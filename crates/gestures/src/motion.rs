//! Continuous single-hand motion tracking for gesture-driven actions (Volume, Scroll, Scrubbing).

use tracker::{Hand, Point3};

/// Continuous motion tracker for a single hand while holding an active gesture.
#[derive(Debug, Clone)]
pub struct SingleHandMotionTracker {
    anchor_pos: Option<Point3>,
    prev_pos: Option<Point3>,
    accumulated_y: f32,
    accumulated_x: f32,
    step_threshold: f32,
    is_active: bool,
}

impl SingleHandMotionTracker {
    pub fn new() -> Self {
        Self {
            anchor_pos: None,
            prev_pos: None,
            accumulated_y: 0.0,
            accumulated_x: 0.0,
            step_threshold: 0.035, // ~3.5% displacement per discrete action tick
            is_active: false,
        }
    }

    pub fn set_step_threshold(&mut self, threshold: f32) {
        self.step_threshold = threshold.clamp(0.010, 0.100);
    }

    pub fn reset(&mut self) {
        self.anchor_pos = None;
        self.prev_pos = None;
        self.accumulated_y = 0.0;
        self.accumulated_x = 0.0;
        self.is_active = false;
    }

    /// Update with current hand while gesture is held.
    /// Returns (y_ticks, x_ticks) where positive Y is upward motion, positive X is rightward motion.
    pub fn update(&mut self, hand: Option<&Hand>, gesture_held: bool) -> (i32, i32) {
        if !gesture_held || hand.is_none() {
            self.reset();
            return (0, 0);
        }

        let hand = hand.unwrap();
        let cur_pos = hand.landmarks[9]; // Middle MCP as stable palm center

        if !self.is_active || self.prev_pos.is_none() {
            self.anchor_pos = Some(cur_pos);
            self.prev_pos = Some(cur_pos);
            self.accumulated_y = 0.0;
            self.accumulated_x = 0.0;
            self.is_active = true;
            return (0, 0);
        }

        let prev = self.prev_pos.unwrap();
        // Camera image coordinate system: Y is 0 at top, 1 at bottom.
        // Therefore, moving hand UP gives negative dy. Invert dy so positive dy means UP.
        let dy = -(cur_pos.y - prev.y);
        let dx = cur_pos.x - prev.x;

        self.prev_pos = Some(cur_pos);

        // Deadzone filter for subtle hand tremor
        if dy.abs() > 0.003 {
            self.accumulated_y += dy;
        }
        if dx.abs() > 0.003 {
            self.accumulated_x += dx;
        }

        let mut y_ticks = 0;
        while self.accumulated_y >= self.step_threshold {
            y_ticks += 1;
            self.accumulated_y -= self.step_threshold;
        }
        while self.accumulated_y <= -self.step_threshold {
            y_ticks -= 1;
            self.accumulated_y += self.step_threshold;
        }

        let mut x_ticks = 0;
        while self.accumulated_x >= self.step_threshold {
            x_ticks += 1;
            self.accumulated_x -= self.step_threshold;
        }
        while self.accumulated_x <= -self.step_threshold {
            x_ticks -= 1;
            self.accumulated_x += self.step_threshold;
        }

        (y_ticks, x_ticks)
    }
}

impl Default for SingleHandMotionTracker {
    fn default() -> Self {
        Self::new()
    }
}
