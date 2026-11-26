//! End-to-end hand tracking pipeline combining palm detection, landmark regression,
//! and landmark-based ROI re-tracking optimization.

use crate::crop::compute_rotation_angle;
use crate::landmark::LandmarkDetector;
use crate::palm_detector::PalmDetector;
use crate::types::{Hand, HandFrame};
use crate::TrackerError;
use filter::{HandLandmarkSmoother, OneEuroParams};
use std::path::Path;
use tracing::debug;

#[derive(Debug, Clone, Copy)]
pub struct HandRoi {
    pub center: [f32; 2],
    pub box_size: f32,
    pub rotation: f32,
}

pub fn compute_hand_roi(hand: &Hand, width: f32, height: f32, prev_roi: Option<HandRoi>) -> HandRoi {
    let wrist = [hand.landmarks[0].x * width, hand.landmarks[0].y * height];
    let middle_mcp = [hand.landmarks[9].x * width, hand.landmarks[9].y * height];
    let rotation = compute_rotation_angle(wrist, middle_mcp);

    // Palm length from wrist (0) to middle MCP (9) - stable anchor invariant to finger poses
    let palm_dx = middle_mcp[0] - wrist[0];
    let palm_dy = middle_mcp[1] - wrist[1];
    let palm_len = (palm_dx * palm_dx + palm_dy * palm_dy).sqrt().max(25.0);

    // Palm center (halfway between wrist and middle MCP)
    let palm_center = [
        (wrist[0] + middle_mcp[0]) * 0.5,
        (wrist[1] + middle_mcp[1]) * 0.5,
    ];

    // Shift along the hand axis towards fingers to align with MediaPipe canonical model space
    let (sin_r, cos_r) = rotation.sin_cos();
    let shift_y = -0.45 * palm_len;
    let target_center = [
        palm_center[0] - sin_r * shift_y,
        palm_center[1] + cos_r * shift_y,
    ];

    // Standard hand box size based on palm length (~2.9x matches Palm Detector 3.0x scale)
    let mut target_box_size = (palm_len * 2.9).max(100.0);

    // Ensure all 21 landmarks fit comfortably within the crop with margin
    for pt in &hand.landmarks {
        let px = pt.x * width;
        let py = pt.y * height;
        let dist = ((px - target_center[0]).powi(2) + (py - target_center[1]).powi(2)).sqrt();
        target_box_size = target_box_size.max(dist * 2.25);
    }

    if let Some(prev) = prev_roi {
        // Smooth ROI transitions (25% prev, 75% target) to eliminate crop oscillation and glitching
        let smooth_center = [
            prev.center[0] * 0.25 + target_center[0] * 0.75,
            prev.center[1] * 0.25 + target_center[1] * 0.75,
        ];
        let smooth_size = prev.box_size * 0.25 + target_box_size * 0.75;

        // Angle wrap-around handling (-PI..PI)
        let mut d_rot = rotation - prev.rotation;
        while d_rot > std::f32::consts::PI {
            d_rot -= 2.0 * std::f32::consts::PI;
        }
        while d_rot < -std::f32::consts::PI {
            d_rot += 2.0 * std::f32::consts::PI;
        }
        let smooth_rot = prev.rotation + d_rot * 0.75;

        HandRoi {
            center: smooth_center,
            box_size: smooth_size,
            rotation: smooth_rot,
        }
    } else {
        HandRoi {
            center: target_center,
            box_size: target_box_size,
            rotation,
        }
    }
}

pub struct HandTracker {
    palm_detector: PalmDetector,
    landmark_detector: LandmarkDetector,
    smoothers: [HandLandmarkSmoother; 2],
    tracked_rois: [Option<HandRoi>; 2],
    enable_smoothing: bool,
}

impl HandTracker {
    pub fn new<P: AsRef<Path>>(
        palm_model_path: P,
        landmark_model_path: P,
        smoothing_params: OneEuroParams,
    ) -> Result<Self, TrackerError> {
        let palm_detector = PalmDetector::new(palm_model_path)?;
        let landmark_detector = LandmarkDetector::new(landmark_model_path)?;

        let smoothers = [
            HandLandmarkSmoother::new(smoothing_params),
            HandLandmarkSmoother::new(smoothing_params),
        ];

        Ok(Self {
            palm_detector,
            landmark_detector,
            smoothers,
            tracked_rois: [None, None],
            enable_smoothing: true,
        })
    }

    pub fn set_smoothing_params(&mut self, params: OneEuroParams) {
        for s in &mut self.smoothers {
            s.set_params(params);
        }
    }

    pub fn set_smoothing_enabled(&mut self, enabled: bool) {
        self.enable_smoothing = enabled;
    }

    /// Process a captured RGB video frame and return all detected hands with 21 landmarks.
    pub fn process_frame(
        &mut self,
        rgb: &[u8],
        width: u32,
        height: u32,
        timestamp_sec: f32,
        max_hands: usize,
        sequence: u64,
    ) -> Result<HandFrame, TrackerError> {
        let target_hands = max_hands.clamp(1, 2);
        let mut hands = Vec::new();
        let (fw, fh) = (width as f32, height as f32);

        // Stage 1: Try re-tracking currently active hands from previous frame's ROI
        for i in 0..target_hands {
            if let Some(roi) = self.tracked_rois[i] {
                match self.landmark_detector.estimate(
                    rgb,
                    width,
                    height,
                    roi.center,
                    roi.box_size,
                    roi.rotation,
                    i,
                )? {
                    Some(mut hand) => {
                        // Apply smoothing
                        if self.enable_smoothing {
                            let mut raw_arr = [[0.0f32; 3]; 21];
                            for (k, pt) in hand.landmarks.iter().enumerate() {
                                raw_arr[k] = pt.to_array();
                            }
                            let smoothed_arr = self.smoothers[i].filter(&raw_arr, timestamp_sec);
                            for (k, pt) in hand.landmarks.iter_mut().enumerate() {
                                *pt = crate::types::Point3::from_array(smoothed_arr[k]);
                            }
                        }

                        // Update tracked ROI for next frame with predictive velocity
                        self.tracked_rois[i] = Some(compute_hand_roi(&hand, fw, fh, self.tracked_rois[i]));
                        hands.push(hand);
                    }
                    None => {
                        // Hand tracking lost on this slot
                        self.tracked_rois[i] = None;
                        self.smoothers[i].reset();
                    }
                }
            }
        }

        // Stage 2: If we need more hands, run Palm Detection to discover new hands
        if hands.len() < target_hands {
            let palm_candidates = self.palm_detector.detect(rgb, width, height, 4)?;

            for candidate in palm_candidates {
                if hands.len() >= target_hands {
                    break;
                }

                // Check if this candidate is already covered by an actively tracked hand
                let is_duplicate = hands.iter().any(|h| {
                    let h_center_x = (h.bbox.min_x + h.bbox.max_x) * 0.5 * fw;
                    let h_center_y = (h.bbox.min_y + h.bbox.max_y) * 0.5 * fh;
                    let dx = candidate.palm_center[0] - h_center_x;
                    let dy = candidate.palm_center[1] - h_center_y;
                    (dx * dx + dy * dy) < (candidate.box_size * 0.45).powi(2)
                });

                if is_duplicate {
                    continue;
                }

                // Find available slot index (0 or 1)
                let slot_idx = if self.tracked_rois[0].is_none() {
                    0
                } else if target_hands > 1 && self.tracked_rois[1].is_none() {
                    1
                } else {
                    continue;
                };

                if let Some(mut hand) = self.landmark_detector.estimate(
                    rgb,
                    width,
                    height,
                    candidate.palm_center,
                    candidate.box_size,
                    candidate.rotation,
                    slot_idx,
                )? {
                    if self.enable_smoothing {
                        let mut raw_arr = [[0.0f32; 3]; 21];
                        for (k, pt) in hand.landmarks.iter().enumerate() {
                            raw_arr[k] = pt.to_array();
                        }
                        let smoothed_arr = self.smoothers[slot_idx].filter(&raw_arr, timestamp_sec);
                        for (k, pt) in hand.landmarks.iter_mut().enumerate() {
                            *pt = crate::types::Point3::from_array(smoothed_arr[k]);
                        }
                    }

                    self.tracked_rois[slot_idx] = Some(compute_hand_roi(&hand, fw, fh, None));
                    hands.push(hand);
                }
            }
        }

        // Clean up unused slot smoothers
        if hands.is_empty() {
            self.tracked_rois[0] = None;
            self.tracked_rois[1] = None;
            self.smoothers[0].reset();
            self.smoothers[1].reset();
        } else if hands.len() == 1 && target_hands > 1 {
            let active_idx = hands[0].hand_index;
            let other_idx = 1 - active_idx;
            if other_idx < 2 {
                self.tracked_rois[other_idx] = None;
                self.smoothers[other_idx].reset();
            }
        }

        debug!("Hand tracker output {} hands for frame {}", hands.len(), sequence);

        Ok(HandFrame { hands, sequence })
    }
}
