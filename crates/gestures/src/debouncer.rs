//! Temporal gesture debouncing and hysteresis state machine.

/// Identifier for any recognized gesture (either built-in or custom).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum GestureId {
    Builtin(crate::classifier::BuiltinGesture),
    Custom(String),
}

impl GestureId {
    pub fn display_name(&self) -> String {
        match self {
            GestureId::Builtin(b) => b.display_name().to_string(),
            GestureId::Custom(name) => format!("Custom: {name}"),
        }
    }
}

/// Output of the debouncing pipeline with hold duration tracking.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DetectedGesture {
    pub id: GestureId,
    pub confidence: f32,
    pub hold_frames: usize,
    pub is_newly_triggered: bool,
}

/// Debouncer that filters noisy single-frame flickers.
#[derive(Debug, Clone)]
pub struct GestureDebouncer {
    candidate: Option<GestureId>,
    candidate_frames: usize,
    active_gesture: Option<GestureId>,
    active_confidence: f32,
    hold_frames: usize,
    release_counter: usize,
    min_trigger_frames: usize,
    max_release_frames: usize,
}

impl GestureDebouncer {
    pub fn new(min_trigger_frames: usize, max_release_frames: usize) -> Self {
        Self {
            candidate: None,
            candidate_frames: 0,
            active_gesture: None,
            active_confidence: 0.0,
            hold_frames: 0,
            release_counter: 0,
            min_trigger_frames: min_trigger_frames.max(1),
            max_release_frames: max_release_frames.max(1),
        }
    }

    pub fn reset(&mut self) {
        self.candidate = None;
        self.candidate_frames = 0;
        self.active_gesture = None;
        self.active_confidence = 0.0;
        self.hold_frames = 0;
        self.release_counter = 0;
    }

    /// Process a raw classified gesture candidate for the current frame.
    pub fn update(
        &mut self,
        raw_gesture: Option<GestureId>,
        confidence: f32,
    ) -> Option<DetectedGesture> {
        match raw_gesture {
            Some(gesture) => {
                self.release_counter = 0;

                if self.active_gesture.as_ref() == Some(&gesture) {
                    // Continuing already active gesture
                    self.hold_frames += 1;
                    self.active_confidence = confidence;
                    return Some(DetectedGesture {
                        id: gesture,
                        confidence,
                        hold_frames: self.hold_frames,
                        is_newly_triggered: false,
                    });
                }

                // Check candidate accumulation
                if self.candidate.as_ref() == Some(&gesture) {
                    self.candidate_frames += 1;
                    if self.candidate_frames >= self.min_trigger_frames {
                        // Promoted to active gesture!
                        self.active_gesture = Some(gesture.clone());
                        self.active_confidence = confidence;
                        self.hold_frames = 1;
                        self.candidate = None;
                        self.candidate_frames = 0;

                        return Some(DetectedGesture {
                            id: gesture,
                            confidence,
                            hold_frames: 1,
                            is_newly_triggered: true,
                        });
                    }
                } else {
                    // New candidate started
                    self.candidate = Some(gesture);
                    self.candidate_frames = 1;
                }

                // If an active gesture is still running, keep it alive during candidate buildup
                if let Some(active) = &self.active_gesture {
                    self.hold_frames += 1;
                    return Some(DetectedGesture {
                        id: active.clone(),
                        confidence: self.active_confidence,
                        hold_frames: self.hold_frames,
                        is_newly_triggered: false,
                    });
                }

                None
            }
            None => {
                // No gesture candidate in this frame
                self.candidate = None;
                self.candidate_frames = 0;

                if let Some(active) = &self.active_gesture {
                    self.release_counter += 1;
                    if self.release_counter >= self.max_release_frames {
                        // Gesture released
                        self.active_gesture = None;
                        self.hold_frames = 0;
                        self.release_counter = 0;
                        None
                    } else {
                        // Tolerate brief single-frame drop
                        self.hold_frames += 1;
                        Some(DetectedGesture {
                            id: active.clone(),
                            confidence: self.active_confidence,
                            hold_frames: self.hold_frames,
                            is_newly_triggered: false,
                        })
                    }
                } else {
                    None
                }
            }
        }
    }
}

impl Default for GestureDebouncer {
    fn default() -> Self {
        Self::new(2, 3)
    }
}
