//! Real-time static gesture recognition, custom gesture recording, and template matching.

pub mod bimanual;
pub mod classifier;
pub mod custom;
pub mod debouncer;
pub mod dynamic;
pub mod features;
pub mod motion;

pub use bimanual::{matches_bimanual_rule, BimanualMotionState, BimanualMotionTracker};
pub use classifier::{classify_builtin_gesture, BuiltinGesture};
pub use custom::{compute_template_similarity, match_custom_gestures, CustomGestureTemplate, GestureRecorder};
pub use debouncer::{DetectedGesture, GestureDebouncer, GestureId};
pub use dynamic::DynamicGestureTracker;
pub use features::{dist3d, extract_hand_features, Finger, FingerCurl, HandFeatures};
pub use motion::SingleHandMotionTracker;

/// Compatibility alias for DetectedGesture
pub type GestureEvent = DetectedGesture;

use tracker::Hand;

/// The primary gesture recognition engine managing classification, recording, and debouncing.
#[derive(Debug, Clone)]
pub struct GestureRecognitionEngine {
    custom_templates: Vec<CustomGestureTemplate>,
    debouncers: [GestureDebouncer; 2],
    dynamic_trackers: [DynamicGestureTracker; 2],
    bimanual_tracker: BimanualMotionTracker,
    recorder: Option<GestureRecorder>,
    custom_match_threshold: f32,
}

impl GestureRecognitionEngine {
    pub fn new() -> Self {
        Self {
            custom_templates: Vec::new(),
            debouncers: [GestureDebouncer::default(), GestureDebouncer::default()],
            dynamic_trackers: [DynamicGestureTracker::default(), DynamicGestureTracker::default()],
            bimanual_tracker: BimanualMotionTracker::new(),
            recorder: None,
            custom_match_threshold: 0.75,
        }
    }

    pub fn set_match_threshold(&mut self, threshold: f32) {
        self.custom_match_threshold = threshold.clamp(0.50, 0.95);
    }

    pub fn match_threshold(&self) -> f32 {
        self.custom_match_threshold
    }

    pub fn set_custom_templates(&mut self, templates: Vec<CustomGestureTemplate>) {
        self.custom_templates = templates;
    }

    pub fn custom_templates(&self) -> &[CustomGestureTemplate] {
        &self.custom_templates
    }

    pub fn add_custom_template(&mut self, template: CustomGestureTemplate) {
        self.custom_templates.retain(|t| t.name != template.name);
        self.custom_templates.push(template);
    }

    pub fn remove_custom_template(&mut self, name: &str) -> bool {
        let initial_len = self.custom_templates.len();
        self.custom_templates.retain(|t| t.name != name);
        self.custom_templates.len() < initial_len
    }

    pub fn start_recording(&mut self, name: impl Into<String>, target_samples: usize) {
        self.recorder = Some(GestureRecorder::new(name, target_samples));
    }

    pub fn is_recording(&self) -> bool {
        self.recorder.is_some()
    }

    pub fn recording_progress(&self) -> Option<f32> {
        self.recorder.as_ref().map(|r| r.progress())
    }

    pub fn cancel_recording(&mut self) {
        self.recorder = None;
    }

    /// Process a tracked hand and detect any active gestures.
    pub fn process_hand(&mut self, hand: &Hand) -> (HandFeatures, Option<DetectedGesture>) {
        self.process_hand_with_time(hand, 0.0)
    }

    /// Process a tracked hand with timestamp to detect both static and dynamic gestures.
    pub fn process_hand_with_time(
        &mut self,
        hand: &Hand,
        timestamp_sec: f32,
    ) -> (HandFeatures, Option<DetectedGesture>) {
        let features = extract_hand_features(&hand.landmarks);
        let slot = hand.hand_index.min(1);

        // If a recording session is active, sample this hand's features
        if let Some(recorder) = &mut self.recorder {
            recorder.add_sample(&features);
            if recorder.is_complete() {
                if let Some(recorder_done) = self.recorder.take() {
                    if let Some(template) = recorder_done.finish() {
                        self.add_custom_template(template);
                    }
                }
            }
        }

        // Priority 0: Check dynamic trajectory gestures if timestamp provided
        if timestamp_sec > 0.0 {
            let center = hand.landmarks[9]; // Middle MCP as stable palm center
            if let Some((dynamic_g, conf)) = self.dynamic_trackers[slot].update(center, features.palm_scale, timestamp_sec) {
                let detected = DetectedGesture {
                    id: GestureId::Builtin(dynamic_g),
                    confidence: conf,
                    hold_frames: 1,
                    is_newly_triggered: true,
                };
                return (features, Some(detected));
            }
        }

        // Priority 1: Check Custom Recorded Gestures
        let raw_match: Option<(GestureId, f32)> = if let Some((custom_name, score)) =
            match_custom_gestures(&features, &self.custom_templates, self.custom_match_threshold)
        {
            Some((GestureId::Custom(custom_name.to_string()), score))
        } else if let Some((builtin, score)) = classify_builtin_gesture(&features, &hand.landmarks) {
            // Priority 2: Check Builtin Gestures
            Some((GestureId::Builtin(builtin), score))
        } else {
            None
        };

        // Apply temporal debouncing to avoid single-frame flickering
        let detected = match raw_match {
            Some((gid, conf)) => self.debouncers[slot].update(Some(gid), conf),
            None => self.debouncers[slot].update(None, 0.0),
        };

        (features, detected)
    }

    pub fn reset_slot(&mut self, slot: usize) {
        if slot < self.debouncers.len() {
            self.debouncers[slot].reset();
        }
    }

    /// Process and track bimanual (two-hand) motion, distance changes, and combo gestures.
    pub fn update_bimanual(
        &mut self,
        hands: &[Hand],
        single_hand_gestures: &[Option<DetectedGesture>],
        timestamp_sec: f32,
    ) -> BimanualMotionState {
        self.bimanual_tracker.update(hands, single_hand_gestures, timestamp_sec)
    }

    pub fn bimanual_tracker(&self) -> &BimanualMotionTracker {
        &self.bimanual_tracker
    }

    pub fn bimanual_tracker_mut(&mut self) -> &mut BimanualMotionTracker {
        &mut self.bimanual_tracker
    }

    pub fn reset_all(&mut self) {
        for d in &mut self.debouncers {
            d.reset();
        }
        self.bimanual_tracker.reset();
        self.recorder = None;
    }
}

impl Default for GestureRecognitionEngine {
    fn default() -> Self {
        Self::new()
    }
}
