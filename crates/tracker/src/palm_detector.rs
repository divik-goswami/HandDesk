//! Palm detector running MediaPipe Palm SSD via ONNX Runtime (DirectML / CPU).

use crate::types::BoundingBox;
use crate::TrackerError;
use ort::session::Session;
use ort::value::Tensor;
use std::path::Path;
use tracing::{debug, info, warn};

/// Result of a single detected palm candidate.
#[derive(Debug, Clone)]
pub struct PalmDetection {
    pub bbox: BoundingBox,
    pub score: f32,
    /// 7 keypoints: 0=wrist, 1=thumb base, 2=middle base, 3=pinky base, etc.
    pub keypoints: [[f32; 2]; 7],
    pub palm_center: [f32; 2],
    pub box_size: f32,
    pub rotation: f32,
}

pub struct PalmDetector {
    session: Session,
    anchors: Vec<[f32; 2]>,
    input_buffer: Vec<f32>,
    score_threshold: f32,
    nms_threshold: f32,
}

impl PalmDetector {
    pub fn new<P: AsRef<Path>>(model_path: P) -> Result<Self, TrackerError> {
        let path = model_path.as_ref();
        if !path.exists() {
            return Err(TrackerError::ModelNotFound(path.display().to_string()));
        }

        info!("Loading Palm Detection ONNX model from {}", path.display());

        let env = crate::get_or_init_ort_env()?;

        // Attempt DirectML execution provider first, fallback to CPU
        let session = match Session::builder(&env)
            .map_err(|e| TrackerError::OrtError(e.to_string()))?
            .with_execution_providers([ort::ep::DirectML::default().build()])
            .map_err(|e| TrackerError::OrtError(e.to_string()))?
            .commit_from_file(path)
        {
            Ok(s) => {
                info!("Palm Detector loaded with DirectML hardware acceleration");
                s
            }
            Err(e) => {
                warn!("DirectML failed ({e}), loading Palm Detector with CPU provider");
                Session::builder(&env)
                    .map_err(|e| TrackerError::OrtError(e.to_string()))?
                    .commit_from_file(path)
                    .map_err(|e| TrackerError::OrtError(e.to_string()))?
            }
        };

        let anchors = generate_anchors();
        let input_buffer = vec![0.0f32; 192 * 192 * 3];

        Ok(Self {
            session,
            anchors,
            input_buffer,
            score_threshold: 0.45,
            nms_threshold: 0.3,
        })
    }

    /// Preprocess image into 192x192 letterboxed float32 buffer [0.0..1.0].
    fn preprocess(
        &mut self,
        rgb: &[u8],
        width: u32,
        height: u32,
    ) -> (f32, [f32; 2]) {
        let (w, h) = (width as f32, height as f32);
        let scale = 192.0 / w.max(h);
        let scaled_w = (w * scale).round() as usize;
        let scaled_h = (h * scale).round() as usize;
        let pad_x = ((192 - scaled_w) / 2) as f32;
        let pad_y = ((192 - scaled_h) / 2) as f32;

        self.input_buffer.fill(0.0);

        for y in 0..scaled_h {
            let src_y = (y as f32 / scale).min(h - 1.0);
            let out_y = (y as f32 + pad_y) as usize;

            for x in 0..scaled_w {
                let src_x = (x as f32 / scale).min(w - 1.0);
                let out_x = (x as f32 + pad_x) as usize;

                let src_idx = ((src_y as usize) * (width as usize) + (src_x as usize)) * 3;
                let out_idx = (out_y * 192 + out_x) * 3;

                if src_idx + 2 < rgb.len() && out_idx + 2 < self.input_buffer.len() {
                    self.input_buffer[out_idx] = rgb[src_idx] as f32 / 255.0;
                    self.input_buffer[out_idx + 1] = rgb[src_idx + 1] as f32 / 255.0;
                    self.input_buffer[out_idx + 2] = rgb[src_idx + 2] as f32 / 255.0;
                }
            }
        }

        (scale, [pad_x, pad_y])
    }

    /// Run palm detection on an RGB frame.
    pub fn detect(
        &mut self,
        rgb: &[u8],
        width: u32,
        height: u32,
        max_palms: usize,
    ) -> Result<Vec<PalmDetection>, TrackerError> {
        let (scale, [pad_x, pad_y]) = self.preprocess(rgb, width, height);

        let input_tensor = Tensor::from_array((
            [1, 192, 192, 3],
            self.input_buffer.clone(),
        ))
        .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        let outputs = self
            .session
            .run(ort::inputs![input_tensor])
            .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        let (_boxes_shape, boxes_data) = outputs["Identity"]
            .try_extract_tensor::<f32>()
            .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        let (_scores_shape, scores_data) = outputs["Identity_1"]
            .try_extract_tensor::<f32>()
            .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        // Decode candidates exceeding score threshold
        let mut candidates = Vec::new();
        let inv_scale = 1.0 / scale;

        for (i, anchor) in self.anchors.iter().enumerate() {
            let raw_score = scores_data[i];
            let score = 1.0 / (1.0 + (-raw_score).exp());

            if score < self.score_threshold {
                continue;
            }

            let b_idx = i * 18;
            let cx_delta = boxes_data[b_idx] / 192.0;
            let cy_delta = boxes_data[b_idx + 1] / 192.0;
            let w_delta = boxes_data[b_idx + 2] / 192.0;
            let h_delta = boxes_data[b_idx + 3] / 192.0;

            let center_x_192 = (anchor[0] + cx_delta) * 192.0;
            let center_y_192 = (anchor[1] + cy_delta) * 192.0;
            let box_w_192 = w_delta * 192.0;
            let box_h_192 = h_delta * 192.0;

            // Map back to original image space
            let center_x = (center_x_192 - pad_x) * inv_scale;
            let center_y = (center_y_192 - pad_y) * inv_scale;
            let box_w = box_w_192 * inv_scale;
            let box_h = box_h_192 * inv_scale;

            let min_x = center_x - box_w * 0.5;
            let min_y = center_y - box_h * 0.5;
            let max_x = center_x + box_w * 0.5;
            let max_y = center_y + box_h * 0.5;

            // Extract 7 palm keypoints
            let mut keypoints = [[0.0f32; 2]; 7];
            for k in 0..7 {
                let kx_delta = boxes_data[b_idx + 4 + k * 2] / 192.0;
                let ky_delta = boxes_data[b_idx + 4 + k * 2 + 1] / 192.0;
                let kx_192 = (anchor[0] + kx_delta) * 192.0;
                let ky_192 = (anchor[1] + ky_delta) * 192.0;
                keypoints[k] = [
                    (kx_192 - pad_x) * inv_scale,
                    (ky_192 - pad_y) * inv_scale,
                ];
            }

            // Keypoint 0: Wrist, Keypoint 2: Middle finger base
            let wrist = keypoints[0];
            let middle_base = keypoints[2];
            let rotation = crate::crop::compute_rotation_angle(wrist, middle_base);

            // Compute enclosing hand box center and size (MediaPipe PALM_BOX_ENLARGE_FACTOR = 3.0)
            let palm_center = [center_x, center_y];
            let raw_size = box_w.max(box_h);
            let box_size = raw_size * 3.0;

            // Shift box center along the wrist-to-middle-base vector towards fingers (PALM_BOX_SHIFT_VECTOR = [0, -0.4])
            let (sin_r, cos_r) = rotation.sin_cos();
            let shift_y = -0.4 * raw_size;
            let shifted_center = [
                palm_center[0] - sin_r * shift_y,
                palm_center[1] + cos_r * shift_y,
            ];

            candidates.push(PalmDetection {
                bbox: BoundingBox::new(min_x, min_y, max_x, max_y),
                score,
                keypoints,
                palm_center: shifted_center,
                box_size,
                rotation,
            });
        }

        // Apply Non-Maximum Suppression (NMS)
        let filtered = non_max_suppression(candidates, self.nms_threshold);
        let selected: Vec<PalmDetection> = filtered.into_iter().take(max_palms).collect();

        debug!("Palm detector found {} filtered palms", selected.len());
        Ok(selected)
    }
}

/// Generate the 2016 standard MediaPipe SSD anchor centers for 192x192.
pub fn generate_anchors() -> Vec<[f32; 2]> {
    let mut anchors = Vec::with_capacity(2016);
    // Grid 1: 24x24 cells, 2 anchors per cell
    for y in 0..24 {
        for x in 0..24 {
            let cx = (x as f32 + 0.5) / 24.0;
            let cy = (y as f32 + 0.5) / 24.0;
            anchors.push([cx, cy]);
            anchors.push([cx, cy]);
        }
    }
    // Grid 2: 12x12 cells, 6 anchors per cell
    for y in 0..12 {
        for x in 0..12 {
            let cx = (x as f32 + 0.5) / 12.0;
            let cy = (y as f32 + 0.5) / 12.0;
            for _ in 0..6 {
                anchors.push([cx, cy]);
            }
        }
    }
    anchors
}

/// Compute IoU between two bounding boxes.
fn compute_iou(a: &BoundingBox, b: &BoundingBox) -> f32 {
    let inter_min_x = a.min_x.max(b.min_x);
    let inter_min_y = a.min_y.max(b.min_y);
    let inter_max_x = a.max_x.min(b.max_x);
    let inter_max_y = a.max_y.min(b.max_y);

    let inter_w = (inter_max_x - inter_min_x).max(0.0);
    let inter_h = (inter_max_y - inter_min_y).max(0.0);
    let inter_area = inter_w * inter_h;

    let area_a = (a.max_x - a.min_x).max(0.0) * (a.max_y - a.min_y).max(0.0);
    let area_b = (b.max_x - b.min_x).max(0.0) * (b.max_y - b.min_y).max(0.0);

    let union_area = area_a + area_b - inter_area;
    if union_area <= 0.0 {
        0.0
    } else {
        inter_area / union_area
    }
}

/// Non-Maximum Suppression to eliminate redundant overlapping palm boxes.
fn non_max_suppression(mut boxes: Vec<PalmDetection>, iou_threshold: f32) -> Vec<PalmDetection> {
    boxes.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

    let mut result = Vec::new();
    let mut suppressed = vec![false; boxes.len()];

    for i in 0..boxes.len() {
        if suppressed[i] {
            continue;
        }
        let current = &boxes[i];
        result.push(current.clone());

        for j in (i + 1)..boxes.len() {
            if suppressed[j] {
                continue;
            }
            if compute_iou(&current.bbox, &boxes[j].bbox) > iou_threshold {
                suppressed[j] = true;
            }
        }
    }

    result
}
