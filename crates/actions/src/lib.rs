//! Desktop action executor traits and bindings (Phase 3 & 4).

pub mod windows;
pub mod cursor;
pub mod dispatcher;
pub mod registry;
pub mod conflict;

#[cfg(windows)]
pub use windows::send_input::get_foreground_window_title;

pub use dispatcher::{
    ActionDispatcher, ActionType, DispatchedEvent, GestureActionRule, HandFilter, PalmOrientation,
    TriggerMode, launch_url_in_browser,
};
pub use registry::{ActionCategory, ActionEntry, all_action_entries};
pub use conflict::{ConflictSeverity, MappingConflict, detect_rule_conflicts};
pub use cursor::{
    ClickEvent, ClutchMode, ClutchStateMachine, CoordinateMapper, CursorAnchor, CursorController,
    CursorTrackingHand, CursorTriggerHand, MouseStateMachine,
};

use gestures::GestureEvent;
use std::fmt::Debug;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ActionError {
    #[error("Failed to execute desktop action: {0}")]
    ExecutionFailed(String),
    #[error("Action not supported on this platform: {0}")]
    Unsupported(String),
}

/// Action to perform on the host desktop environment.
#[derive(Debug, Clone, PartialEq)]
pub enum DesktopAction {
    /// Move system mouse cursor to coordinates (normalized 0.0..1.0 or pixels)
    MouseMove { x: f32, y: f32 },
    /// Left mouse button down/up or click
    MouseClick { button: MouseButton, pressed: bool },
    /// Scroll mouse wheel
    MouseScroll { delta_x: f32, delta_y: f32 },
    /// Media key action (Play, Pause, VolumeUp, VolumeDown)
    MediaControl { command: MediaCommand },
    /// Custom key combination (e.g. Win+Tab, Ctrl+C)
    HotKey { keys: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    PlayPause,
    NextTrack,
    PreviousTrack,
    VolumeUp,
    VolumeDown,
    Mute,
}

/// Trait implemented by desktop automation backends.
pub trait ActionExecutor: Send + Sync + Debug {
    /// Execute an action triggered by a gesture event.
    fn execute(&mut self, action: &DesktopAction, event: &GestureEvent) -> Result<(), ActionError>;
}

/// Default no-op action executor for Phase 1.
#[derive(Debug, Default)]
pub struct NoOpActionExecutor;

impl ActionExecutor for NoOpActionExecutor {
    fn execute(&mut self, _action: &DesktopAction, _event: &GestureEvent) -> Result<(), ActionError> {
        Ok(())
    }
}
