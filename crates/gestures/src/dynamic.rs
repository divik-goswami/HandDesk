//! Dynamic gesture trajectory tracking and temporal classification.

use std::collections::VecDeque;
use tracker::Point3;
use crate::classifier::BuiltinGesture;

/// Tracks spatial trajectory of hand center over time to detect dynamic gestures.
#[derive(Debug, Clone)]
pub struct DynamicGestureTracker {
    history: VecDeque<(Point3, f32, f32)>, // (palm_center, palm_scale, timestamp_sec)
    max_history_sec: f32,
    cooldown_until: f32,
}

impl DynamicGestureTracker {
    pub fn new() -> Self {
        Self {
            history: VecDeque::with_capacity(60),
            max_history_sec: 0.5,
            cooldown_until: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.history.clear();
        self.cooldown_until = 0.0;
    }

    /// Update with current hand landmark palm center, palm scale, and timestamp.
    /// Returns any dynamic gesture detected on this frame.
    pub fn update(
        &mut self,
        center: Point3,
        scale: f32,
        timestamp_sec: f32,
    ) -> Option<(BuiltinGesture, f32)> {
        // Enforce cooldown
        if timestamp_sec < self.cooldown_until {
            self.history.push_back((center, scale, timestamp_sec));
            while let Some(&(_, _, t)) = self.history.front() {
                if timestamp_sec - t > self.max_history_sec {
                    self.history.pop_front();
                } else {
                    break;
                }
            }
            return None;
        }

        self.history.push_back((center, scale, timestamp_sec));
        while let Some(&(_, _, t)) = self.history.front() {
            if timestamp_sec - t > self.max_history_sec {
                self.history.pop_front();
            } else {
                break;
            }
        }

        if self.history.len() < 5 {
            return None;
        }

        let first = self.history.front()?;
        let last = self.history.back()?;
        let dt = last.2 - first.2;
        if dt < 0.12 {
            return None;
        }

        let dx = last.0.x - first.0.x;
        let dy = last.0.y - first.0.y;
        let dscale = (last.1 - first.1) / first.1.max(1e-4);

        // Check Push Forward / Pull Back (scale change)
        if dscale > 0.35 && dx.abs() < 0.15 && dy.abs() < 0.15 {
            self.cooldown_until = timestamp_sec + 0.6;
            self.history.clear();
            return Some((BuiltinGesture::MoveCloser, 0.88));
        }
        if dscale < -0.30 && dx.abs() < 0.15 && dy.abs() < 0.15 {
            self.cooldown_until = timestamp_sec + 0.6;
            self.history.clear();
            return Some((BuiltinGesture::MoveFarther, 0.88));
        }

        // Check Hand Wave (at least 2 direction reversals in X)
        let mut x_reversals = 0;
        let mut prev_sign = 0;
        for window in self.history.make_contiguous().windows(2) {
            let seg_dx = window[1].0.x - window[0].0.x;
            if seg_dx.abs() > 0.02 {
                let sign = if seg_dx > 0.0 { 1 } else { -1 };
                if prev_sign != 0 && sign != prev_sign {
                    x_reversals += 1;
                }
                prev_sign = sign;
            }
        }
        if x_reversals >= 2 {
            self.cooldown_until = timestamp_sec + 0.7;
            self.history.clear();
            return Some((BuiltinGesture::HandWave, 0.90));
        }

        // Swipes (dominant movement along X or Y axis with threshold > 0.18)
        let abs_dx = dx.abs();
        let abs_dy = dy.abs();

        if abs_dx > 0.18 && abs_dx > abs_dy * 1.5 {
            self.cooldown_until = timestamp_sec + 0.55;
            self.history.clear();
            if dx > 0.0 {
                return Some((BuiltinGesture::SwipeRight, 0.90));
            } else {
                return Some((BuiltinGesture::SwipeLeft, 0.90));
            }
        }

        if abs_dy > 0.18 && abs_dy > abs_dx * 1.5 {
            self.cooldown_until = timestamp_sec + 0.55;
            self.history.clear();
            if dy < 0.0 {
                return Some((BuiltinGesture::SwipeUp, 0.90)); // Negative Y is upward in camera frame
            } else {
                return Some((BuiltinGesture::SwipeDown, 0.90));
            }
        }

        None
    }
}

impl Default for DynamicGestureTracker {
    fn default() -> Self {
        Self::new()
    }
}
