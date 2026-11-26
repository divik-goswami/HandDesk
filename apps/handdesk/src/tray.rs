//! System tray integration for HandDesk (Close-to-tray, status tooltip, and context menu).

use crossbeam_channel::{unbounded, Receiver, Sender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use tracing::{debug, error, info};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    ShowWindow,
    TogglePause,
    ToggleDeepSleep,
    ExitApp,
}

#[derive(Debug, Clone)]
pub enum TrayCommand {
    UpdateStatus { is_paused: bool, is_deep_sleep: bool },
    ShowNotification { title: String, message: String },
    Shutdown,
}

pub struct TrayHandle {
    pub event_rx: Receiver<TrayEvent>,
    pub command_tx: Sender<TrayCommand>,
    running: Arc<AtomicBool>,
    thread_handle: Option<JoinHandle<()>>,
}

impl TrayHandle {
    #[cfg(windows)]
    pub fn new() -> Self {
        let (event_tx, event_rx) = unbounded();
        let (command_tx, command_rx) = unbounded();
        let running = Arc::new(AtomicBool::new(true));
        let running_clone = running.clone();

        let thread_handle = thread::spawn(move || {
            run_windows_tray_loop(event_tx, command_rx, running_clone);
        });

        Self {
            event_rx,
            command_tx,
            running,
            thread_handle: Some(thread_handle),
        }
    }

    #[cfg(not(windows))]
    pub fn new() -> Self {
        let (_event_tx, event_rx) = unbounded();
        let (command_tx, _command_rx) = unbounded();
        Self {
            event_rx,
            command_tx,
            running: Arc::new(AtomicBool::new(true)),
            thread_handle: None,
        }
    }

    pub fn update_status(&self, is_paused: bool, is_deep_sleep: bool) {
        let _ = self.command_tx.send(TrayCommand::UpdateStatus { is_paused, is_deep_sleep });
    }

    pub fn show_notification(&self, title: impl Into<String>, message: impl Into<String>) {
        let _ = self.command_tx.send(TrayCommand::ShowNotification {
            title: title.into(),
            message: message.into(),
        });
    }

    pub fn shutdown(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        let _ = self.command_tx.send(TrayCommand::Shutdown);
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

// ---------------------------------------------------------------------------
// Native Windows System Tray Implementation (Win32)
// ---------------------------------------------------------------------------

#[cfg(windows)]
const WM_TRAY_CALLBACK: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 101;
#[cfg(windows)]
const ID_TRAY_OPEN: usize = 1001;
#[cfg(windows)]
const ID_TRAY_PAUSE: usize = 1002;
#[cfg(windows)]
const ID_TRAY_DEEP_SLEEP: usize = 1003;
#[cfg(windows)]
const ID_TRAY_EXIT: usize = 1005;

#[cfg(windows)]
fn encode_wide_str(s: &str, dest: &mut [u16]) {
    let mut i = 0;
    for c in s.encode_utf16() {
        if i + 1 >= dest.len() {
            break;
        }
        dest[i] = c;
        i += 1;
    }
    if i < dest.len() {
        dest[i] = 0;
    }
}

#[cfg(windows)]
fn run_windows_tray_loop(
    event_tx: Sender<TrayEvent>,
    command_rx: Receiver<TrayCommand>,
    running: Arc<AtomicBool>,
) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NOTIFYICONDATAW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
        NIM_MODIFY,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;

    info!("Initializing Windows System Tray worker");

    unsafe {
        let class_name: Vec<u16> = "HandDeskTrayWindowClass\0".encode_utf16().collect();
        let class_pcwstr = PCWSTR(class_name.as_ptr());

        // Register window class for message-only tray window
        let wnd_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(tray_window_proc),
            lpszClassName: class_pcwstr,
            hInstance: windows::Win32::Foundation::HMODULE(std::ptr::null_mut()).into(),
            ..Default::default()
        };

        let _ = RegisterClassExW(&wnd_class);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_pcwstr,
            class_pcwstr,
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            HWND(std::ptr::null_mut()),
            HMENU(std::ptr::null_mut()),
            windows::Win32::Foundation::HMODULE(std::ptr::null_mut()),
            None,
        );

        if hwnd.is_err() || hwnd.as_ref().unwrap().0.is_null() {
            error!("Failed to create hidden window for System Tray");
            return;
        }
        let hwnd = hwnd.unwrap();

        // Load standard application icon for tray
        let hicon = LoadIconW(windows::Win32::Foundation::HMODULE(std::ptr::null_mut()), IDI_APPLICATION)
            .unwrap_or(HICON(std::ptr::null_mut()));

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 100,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: hicon,
            ..Default::default()
        };
        encode_wide_str("HandDesk - Gestures Active (Double-clap to pause)", &mut nid.szTip);

        let added = Shell_NotifyIconW(NIM_ADD, &nid);
        if !added.as_bool() {
            error!("Shell_NotifyIconW NIM_ADD failed");
        } else {
            info!("System Tray icon successfully added");
        }

        let mut is_paused = false;
        let mut is_deep_sleep = false;

        // Tray message loop
        let mut msg = MSG::default();

        while running.load(Ordering::Relaxed) {
            // 1. Process pending commands from HandDesk application
            while let Ok(cmd) = command_rx.try_recv() {
                match cmd {
                    TrayCommand::UpdateStatus { is_paused: p, is_deep_sleep: d } => {
                        is_paused = p;
                        is_deep_sleep = d;
                        let tip_text = if is_deep_sleep {
                            "HandDesk - Deep Sleep (0% GPU / Game Mode)"
                        } else if is_paused {
                            "HandDesk - Gestures Paused (Double-clap to resume)"
                        } else {
                            "HandDesk - Gestures Active (Double-clap to pause)"
                        };
                        encode_wide_str(tip_text, &mut nid.szTip);
                        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                    }
                    TrayCommand::ShowNotification { title, message } => {
                        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_INFO;
                        encode_wide_str(&message, &mut nid.szInfo);
                        encode_wide_str(&title, &mut nid.szInfoTitle);
                        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                    }
                    TrayCommand::Shutdown => {
                        running.store(false, Ordering::Relaxed);
                        break;
                    }
                }
            }

            // 2. Poll Win32 messages
            while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_TRAY_CALLBACK {
                    let mouse_event = (msg.lParam.0 & 0xFFFF) as u32;

                    // Left click or double-click restores/shows HandDesk window
                    if mouse_event == WM_LBUTTONUP || mouse_event == WM_LBUTTONDBLCLK {
                        let _ = event_tx.send(TrayEvent::ShowWindow);
                    } else if mouse_event == WM_RBUTTONUP {
                        // Right click pops up native tray context menu
                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);

                        let hmenu = CreatePopupMenu().unwrap_or(HMENU(std::ptr::null_mut()));
                        if !hmenu.0.is_null() {
                            let open_txt: Vec<u16> = "🖐 Open HandDesk\0".encode_utf16().collect();
                            let pause_txt: Vec<u16> = if is_paused {
                                "▶ Resume Gestures (Double-Clap)\0"
                            } else {
                                "⏸ Pause Gestures (Double-Clap)\0"
                            }
                            .encode_utf16()
                            .collect();

                            let sleep_txt: Vec<u16> = if is_deep_sleep {
                                "⚡ Wake Up (Exit Deep Sleep)\0"
                            } else {
                                "💤 Deep Sleep (0% GPU / Game Mode)\0"
                            }
                            .encode_utf16()
                            .collect();

                            let exit_txt: Vec<u16> = "❌ Exit HandDesk\0".encode_utf16().collect();

                            let _ = AppendMenuW(hmenu, MF_STRING, ID_TRAY_OPEN, PCWSTR(open_txt.as_ptr()));
                            let _ = AppendMenuW(hmenu, MF_STRING, ID_TRAY_PAUSE, PCWSTR(pause_txt.as_ptr()));
                            let _ = AppendMenuW(hmenu, MF_STRING, ID_TRAY_DEEP_SLEEP, PCWSTR(sleep_txt.as_ptr()));
                            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR(std::ptr::null()));
                            let _ = AppendMenuW(hmenu, MF_STRING, ID_TRAY_EXIT, PCWSTR(exit_txt.as_ptr()));

                            let _ = SetForegroundWindow(hwnd);
                            let selected = TrackPopupMenu(
                                hmenu,
                                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                None,
                            );
                            let _ = DestroyMenu(hmenu);

                            match selected.0 as usize {
                                ID_TRAY_OPEN => {
                                    let _ = event_tx.send(TrayEvent::ShowWindow);
                                }
                                ID_TRAY_PAUSE => {
                                    let _ = event_tx.send(TrayEvent::TogglePause);
                                }
                                ID_TRAY_DEEP_SLEEP => {
                                    let _ = event_tx.send(TrayEvent::ToggleDeepSleep);
                                }
                                ID_TRAY_EXIT => {
                                    let _ = event_tx.send(TrayEvent::ExitApp);
                                }
                                _ => {}
                            }
                        }
                    }
                } else {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            thread::sleep(std::time::Duration::from_millis(35));
        }

        // Cleanup tray icon on thread exit
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        let _ = DestroyWindow(hwnd);
        debug!("Windows System Tray worker exited cleanly");
    }
}

#[cfg(windows)]
unsafe extern "system" fn tray_window_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam)
}
