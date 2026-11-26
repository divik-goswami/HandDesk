//! Clutch state machine for gating cursor movement.

use gestures::DetectedGesture;
use serde::{Deserialize, Serialize};

/// Mode of operation for the clutch gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClutchMode {
    /// Cursor moves only while the clutch gesture is actively held.
    Hold,
    /// Each trigger of the clutch gesture toggles cursor movement on / off.
    Toggle,
}

impl Default for ClutchMode {
    fn default() -> Self {
        Self::Hold
    }
}

/// State machine tracking whether cursor navigation is currently active.
#[derive(Debug, Clone)]
pub struct ClutchStateMachine {
    mode: ClutchMode,
    is_engaged: bool,
    was_engaged: bool,
    newly_engaged: bool,
    newly_disengaged: bool,
}

impl ClutchStateMachine {
    pub fn new(mode: ClutchMode) -> Self {
        Self {
            mode,
            is_engaged: false,
            was_engaged: false,
            newly_engaged: false,
            newly_disengaged: false,
        }
    }

    pub fn set_mode(&mut self, mode: ClutchMode) {
        self.mode = mode;
        if mode == ClutchMode::Hold {
            self.is_engaged = false;
        }
    }

    pub fn mode(&self) -> ClutchMode {
        self.mode
    }

    pub fn is_engaged(&self) -> bool {
        self.is_engaged
    }

    pub fn newly_engaged(&self) -> bool {
        self.newly_engaged
    }

    pub fn newly_disengaged(&self) -> bool {
        self.newly_disengaged
    }

    pub fn disengage(&mut self) {
        self.is_engaged = false;
        self.was_engaged = false;
        self.newly_engaged = false;
        self.newly_disengaged = true;
    }

    /// Update clutch state for the current frame given active gesture.
    pub fn update(
        &mut self,
        detected_gesture: Option<&DetectedGesture>,
        clutch_gesture_name: &str,
    ) {
        self.was_engaged = self.is_engaged;
        self.newly_engaged = false;
        self.newly_disengaged = false;

        let gesture_matches = if clutch_gesture_name.is_empty()
            || clutch_gesture_name == "None"
            || clutch_gesture_name == "(None)"
        {
            false
        } else {
            match detected_gesture {
                Some(g) => {
                    let name = match &g.id {
                        gestures::GestureId::Builtin(b) => format!("{:?}", b),
                        gestures::GestureId::Custom(c) => c.clone(),
                    };
                    name == clutch_gesture_name
                }
                None => false,
            }
        };

        let is_newly_triggered = detected_gesture
            .map(|g| g.is_newly_triggered)
            .unwrap_or(false);

        match self.mode {
            ClutchMode::Hold => {
                self.is_engaged = gesture_matches;
            }
            ClutchMode::Toggle => {
                if gesture_matches && is_newly_triggered {
                    self.is_engaged = !self.is_engaged;
                }
            }
        }

        if !self.was_engaged && self.is_engaged {
            self.newly_engaged = true;
        } else if self.was_engaged && !self.is_engaged {
            self.newly_disengaged = true;
        }
    }
}

impl Default for ClutchStateMachine {
    fn default() -> Self {
        Self::new(ClutchMode::default())
    }
}
