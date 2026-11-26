//! Camera abstraction layer with native Windows Media Foundation backend.

use std::fmt::Debug;
use std::sync::Arc;
use std::time::Instant;
use thiserror::Error;

pub mod nokhwa_backend;
pub use nokhwa_backend::NokhwaBackend;

#[derive(Debug, Error)]
pub enum CameraError {
    #[error("No camera devices detected on system")]
    NoDevicesFound,
    #[error("Failed to query camera devices: {0}")]
    QueryFailed(String),
    #[error("Camera device {0} not found or disconnected")]
    DeviceNotFound(String),
    #[error("Camera device is busy or in use by another application: {0}")]
    DeviceBusy(String),
    #[error("Failed to open camera stream: {0}")]
    OpenFailed(String),
    #[error("Frame capture failed: {0}")]
    CaptureFailed(String),
    #[error("Backend initialization error: {0}")]
    BackendInit(String),
}

/// Information about an available camera device.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DeviceInfo {
    /// Zero-based device index
    pub index: u32,
    /// Human-readable device name (e.g. "Integrated Camera")
    pub name: String,
    /// Detailed device description or hardware ID
    pub description: String,
}

/// Configuration used to initialize or reconfigure the camera.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CameraConfig {
    /// Camera device index
    pub device_index: u32,
    /// Requested capture width (e.g. 640 or 1280)
    pub width: u32,
    /// Requested capture height (e.g. 480 or 720)
    pub height: u32,
    /// Requested frame rate (e.g. 30 or 60)
    pub fps: u32,
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            device_index: 0,
            width: 640,
            height: 480,
            fps: 30,
        }
    }
}

/// A captured RGB frame buffer with timestamp and sequence metadata.
#[derive(Clone)]
pub struct Frame {
    /// Flat RGB byte buffer (width * height * 3 bytes)
    pub data: Arc<Vec<u8>>,
    /// Image width in pixels
    pub width: u32,
    /// Image height in pixels
    pub height: u32,
    /// Capture timestamp
    pub timestamp: Instant,
    /// Monotonically increasing frame sequence number
    pub sequence: u64,
}

impl Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Frame")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("sequence", &self.sequence)
            .field("bytes_len", &self.data.len())
            .finish()
    }
}

/// Abstract camera capture backend interface.
/// Instances are owned and operated by a dedicated capture thread.
pub trait CameraBackend {
    /// Name of backend implementation (e.g. "Nokhwa (MediaFoundation)")
    fn name(&self) -> &str;

    /// Enumerate all currently connected video capture devices.
    fn query_devices(&self) -> Result<Vec<DeviceInfo>, CameraError>;

    /// Open and start streaming from the camera with specified config.
    fn open(&mut self, config: &CameraConfig) -> Result<(), CameraError>;

    /// Poll for the next available frame (non-blocking or short wait).
    fn poll_frame(&mut self) -> Result<Option<Frame>, CameraError>;

    /// Check if the camera is actively capturing and streaming.
    fn is_streaming(&self) -> bool;

    /// Stop streaming and release the camera hardware.
    fn stop(&mut self) -> Result<(), CameraError>;
}
