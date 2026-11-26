//! Coordinate mapping, active interaction box, and cursor position filtering.

use filter::{OneEuroFilter, OneEuroParams};
use serde::{Deserialize, Serialize};
use tracker::Hand;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CursorAnchor {
    IndexTip,
    PalmCenter,
}

impl Default for CursorAnchor {
    fn default() -> Self {
        Self::IndexTip
    }
}

/// Active interaction box and coordinate transformer.
#[derive(Debug, Clone)]
pub struct CoordinateMapper {
    box_scale: f32,
    speed: f32,
    acceleration: f32,
    anchor: CursorAnchor,
    mirror: bool,
    filter_x: OneEuroFilter,
    filter_y: OneEuroFilter,
    last_pixel: Option<(f32, f32)>,
}

impl CoordinateMapper {
    pub fn new(
        box_scale: f32,
        speed: f32,
        acceleration: f32,
        anchor: CursorAnchor,
        mirror: bool,
        smoothing_params: OneEuroParams,
    ) -> Self {
        Self {
            box_scale: box_scale.clamp(0.40, 0.95),
            speed: speed.clamp(0.2, 5.0),
            acceleration: acceleration.clamp(1.0, 3.0),
            anchor,
            mirror,
            filter_x: OneEuroFilter::new(smoothing_params),
            filter_y: OneEuroFilter::new(smoothing_params),
            last_pixel: None,
        }
    }

    pub fn set_box_scale(&mut self, scale: f32) {
        self.box_scale = scale.clamp(0.40, 0.95);
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed.clamp(0.2, 5.0);
    }

    pub fn set_acceleration(&mut self, accel: f32) {
        self.acceleration = accel.clamp(1.0, 3.0);
    }

    pub fn set_anchor(&mut self, anchor: CursorAnchor) {
        self.anchor = anchor;
    }

    pub fn set_mirror(&mut self, mirror: bool) {
        self.mirror = mirror;
    }

    pub fn set_smoothing(&mut self, params: OneEuroParams) {
        self.filter_x.set_params(params);
        self.filter_y.set_params(params);
    }

    pub fn reset_filter(&mut self) {
        self.filter_x.reset();
        self.filter_y.reset();
        self.last_pixel = None;
    }

    /// Interaction box boundaries in normalized camera coordinates [0.0..1.0].
    /// Returns `[min_x, min_y, max_x, max_y]`.
    pub fn interaction_box_rect(&self) -> [f32; 4] {
        let half = self.box_scale * 0.5;
        [0.5 - half, 0.5 - half, 0.5 + half, 0.5 + half]
    }

    /// Extract anchor point from hand landmarks in normalized camera space [0.0..1.0].
    pub fn extract_anchor_point(&self, hand: &Hand) -> (f32, f32) {
        match self.anchor {
            CursorAnchor::IndexTip => {
                let pt = &hand.landmarks[8]; // Index tip
                (pt.x, pt.y)
            }
            CursorAnchor::PalmCenter => {
                let wrist = &hand.landmarks[0];
                let middle_mcp = &hand.landmarks[9];
                ((wrist.x + middle_mcp.x) * 0.5, (wrist.y + middle_mcp.y) * 0.5)
            }
        }
    }

    /// Map hand position to target screen pixel coordinates.
    pub fn map_to_screen(
        &mut self,
        hand: &Hand,
        screen_x: i32,
        screen_y: i32,
        screen_w: i32,
        screen_h: i32,
        timestamp_sec: f32,
    ) -> (i32, i32) {
        let (raw_x, raw_y) = self.extract_anchor_point(hand);

        // Mirror X if enabled so moving hand right moves cursor right
        let effective_x = if self.mirror { 1.0 - raw_x } else { raw_x };

        // Normalize within interaction box to [0.0..1.0]
        let half = self.box_scale * 0.5;
        let box_min_x = 0.5 - half;
        let box_min_y = 0.5 - half;

        let norm_x = ((effective_x - box_min_x) / self.box_scale).clamp(0.0, 1.0);
        let norm_y = ((raw_y - box_min_y) / self.box_scale).clamp(0.0, 1.0);

        // Apply non-linear curve from center for natural wrist ergonomics:
        // (x - 0.5) with gentle power curve preserves center precision while reaching corners easily
        let centered_x = norm_x - 0.5;
        let centered_y = norm_y - 0.5;

        let curve_x = centered_x.signum() * centered_x.abs().powf(self.acceleration * 0.7);
        let curve_y = centered_y.signum() * centered_y.abs().powf(self.acceleration * 0.7);

        let target_norm_x = (curve_x * self.speed + 0.5).clamp(0.0, 1.0);
        let target_norm_y = (curve_y * self.speed + 0.5).clamp(0.0, 1.0);

        // Map to virtual screen pixel coordinates
        let raw_pixel_x = screen_x as f32 + target_norm_x * screen_w as f32;
        let raw_pixel_y = screen_y as f32 + target_norm_y * screen_h as f32;

        // Apply One Euro smoothing to eliminate pixel tremor while keeping fast responsiveness
        let smoothed_x = self.filter_x.filter(raw_pixel_x, timestamp_sec);
        let smoothed_y = self.filter_y.filter(raw_pixel_y, timestamp_sec);

        self.last_pixel = Some((smoothed_x, smoothed_y));

        (smoothed_x.round() as i32, smoothed_y.round() as i32)
    }
}
