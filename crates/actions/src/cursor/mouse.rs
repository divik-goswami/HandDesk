//! Mouse button click, drag-and-drop, and scroll state machine.

use gestures::DetectedGesture;
use crate::MouseButton;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickEvent {
    MouseDown(MouseButton),
    MouseUp(MouseButton),
    Scroll(i32),
}

/// State tracker for mouse buttons and drag-and-drop mechanics.
#[derive(Debug, Clone, Default)]
pub struct MouseStateMachine {
    pub left_down: bool,
    pub right_down: bool,
    pub middle_down: bool,
    pub drag_active: bool,
    last_scroll_y: Option<f32>,
}

impl MouseStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Process boolean action triggers directly (supports multi-hand / bimanual inputs).
    pub fn update_actions(
        &mut self,
        primary_active: bool,
        secondary_active: bool,
        secondary_is_new: bool,
        middle_active: bool,
        middle_is_new: bool,
    ) -> Vec<ClickEvent> {
        let mut events = Vec::new();

        // 1. Primary Left Click & Drag
        if primary_active {
            if !self.left_down {
                self.left_down = true;
                self.drag_active = true;
                events.push(ClickEvent::MouseDown(MouseButton::Left));
            }
        } else if self.left_down {
            self.left_down = false;
            self.drag_active = false;
            events.push(ClickEvent::MouseUp(MouseButton::Left));
        }

        // 2. Secondary (Right) Click
        if secondary_active && secondary_is_new && !self.left_down {
            events.push(ClickEvent::MouseDown(MouseButton::Right));
            events.push(ClickEvent::MouseUp(MouseButton::Right));
        }

        // 3. Middle Click
        if middle_active && middle_is_new && !self.left_down {
            events.push(ClickEvent::MouseDown(MouseButton::Middle));
            events.push(ClickEvent::MouseUp(MouseButton::Middle));
        }

        events
    }

    /// Process single-hand active gestures and output any click / drag / scroll events.
    pub fn update(
        &mut self,
        detected_gesture: Option<&DetectedGesture>,
        primary_click_gesture: &str,
        secondary_click_gesture: &str,
    ) -> Vec<ClickEvent> {
        let gesture_name = detected_gesture.map(|g| match &g.id {
            gestures::GestureId::Builtin(b) => format!("{:?}", b),
            gestures::GestureId::Custom(c) => c.clone(),
        });

        let is_newly_triggered = detected_gesture
            .map(|g| g.is_newly_triggered)
            .unwrap_or(false);

        let is_valid_name = |name: &str| !name.is_empty() && name != "None" && name != "(None)";
        let is_primary_active = is_valid_name(primary_click_gesture) && gesture_name.as_deref() == Some(primary_click_gesture);
        let is_secondary_active = is_valid_name(secondary_click_gesture) && gesture_name.as_deref() == Some(secondary_click_gesture);

        self.update_actions(
            is_primary_active,
            is_secondary_active,
            is_newly_triggered,
            false,
            false,
        )
    }

    /// Force release any held buttons (e.g. when clutch is disengaged or hand tracking is lost).
    pub fn release_all(&mut self) -> Vec<ClickEvent> {
        let mut events = Vec::new();
        if self.left_down {
            self.left_down = false;
            self.drag_active = false;
            events.push(ClickEvent::MouseUp(MouseButton::Left));
        }
        if self.right_down {
            self.right_down = false;
            events.push(ClickEvent::MouseUp(MouseButton::Right));
        }
        if self.middle_down {
            self.middle_down = false;
            events.push(ClickEvent::MouseUp(MouseButton::Middle));
        }
        self.last_scroll_y = None;
        events
    }
}
