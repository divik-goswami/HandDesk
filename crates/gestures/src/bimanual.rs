//! Bimanual (two-hand) gesture tracking, distance motion analysis, and combination detection.

use tracker::{Hand, Handedness, Point3};
use crate::debouncer::DetectedGesture;
use crate::features::dist3d;

/// Current live state of bimanual (two-hand) tracking.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BimanualMotionState {
    /// True when at least two hands are detected in the current frame.
    pub both_hands_present: bool,
    /// Indices of the left and right hands in the tracker hand array.
    pub left_hand_idx: Option<usize>,
    pub right_hand_idx: Option<usize>,

    /// Raw gesture names detected on left and right hands.
    pub left_gesture: Option<String>,
    pub right_gesture: Option<String>,

    /// True if left hand is currently in a pinch pose.
    pub left_pinch: bool,
    /// True if right hand is currently in a pinch pose.
    pub right_pinch: bool,
    /// True when BOTH hands are pinching simultaneously.
    pub is_bimanual_pinch: bool,

    /// 3D position of the pinch contact point on left hand (midpoint of thumb tip and index tip).
    pub left_pinch_pos: Option<Point3>,
    /// 3D position of the pinch contact point on right hand.
    pub right_pinch_pos: Option<Point3>,

    /// Euclidean distance between the two hand centers or pinch points in normalized space.
    pub distance: f32,
    /// Frame-to-frame change in distance (positive = moving apart, negative = moving together).
    pub distance_delta: f32,

    /// Accumulated zoom value since the bimanual pinch started.
    pub zoom_accumulator: f32,
    /// Number of discrete zoom ticks emitted this frame (positive = Zoom In, negative = Zoom Out).
    pub zoom_ticks: i32,

    /// True when a double-clap (clapping hands twice quickly) is detected in this frame.
    pub is_double_clap: bool,

    /// 3D midpoint between the two hands.
    pub midpoint: Option<Point3>,
    /// Velocity / displacement of the two-hand midpoint.
    pub midpoint_delta: (f32, f32),

    /// Name of any active bimanual combination gesture (e.g. "BimanualPinchZoom", "BothOpenPalm", "Left: Fist + Right: Point").
    pub detected_bimanual_gesture: Option<String>,
    /// Confidence of the detected bimanual gesture.
    pub confidence: f32,
}

/// Phases of a physical clapping gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ClapPhase {
    Idle,
    /// Hands are moving rapidly inward toward each other.
    Approaching { start_dist: f32, time: f32 },
    /// Hands made physical contact (or merged upon collision).
    InContact { time: f32 },
}

/// Tracks two-hand motion, pinch separation/convergence, and combination gestures across frames.
#[derive(Debug, Clone)]
pub struct BimanualMotionTracker {
    prev_distance: Option<f32>,
    initial_pinch_distance: Option<f32>,
    prev_midpoint: Option<Point3>,
    zoom_accumulator: f32,
    step_threshold: f32,
    hold_frames: u32,
    last_detected_combo: Option<String>,
    // Velocity-aware clap state machine:
    clap_phase: ClapPhase,
    prev_hand_dist: Option<f32>,
    prev_hand_dist_time: f32,
    last_clap_time: Option<f32>,
    clap_cooldown_until: f32,
}

impl BimanualMotionTracker {
    pub fn new() -> Self {
        Self {
            prev_distance: None,
            initial_pinch_distance: None,
            prev_midpoint: None,
            zoom_accumulator: 0.0,
            step_threshold: 0.028, // ~2.8% of screen separation per zoom step
            hold_frames: 0,
            last_detected_combo: None,
            clap_phase: ClapPhase::Idle,
            prev_hand_dist: None,
            prev_hand_dist_time: 0.0,
            last_clap_time: None,
            clap_cooldown_until: 0.0,
        }
    }

    pub fn set_step_threshold(&mut self, threshold: f32) {
        self.step_threshold = threshold.clamp(0.010, 0.100);
    }

    pub fn step_threshold(&self) -> f32 {
        self.step_threshold
    }

    pub fn reset(&mut self) {
        self.prev_distance = None;
        self.initial_pinch_distance = None;
        self.prev_midpoint = None;
        self.zoom_accumulator = 0.0;
        self.hold_frames = 0;
        self.last_detected_combo = None;
        self.clap_phase = ClapPhase::Idle;
        self.prev_hand_dist = None;
        self.prev_hand_dist_time = 0.0;
    }

    /// Update bimanual tracking with the hands and single-hand gestures detected in this frame.
    pub fn update(
        &mut self,
        hands: &[Hand],
        single_hand_gestures: &[Option<DetectedGesture>],
        timestamp_sec: f32,
    ) -> BimanualMotionState {
        // Expire stale single-clap after 1.15s
        if let Some(t) = self.last_clap_time {
            if timestamp_sec - t > 1.15 {
                self.last_clap_time = None;
            }
        }

        if hands.len() < 2 {
            self.prev_distance = None;
            self.initial_pinch_distance = None;
            self.prev_midpoint = None;
            self.zoom_accumulator = 0.0;
            self.hold_frames = 0;
            self.last_detected_combo = None;

            // Handle the critical case where clapping hands merge into 1 single hand at impact
            if hands.len() == 1 {
                if let ClapPhase::Approaching { time, .. } = self.clap_phase {
                    if timestamp_sec - time <= 0.35 {
                        // Hands were rushing inward and merged upon collision
                        self.clap_phase = ClapPhase::InContact { time: timestamp_sec };
                    }
                }
            } else {
                // 0 hands detected: if absent for too long, reset clap phase
                if let ClapPhase::InContact { time } = self.clap_phase {
                    if timestamp_sec - time > 0.45 {
                        self.clap_phase = ClapPhase::Idle;
                    }
                } else {
                    self.clap_phase = ClapPhase::Idle;
                }
            }

            self.prev_hand_dist = None;
            return BimanualMotionState::default();
        }

        let mut state = BimanualMotionState {
            both_hands_present: true,
            ..Default::default()
        };

        // Determine which hand is Left and which is Right
        let mut left_idx = None;
        let mut right_idx = None;

        for (i, hand) in hands.iter().enumerate() {
            match hand.handedness {
                Handedness::Left => {
                    if left_idx.is_none() {
                        left_idx = Some(i);
                    }
                }
                Handedness::Right => {
                    if right_idx.is_none() {
                        right_idx = Some(i);
                    }
                }
            }
        }

        // Fallback: If both hands were classified with the same handedness, separate by X position
        if left_idx.is_none() || right_idx.is_none() {
            if hands[0].landmarks[0].x <= hands[1].landmarks[0].x {
                left_idx = Some(0);
                right_idx = Some(1);
            } else {
                left_idx = Some(1);
                right_idx = Some(0);
            }
        }

        state.left_hand_idx = left_idx;
        state.right_hand_idx = right_idx;

        let left_i = left_idx.unwrap();
        let right_i = right_idx.unwrap();
        let left_hand = &hands[left_i];
        let right_hand = &hands[right_i];

        // High-precision Clap Detection (tracks approach velocity, physical contact, and recoil)
        let left_palm = left_hand.landmarks[9];
        let right_palm = right_hand.landmarks[9];
        let left_wrist = left_hand.landmarks[0];
        let right_wrist = right_hand.landmarks[0];

        // 2D normalized Euclidean distances (avoids landmark relative depth noise)
        let dx_palm = left_palm.x - right_palm.x;
        let dy_palm = left_palm.y - right_palm.y;
        let palm_dist_2d = (dx_palm * dx_palm + dy_palm * dy_palm).sqrt();

        let dx_wrist = left_wrist.x - right_wrist.x;
        let dy_wrist = left_wrist.y - right_wrist.y;
        let wrist_dist_2d = (dx_wrist * dx_wrist + dy_wrist * dy_wrist).sqrt();

        let min_hand_dist = palm_dist_2d.min(wrist_dist_2d);

        // Compute closing velocity (negative = hands moving toward each other)
        let dt_dist = (timestamp_sec - self.prev_hand_dist_time).max(1e-4);
        let velocity = if let Some(prev_d) = self.prev_hand_dist {
            (min_hand_dist - prev_d) / dt_dist
        } else {
            0.0
        };
        self.prev_hand_dist = Some(min_hand_dist);
        self.prev_hand_dist_time = timestamp_sec;

        // Clap detection state machine
        match self.clap_phase {
            ClapPhase::Idle => {
                // If hands are separated and closing quickly (velocity < -0.35 per second)
                if min_hand_dist > 0.15 && velocity < -0.35 {
                    self.clap_phase = ClapPhase::Approaching {
                        start_dist: min_hand_dist,
                        time: timestamp_sec,
                    };
                } else if min_hand_dist < 0.11 {
                    // Direct sharp collision
                    self.clap_phase = ClapPhase::InContact { time: timestamp_sec };
                }
            }
            ClapPhase::Approaching { start_dist, time } => {
                if timestamp_sec - time > 0.40 {
                    // Approach timed out
                    self.clap_phase = ClapPhase::Idle;
                } else if min_hand_dist < 0.12 {
                    // Hands collided in contact
                    self.clap_phase = ClapPhase::InContact { time: timestamp_sec };
                } else if velocity > 0.25 && min_hand_dist >= start_dist {
                    // Pulled away without contact
                    self.clap_phase = ClapPhase::Idle;
                }
            }
            ClapPhase::InContact { time } => {
                let contact_duration = timestamp_sec - time;
                if contact_duration > 0.45 {
                    // Held together too long (prayer or resting hands)
                    self.clap_phase = ClapPhase::Idle;
                } else if min_hand_dist > 0.16 {
                    // REBOUND! Completed one clean clap!
                    self.clap_phase = ClapPhase::Idle;
                    if timestamp_sec >= self.clap_cooldown_until {
                        if let Some(prev_clap) = self.last_clap_time {
                            let interval = timestamp_sec - prev_clap;
                            if (0.10..=1.15).contains(&interval) {
                                // Double Clap Triggered!
                                state.is_double_clap = true;
                                state.detected_bimanual_gesture = Some("DoubleClap".into());
                                state.confidence = 0.98;
                                self.last_clap_time = None;
                                self.clap_cooldown_until = timestamp_sec + 0.90;
                            } else {
                                self.last_clap_time = Some(timestamp_sec);
                            }
                        } else {
                            self.last_clap_time = Some(timestamp_sec);
                        }
                    }
                }
            }
        }

        // Retrieve single-hand gestures
        state.left_gesture = single_hand_gestures.get(left_i).and_then(|g| g.as_ref()).map(|g| {
            match &g.id {
                crate::debouncer::GestureId::Builtin(b) => format!("{:?}", b),
                crate::debouncer::GestureId::Custom(c) => c.clone(),
            }
        });

        state.right_gesture = single_hand_gestures.get(right_i).and_then(|g| g.as_ref()).map(|g| {
            match &g.id {
                crate::debouncer::GestureId::Builtin(b) => format!("{:?}", b),
                crate::debouncer::GestureId::Custom(c) => c.clone(),
            }
        });

        // Check pinch on both hands
        let is_hand_pinching = |hand: &Hand, gesture: Option<&String>| -> (bool, Point3) {
            let thumb_tip = hand.landmarks[4];
            let index_tip = hand.landmarks[8];
            let wrist = hand.landmarks[0];
            let middle_mcp = hand.landmarks[9];
            let palm_scale = dist3d(&wrist, &middle_mcp).max(1e-4);
            let pinch_dist = dist3d(&thumb_tip, &index_tip) / palm_scale;

            let center = Point3::new(
                (thumb_tip.x + index_tip.x) * 0.5,
                (thumb_tip.y + index_tip.y) * 0.5,
                (thumb_tip.z + index_tip.z) * 0.5,
            );

            let pinch_classified = gesture.map_or(false, |g| {
                g == "Pinch" || g == "OkSign"
            });

            // True if either classifier detected pinch or physical distance is very small (< 0.38 palm scale)
            let is_pinching = pinch_classified || pinch_dist < 0.38;
            (is_pinching, center)
        };

        let (left_pinch, left_center) = is_hand_pinching(left_hand, state.left_gesture.as_ref());
        let (right_pinch, right_center) = is_hand_pinching(right_hand, state.right_gesture.as_ref());

        state.left_pinch = left_pinch;
        state.right_pinch = right_pinch;
        state.left_pinch_pos = Some(left_center);
        state.right_pinch_pos = Some(right_center);
        state.is_bimanual_pinch = left_pinch && right_pinch;

        // Use pinch contact points if pinching, otherwise palm centers (Middle MCP landmark 9)
        let pt_left = if left_pinch { left_center } else { left_hand.landmarks[9] };
        let pt_right = if right_pinch { right_center } else { right_hand.landmarks[9] };

        let current_dist = dist3d(&pt_left, &pt_right);
        state.distance = current_dist;

        let midpoint = Point3::new(
            (pt_left.x + pt_right.x) * 0.5,
            (pt_left.y + pt_right.y) * 0.5,
            (pt_left.z + pt_right.z) * 0.5,
        );
        state.midpoint = Some(midpoint);

        if let Some(prev_m) = self.prev_midpoint {
            state.midpoint_delta = (midpoint.x - prev_m.x, midpoint.y - prev_m.y);
        }
        self.prev_midpoint = Some(midpoint);

        // Frame-to-frame distance delta
        if let Some(prev_d) = self.prev_distance {
            state.distance_delta = current_dist - prev_d;
        } else {
            state.distance_delta = 0.0;
        }
        self.prev_distance = Some(current_dist);

        // Continuous Bimanual Pinch-to-Zoom logic
        if state.is_bimanual_pinch {
            self.hold_frames += 1;

            if self.initial_pinch_distance.is_none() {
                self.initial_pinch_distance = Some(current_dist);
                self.zoom_accumulator = 0.0;
            }

            // Deadzone to prevent small jitter from triggering zoom ticks
            let delta = state.distance_delta;
            if delta.abs() > 0.002 {
                self.zoom_accumulator += delta;
            }

            // Check if accumulated distance delta exceeded step threshold
            let mut ticks = 0;
            while self.zoom_accumulator >= self.step_threshold {
                ticks += 1;
                self.zoom_accumulator -= self.step_threshold;
            }
            while self.zoom_accumulator <= -self.step_threshold {
                ticks -= 1;
                self.zoom_accumulator += self.step_threshold;
            }

            state.zoom_ticks = ticks;
            state.zoom_accumulator = self.zoom_accumulator;
            state.detected_bimanual_gesture = Some("BimanualPinchZoom".into());
            state.confidence = 0.95;
            self.last_detected_combo = Some("BimanualPinchZoom".into());
        } else {
            // Not a dual pinch - reset pinch zoom accumulator
            self.initial_pinch_distance = None;
            self.zoom_accumulator = 0.0;
            self.hold_frames = 0;

            // Classify discrete dual-hand combinations
            let left_g = state.left_gesture.as_deref().unwrap_or("None");
            let right_g = state.right_gesture.as_deref().unwrap_or("None");

            if left_g != "None" && right_g != "None" {
                if left_g == right_g {
                    // Both hands doing the same gesture
                    let combo_name = match left_g {
                        "OpenPalm" => "BothOpenPalm",
                        "Fist" => "BothFist",
                        "Peace" | "TwoFingers" => "BothPeace",
                        "ThumbsUp" => "BothThumbsUp",
                        "Point" => "BothPoint",
                        "Pinch" | "OkSign" => "BothPinch",
                        _ => "",
                    };

                    if !combo_name.is_empty() {
                        state.detected_bimanual_gesture = Some(combo_name.to_string());
                        state.confidence = 0.90;
                    } else {
                        state.detected_bimanual_gesture = Some(format!("Both: {}", left_g));
                        state.confidence = 0.85;
                    }
                } else {
                    // Left hand G1 + Right hand G2
                    let specific_combo = match (left_g, right_g) {
                        ("Fist", "Point") => "LeftFistRightPoint",
                        ("Point", "Pinch") | ("Point", "OkSign") => "LeftPointRightPinch",
                        ("OpenPalm", "Fist") => "LeftOpenRightFist",
                        ("Peace", "Peace") | ("TwoFingers", "TwoFingers") => "LeftPeaceRightPeace",
                        ("ThumbsUp", "OpenPalm") => "LeftThumbsUpRightOpen",
                        _ => "",
                    };

                    if !specific_combo.is_empty() {
                        state.detected_bimanual_gesture = Some(specific_combo.to_string());
                    } else {
                        state.detected_bimanual_gesture = Some(format!("Left: {} + Right: {}", left_g, right_g));
                    }
                    state.confidence = 0.88;
                }
            }
        }

        state
    }
}

impl Default for BimanualMotionTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper function to check if a rule's gesture name matches the active bimanual state.
pub fn matches_bimanual_rule(
    rule_gesture_name: &str,
    bimanual_state: &BimanualMotionState,
) -> bool {
    if !bimanual_state.both_hands_present {
        return false;
    }

    let rule_clean = rule_gesture_name.trim();

    // 1. Two-Hand Pinch Zoom / Magnifier
    if rule_clean == "BimanualPinchZoom" || rule_clean == "TwoHandPinchZoom" || rule_clean == "PinchZoom" {
        return bimanual_state.is_bimanual_pinch;
    }

    // 2. Exact match with detected bimanual gesture
    if let Some(detected) = &bimanual_state.detected_bimanual_gesture {
        if detected == rule_clean {
            return true;
        }
    }

    if rule_clean == "DoubleClap" || rule_clean == "ClapTwice" || rule_clean == "Clap" {
        return bimanual_state.is_double_clap;
    }

    let left_g = bimanual_state.left_gesture.as_deref().unwrap_or("");
    let right_g = bimanual_state.right_gesture.as_deref().unwrap_or("");

    // 3. "Both<Gesture>" aliases
    match rule_clean {
        "BothPinch" => return bimanual_state.is_bimanual_pinch,
        "BothOpenPalm" => return left_g == "OpenPalm" && right_g == "OpenPalm",
        "BothFist" => return left_g == "Fist" && right_g == "Fist",
        "BothPeace" => return (left_g == "Peace" || left_g == "TwoFingers") && (right_g == "Peace" || right_g == "TwoFingers"),
        "BothThumbsUp" => return left_g == "ThumbsUp" && right_g == "ThumbsUp",
        "BothPoint" => return left_g == "Point" && right_g == "Point",
        _ => {}
    }

    // 4. "LeftFistRightPoint", etc. aliases
    match rule_clean {
        "LeftFistRightPoint" => return left_g == "Fist" && right_g == "Point",
        "LeftPointRightPinch" => return left_g == "Point" && (right_g == "Pinch" || right_g == "OkSign"),
        "LeftOpenRightFist" => return left_g == "OpenPalm" && right_g == "Fist",
        "LeftPeaceRightPeace" => return (left_g == "Peace" || left_g == "TwoFingers") && (right_g == "Peace" || right_g == "TwoFingers"),
        _ => {}
    }

    // 5. "Left: <G1> + Right: <G2>" pattern
    if let Some((left_part, right_part)) = rule_clean.split_once('+') {
        let left_target = left_part.replace("Left:", "").replace("left:", "").trim().to_string();
        let right_target = right_part.replace("Right:", "").replace("right:", "").trim().to_string();

        let l_match = left_g == left_target
            || (left_target == "Pinch" && (left_g == "Pinch" || left_g == "OkSign"))
            || (left_target == "Peace" && (left_g == "Peace" || left_g == "TwoFingers"));

        let r_match = right_g == right_target
            || (right_target == "Pinch" && (right_g == "Pinch" || right_g == "OkSign"))
            || (right_target == "Peace" && (right_g == "Peace" || right_g == "TwoFingers"));

        return l_match && r_match;
    }

    // 6. "Both: <G>" pattern
    if let Some(target) = rule_clean.strip_prefix("Both: ") {
        let t = target.trim();
        let l_match = left_g == t
            || (t == "Pinch" && (left_g == "Pinch" || left_g == "OkSign"))
            || (t == "Peace" && (left_g == "Peace" || left_g == "TwoFingers"));
        let r_match = right_g == t
            || (t == "Pinch" && (right_g == "Pinch" || right_g == "OkSign"))
            || (t == "Peace" && (right_g == "Peace" || right_g == "TwoFingers"));
        return l_match && r_match;
    }

    // 7. Single gesture name when HandFilter::Both is active:
    // User selected "Peace" with "Both Hands" -> requires both hands to hold "Peace"
    let l_match = left_g == rule_clean
        || (rule_clean == "Pinch" && (left_g == "Pinch" || left_g == "OkSign"))
        || (rule_clean == "Peace" && (left_g == "Peace" || left_g == "TwoFingers"));
    let r_match = right_g == rule_clean
        || (rule_clean == "Pinch" && (right_g == "Pinch" || right_g == "OkSign"))
        || (rule_clean == "Peace" && (right_g == "Peace" || right_g == "TwoFingers"));

    l_match && r_match
}
