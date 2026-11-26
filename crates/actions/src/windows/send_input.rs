//! Windows native input injection via SendInput and SetCursorPos.

use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::Foundation::POINT;

/// Virtual screen metrics covering all connected monitors.
#[derive(Debug, Clone, Copy)]
pub struct ScreenBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ScreenBounds {
    pub fn current() -> Self {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

            // Fallback to primary monitor if virtual metrics fail
            let (width, height) = if width > 0 && height > 0 {
                (width, height)
            } else {
                (
                    GetSystemMetrics(SM_CXSCREEN).max(800),
                    GetSystemMetrics(SM_CYSCREEN).max(600),
                )
            };

            Self { x, y, width, height }
        }
    }
}

/// Send mouse position move to absolute pixel coordinates.
pub fn set_cursor_position(pixel_x: i32, pixel_y: i32) -> bool {
    unsafe {
        SetCursorPos(pixel_x, pixel_y).is_ok()
    }
}

/// Get current system cursor position in screen coordinates.
pub fn get_cursor_position() -> Option<(i32, i32)> {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

/// Dispatch mouse button down or up event.
pub fn send_mouse_button(left: bool, down: bool) {
    let btn = if left {
        crate::MouseButton::Left
    } else {
        crate::MouseButton::Right
    };
    send_mouse_btn(btn, down);
}

/// Dispatch mouse button event for Left, Right, or Middle button.
pub fn send_mouse_btn(button: crate::MouseButton, down: bool) {
    let flag = match (button, down) {
        (crate::MouseButton::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (crate::MouseButton::Left, false) => MOUSEEVENTF_LEFTUP,
        (crate::MouseButton::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (crate::MouseButton::Right, false) => MOUSEEVENTF_RIGHTUP,
        (crate::MouseButton::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
        (crate::MouseButton::Middle, false) => MOUSEEVENTF_MIDDLEUP,
    };

    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flag,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };

    unsafe {
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

/// Dispatch a full mouse button click (down then up).
pub fn send_mouse_click(button: crate::MouseButton) {
    send_mouse_btn(button, true);
    send_mouse_btn(button, false);
}

/// Send vertical mouse wheel scroll (positive = scroll up, negative = scroll down).
pub fn send_mouse_scroll(delta: i32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: delta as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };

    unsafe {
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

/// Send a single key down or key up event.
pub fn send_key_event(vk: VIRTUAL_KEY, key_up: bool) {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if key_up {
        flags |= KEYEVENTF_KEYUP;
    }
    match vk {
        VK_LWIN | VK_RWIN | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN |
        VK_MEDIA_PLAY_PAUSE | VK_MEDIA_NEXT_TRACK | VK_MEDIA_PREV_TRACK | VK_MEDIA_STOP |
        VK_VOLUME_MUTE | VK_VOLUME_DOWN | VK_VOLUME_UP |
        VK_BROWSER_BACK | VK_BROWSER_FORWARD | VK_BROWSER_REFRESH |
        VK_SNAPSHOT => {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        _ => {}
    }

    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };

    unsafe {
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

/// Send a full key click (down then up).
pub fn send_key_click(vk: VIRTUAL_KEY) {
    send_key_event(vk, false);
    send_key_event(vk, true);
}

/// Send a sequence of keys pressed together (e.g. Win + Tab or Ctrl + C) and released in reverse order.
pub fn send_key_combo(keys: &[VIRTUAL_KEY]) {
    for &k in keys {
        send_key_event(k, false);
    }
    for &k in keys.iter().rev() {
        send_key_event(k, true);
    }
}

/// Zoom in screen using Windows Magnifier (Win + Plus / Win + Add).
pub fn send_magnifier_zoom_in() {
    send_key_combo(&[VK_LWIN, VK_ADD]);
    // Also send VK_OEM_PLUS in case numeric keypad is not mapped
    send_key_combo(&[VK_LWIN, VK_OEM_PLUS]);
}

/// Zoom out screen using Windows Magnifier (Win + Minus / Win + Subtract).
pub fn send_magnifier_zoom_out() {
    send_key_combo(&[VK_LWIN, VK_SUBTRACT]);
    send_key_combo(&[VK_LWIN, VK_OEM_MINUS]);
}

/// Close / Exit Windows Magnifier (Win + Esc).
pub fn send_magnifier_close() {
    send_key_combo(&[VK_LWIN, VK_ESCAPE]);
}

/// Send application / browser zoom via Ctrl + MouseWheel.
pub fn send_mouse_zoom(delta: i32) {
    send_key_event(VK_CONTROL, false);
    send_mouse_scroll(delta);
    send_key_event(VK_CONTROL, true);
}

/// Open an arbitrary application, path, or URL asynchronously.
pub fn open_target(target: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn()?;
    }
    #[cfg(not(windows))]
    {
        let _ = target;
    }
    Ok(())
}

/// Get the title of the current foreground window on Windows.
pub fn get_foreground_window_title() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

