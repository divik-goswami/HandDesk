//! Hand tracking pipeline: ONNX palm detection + 21-point hand landmark regression.

use std::sync::{Arc, OnceLock};
use thiserror::Error;

pub mod crop;
pub mod hand_tracker;
pub mod landmark;
pub mod palm_detector;
pub mod types;

pub use hand_tracker::HandTracker;
pub use landmark::LandmarkDetector;
pub use palm_detector::PalmDetector;
pub use types::*;

static ORT_ENV: OnceLock<Arc<ort::environment::Environment>> = OnceLock::new();

/// Retrieve or initialize the single shared ONNX Runtime environment for the process.
pub fn get_or_init_ort_env() -> Result<Arc<ort::environment::Environment>, TrackerError> {
    if let Some(env) = ORT_ENV.get() {
        return Ok(env.clone());
    }
    let env = Arc::new(
        ort::init()
            .with_name("handdesk_env")
            .build()
            .map_err(|e| TrackerError::OrtError(e.to_string()))?,
    );
    let _ = ORT_ENV.set(env.clone());
    Ok(env)
}

#[derive(Debug, Error)]
pub enum TrackerError {
    #[error("ONNX Runtime error: {0}")]
    OrtError(String),
    #[error("Model file not found: {0}")]
    ModelNotFound(String),
    #[error("Image processing error: {0}")]
    ImageError(String),
    #[error("Inference failure: {0}")]
    InferenceFailed(String),
}
