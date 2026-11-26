//! Hand landmark estimator running MediaPipe HandLandmark via ONNX Runtime (DirectML / CPU).

use crate::crop::{extract_oriented_crop, transform_landmark_back};
use crate::types::{BoundingBox, Hand, Handedness, Point3};
use crate::TrackerError;
use ort::session::Session;
use ort::value::Tensor;
use std::path::Path;
use tracing::{info, warn};

pub struct LandmarkDetector {
    session: Session,
    crop_buffer: Vec<f32>,
    conf_threshold: f32,
}

impl LandmarkDetector {
    pub fn new<P: AsRef<Path>>(model_path: P) -> Result<Self, TrackerError> {
        let path = model_path.as_ref();
        if !path.exists() {
            return Err(TrackerError::ModelNotFound(path.display().to_string()));
        }

        info!("Loading Hand Landmark ONNX model from {}", path.display());

        let env = crate::get_or_init_ort_env()?;

        let session = match Session::builder(&env)
            .map_err(|e| TrackerError::OrtError(e.to_string()))?
            .with_execution_providers([ort::ep::DirectML::default().build()])
            .map_err(|e| TrackerError::OrtError(e.to_string()))?
            .commit_from_file(path)
        {
            Ok(s) => {
                info!("Hand Landmark detector loaded with DirectML hardware acceleration");
                s
            }
            Err(e) => {
                warn!("DirectML failed ({e}), loading Landmark detector with CPU provider");
                Session::builder(&env)
                    .map_err(|e| TrackerError::OrtError(e.to_string()))?
                    .commit_from_file(path)
                    .map_err(|e| TrackerError::OrtError(e.to_string()))?
            }
        };

        let crop_buffer = vec![0.0f32; 224 * 224 * 3];

        Ok(Self {
            session,
            crop_buffer,
            conf_threshold: 0.25,
        })
    }

    /// Estimate 21 hand landmarks from an oriented square crop region of the frame.
    pub fn estimate(
        &mut self,
        rgb: &[u8],
        frame_w: u32,
        frame_h: u32,
        center: [f32; 2],
        box_size: f32,
        rotation: f32,
        hand_index: usize,
    ) -> Result<Option<Hand>, TrackerError> {
        // Extract 224x224 oriented crop
        extract_oriented_crop(
            rgb,
            frame_w,
            frame_h,
            center,
            box_size,
            rotation,
            224,
            &mut self.crop_buffer,
        );

        let input_tensor = Tensor::from_array((
            [1, 224, 224, 3],
            self.crop_buffer.clone(),
        ))
        .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        let outputs = self
            .session
            .run(ort::inputs![input_tensor])
            .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        // Extract outputs
        let (_lm_shape, lm_data) = outputs["Identity"]
            .try_extract_tensor::<f32>()
            .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        let (_conf_shape, conf_data) = outputs["Identity_1"]
            .try_extract_tensor::<f32>()
            .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        let (_handedness_shape, handedness_data) = outputs["Identity_2"]
            .try_extract_tensor::<f32>()
            .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        let (_world_shape, world_data) = outputs["Identity_3"]
            .try_extract_tensor::<f32>()
            .map_err(|e| TrackerError::OrtError(e.to_string()))?;

        let score = conf_data[0];
        if score < self.conf_threshold {
            return Ok(None);
        }

        // Handedness score: > 0.5 = Right, <= 0.5 = Left
        let handedness = if handedness_data[0] > 0.5 {
            Handedness::Right
        } else {
            Handedness::Left
        };

        let mut landmarks = [Point3::default(); 21];
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;

        for i in 0..21 {
            let cx = lm_data[i * 3];
            let cy = lm_data[i * 3 + 1];
            let cz = lm_data[i * 3 + 2];

            let [fx, fy, fz] = transform_landmark_back(
                cx,
                cy,
                cz,
                center,
                box_size,
                rotation,
                224.0,
                frame_w as f32,
                frame_h as f32,
            );

            landmarks[i] = Point3::new(fx, fy, fz);

            min_x = min_x.min(fx);
            min_y = min_y.min(fy);
            max_x = max_x.max(fx);
            max_y = max_y.max(fy);
        }

        let mut world_landmarks = [Point3::default(); 21];
        for i in 0..21 {
            world_landmarks[i] = Point3::new(
                world_data[i * 3],
                world_data[i * 3 + 1],
                world_data[i * 3 + 2],
            );
        }

        let bbox = BoundingBox::new(min_x, min_y, max_x, max_y);

        Ok(Some(Hand {
            hand_index,
            handedness,
            score,
            bbox,
            landmarks,
            world_landmarks,
        }))
    }
}
