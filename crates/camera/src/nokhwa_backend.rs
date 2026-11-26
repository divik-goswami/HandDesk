//! Nokhwa camera backend implementation using Windows Media Foundation.

use crate::{CameraBackend, CameraConfig, CameraError, DeviceInfo, Frame};
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{
    ApiBackend, CameraIndex, RequestedFormat, RequestedFormatType,
};
use nokhwa::Camera;
use std::sync::Arc;
use std::time::Instant;
use tracing::{debug, error, info, warn};

pub struct NokhwaBackend {
    camera: Option<Camera>,
    is_streaming: bool,
    sequence: u64,
    current_config: Option<CameraConfig>,
}

impl NokhwaBackend {
    pub fn new() -> Self {
        Self {
            camera: None,
            is_streaming: false,
            sequence: 0,
            current_config: None,
        }
    }
}

impl Default for NokhwaBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraBackend for NokhwaBackend {
    fn name(&self) -> &str {
        "Nokhwa (MediaFoundation)"
    }

    fn query_devices(&self) -> Result<Vec<DeviceInfo>, CameraError> {
        debug!("Querying video capture devices via Media Foundation");
        // Try MediaFoundation first, fallback to Auto
        let query_res = nokhwa::query(ApiBackend::MediaFoundation)
            .or_else(|_| nokhwa::query(ApiBackend::Auto));

        let camera_list = query_res.map_err(|e| {
            error!("Failed to query camera devices: {e}");
            CameraError::QueryFailed(e.to_string())
        })?;

        let devices = camera_list
            .into_iter()
            .enumerate()
            .map(|(i, info)| DeviceInfo {
                index: i as u32,
                name: if info.human_name().is_empty() {
                    format!("Camera {}", i)
                } else {
                    info.human_name()
                },
                description: info.description().to_string(),
            })
            .collect();

        Ok(devices)
    }

    fn open(&mut self, config: &CameraConfig) -> Result<(), CameraError> {
        self.stop()?;

        info!(
            "Opening camera index {} with desired resolution {}x{} @ {} FPS",
            config.device_index, config.width, config.height, config.fps
        );

        let camera_idx = CameraIndex::Index(config.device_index);

        // Try format negotiation strategies in priority order:
        // Strategy 1: RequestedFormatType::None (lets driver select valid native default)
        // Strategy 2: AbsoluteHighestFrameRate
        // Strategy 3: AbsoluteHighestResolution
        let candidate_requests = [
            RequestedFormat::new::<RgbFormat>(RequestedFormatType::None),
            RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate),
            RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestResolution),
        ];

        let mut camera: Option<Camera> = None;
        let mut last_err = String::new();

        for req in candidate_requests {
            match Camera::new(camera_idx.clone(), req) {
                Ok(c) => {
                    camera = Some(c);
                    break;
                }
                Err(e) => {
                    last_err = e.to_string();
                    debug!("Format request strategy failed: {e}, trying next");
                }
            }
        }

        let mut camera = camera.ok_or_else(|| {
            if last_err.contains("busy") || last_err.contains("in use") {
                CameraError::DeviceBusy(last_err)
            } else if last_err.contains("not found") || last_err.contains("disconnected") {
                CameraError::DeviceNotFound(last_err)
            } else {
                CameraError::OpenFailed(format!("Failed to initialize camera format: {last_err}"))
            }
        })?;

        // Inspect compatible formats to find best match for user's desired width & height
        if let Ok(supported) = camera.compatible_camera_formats() {
            info!("Camera reported {} compatible hardware format(s)", supported.len());
            for f in &supported {
                debug!(
                    "  format: {}x{} @ {} fps ({:?})",
                    f.resolution().width(),
                    f.resolution().height(),
                    f.frame_rate(),
                    f.format()
                );
            }

            // Pick closest format (closest resolution area and fps)
            let target_pixels = (config.width * config.height) as i64;
            let target_fps = config.fps as i32;

            if let Some(best) = supported.into_iter().min_by_key(|f| {
                let w = f.resolution().width();
                let h = f.resolution().height();
                let pixels = (w * h) as i64;
                let pixel_diff = (pixels - target_pixels).abs();
                let fps_diff = ((f.frame_rate() as i32) - target_fps).abs() as i64;
                pixel_diff * 10 + fps_diff
            }) {
                info!(
                    "Negotiated best camera hardware format: {}x{} @ {} fps ({:?})",
                    best.resolution().width(),
                    best.resolution().height(),
                    best.frame_rate(),
                    best.format()
                );
                let exact_req = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Exact(best));
                let _ = camera.set_camera_requset(exact_req);
            }
        }

        camera.open_stream().map_err(|e| {
            error!("Failed to open camera stream: {e}");
            CameraError::OpenFailed(e.to_string())
        })?;

        info!("Camera stream successfully opened: {}", camera.info().human_name());
        self.camera = Some(camera);
        self.is_streaming = true;
        self.sequence = 0;
        self.current_config = Some(config.clone());

        Ok(())
    }

    fn poll_frame(&mut self) -> Result<Option<Frame>, CameraError> {
        let camera = match &mut self.camera {
            Some(c) if self.is_streaming => c,
            _ => return Ok(None),
        };

        match camera.frame() {
            Ok(buffer) => {
                let decoded = buffer.decode_image::<RgbFormat>().map_err(|e| {
                    warn!("Failed to decode camera frame: {e}");
                    CameraError::CaptureFailed(e.to_string())
                })?;

                let width = decoded.width();
                let height = decoded.height();
                let raw_bytes = decoded.into_raw();

                self.sequence += 1;
                Ok(Some(Frame {
                    data: Arc::new(raw_bytes),
                    width,
                    height,
                    timestamp: Instant::now(),
                    sequence: self.sequence,
                }))
            }
            Err(e) => {
                let err_str = e.to_string();
                warn!("Camera poll_frame error: {err_str}");
                if err_str.contains("disconnected") || err_str.contains("Device lost") {
                    self.is_streaming = false;
                    Err(CameraError::DeviceNotFound(err_str))
                } else {
                    Err(CameraError::CaptureFailed(err_str))
                }
            }
        }
    }

    fn is_streaming(&self) -> bool {
        self.is_streaming && self.camera.is_some()
    }

    fn stop(&mut self) -> Result<(), CameraError> {
        if let Some(mut camera) = self.camera.take() {
            if self.is_streaming {
                let _ = camera.stop_stream();
            }
        }
        self.is_streaming = false;
        self.current_config = None;
        Ok(())
    }
}

impl Drop for NokhwaBackend {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
