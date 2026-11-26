//! Gesture-to-Desktop Action Dispatcher (Phase 4).

use std::collections::HashMap;
use std::time::Instant;
use tracker::{HandFrame, Handedness};
use gestures::DetectedGesture;
use serde::{Deserialize, Serialize};

#[cfg(windows)]
use crate::windows::send_input::*;
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Filter which hand is allowed to trigger a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HandFilter {
    Any,
    Left,
    Right,
    Both,
}

impl Default for HandFilter {
    fn default() -> Self {
        Self::Any
    }
}

impl HandFilter {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Any => "Either Hand",
            Self::Left => "Left Hand Only",
            Self::Right => "Right Hand Only",
            Self::Both => "Both Hands Simultaneously",
        }
    }
}

/// Palm orientation condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PalmOrientation {
    Any,
    FacingCamera,
    FacingAway,
    FacingUp,
    FacingDown,
}

impl Default for PalmOrientation {
    fn default() -> Self {
        Self::Any
    }
}

impl PalmOrientation {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Any => "Any Orientation",
            Self::FacingCamera => "Palm Facing Camera",
            Self::FacingAway => "Palm Facing Away",
            Self::FacingUp => "Palm Facing Upward",
            Self::FacingDown => "Palm Facing Downward",
        }
    }
}

/// Trigger behavior for a gesture rule.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum TriggerMode {
    /// Fire once when gesture is recognized; must release gesture to re-arm.
    OnTrigger,
    /// Fire repeatedly every `interval_ms` while gesture is held.
    RepeatWhileHeld { interval_ms: u64 },
    /// Fire when gesture is released.
    OnRelease,
    /// Fire when gesture is triggered twice within `window_ms`.
    DoubleActivation { window_ms: u64 },
    /// Continuous proportional movement control while holding gesture.
    ContinuousMotion { sensitivity: f32 },
}

impl Default for TriggerMode {
    fn default() -> Self {
        Self::OnTrigger
    }
}

/// Target engine for continuous zoom actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoomMode {
    /// Windows Magnifier (Win + Plus / Win + Minus)
    Magnifier,
    /// Application and browser canvas zoom (Ctrl + MouseWheel)
    Application,
    /// Both Windows Magnifier and application zoom
    Both,
}

impl Default for ZoomMode {
    fn default() -> Self {
        Self::Magnifier
    }
}

/// Supported desktop actions across all 16 categories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionType {
    None,

    // A. Mouse and Pointer
    MouseMoveCursor,
    MouseLeftClick,
    MouseRightClick,
    MouseDoubleClick,
    MouseMiddleClick,
    MouseClickAndHold,
    MouseReleaseButton,
    MouseScrollUp,
    MouseScrollDown,
    MouseScrollLeft,
    MouseScrollRight,
    MouseZoomIn,
    MouseZoomOut,
    MouseMoveEdgeLeft,
    MouseMoveEdgeRight,
    MouseMoveCenter,

    // B. Keyboard and Shortcuts
    KeyEnter,
    KeyEscape,
    KeySpace,
    KeyTab,
    KeyBackspace,
    KeyDelete,
    KeyArrowUp,
    KeyArrowDown,
    KeyArrowLeft,
    KeyArrowRight,
    KeyF1, KeyF2, KeyF3, KeyF4, KeyF5, KeyF6,
    KeyF7, KeyF8, KeyF9, KeyF10, KeyF11, KeyF12,
    Copy,
    Paste,
    Cut,
    Undo,
    Redo,
    SelectAll,
    Find,
    Save,
    SaveAs,
    Print,
    OpenTaskMgr,
    OpenTerminal,
    OpenClipboardHistory,
    ShowVirtualKeyboard,
    KeyCombo(Vec<String>),
    KeySequence(Vec<String>),

    // C. Window Management
    WindowSwitchActive, // Alt+Tab
    WindowSwitchPrev,   // Alt+Shift+Tab
    TaskView,           // Win+Tab
    ShowDesktop,        // Win+D
    WindowMinimize,     // Win+Down
    WindowMaximize,     // Win+Up
    WindowRestore,
    WindowClose,        // Alt+F4
    WindowToggleFullscreen, // F11
    WindowSnapLeft,     // Win+Left
    WindowSnapRight,    // Win+Right
    WindowSnapTop,      // Win+Up
    WindowSnapBottom,   // Win+Down
    WindowCenter,
    WindowMoveToNextMonitor, // Win+Shift+Right
    WindowMoveToPrevMonitor, // Win+Shift+Left
    DesktopNew,         // Ctrl+Win+D
    DesktopClose,       // Ctrl+Win+F4
    DesktopNext,        // Ctrl+Win+Right
    DesktopPrev,        // Ctrl+Win+Left

    // D. Audio and Microphone
    VolumeUp,
    VolumeDown,
    VolumeMute,
    VolumeSetPercent(u32),
    MicMuteToggle,
    PushToTalk,
    StartAudioRecording,
    StopAudioRecording,

    // E. Media Controls
    MediaPlayPause,
    MediaNextTrack,
    MediaPrevTrack,
    MediaStop,
    MediaSeekForward,
    MediaSeekBackward,
    MediaSpeedUp,
    MediaSpeedDown,
    MediaToggleFullscreen,
    MediaTogglePiP,

    // F. Browser Controls
    BrowserNewTab,
    BrowserCloseTab,
    BrowserReopenTab,
    BrowserNextTab,
    BrowserPrevTab,
    BrowserNewWindow,
    BrowserCloseWindow,
    BrowserRefresh,
    BrowserBack,
    BrowserForward,
    BrowserFocusAddress,
    BrowserBookmarks,
    BrowserDownloads,
    BrowserHistory,
    BrowserZoomIn,
    BrowserZoomOut,
    BrowserZoomReset,
    BrowserDevTools,

    // G. Website & Custom URL Launcher
    LaunchUrl {
        url: String,
        browser: String,
        new_window: bool,
        private_mode: bool,
    },

    // H. Display and Screen
    BrightnessUp,
    BrightnessDown,
    BrightnessSet(u32),
    ToggleNightLight,
    ScreenMagnifierZoomIn,
    ScreenMagnifierZoomOut,
    ScreenMagnifierClose,
    ContinuousZoom { mode: ZoomMode },
    ContinuousVolume,
    ContinuousScroll,
    ContinuousScrub,
    Screenshot,           // Win+Shift+S
    ScreenshotFull,       // PrintScreen
    ScreenshotWindow,     // Alt+PrintScreen
    ScreenRecordToggle,   // Win+Alt+R

    // I. System and Power
    LockScreen,
    SystemSleep,
    SystemHibernate,
    SystemShutdown,
    SystemRestart,
    SystemLogout,
    OpenSettings,
    ToggleWiFi,
    ToggleBluetooth,
    DeepSleep,            // 0% GPU / Game Mode: shuts down camera & vision inference
    ToggleGestureControl, // Small switch: toggle pause/resume gesture control

    // J. Application Controls
    LaunchTarget(String),
    LaunchTargetWithArgs { target: String, args: Vec<String> },
    CloseActiveApp,
    KillProcess(String),

    // K. Developer Tools
    DevCommandPalette,
    DevToggleSidebar,
    DevToggleTerminal,
    DevFormatDocument,
    DevRunCode,
    DevStopCode,
    DevSaveProject,

    // L. Creative Software
    CreativeBrushSizeInc,
    CreativeBrushSizeDec,
    CreativeZoomCanvas,
    CreativePanCanvas,
    CreativeCutClip,
    CreativeSplitClip,

    // M. Gaming
    GameOverlay,
    GameFPSCounter,

    // N. AI Assistant
    AIAssistantActivate,
    AIVoiceInput,

    // O. External Devices & Webhooks
    Webhook {
        url: String,
        method: String,
    },

    // P. Custom Actions
    CustomCommand(String),
}

impl Default for ActionType {
    fn default() -> Self {
        Self::None
    }
}

impl ActionType {
    pub fn display_name(&self) -> String {
        match self {
            Self::None => "No Action".into(),

            // A. Mouse
            Self::MouseMoveCursor => "Mouse: Move Cursor".into(),
            Self::MouseLeftClick => "Mouse: Left Click".into(),
            Self::MouseRightClick => "Mouse: Right Click".into(),
            Self::MouseDoubleClick => "Mouse: Double Click".into(),
            Self::MouseMiddleClick => "Mouse: Middle Click".into(),
            Self::MouseClickAndHold => "Mouse: Click and Hold (Drag)".into(),
            Self::MouseReleaseButton => "Mouse: Release Buttons (Drop)".into(),
            Self::MouseScrollUp => "Mouse: Scroll Up".into(),
            Self::MouseScrollDown => "Mouse: Scroll Down".into(),
            Self::MouseScrollLeft => "Mouse: Horizontal Scroll Left".into(),
            Self::MouseScrollRight => "Mouse: Horizontal Scroll Right".into(),
            Self::MouseZoomIn => "Mouse: Zoom In (Ctrl+Scroll)".into(),
            Self::MouseZoomOut => "Mouse: Zoom Out (Ctrl+Scroll)".into(),
            Self::MouseMoveCenter => "Mouse: Move to Center".into(),
            Self::MouseMoveEdgeLeft => "Mouse: Move to Left Edge".into(),
            Self::MouseMoveEdgeRight => "Mouse: Move to Right Edge".into(),

            // B. Keyboard
            Self::KeyEnter => "Key: Enter".into(),
            Self::KeyEscape => "Key: Escape (Esc)".into(),
            Self::KeySpace => "Key: Spacebar".into(),
            Self::KeyTab => "Key: Tab".into(),
            Self::KeyBackspace => "Key: Backspace".into(),
            Self::KeyDelete => "Key: Delete".into(),
            Self::KeyArrowUp => "Key: Arrow Up".into(),
            Self::KeyArrowDown => "Key: Arrow Down".into(),
            Self::KeyArrowLeft => "Key: Arrow Left".into(),
            Self::KeyArrowRight => "Key: Arrow Right".into(),
            Self::KeyF1 => "Key: F1".into(),
            Self::KeyF2 => "Key: F2".into(),
            Self::KeyF3 => "Key: F3".into(),
            Self::KeyF4 => "Key: F4".into(),
            Self::KeyF5 => "Key: F5 (Refresh)".into(),
            Self::KeyF6 => "Key: F6".into(),
            Self::KeyF7 => "Key: F7".into(),
            Self::KeyF8 => "Key: F8".into(),
            Self::KeyF9 => "Key: F9".into(),
            Self::KeyF10 => "Key: F10".into(),
            Self::KeyF11 => "Key: F11 (Fullscreen)".into(),
            Self::KeyF12 => "Key: F12 (DevTools)".into(),
            Self::Copy => "Clipboard: Copy (Ctrl + C)".into(),
            Self::Paste => "Clipboard: Paste (Ctrl + V)".into(),
            Self::Cut => "Clipboard: Cut (Ctrl + X)".into(),
            Self::Undo => "Edit: Undo (Ctrl + Z)".into(),
            Self::Redo => "Edit: Redo (Ctrl + Y)".into(),
            Self::SelectAll => "Edit: Select All (Ctrl + A)".into(),
            Self::Find => "Edit: Find (Ctrl + F)".into(),
            Self::Save => "File: Save (Ctrl + S)".into(),
            Self::SaveAs => "File: Save As (Ctrl + Shift + S)".into(),
            Self::Print => "File: Print (Ctrl + P)".into(),
            Self::OpenTaskMgr => "System: Task Manager (Ctrl+Shift+Esc)".into(),
            Self::OpenTerminal => "System: Open Terminal / PowerShell".into(),
            Self::OpenClipboardHistory => "Clipboard: History (Win + V)".into(),
            Self::ShowVirtualKeyboard => "Input: On-Screen Keyboard (Ctrl+Win+O)".into(),
            Self::KeyCombo(keys) => format!("Hotkey: {}", keys.join(" + ")),
            Self::KeySequence(keys) => format!("Macro: {}", keys.join(" → ")),

            // C. Window
            Self::WindowSwitchActive => "Window: Switch Window (Alt + Tab)".into(),
            Self::WindowSwitchPrev => "Window: Switch Prev (Alt + Shift + Tab)".into(),
            Self::TaskView => "Window: Task View (Win + Tab)".into(),
            Self::ShowDesktop => "Desktop: Show Desktop (Win + D)".into(),
            Self::WindowMinimize => "Window: Minimize (Win + Down)".into(),
            Self::WindowMaximize => "Window: Maximize (Win + Up)".into(),
            Self::WindowRestore => "Window: Restore (Win + Down)".into(),
            Self::WindowClose => "Window: Close (Alt + F4)".into(),
            Self::WindowToggleFullscreen => "Window: Fullscreen (F11)".into(),
            Self::WindowSnapLeft => "Window: Snap Left (Win + Left)".into(),
            Self::WindowSnapRight => "Window: Snap Right (Win + Right)".into(),
            Self::WindowSnapTop => "Window: Snap Top (Win + Up)".into(),
            Self::WindowSnapBottom => "Window: Snap Bottom (Win + Down)".into(),
            Self::WindowCenter => "Window: Center Window".into(),
            Self::WindowMoveToNextMonitor => "Window: Move Next Monitor (Win+Shift+Right)".into(),
            Self::WindowMoveToPrevMonitor => "Window: Move Prev Monitor (Win+Shift+Left)".into(),
            Self::DesktopNew => "Virtual Desktop: New (Ctrl + Win + D)".into(),
            Self::DesktopClose => "Virtual Desktop: Close (Ctrl + Win + F4)".into(),
            Self::DesktopNext => "Virtual Desktop: Next (Ctrl + Win + Right)".into(),
            Self::DesktopPrev => "Virtual Desktop: Prev (Ctrl + Win + Left)".into(),

            // D. Audio
            Self::VolumeUp => "Volume: Volume Up".into(),
            Self::VolumeDown => "Volume: Volume Down".into(),
            Self::VolumeMute => "Volume: Mute / Unmute".into(),
            Self::VolumeSetPercent(pct) => format!("Volume: Set to {}%", pct),
            Self::MicMuteToggle => "Microphone: Mute / Unmute (Win+Alt+K)".into(),
            Self::PushToTalk => "Microphone: Push to Talk".into(),
            Self::StartAudioRecording => "Audio: Start Recording".into(),
            Self::StopAudioRecording => "Audio: Stop Recording".into(),

            // E. Media
            Self::MediaPlayPause => "Media: Play / Pause".into(),
            Self::MediaNextTrack => "Media: Next Track".into(),
            Self::MediaPrevTrack => "Media: Previous Track".into(),
            Self::MediaStop => "Media: Stop".into(),
            Self::MediaSeekForward => "Media: Seek Forward (+10s)".into(),
            Self::MediaSeekBackward => "Media: Seek Backward (-10s)".into(),
            Self::MediaSpeedUp => "Media: Increase Speed (Shift + >)".into(),
            Self::MediaSpeedDown => "Media: Decrease Speed (Shift + <)".into(),
            Self::MediaToggleFullscreen => "Media: Toggle Fullscreen (F)".into(),
            Self::MediaTogglePiP => "Media: Picture-in-Picture".into(),

            // F. Browser
            Self::BrowserNewTab => "Browser: New Tab (Ctrl + T)".into(),
            Self::BrowserCloseTab => "Browser: Close Tab (Ctrl + W)".into(),
            Self::BrowserReopenTab => "Browser: Reopen Tab (Ctrl+Shift+T)".into(),
            Self::BrowserNextTab => "Browser: Next Tab (Ctrl + Tab)".into(),
            Self::BrowserPrevTab => "Browser: Previous Tab (Ctrl + Shift + Tab)".into(),
            Self::BrowserNewWindow => "Browser: New Window (Ctrl + N)".into(),
            Self::BrowserCloseWindow => "Browser: Close Window (Ctrl+Shift+W)".into(),
            Self::BrowserRefresh => "Browser: Refresh (F5)".into(),
            Self::BrowserBack => "Browser: Navigate Back (Alt + Left)".into(),
            Self::BrowserForward => "Browser: Navigate Forward (Alt + Right)".into(),
            Self::BrowserFocusAddress => "Browser: Focus Address Bar (Ctrl + L)".into(),
            Self::BrowserBookmarks => "Browser: Bookmarks (Ctrl+Shift+O)".into(),
            Self::BrowserDownloads => "Browser: Downloads (Ctrl + J)".into(),
            Self::BrowserHistory => "Browser: History (Ctrl + H)".into(),
            Self::BrowserZoomIn => "Browser: Zoom In (Ctrl + +)".into(),
            Self::BrowserZoomOut => "Browser: Zoom Out (Ctrl + -)".into(),
            Self::BrowserZoomReset => "Browser: Reset Zoom (Ctrl + 0)".into(),
            Self::BrowserDevTools => "Browser: DevTools (F12)".into(),

            // G. Website
            Self::LaunchUrl { url, browser, .. } => {
                let b_str = if browser.is_empty() || browser == "Default" { "" } else { &format!(" [{}]", browser) };
                format!("Open Website: {}{}", url, b_str)
            }

            // H. Display
            Self::BrightnessUp => "Display: Brightness Up".into(),
            Self::BrightnessDown => "Display: Brightness Down".into(),
            Self::BrightnessSet(pct) => format!("Display: Set Brightness to {}%", pct),
            Self::ToggleNightLight => "Display: Toggle Quick Settings (Win + A)".into(),
            Self::ScreenMagnifierZoomIn => "Screen Magnifier: Zoom In (Win + Plus)".into(),
            Self::ScreenMagnifierZoomOut => "Screen Magnifier: Zoom Out (Win + Minus)".into(),
            Self::ScreenMagnifierClose => "Screen Magnifier: Exit (Win + Esc)".into(),
            Self::ContinuousZoom { mode } => match mode {
                ZoomMode::Magnifier => "Two-Hand Pinch: Magnify Screen (Win + / -)".into(),
                ZoomMode::Application => "Two-Hand Pinch: App Canvas Zoom (Ctrl + Wheel)".into(),
                ZoomMode::Both => "Two-Hand Pinch: Screen & App Zoom".into(),
            },
            Self::ContinuousVolume => "Continuous Motion: Volume Control (Hand Up/Down)".into(),
            Self::ContinuousScroll => "Continuous Motion: Vertical Scroll (Hand Up/Down)".into(),
            Self::ContinuousScrub => "Continuous Motion: Timeline Scrub (Hand Left/Right)".into(),
            Self::Screenshot => "Capture: Snipping Tool (Win + Shift + S)".into(),
            Self::ScreenshotFull => "Capture: Full Screen (PrintScreen)".into(),
            Self::ScreenshotWindow => "Capture: Active Window (Alt + PrintScreen)".into(),
            Self::ScreenRecordToggle => "Capture: Screen Recording (Win + Alt + R)".into(),

            // I. System
            Self::LockScreen => "System: Lock PC (Win + L)".into(),
            Self::SystemSleep => "System: Sleep PC".into(),
            Self::SystemHibernate => "System: Hibernate PC".into(),
            Self::SystemShutdown => "System: Shut Down PC (30s timer)".into(),
            Self::SystemRestart => "System: Restart PC (30s timer)".into(),
            Self::SystemLogout => "System: Log Out User".into(),
            Self::OpenSettings => "System: Windows Settings (Win + I)".into(),
            Self::ToggleWiFi => "System: Toggle Wi-Fi / Action Center".into(),
            Self::ToggleBluetooth => "System: Toggle Bluetooth / Action Center".into(),
            Self::DeepSleep => "System: Deep Sleep (0% GPU / Game Mode)".into(),
            Self::ToggleGestureControl => "Control: Toggle Gesture Pause / Resume".into(),

            // J. App
            Self::LaunchTarget(target) => format!("Launch App: {}", target),
            Self::LaunchTargetWithArgs { target, args } => format!("Launch App: {} {}", target, args.join(" ")),
            Self::CloseActiveApp => "App: Close Active Window (Alt + F4)".into(),
            Self::KillProcess(name) => format!("App: Kill Process ({})", name),

            // K. Dev
            Self::DevCommandPalette => "Dev: Command Palette (Ctrl+Shift+P)".into(),
            Self::DevToggleSidebar => "Dev: Toggle Sidebar (Ctrl + B)".into(),
            Self::DevToggleTerminal => "Dev: Toggle Terminal (Ctrl + `)".into(),
            Self::DevFormatDocument => "Dev: Format Document (Shift+Alt+F)".into(),
            Self::DevRunCode => "Dev: Run / Debug (F5)".into(),
            Self::DevStopCode => "Dev: Stop Execution (Shift + F5)".into(),
            Self::DevSaveProject => "Dev: Save All (Ctrl + K S)".into(),

            // L. Creative
            Self::CreativeBrushSizeInc => "Creative: Increase Brush Size (])".into(),
            Self::CreativeBrushSizeDec => "Creative: Decrease Brush Size ([)".into(),
            Self::CreativeZoomCanvas => "Creative: Zoom Canvas (Z)".into(),
            Self::CreativePanCanvas => "Creative: Pan Canvas (Space)".into(),
            Self::CreativeCutClip => "Creative: Cut Clip (Ctrl + K)".into(),
            Self::CreativeSplitClip => "Creative: Split Clip (S)".into(),

            // M. Gaming
            Self::GameOverlay => "Game: Xbox Game Bar (Win + G)".into(),
            Self::GameFPSCounter => "Game: Performance / FPS Widget".into(),

            // N. AI
            Self::AIAssistantActivate => "AI: Open Copilot / Assistant (Win + C)".into(),
            Self::AIVoiceInput => "AI: Voice Dictation (Win + H)".into(),

            // O. Webhook
            Self::Webhook { url, method } => format!("Webhook: {} {}", method, url),

            // P. Custom
            Self::CustomCommand(cmd) => format!("Command: {}", cmd),
        }
    }

    pub fn all_standard() -> &'static [ActionType] {
        &[
            Self::None,
            Self::MediaPlayPause,
            Self::MediaNextTrack,
            Self::MediaPrevTrack,
            Self::VolumeUp,
            Self::VolumeDown,
            Self::VolumeMute,
            Self::WindowSnapLeft,
            Self::WindowSnapRight,
            Self::WindowMinimize,
            Self::WindowMaximize,
            Self::ShowDesktop,
            Self::TaskView,
            Self::WindowSwitchActive,
            Self::DesktopNext,
            Self::DesktopPrev,
            Self::BrowserBack,
            Self::BrowserForward,
            Self::BrowserRefresh,
            Self::BrowserNewTab,
            Self::BrowserCloseTab,
            Self::Copy,
            Self::Paste,
            Self::Undo,
            Self::SelectAll,
            Self::Screenshot,
            Self::LockScreen,
        ]
    }
}

fn default_hold_duration() -> u64 { 0 }
fn default_cooldown() -> u64 { 200 }
fn default_min_confidence() -> f32 { 0.70 }
fn default_true() -> bool { true }

/// A user-configured rule binding a gesture to an action with full behavior & context options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GestureActionRule {
    pub id: String,
    pub name: String,
    pub gesture_name: String,
    #[serde(default)]
    pub is_dynamic: bool,
    #[serde(default)]
    pub hand: HandFilter,
    #[serde(default)]
    pub palm_orientation: PalmOrientation,
    pub action: ActionType,
    #[serde(default)]
    pub trigger_mode: TriggerMode,
    #[serde(default = "default_hold_duration")]
    pub hold_duration_ms: u64,
    #[serde(default = "default_cooldown")]
    pub cooldown_ms: u64,
    #[serde(default = "default_min_confidence")]
    pub min_confidence: f32,
    #[serde(default = "default_true")]
    pub sound_feedback: bool,
    #[serde(default = "default_true")]
    pub visual_feedback: bool,
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub app_condition: String,
    #[serde(default)]
    pub priority: i32,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl GestureActionRule {
    pub fn new(
        name: impl Into<String>,
        gesture_name: impl Into<String>,
        hand: HandFilter,
        action: ActionType,
        trigger_mode: TriggerMode,
    ) -> Self {
        let name_str = name.into();
        let id = format!("{}_{}", name_str.to_lowercase().replace(' ', "_"), Instant::now().elapsed().as_nanos());
        Self {
            id,
            name: name_str,
            gesture_name: gesture_name.into(),
            is_dynamic: false,
            hand,
            palm_orientation: PalmOrientation::Any,
            action,
            trigger_mode,
            hold_duration_ms: 0,
            cooldown_ms: 200,
            min_confidence: 0.70,
            sound_feedback: true,
            visual_feedback: true,
            profile_id: String::new(),
            app_condition: String::new(),
            priority: 0,
            enabled: true,
        }
    }
}

/// Event emitted when an action rule is triggered.
#[derive(Debug, Clone)]
pub struct DispatchedEvent {
    pub rule_id: String,
    pub rule_name: String,
    pub gesture_name: String,
    pub action: ActionType,
    pub timestamp_sec: f32,
}

#[derive(Debug, Default)]
struct RuleRuntimeState {
    fired_for_current_hold: bool,
    held_since_sec: Option<f32>,
    last_dispatched_sec: Option<f32>,
    last_trigger_instant: Option<Instant>,
}

/// Central action dispatcher engine.
pub struct ActionDispatcher {
    rules: Vec<GestureActionRule>,
    state: HashMap<String, RuleRuntimeState>,
    pub recent_dispatched: Vec<DispatchedEvent>,
    pub active_profile: String,
    pub gesture_control_enabled: bool,
    pub enable_double_clap: bool,
    single_motion_trackers: [gestures::SingleHandMotionTracker; 2],
}

impl ActionDispatcher {
    pub fn new(rules: Vec<GestureActionRule>) -> Self {
        Self {
            rules,
            state: HashMap::new(),
            recent_dispatched: Vec::new(),
            active_profile: String::new(),
            gesture_control_enabled: true,
            enable_double_clap: true,
            single_motion_trackers: [gestures::SingleHandMotionTracker::new(), gestures::SingleHandMotionTracker::new()],
        }
    }

    pub fn set_rules(&mut self, rules: Vec<GestureActionRule>) {
        self.rules = rules;
    }

    pub fn rules(&self) -> &[GestureActionRule] {
        &self.rules
    }

    pub fn rules_mut(&mut self) -> &mut Vec<GestureActionRule> {
        &mut self.rules
    }

    pub fn set_active_profile(&mut self, profile_id: impl Into<String>) {
        self.active_profile = profile_id.into();
    }

    pub fn set_gesture_control_enabled(&mut self, enabled: bool) {
        self.gesture_control_enabled = enabled;
    }

    pub fn is_gesture_control_enabled(&self) -> bool {
        self.gesture_control_enabled
    }

    pub fn set_enable_double_clap(&mut self, enabled: bool) {
        self.enable_double_clap = enabled;
    }

    /// Update dispatcher state with current hand, gesture detections, and bimanual motion state.
    pub fn update(
        &mut self,
        hand_frame: &HandFrame,
        detected_gestures: &[Option<DetectedGesture>],
        bimanual_state: Option<&gestures::BimanualMotionState>,
        timestamp_sec: f32,
    ) -> Vec<DispatchedEvent> {
        let mut newly_dispatched = Vec::new();

        // 0. Double Clap Toggle (Small Switch: clap twice to pause / resume gesture control)
        if self.enable_double_clap && bimanual_state.map(|b| b.is_double_clap).unwrap_or(false) {
            self.gesture_control_enabled = !self.gesture_control_enabled;
            newly_dispatched.push(DispatchedEvent {
                rule_id: "system_double_clap".into(),
                rule_name: if self.gesture_control_enabled {
                    "▶ Gestures Resumed (Double Clap)".into()
                } else {
                    "⏸ Gestures Paused (Double Clap)".into()
                },
                gesture_name: "DoubleClap".into(),
                action: ActionType::ToggleGestureControl,
                timestamp_sec,
            });
            play_audio_chime();
        }

        for rule in &self.rules {
            if !rule.enabled
                || rule.action == ActionType::None
                || rule.gesture_name == "(None)"
                || rule.gesture_name == "None"
                || rule.gesture_name.is_empty()
            {
                continue;
            }

            // When gestures are paused (Small Switch), suppress normal actions except toggle/deep sleep
            if !self.gesture_control_enabled && rule.action != ActionType::ToggleGestureControl && rule.action != ActionType::DeepSleep {
                continue;
            }

            // Profile condition check
            if !rule.profile_id.is_empty() && !self.active_profile.is_empty() && rule.profile_id != self.active_profile {
                continue;
            }

            // Hand matching check
            let mut _gesture_confidence = 0.0f32;
            let mut gesture_hold_frames = 0;
            let mut active_hand_idx = None;
            let mut is_bimanual_continuous_zoom = false;

            let is_active = match rule.hand {
                HandFilter::Both => {
                    if let Some(bi) = bimanual_state {
                        if bi.both_hands_present && gestures::matches_bimanual_rule(&rule.gesture_name, bi) {
                            _gesture_confidence = bi.confidence;
                            gesture_hold_frames = 2;

                            // Handle continuous bimanual pinch-to-zoom ticks immediately
                            if bi.is_bimanual_pinch && (rule.gesture_name == "BimanualPinchZoom" || matches!(rule.action, ActionType::ContinuousZoom { .. })) {
                                is_bimanual_continuous_zoom = true;
                                if bi.zoom_ticks != 0 {
                                    if bi.zoom_ticks > 0 {
                                        match &rule.action {
                                            ActionType::ContinuousZoom { mode } => match mode {
                                                ZoomMode::Magnifier => send_magnifier_zoom_in(),
                                                ZoomMode::Application => send_mouse_zoom(120),
                                                ZoomMode::Both => {
                                                    send_magnifier_zoom_in();
                                                    send_mouse_zoom(120);
                                                }
                                            },
                                            ActionType::MouseZoomIn => send_mouse_zoom(120),
                                            ActionType::ScreenMagnifierZoomIn => send_magnifier_zoom_in(),
                                            _ => execute_action(&rule.action),
                                        }
                                        newly_dispatched.push(DispatchedEvent {
                                            rule_id: rule.id.clone(),
                                            rule_name: rule.name.clone(),
                                            gesture_name: "Bimanual Pinch (Zoom In)".into(),
                                            action: rule.action.clone(),
                                            timestamp_sec,
                                        });
                                    } else {
                                        match &rule.action {
                                            ActionType::ContinuousZoom { mode } => match mode {
                                                ZoomMode::Magnifier => send_magnifier_zoom_out(),
                                                ZoomMode::Application => send_mouse_zoom(-120),
                                                ZoomMode::Both => {
                                                    send_magnifier_zoom_out();
                                                    send_mouse_zoom(-120);
                                                }
                                            },
                                            ActionType::MouseZoomOut => send_mouse_zoom(-120),
                                            ActionType::ScreenMagnifierZoomOut => send_magnifier_zoom_out(),
                                            _ => execute_action(&rule.action),
                                        }
                                        newly_dispatched.push(DispatchedEvent {
                                            rule_id: rule.id.clone(),
                                            rule_name: rule.name.clone(),
                                            gesture_name: "Bimanual Pinch (Zoom Out)".into(),
                                            action: rule.action.clone(),
                                            timestamp_sec,
                                        });
                                    }
                                }
                                true
                            } else {
                                true
                            }
                        } else {
                            false
                        }
                    } else if hand_frame.hands.len() >= 2 {
                        hand_frame.hands.iter().enumerate().any(|(idx, _)| {
                            if let Some(Some(g)) = detected_gestures.get(idx) {
                                let g_name = match &g.id {
                                    gestures::GestureId::Builtin(b) => format!("{:?}", b),
                                    gestures::GestureId::Custom(c) => c.clone(),
                                };
                                let matches_gesture = g_name == rule.gesture_name
                                    || (rule.gesture_name == "OkSign" && g_name == "Pinch")
                                    || (rule.gesture_name == "TwoFingers" && g_name == "Peace");
                                if matches_gesture && g.confidence >= rule.min_confidence {
                                    _gesture_confidence = g.confidence;
                                    gesture_hold_frames = g.hold_frames;
                                    true
                                } else {
                                    false
                                }
                            } else {
                                false
                            }
                        })
                    } else {
                        false
                    }
                }
                _ => {
                    let mut found = false;
                    for (idx, hand) in hand_frame.hands.iter().enumerate() {
                        let hand_matches = match rule.hand {
                            HandFilter::Any => true,
                            HandFilter::Left => hand.handedness == Handedness::Left,
                            HandFilter::Right => hand.handedness == Handedness::Right,
                            HandFilter::Both => unreachable!(),
                        };
                        if !hand_matches {
                            continue;
                        }

                        if let Some(Some(g)) = detected_gestures.get(idx) {
                            let g_name = match &g.id {
                                gestures::GestureId::Builtin(b) => format!("{:?}", b),
                                gestures::GestureId::Custom(c) => c.clone(),
                            };
                            let matches_gesture = g_name == rule.gesture_name
                                || (rule.gesture_name == "OkSign" && g_name == "Pinch")
                                || (rule.gesture_name == "TwoFingers" && g_name == "Peace");

                            if matches_gesture && g.confidence >= rule.min_confidence {
                                _gesture_confidence = g.confidence;
                                gesture_hold_frames = g.hold_frames;
                                active_hand_idx = Some(idx);
                                found = true;
                                break;
                            }
                        }
                    }
                    found
                }
            };

            // Single-hand continuous motion handling (Volume, Scroll, Scrub)
            let is_single_continuous_action = matches!(
                rule.action,
                ActionType::ContinuousVolume | ActionType::ContinuousScroll | ActionType::ContinuousScrub
            ) || matches!(rule.trigger_mode, TriggerMode::ContinuousMotion { .. });

            if is_single_continuous_action {
                if let Some(h_idx) = active_hand_idx {
                    let slot = h_idx.min(1);
                    let (y_ticks, x_ticks) = self.single_motion_trackers[slot].update(hand_frame.hands.get(h_idx), is_active);

                    if y_ticks != 0 || x_ticks != 0 {
                        match &rule.action {
                            ActionType::ContinuousVolume => {
                                if y_ticks > 0 {
                                    execute_action(&ActionType::VolumeUp);
                                } else if y_ticks < 0 {
                                    execute_action(&ActionType::VolumeDown);
                                }
                            }
                            ActionType::ContinuousScroll => {
                                if y_ticks > 0 {
                                    execute_action(&ActionType::MouseScrollUp);
                                } else if y_ticks < 0 {
                                    execute_action(&ActionType::MouseScrollDown);
                                }
                            }
                            ActionType::ContinuousScrub => {
                                if x_ticks > 0 {
                                    execute_action(&ActionType::MediaSeekForward);
                                } else if x_ticks < 0 {
                                    execute_action(&ActionType::MediaSeekBackward);
                                }
                            }
                            _ => {
                                if y_ticks > 0 || x_ticks > 0 {
                                    trigger_and_feedback(rule);
                                }
                            }
                        }

                        newly_dispatched.push(DispatchedEvent {
                            rule_id: rule.id.clone(),
                            rule_name: rule.name.clone(),
                            gesture_name: rule.gesture_name.clone(),
                            action: rule.action.clone(),
                            timestamp_sec,
                        });
                    }
                } else {
                    for tracker in &mut self.single_motion_trackers {
                        tracker.reset();
                    }
                }

                // Continuous motion is handled dynamically above; skip discrete OnTrigger
                continue;
            }

            // Bimanual zoom is handled dynamically above
            if is_bimanual_continuous_zoom {
                continue;
            }

            let state_entry = self.state.entry(rule.id.clone()).or_default();

            // Track hold duration
            if is_active {
                if state_entry.held_since_sec.is_none() {
                    state_entry.held_since_sec = Some(timestamp_sec);
                }
            } else {
                state_entry.held_since_sec = None;
            }

            let held_time_ms = if let Some(since) = state_entry.held_since_sec {
                ((timestamp_sec - since).max(0.0) * 1000.0) as u64
            } else {
                0
            };

            let hold_satisfied = held_time_ms >= rule.hold_duration_ms && gesture_hold_frames >= 2;

            // Cooldown check
            let cooldown_sec = (rule.cooldown_ms as f32) / 1000.0;
            let cooldown_satisfied = match state_entry.last_dispatched_sec {
                None => true,
                Some(last) => timestamp_sec - last >= cooldown_sec,
            };

            match rule.trigger_mode {
                TriggerMode::OnTrigger => {
                    if is_active && hold_satisfied {
                        if !state_entry.fired_for_current_hold {
                            state_entry.fired_for_current_hold = true;
                            state_entry.last_dispatched_sec = Some(timestamp_sec);
                            if rule.action == ActionType::ToggleGestureControl {
                                self.gesture_control_enabled = !self.gesture_control_enabled;
                                play_audio_chime();
                            }
                            trigger_and_feedback(rule);
                            let ev = DispatchedEvent {
                                rule_id: rule.id.clone(),
                                rule_name: rule.name.clone(),
                                gesture_name: rule.gesture_name.clone(),
                                action: rule.action.clone(),
                                timestamp_sec,
                            };
                            newly_dispatched.push(ev);
                        }
                    } else if !is_active {
                        state_entry.fired_for_current_hold = false;
                    }
                }
                TriggerMode::RepeatWhileHeld { interval_ms } => {
                    if is_active && hold_satisfied {
                        let interval_sec = (interval_ms as f32) / 1000.0;
                        let should_fire = match state_entry.last_dispatched_sec {
                            None => true,
                            Some(last) => timestamp_sec - last >= interval_sec,
                        };

                        if should_fire {
                            let is_first_fire = state_entry.last_dispatched_sec.is_none();
                            state_entry.last_dispatched_sec = Some(timestamp_sec);
                            if is_first_fire && rule.sound_feedback {
                                play_feedback_sound();
                            }
                            execute_action(&rule.action);
                            let ev = DispatchedEvent {
                                rule_id: rule.id.clone(),
                                rule_name: rule.name.clone(),
                                gesture_name: rule.gesture_name.clone(),
                                action: rule.action.clone(),
                                timestamp_sec,
                            };
                            newly_dispatched.push(ev);
                        }
                    } else if !is_active {
                        state_entry.last_dispatched_sec = None;
                    }
                }
                TriggerMode::OnRelease => {
                    if is_active && hold_satisfied {
                        state_entry.fired_for_current_hold = true;
                    } else if !is_active && state_entry.fired_for_current_hold && cooldown_satisfied {
                        state_entry.fired_for_current_hold = false;
                        state_entry.last_dispatched_sec = Some(timestamp_sec);
                        trigger_and_feedback(rule);
                        let ev = DispatchedEvent {
                            rule_id: rule.id.clone(),
                            rule_name: rule.name.clone(),
                            gesture_name: rule.gesture_name.clone(),
                            action: rule.action.clone(),
                            timestamp_sec,
                        };
                        newly_dispatched.push(ev);
                    }
                }
                TriggerMode::DoubleActivation { window_ms } => {
                    let now = Instant::now();
                    if is_active && hold_satisfied && !state_entry.fired_for_current_hold {
                        state_entry.fired_for_current_hold = true;
                        let window_dur = std::time::Duration::from_millis(window_ms.max(200));

                        let is_double = if let Some(last_inst) = state_entry.last_trigger_instant {
                            now.duration_since(last_inst) <= window_dur
                        } else {
                            false
                        };

                        state_entry.last_trigger_instant = Some(now);

                        if is_double && cooldown_satisfied {
                            state_entry.last_dispatched_sec = Some(timestamp_sec);
                            state_entry.last_trigger_instant = None;
                            trigger_and_feedback(rule);
                            let ev = DispatchedEvent {
                                rule_id: rule.id.clone(),
                                rule_name: rule.name.clone(),
                                gesture_name: rule.gesture_name.clone(),
                                action: rule.action.clone(),
                                timestamp_sec,
                            };
                            newly_dispatched.push(ev);
                        }
                    } else if !is_active {
                        state_entry.fired_for_current_hold = false;
                    }
                }
                TriggerMode::ContinuousMotion { .. } => {
                    // Continuous motion tracking is handled dynamically each frame
                    if !is_active {
                        state_entry.fired_for_current_hold = false;
                    }
                }
            }
        }

        // Store latest dispatched events (keep last 5)
        for ev in &newly_dispatched {
            self.recent_dispatched.push(ev.clone());
            if self.recent_dispatched.len() > 5 {
                self.recent_dispatched.remove(0);
            }
        }

        newly_dispatched
    }
}

/// Helper to trigger action and sound feedback.
fn trigger_and_feedback(rule: &GestureActionRule) {
    if rule.sound_feedback {
        play_feedback_sound();
    }
    execute_action(&rule.action);
}

/// Play subtle audio feedback cue.
pub fn play_feedback_sound() {
    // Kept non-intrusive to prevent annoying console beeping during active gesture usage
}

/// Play clean Windows notification chime (or ASCII bell on other platforms).
pub fn play_audio_chime() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBeep(uType: u32) -> i32;
        }
        unsafe {
            let _ = MessageBeep(0);
        }
    }
    #[cfg(not(windows))]
    {
        play_feedback_sound();
    }
}

/// Launch a URL safely in the requested or default web browser.
pub fn launch_url_in_browser(raw_url: &str, browser: &str, new_window: bool, private_mode: bool) {
    let clean_url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
        raw_url.trim().to_string()
    } else {
        format!("https://{}", raw_url.trim())
    };

    let browser_lower = browser.to_lowercase();
    let (exe_name, new_win_arg, incognito_arg) = if browser_lower.contains("chrome") {
        ("chrome.exe", "--new-window", "--incognito")
    } else if browser_lower.contains("edge") {
        ("msedge.exe", "--new-window", "-inprivate")
    } else if browser_lower.contains("firefox") {
        ("firefox.exe", "-new-window", "-private-window")
    } else if browser_lower.contains("brave") {
        ("brave.exe", "--new-window", "--incognito")
    } else {
        // Default browser
        let _ = open_target(&clean_url);
        return;
    };

    let mut args = Vec::new();
    if new_window {
        args.push(new_win_arg);
    }
    if private_mode {
        args.push(incognito_arg);
    }
    args.push(&clean_url);

    if std::process::Command::new(exe_name).args(&args).spawn().is_err() {
        // Fallback to default browser if specific executable is not on PATH
        let _ = open_target(&clean_url);
    }
}

/// Parse a key string into Windows VIRTUAL_KEY.
#[cfg(windows)]
pub fn parse_key_str(name: &str) -> Option<VIRTUAL_KEY> {
    match name.to_uppercase().as_str() {
        "WIN" | "LWIN" | "WINDOWS" => Some(VK_LWIN),
        "RWIN" => Some(VK_RWIN),
        "CTRL" | "CONTROL" | "LCTRL" => Some(VK_CONTROL),
        "ALT" | "MENU" => Some(VK_MENU),
        "SHIFT" | "LSHIFT" => Some(VK_SHIFT),
        "TAB" => Some(VK_TAB),
        "ESC" | "ESCAPE" => Some(VK_ESCAPE),
        "ENTER" | "RETURN" => Some(VK_RETURN),
        "SPACE" => Some(VK_SPACE),
        "BACKSPACE" | "BACK" => Some(VK_BACK),
        "DELETE" | "DEL" => Some(VK_DELETE),
        "UP" => Some(VK_UP),
        "DOWN" => Some(VK_DOWN),
        "LEFT" => Some(VK_LEFT),
        "RIGHT" => Some(VK_RIGHT),
        "PRINTSCREEN" | "SNAPSHOT" => Some(VK_SNAPSHOT),
        "PLAY" | "PLAYPAUSE" => Some(VK_MEDIA_PLAY_PAUSE),
        "NEXT" => Some(VK_MEDIA_NEXT_TRACK),
        "PREV" => Some(VK_MEDIA_PREV_TRACK),
        "MUTE" => Some(VK_VOLUME_MUTE),
        "VOLUP" | "VOLUMEUP" => Some(VK_VOLUME_UP),
        "VOLDOWN" | "VOLUMEDOWN" => Some(VK_VOLUME_DOWN),
        "F1" => Some(VK_F1),
        "F2" => Some(VK_F2),
        "F3" => Some(VK_F3),
        "F4" => Some(VK_F4),
        "F5" => Some(VK_F5),
        "F6" => Some(VK_F6),
        "F7" => Some(VK_F7),
        "F8" => Some(VK_F8),
        "F9" => Some(VK_F9),
        "F10" => Some(VK_F10),
        "F11" => Some(VK_F11),
        "F12" => Some(VK_F12),
        s if s.len() == 1 => {
            if let Some(ch) = s.chars().next() {
                if ch.is_ascii_alphanumeric() {
                    Some(VIRTUAL_KEY(ch.to_ascii_uppercase() as u16))
                } else {
                    None
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Execute native action on Windows.
pub fn execute_action(action: &ActionType) {
    #[cfg(windows)]
    match action {
        ActionType::None => {}

        // A. Mouse
        ActionType::MouseMoveCursor => {}
        ActionType::MouseLeftClick => send_mouse_click(crate::MouseButton::Left),
        ActionType::MouseRightClick => send_mouse_click(crate::MouseButton::Right),
        ActionType::MouseDoubleClick => {
            send_mouse_click(crate::MouseButton::Left);
            std::thread::sleep(std::time::Duration::from_millis(40));
            send_mouse_click(crate::MouseButton::Left);
        }
        ActionType::MouseMiddleClick => send_mouse_click(crate::MouseButton::Middle),
        ActionType::MouseClickAndHold => send_mouse_btn(crate::MouseButton::Left, true),
        ActionType::MouseReleaseButton => {
            send_mouse_btn(crate::MouseButton::Left, false);
            send_mouse_btn(crate::MouseButton::Right, false);
            send_mouse_btn(crate::MouseButton::Middle, false);
        }
        ActionType::MouseScrollUp => send_mouse_scroll(120),
        ActionType::MouseScrollDown => send_mouse_scroll(-120),
        ActionType::MouseScrollLeft => {
            send_key_event(VK_SHIFT, false);
            send_mouse_scroll(120);
            send_key_event(VK_SHIFT, true);
        }
        ActionType::MouseScrollRight => {
            send_key_event(VK_SHIFT, false);
            send_mouse_scroll(-120);
            send_key_event(VK_SHIFT, true);
        }
        ActionType::MouseZoomIn => {
            send_key_event(VK_CONTROL, false);
            send_mouse_scroll(120);
            send_key_event(VK_CONTROL, true);
        }
        ActionType::MouseZoomOut => {
            send_key_event(VK_CONTROL, false);
            send_mouse_scroll(-120);
            send_key_event(VK_CONTROL, true);
        }
        ActionType::MouseMoveCenter => {
            let sb = ScreenBounds::current();
            set_cursor_position(sb.x + sb.width / 2, sb.y + sb.height / 2);
        }
        ActionType::MouseMoveEdgeLeft => {
            let sb = ScreenBounds::current();
            set_cursor_position(sb.x + 2, sb.y + sb.height / 2);
        }
        ActionType::MouseMoveEdgeRight => {
            let sb = ScreenBounds::current();
            set_cursor_position(sb.x + sb.width - 3, sb.y + sb.height / 2);
        }

        // B. Keyboard
        ActionType::KeyEnter => send_key_click(VK_RETURN),
        ActionType::KeyEscape => send_key_click(VK_ESCAPE),
        ActionType::KeySpace => send_key_click(VK_SPACE),
        ActionType::KeyTab => send_key_click(VK_TAB),
        ActionType::KeyBackspace => send_key_click(VK_BACK),
        ActionType::KeyDelete => send_key_click(VK_DELETE),
        ActionType::KeyArrowUp => send_key_click(VK_UP),
        ActionType::KeyArrowDown => send_key_click(VK_DOWN),
        ActionType::KeyArrowLeft => send_key_click(VK_LEFT),
        ActionType::KeyArrowRight => send_key_click(VK_RIGHT),
        ActionType::KeyF1 => send_key_click(VK_F1),
        ActionType::KeyF2 => send_key_click(VK_F2),
        ActionType::KeyF3 => send_key_click(VK_F3),
        ActionType::KeyF4 => send_key_click(VK_F4),
        ActionType::KeyF5 => send_key_click(VK_F5),
        ActionType::KeyF6 => send_key_click(VK_F6),
        ActionType::KeyF7 => send_key_click(VK_F7),
        ActionType::KeyF8 => send_key_click(VK_F8),
        ActionType::KeyF9 => send_key_click(VK_F9),
        ActionType::KeyF10 => send_key_click(VK_F10),
        ActionType::KeyF11 => send_key_click(VK_F11),
        ActionType::KeyF12 => send_key_click(VK_F12),
        ActionType::Copy => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'C' as u16)]),
        ActionType::Paste => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'V' as u16)]),
        ActionType::Cut => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'X' as u16)]),
        ActionType::Undo => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'Z' as u16)]),
        ActionType::Redo => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'Y' as u16)]),
        ActionType::SelectAll => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'A' as u16)]),
        ActionType::Find => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'F' as u16)]),
        ActionType::Save => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'S' as u16)]),
        ActionType::SaveAs => send_key_combo(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'S' as u16)]),
        ActionType::Print => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'P' as u16)]),
        ActionType::OpenTaskMgr => send_key_combo(&[VK_CONTROL, VK_SHIFT, VK_ESCAPE]),
        ActionType::OpenTerminal => {
            let _ = open_target("powershell.exe");
        }
        ActionType::OpenClipboardHistory => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'V' as u16)]),
        ActionType::ShowVirtualKeyboard => send_key_combo(&[VK_CONTROL, VK_LWIN, VIRTUAL_KEY(b'O' as u16)]),
        ActionType::KeyCombo(keys) => {
            let vks: Vec<VIRTUAL_KEY> = keys.iter().filter_map(|k| parse_key_str(k)).collect();
            if !vks.is_empty() {
                send_key_combo(&vks);
            }
        }
        ActionType::KeySequence(keys) => {
            for k in keys {
                if let Some(vk) = parse_key_str(k) {
                    send_key_click(vk);
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
            }
        }

        // C. Window
        ActionType::WindowSwitchActive => send_key_combo(&[VK_MENU, VK_TAB]),
        ActionType::WindowSwitchPrev => send_key_combo(&[VK_MENU, VK_SHIFT, VK_TAB]),
        ActionType::TaskView => send_key_combo(&[VK_LWIN, VK_TAB]),
        ActionType::ShowDesktop => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'D' as u16)]),
        ActionType::WindowMinimize => send_key_combo(&[VK_LWIN, VK_DOWN]),
        ActionType::WindowMaximize => send_key_combo(&[VK_LWIN, VK_UP]),
        ActionType::WindowRestore => send_key_combo(&[VK_LWIN, VK_DOWN]),
        ActionType::WindowClose => send_key_combo(&[VK_MENU, VK_F4]),
        ActionType::WindowToggleFullscreen => send_key_click(VK_F11),
        ActionType::WindowSnapLeft => send_key_combo(&[VK_LWIN, VK_LEFT]),
        ActionType::WindowSnapRight => send_key_combo(&[VK_LWIN, VK_RIGHT]),
        ActionType::WindowSnapTop => send_key_combo(&[VK_LWIN, VK_UP]),
        ActionType::WindowSnapBottom => send_key_combo(&[VK_LWIN, VK_DOWN]),
        ActionType::WindowCenter => {
            send_key_combo(&[VK_LWIN, VK_UP]);
        }
        ActionType::WindowMoveToNextMonitor => send_key_combo(&[VK_LWIN, VK_SHIFT, VK_RIGHT]),
        ActionType::WindowMoveToPrevMonitor => send_key_combo(&[VK_LWIN, VK_SHIFT, VK_LEFT]),
        ActionType::DesktopNew => send_key_combo(&[VK_CONTROL, VK_LWIN, VIRTUAL_KEY(b'D' as u16)]),
        ActionType::DesktopClose => send_key_combo(&[VK_CONTROL, VK_LWIN, VK_F4]),
        ActionType::DesktopNext => send_key_combo(&[VK_CONTROL, VK_LWIN, VK_RIGHT]),
        ActionType::DesktopPrev => send_key_combo(&[VK_CONTROL, VK_LWIN, VK_LEFT]),

        // D. Audio
        ActionType::VolumeUp => send_key_click(VK_VOLUME_UP),
        ActionType::VolumeDown => send_key_click(VK_VOLUME_DOWN),
        ActionType::VolumeMute => send_key_click(VK_VOLUME_MUTE),
        ActionType::VolumeSetPercent(_) => {
            // Mute toggle or approximate volume
            send_key_click(VK_VOLUME_UP);
        }
        ActionType::MicMuteToggle => send_key_combo(&[VK_LWIN, VK_MENU, VIRTUAL_KEY(b'K' as u16)]),
        ActionType::PushToTalk => send_key_combo(&[VK_MENU, VIRTUAL_KEY(b'A' as u16)]),
        ActionType::StartAudioRecording => send_key_combo(&[VK_LWIN, VK_MENU, VIRTUAL_KEY(b'R' as u16)]),
        ActionType::StopAudioRecording => send_key_combo(&[VK_LWIN, VK_MENU, VIRTUAL_KEY(b'R' as u16)]),

        // E. Media
        ActionType::MediaPlayPause => send_key_click(VK_MEDIA_PLAY_PAUSE),
        ActionType::MediaNextTrack => send_key_click(VK_MEDIA_NEXT_TRACK),
        ActionType::MediaPrevTrack => send_key_click(VK_MEDIA_PREV_TRACK),
        ActionType::MediaStop => send_key_click(VK_MEDIA_STOP),
        ActionType::MediaSeekForward => send_key_click(VK_RIGHT),
        ActionType::MediaSeekBackward => send_key_click(VK_LEFT),
        ActionType::MediaSpeedUp => send_key_combo(&[VK_SHIFT, VIRTUAL_KEY(0xBE)]),
        ActionType::MediaSpeedDown => send_key_combo(&[VK_SHIFT, VIRTUAL_KEY(0xBC)]),
        ActionType::MediaToggleFullscreen => send_key_click(VIRTUAL_KEY(b'F' as u16)),
        ActionType::MediaTogglePiP => send_key_combo(&[VK_MENU, VIRTUAL_KEY(b'P' as u16)]),

        // F. Browser
        ActionType::BrowserNewTab => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'T' as u16)]),
        ActionType::BrowserCloseTab => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'W' as u16)]),
        ActionType::BrowserReopenTab => send_key_combo(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'T' as u16)]),
        ActionType::BrowserNextTab => send_key_combo(&[VK_CONTROL, VK_TAB]),
        ActionType::BrowserPrevTab => send_key_combo(&[VK_CONTROL, VK_SHIFT, VK_TAB]),
        ActionType::BrowserNewWindow => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'N' as u16)]),
        ActionType::BrowserCloseWindow => send_key_combo(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'W' as u16)]),
        ActionType::BrowserRefresh => send_key_click(VK_F5),
        ActionType::BrowserBack => send_key_click(VK_BROWSER_BACK),
        ActionType::BrowserForward => send_key_click(VK_BROWSER_FORWARD),
        ActionType::BrowserFocusAddress => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'L' as u16)]),
        ActionType::BrowserBookmarks => send_key_combo(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'O' as u16)]),
        ActionType::BrowserDownloads => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'J' as u16)]),
        ActionType::BrowserHistory => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'H' as u16)]),
        ActionType::BrowserZoomIn => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(0xBB)]),
        ActionType::BrowserZoomOut => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(0xBD)]),
        ActionType::BrowserZoomReset => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'0' as u16)]),
        ActionType::BrowserDevTools => send_key_click(VK_F12),

        // G. Website
        ActionType::LaunchUrl { url, browser, new_window, private_mode } => {
            launch_url_in_browser(url, browser, *new_window, *private_mode);
        }

        // H. Display
        ActionType::BrightnessUp => {
            let script = "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods).WmiSetBrightness(1, 90)";
            let _ = std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]).spawn();
        }
        ActionType::BrightnessDown => {
            let script = "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods).WmiSetBrightness(1, 40)";
            let _ = std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]).spawn();
        }
        ActionType::BrightnessSet(pct) => {
            let script = format!("(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods).WmiSetBrightness(1, {})", pct);
            let _ = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &script]).spawn();
        }
        ActionType::ToggleNightLight => {
            send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'A' as u16)]);
        }
        ActionType::Screenshot => send_key_combo(&[VK_LWIN, VK_SHIFT, VIRTUAL_KEY(b'S' as u16)]),
        ActionType::ScreenshotFull => send_key_click(VK_SNAPSHOT),
        ActionType::ScreenshotWindow => send_key_combo(&[VK_MENU, VK_SNAPSHOT]),
        ActionType::ScreenRecordToggle => send_key_combo(&[VK_LWIN, VK_MENU, VIRTUAL_KEY(b'R' as u16)]),
        ActionType::ScreenMagnifierZoomIn => send_magnifier_zoom_in(),
        ActionType::ScreenMagnifierZoomOut => send_magnifier_zoom_out(),
        ActionType::ScreenMagnifierClose => send_magnifier_close(),
        ActionType::ContinuousZoom { mode } => match mode {
            ZoomMode::Magnifier => send_magnifier_zoom_in(),
            ZoomMode::Application => send_mouse_zoom(120),
            ZoomMode::Both => {
                send_magnifier_zoom_in();
                send_mouse_zoom(120);
            }
        },
        ActionType::ContinuousVolume => send_key_click(VK_VOLUME_UP),
        ActionType::ContinuousScroll => send_mouse_scroll(120),
        ActionType::ContinuousScrub => send_key_click(VK_RIGHT),

        // I. System & Power
        ActionType::LockScreen => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'L' as u16)]),
        ActionType::SystemSleep => {
            let _ = std::process::Command::new("rundll32.exe").args(["powrprof.dll,SetSuspendState", "0,1,0"]).spawn();
        }
        ActionType::SystemHibernate => {
            let _ = std::process::Command::new("shutdown").args(["/h"]).spawn();
        }
        ActionType::SystemShutdown => {
            let _ = std::process::Command::new("shutdown").args(["/s", "/t", "30", "/c", "HandDesk Gesture Triggered Shutdown"]).spawn();
        }
        ActionType::SystemRestart => {
            let _ = std::process::Command::new("shutdown").args(["/r", "/t", "30", "/c", "HandDesk Gesture Triggered Restart"]).spawn();
        }
        ActionType::SystemLogout => {
            let _ = std::process::Command::new("shutdown").args(["/l"]).spawn();
        }
        ActionType::OpenSettings => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'I' as u16)]),
        ActionType::ToggleWiFi => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'A' as u16)]),
        ActionType::ToggleBluetooth => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'A' as u16)]),
        ActionType::DeepSleep => {}
        ActionType::ToggleGestureControl => {}

        // J. Application
        ActionType::LaunchTarget(target) => {
            let _ = open_target(target);
        }
        ActionType::LaunchTargetWithArgs { target, args } => {
            let _ = std::process::Command::new(target).args(args).spawn();
        }
        ActionType::CloseActiveApp => send_key_combo(&[VK_MENU, VK_F4]),
        ActionType::KillProcess(name) => {
            let _ = std::process::Command::new("taskkill").args(["/IM", name, "/F"]).spawn();
        }

        // K. Developer
        ActionType::DevCommandPalette => send_key_combo(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'P' as u16)]),
        ActionType::DevToggleSidebar => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'B' as u16)]),
        ActionType::DevToggleTerminal => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(0xC0)]),
        ActionType::DevFormatDocument => send_key_combo(&[VK_SHIFT, VK_MENU, VK_F]),
        ActionType::DevRunCode => send_key_click(VK_F5),
        ActionType::DevStopCode => send_key_combo(&[VK_SHIFT, VK_F5]),
        ActionType::DevSaveProject => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'K' as u16)]),

        // L. Creative
        ActionType::CreativeBrushSizeInc => send_key_click(VIRTUAL_KEY(0xDD)),
        ActionType::CreativeBrushSizeDec => send_key_click(VIRTUAL_KEY(0xDB)),
        ActionType::CreativeZoomCanvas => send_key_click(VIRTUAL_KEY(b'Z' as u16)),
        ActionType::CreativePanCanvas => send_key_combo(&[VK_SPACE]),
        ActionType::CreativeCutClip => send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'K' as u16)]),
        ActionType::CreativeSplitClip => send_key_click(VIRTUAL_KEY(b'S' as u16)),

        // M. Gaming
        ActionType::GameOverlay => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'G' as u16)]),
        ActionType::GameFPSCounter => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'G' as u16)]),

        // N. AI
        ActionType::AIAssistantActivate => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'C' as u16)]),
        ActionType::AIVoiceInput => send_key_combo(&[VK_LWIN, VIRTUAL_KEY(b'H' as u16)]),

        // O. Webhook
        ActionType::Webhook { url, method } => {
            let method = if method.is_empty() { "GET" } else { method.as_str() };
            let _ = std::process::Command::new("curl")
                .args(["-s", "-X", method, url])
                .spawn();
        }

        // P. Custom
        ActionType::CustomCommand(cmd) => {
            let _ = std::process::Command::new("cmd")
                .args(["/C", cmd])
                .spawn();
        }
    }

    #[cfg(not(windows))]
    {
        let _ = action;
    }
}
