//! High-level cursor controller unifying clutch, mapping, mouse state, and Windows injection.

pub mod clutch;
pub mod mapping;
pub mod mouse;

pub use clutch::{ClutchMode, ClutchStateMachine};
pub use mapping::{CoordinateMapper, CursorAnchor};
pub use mouse::{ClickEvent, MouseStateMachine};

use filter::OneEuroParams;
use gestures::DetectedGesture;
use tracker::{Hand, HandFrame, Handedness};
use serde::{Deserialize, Serialize};

#[cfg(windows)]
use crate::windows::{ScreenBounds, send_mouse_btn, send_mouse_scroll, set_cursor_position};

/// Preferred hand to drive cursor movements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CursorTrackingHand {
    Auto,  // First detected hand
    Right, // Right hand drives cursor
    Left,  // Left hand drives cursor
}

impl Default for CursorTrackingHand {
    fn default() -> Self {
        Self::Auto
    }
}

impl CursorTrackingHand {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Auto => "Auto (First Hand)",
            Self::Right => "Right Hand Only",
            Self::Left => "Left Hand Only",
        }
    }
}

/// Allowed hand for triggering cursor clutch and clicks (supports two-handed bimanual control).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CursorTriggerHand {
    Any,          // Either hand can trigger
    TrackingHand, // Same hand driving the cursor
    OffHand,      // Opposite / Other hand
    Left,         // Left hand only
    Right,        // Right hand only
}

impl Default for CursorTriggerHand {
    fn default() -> Self {
        Self::Any
    }
}

impl CursorTriggerHand {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Any => "Either Hand",
            Self::TrackingHand => "Tracking Hand",
            Self::OffHand => "Opposite Hand (Off-hand)",
            Self::Left => "Left Hand",
            Self::Right => "Right Hand",
        }
    }

    pub fn matches(&self, hand_index: usize, hand: &Hand, tracking_idx: Option<usize>) -> bool {
        match self {
            Self::Any => true,
            Self::TrackingHand => tracking_idx == Some(hand_index),
            Self::OffHand => tracking_idx.is_some() && tracking_idx != Some(hand_index),
            Self::Left => hand.handedness == Handedness::Left,
            Self::Right => hand.handedness == Handedness::Right,
        }
    }
}

/// Master cursor and mouse controller for Phase 3 & 4.
#[derive(Debug, Clone)]
pub struct CursorController {
    pub enabled: bool,
    pub clutch: ClutchStateMachine,
    pub mapper: CoordinateMapper,
    pub mouse: MouseStateMachine,
    pub tracking_hand: CursorTrackingHand,
    pub clutch_hand: CursorTriggerHand,
    pub primary_click_hand: CursorTriggerHand,
    pub secondary_click_hand: CursorTriggerHand,
    pub middle_click_hand: CursorTriggerHand,
    pub clutch_gesture: String,
    pub primary_click_gesture: String,
    pub secondary_click_gesture: String,
    pub middle_click_gesture: String,
    pub screen_bounds: (i32, i32, i32, i32), // (x, y, w, h)
}

impl CursorController {
    pub fn new(
        enabled: bool,
        clutch_mode: ClutchMode,
        box_scale: f32,
        speed: f32,
        acceleration: f32,
        anchor: CursorAnchor,
        mirror: bool,
        smoothing_params: OneEuroParams,
        tracking_hand: CursorTrackingHand,
        clutch_hand: CursorTriggerHand,
        primary_click_hand: CursorTriggerHand,
        secondary_click_hand: CursorTriggerHand,
        middle_click_hand: CursorTriggerHand,
        clutch_gesture: impl Into<String>,
        primary_click_gesture: impl Into<String>,
        secondary_click_gesture: impl Into<String>,
        middle_click_gesture: impl Into<String>,
    ) -> Self {
        #[cfg(windows)]
        let bounds = {
            let sb = ScreenBounds::current();
            (sb.x, sb.y, sb.width, sb.height)
        };
        #[cfg(not(windows))]
        let bounds = (0, 0, 1920, 1080);

        Self {
            enabled,
            clutch: ClutchStateMachine::new(clutch_mode),
            mapper: CoordinateMapper::new(
                box_scale,
                speed,
                acceleration,
                anchor,
                mirror,
                smoothing_params,
            ),
            mouse: MouseStateMachine::new(),
            tracking_hand,
            clutch_hand,
            primary_click_hand,
            secondary_click_hand,
            middle_click_hand,
            clutch_gesture: clutch_gesture.into(),
            primary_click_gesture: primary_click_gesture.into(),
            secondary_click_gesture: secondary_click_gesture.into(),
            middle_click_gesture: middle_click_gesture.into(),
            screen_bounds: bounds,
        }
    }

    /// Refresh screen bounds (e.g. if monitor layout or resolution changes).
    pub fn refresh_screen_bounds(&mut self) {
        #[cfg(windows)]
        {
            let sb = ScreenBounds::current();
            self.screen_bounds = (sb.x, sb.y, sb.width, sb.height);
        }
    }

    /// Process a multi-hand frame update and dispatch cursor navigation and mouse input.
    /// Returns the index of the hand currently driving the cursor (if any).
    pub fn update_frame(
        &mut self,
        hand_frame: &HandFrame,
        detected_gestures: &[Option<DetectedGesture>],
        timestamp_sec: f32,
    ) -> Option<usize> {
        if !self.enabled {
            self.release_all();
            return None;
        }

        // 1. Identify which hand is driving cursor movement
        let tracking_idx = match self.tracking_hand {
            CursorTrackingHand::Auto => {
                if !hand_frame.hands.is_empty() { Some(0) } else { None }
            }
            CursorTrackingHand::Right => {
                hand_frame.hands.iter().position(|h| h.handedness == Handedness::Right)
            }
            CursorTrackingHand::Left => {
                hand_frame.hands.iter().position(|h| h.handedness == Handedness::Left)
            }
        };

        // 2. Identify clutch activation across eligible hands
        let is_valid = |g: &str| !g.is_empty() && g != "None" && g != "(None)";

        let matching_clutch_gesture = if is_valid(&self.clutch_gesture) {
            hand_frame.hands.iter().enumerate().find_map(|(idx, hand)| {
                if self.clutch_hand.matches(idx, hand, tracking_idx) {
                    if let Some(Some(g)) = detected_gestures.get(idx) {
                        let name = match &g.id {
                            gestures::GestureId::Builtin(b) => format!("{:?}", b),
                            gestures::GestureId::Custom(c) => c.clone(),
                        };
                        if name == self.clutch_gesture {
                            return Some(g);
                        }
                    }
                }
                None
            })
        } else {
            None
        };

        self.clutch.update(matching_clutch_gesture, &self.clutch_gesture);

        if self.clutch.newly_disengaged() || tracking_idx.is_none() || !self.clutch.is_engaged() {
            self.release_all();
            self.mapper.reset_filter();
            return None;
        }

        let tracking_idx_val = tracking_idx.unwrap();
        let tracking_hand = &hand_frame.hands[tracking_idx_val];

        // 3. Cursor Position Mapping & Move Injection
        let (sx, sy, sw, sh) = self.screen_bounds;
        let (target_x, target_y) = self.mapper.map_to_screen(
            tracking_hand,
            sx,
            sy,
            sw,
            sh,
            timestamp_sec,
        );

        #[cfg(windows)]
        set_cursor_position(target_x, target_y);

        // 4. Check Click Triggers (Primary, Secondary, Middle) across configured hands
        let primary_gesture = if is_valid(&self.primary_click_gesture) {
            hand_frame.hands.iter().enumerate().find_map(|(idx, hand)| {
                if self.primary_click_hand.matches(idx, hand, tracking_idx) {
                    if let Some(Some(g)) = detected_gestures.get(idx) {
                        let name = match &g.id {
                            gestures::GestureId::Builtin(b) => format!("{:?}", b),
                            gestures::GestureId::Custom(c) => c.clone(),
                        };
                        if name == self.primary_click_gesture {
                            return Some(g);
                        }
                    }
                }
                None
            })
        } else {
            None
        };

        let secondary_gesture = if is_valid(&self.secondary_click_gesture) {
            hand_frame.hands.iter().enumerate().find_map(|(idx, hand)| {
                if self.secondary_click_hand.matches(idx, hand, tracking_idx) {
                    if let Some(Some(g)) = detected_gestures.get(idx) {
                        let name = match &g.id {
                            gestures::GestureId::Builtin(b) => format!("{:?}", b),
                            gestures::GestureId::Custom(c) => c.clone(),
                        };
                        if name == self.secondary_click_gesture {
                            return Some(g);
                        }
                    }
                }
                None
            })
        } else {
            None
        };

        let middle_gesture = if is_valid(&self.middle_click_gesture) {
            hand_frame.hands.iter().enumerate().find_map(|(idx, hand)| {
                if self.middle_click_hand.matches(idx, hand, tracking_idx) {
                    if let Some(Some(g)) = detected_gestures.get(idx) {
                        let name = match &g.id {
                            gestures::GestureId::Builtin(b) => format!("{:?}", b),
                            gestures::GestureId::Custom(c) => c.clone(),
                        };
                        if name == self.middle_click_gesture {
                            return Some(g);
                        }
                    }
                }
                None
            })
        } else {
            None
        };

        let click_events = self.mouse.update_actions(
            primary_gesture.is_some(),
            secondary_gesture.is_some(),
            secondary_gesture.map(|g| g.is_newly_triggered).unwrap_or(false),
            middle_gesture.is_some(),
            middle_gesture.map(|g| g.is_newly_triggered).unwrap_or(false),
        );

        #[cfg(windows)]
        for event in click_events {
            match event {
                ClickEvent::MouseDown(btn) => send_mouse_btn(btn, true),
                ClickEvent::MouseUp(btn) => send_mouse_btn(btn, false),
                ClickEvent::Scroll(delta) => send_mouse_scroll(delta),
            }
        }

        Some(tracking_idx_val)
    }

    /// Process a single hand update (calls `update_frame` internally).
    pub fn update(
        &mut self,
        hand: Option<&Hand>,
        detected_gesture: Option<&DetectedGesture>,
        timestamp_sec: f32,
    ) {
        let hands = match hand {
            Some(h) => vec![h.clone()],
            None => Vec::new(),
        };
        let gestures = vec![detected_gesture.cloned()];
        let hf = HandFrame { hands, sequence: 0 };
        self.update_frame(&hf, &gestures, timestamp_sec);
    }

    /// Safely release all active mouse button holds.
    pub fn release_all(&mut self) {
        let events = self.mouse.release_all();
        #[cfg(windows)]
        for event in events {
            match event {
                ClickEvent::MouseUp(btn) => send_mouse_btn(btn, false),
                _ => {}
            }
        }
    }
}
