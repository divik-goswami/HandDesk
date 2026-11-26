//! Multi-threaded pipeline orchestrator (Camera -> Inference -> UI).

use actions::cursor::CursorController;
use actions::dispatcher::{ActionDispatcher, DispatchedEvent, GestureActionRule};
use camera::{CameraBackend, CameraConfig, DeviceInfo, Frame, NokhwaBackend};
use crossbeam_channel::{bounded, Receiver, Sender};
use filter::OneEuroParams;
use gestures::{CustomGestureTemplate, DetectedGesture, GestureRecognitionEngine};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Instant;
use tracker::{HandFrame, HandTracker};
use tracing::{error, info, warn};

/// Microsecond / millisecond latencies for each pipeline stage.
#[derive(Debug, Clone, Copy, Default)]
pub struct PipelineTimings {
    pub capture_latency_ms: f32,
    pub inference_latency_ms: f32,
    pub render_latency_ms: f32,
}

/// Dynamic cursor navigation configuration passed between UI and inference worker.
#[derive(Debug, Clone)]
pub struct CursorPipelineConfig {
    pub enabled: bool,
    pub speed: f32,
    pub acceleration: f32,
    pub box_scale: f32,
    pub clutch_mode: actions::cursor::ClutchMode,
    pub anchor: actions::cursor::CursorAnchor,
    pub mirror: bool,
    pub tracking_hand: actions::cursor::CursorTrackingHand,
    pub clutch_hand: actions::cursor::CursorTriggerHand,
    pub primary_click_hand: actions::cursor::CursorTriggerHand,
    pub secondary_click_hand: actions::cursor::CursorTriggerHand,
    pub middle_click_hand: actions::cursor::CursorTriggerHand,
    pub middle_click_gesture: String,
    pub bindings: crate::config::FunctionBindings,
}

/// Commands sent from UI to control camera hardware.
#[derive(Debug, Clone)]
pub enum CameraControl {
    Reconfigure(CameraConfig),
    RefreshDevices,
    Pause,
    Resume(CameraConfig),
    Stop,
}

/// Commands sent from UI to control hand tracker.
#[derive(Debug, Clone)]
pub enum TrackerControl {
    SetMaxHands(usize),
    SetSmoothing(OneEuroParams),
    SetMatchThreshold(f32),
    SetCursorConfig(CursorPipelineConfig),
    SetActionRules(Vec<GestureActionRule>),
    StartRecording { name: String, target_samples: usize },
    CancelRecording,
    SetCustomTemplates(Vec<CustomGestureTemplate>),
    SetGesturesPaused(bool),
    SetDeepSleep(bool),
    SetDoubleClapEnabled(bool),
}

/// Status report from camera thread to UI.
#[derive(Debug, Clone)]
pub enum CameraStatus {
    Starting,
    Streaming { width: u32, height: u32, fps: u32 },
    Error(String),
}

/// Complete payload delivered to the UI for each new frame.
pub struct FramePayload {
    pub frame: Frame,
    pub hand_frame: HandFrame,
    pub detected_gestures: Vec<Option<DetectedGesture>>,
    pub bimanual_state: gestures::BimanualMotionState,
    pub cursor_engaged: bool,
    pub tracking_hand_idx: Option<usize>,
    pub interaction_box: [f32; 4],
    pub recent_actions: Vec<DispatchedEvent>,
    pub is_recording: bool,
    pub recording_progress: Option<f32>,
    pub timings: PipelineTimings,
}

pub struct PipelineHandle {
    pub payload_rx: Receiver<FramePayload>,
    pub control_tx: Sender<CameraControl>,
    pub tracker_control_tx: Sender<TrackerControl>,
    pub templates_rx: Receiver<Vec<CustomGestureTemplate>>,
    pub status_rx: Receiver<CameraStatus>,
    pub devices_rx: Receiver<Vec<DeviceInfo>>,
    running: Arc<AtomicBool>,
    capture_thread: Option<JoinHandle<()>>,
    inference_thread: Option<JoinHandle<()>>,
}

impl PipelineHandle {
    pub fn new(
        initial_config: CameraConfig,
        smoothing_params: OneEuroParams,
        max_hands: usize,
        initial_templates: Vec<CustomGestureTemplate>,
        initial_match_threshold: f32,
        cursor_cfg: CursorPipelineConfig,
        action_rules: Vec<GestureActionRule>,
    ) -> Self {
        let running = Arc::new(AtomicBool::new(true));

        // Bounded(1) channels ensure zero stale frame queuing:
        // If consumer is busy, the oldest frame is dropped.
        let (raw_frame_tx, raw_frame_rx) = bounded::<Frame>(1);
        let (payload_tx, payload_rx) = bounded::<FramePayload>(1);
        let (control_tx, control_rx) = bounded::<CameraControl>(8);
        let (tracker_control_tx, tracker_control_rx) = bounded::<TrackerControl>(8);
        let (templates_tx, templates_rx) = bounded::<Vec<CustomGestureTemplate>>(4);
        let (status_tx, status_rx) = bounded::<CameraStatus>(4);
        let (devices_tx, devices_rx) = bounded::<Vec<DeviceInfo>>(4);

        // Spawn Camera Capture Thread
        let running_capture = running.clone();
        let frame_rx_drop = raw_frame_rx.clone();
        let capture_thread = thread::Builder::new()
            .name("camera-capture".into())
            .spawn(move || {
                run_capture_loop(
                    initial_config,
                    raw_frame_tx,
                    frame_rx_drop,
                    control_rx,
                    status_tx,
                    devices_tx,
                    running_capture,
                );
            })
            .expect("Failed to spawn camera capture thread");

        // Spawn Inference & Tracking Thread
        let running_inference = running.clone();
        let payload_rx_drop = payload_rx.clone();
        let inference_thread = thread::Builder::new()
            .name("hand-tracker".into())
            .spawn(move || {
                run_inference_loop(
                    raw_frame_rx,
                    payload_tx,
                    payload_rx_drop,
                    tracker_control_rx,
                    templates_tx,
                    smoothing_params,
                    max_hands,
                    initial_templates,
                    initial_match_threshold,
                    cursor_cfg,
                    action_rules,
                    running_inference,
                );
            })
            .expect("Failed to spawn inference thread");

        Self {
            payload_rx,
            control_tx,
            tracker_control_tx,
            templates_rx,
            status_rx,
            devices_rx,
            running,
            capture_thread: Some(capture_thread),
            inference_thread: Some(inference_thread),
        }
    }

    pub fn shutdown(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        let _ = self.control_tx.send(CameraControl::Stop);

        if let Some(handle) = self.capture_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.inference_thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for PipelineHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn open_camera_device(
    backend: &mut NokhwaBackend,
    status_tx: &Sender<CameraStatus>,
    cfg: &CameraConfig,
) -> bool {
    let _ = status_tx.send(CameraStatus::Starting);
    match backend.open(cfg) {
        Ok(_) => {
            let _ = status_tx.send(CameraStatus::Streaming {
                width: cfg.width,
                height: cfg.height,
                fps: cfg.fps,
            });
            true
        }
        Err(e) => {
            let _ = status_tx.send(CameraStatus::Error(e.to_string()));
            false
        }
    }
}

/// Camera capture thread loop.
fn run_capture_loop(
    mut config: CameraConfig,
    frame_tx: Sender<Frame>,
    frame_rx_drop: Receiver<Frame>,
    control_rx: Receiver<CameraControl>,
    status_tx: Sender<CameraStatus>,
    devices_tx: Sender<Vec<DeviceInfo>>,
    running: Arc<AtomicBool>,
) {
    info!("Starting camera capture worker thread");
    let mut backend = NokhwaBackend::new();

    // Initial device list query
    if let Ok(devices) = backend.query_devices() {
        let _ = devices_tx.send(devices);
    }

    let mut is_open = open_camera_device(&mut backend, &status_tx, &config);
    let mut is_paused = false;

    while running.load(Ordering::Relaxed) {
        // Handle pending control commands
        while let Ok(cmd) = control_rx.try_recv() {
            match cmd {
                CameraControl::Reconfigure(new_cfg) => {
                    config = new_cfg;
                    if !is_paused {
                        is_open = open_camera_device(&mut backend, &status_tx, &config);
                    }
                }
                CameraControl::RefreshDevices => {
                    if let Ok(devices) = backend.query_devices() {
                        let _ = devices_tx.send(devices);
                    }
                }
                CameraControl::Pause => {
                    is_paused = true;
                    let _ = backend.stop();
                    is_open = false;
                    info!("Camera hardware stopped for Deep Sleep (0% GPU mode)");
                }
                CameraControl::Resume(new_cfg) => {
                    config = new_cfg;
                    is_paused = false;
                    info!("Resuming camera hardware from Deep Sleep");
                    is_open = open_camera_device(&mut backend, &status_tx, &config);
                }
                CameraControl::Stop => {
                    let _ = backend.stop();
                    return;
                }
            }
        }

        if is_paused {
            thread::sleep(std::time::Duration::from_millis(100));
            continue;
        }

        if !is_open {
            thread::sleep(std::time::Duration::from_millis(500));
            // Attempt auto-reconnect if device was busy or temporarily missing
            is_open = open_camera_device(&mut backend, &status_tx, &config);
            continue;
        }

        // Poll next frame
        match backend.poll_frame() {
            Ok(Some(frame)) => {
                // Drop stale frame if channel is full to prevent latency accumulation
                if frame_tx.is_full() {
                    let _ = frame_rx_drop.try_recv();
                }
                let _ = frame_tx.try_send(frame);
            }
            Ok(None) => {
                // Yield briefly when no frame is ready
                thread::sleep(std::time::Duration::from_millis(1));
            }
            Err(e) => {
                warn!("Capture error encountered: {e}");
                let _ = status_tx.send(CameraStatus::Error(e.to_string()));
                is_open = false;
                thread::sleep(std::time::Duration::from_millis(300));
            }
        }
    }

    let _ = backend.stop();
    info!("Camera capture worker thread exiting cleanly");
}

fn find_model_path(filename: &str) -> PathBuf {
    let p = PathBuf::from("models").join(filename);
    if p.exists() {
        return p;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let p1 = parent.join("models").join(filename);
            if p1.exists() {
                return p1;
            }
            let p2 = parent.join("../../models").join(filename);
            if p2.exists() {
                return p2;
            }
            let p3 = parent.join("../../../models").join(filename);
            if p3.exists() {
                return p3;
            }
        }
    }
    p
}

/// Inference & tracking thread loop.
fn run_inference_loop(
    raw_frame_rx: Receiver<Frame>,
    payload_tx: Sender<FramePayload>,
    payload_rx_drop: Receiver<FramePayload>,
    control_rx: Receiver<TrackerControl>,
    templates_tx: Sender<Vec<CustomGestureTemplate>>,
    smoothing_params: OneEuroParams,
    mut max_hands: usize,
    initial_templates: Vec<CustomGestureTemplate>,
    initial_match_threshold: f32,
    cursor_cfg: CursorPipelineConfig,
    action_rules: Vec<GestureActionRule>,
    running: Arc<AtomicBool>,
) {
    info!("Starting hand tracking inference worker thread");

    let palm_path = find_model_path("palm_detection.onnx");
    let landmark_path = find_model_path("hand_landmark.onnx");

    let mut tracker = match HandTracker::new(&palm_path, &landmark_path, smoothing_params) {
        Ok(t) => {
            info!("HandTracker successfully initialized");
            Some(t)
        }
        Err(e) => {
            error!("Failed to initialize HandTracker: {e}");
            None
        }
    };

    let mut gesture_engine = GestureRecognitionEngine::new();
    gesture_engine.set_custom_templates(initial_templates);
    gesture_engine.set_match_threshold(initial_match_threshold);
    let mut last_template_count = gesture_engine.custom_templates().len();

    let mut action_dispatcher = ActionDispatcher::new(action_rules);

    let mut cursor_ctrl = CursorController::new(
        cursor_cfg.enabled,
        cursor_cfg.clutch_mode,
        cursor_cfg.box_scale,
        cursor_cfg.speed,
        cursor_cfg.acceleration,
        cursor_cfg.anchor,
        cursor_cfg.mirror,
        smoothing_params,
        cursor_cfg.tracking_hand,
        cursor_cfg.clutch_hand,
        cursor_cfg.primary_click_hand,
        cursor_cfg.secondary_click_hand,
        cursor_cfg.middle_click_hand,
        cursor_cfg.bindings.cursor_clutch,
        cursor_cfg.bindings.primary_click,
        cursor_cfg.bindings.secondary_click,
        cursor_cfg.middle_click_gesture,
    );

    let mut cursor_cfg_enabled = cursor_cfg.enabled;
    let mut is_gestures_paused = false;
    let mut is_deep_sleep = false;

    let start_instant = Instant::now();

    while running.load(Ordering::Relaxed) {
        // Handle pending tracker control commands
        while let Ok(cmd) = control_rx.try_recv() {
            match cmd {
                TrackerControl::SetMaxHands(n) => {
                    max_hands = n;
                }
                TrackerControl::SetSmoothing(params) => {
                    if let Some(t) = &mut tracker {
                        t.set_smoothing_params(params);
                    }
                    cursor_ctrl.mapper.set_smoothing(params);
                }
                TrackerControl::SetMatchThreshold(th) => {
                    gesture_engine.set_match_threshold(th);
                }
                TrackerControl::SetCursorConfig(cfg) => {
                    cursor_cfg_enabled = cfg.enabled;
                    cursor_ctrl.clutch.set_mode(cfg.clutch_mode);
                    cursor_ctrl.mapper.set_speed(cfg.speed);
                    cursor_ctrl.mapper.set_acceleration(cfg.acceleration);
                    cursor_ctrl.mapper.set_box_scale(cfg.box_scale);
                    cursor_ctrl.mapper.set_anchor(cfg.anchor);
                    cursor_ctrl.mapper.set_mirror(cfg.mirror);
                    cursor_ctrl.tracking_hand = cfg.tracking_hand;
                    cursor_ctrl.clutch_hand = cfg.clutch_hand;
                    cursor_ctrl.primary_click_hand = cfg.primary_click_hand;
                    cursor_ctrl.secondary_click_hand = cfg.secondary_click_hand;
                    cursor_ctrl.middle_click_hand = cfg.middle_click_hand;
                    cursor_ctrl.middle_click_gesture = cfg.middle_click_gesture;
                    cursor_ctrl.clutch_gesture = cfg.bindings.cursor_clutch;
                    cursor_ctrl.primary_click_gesture = cfg.bindings.primary_click;
                    cursor_ctrl.secondary_click_gesture = cfg.bindings.secondary_click;
                    cursor_ctrl.enabled = cursor_cfg_enabled && !is_gestures_paused && !is_deep_sleep;
                }
                TrackerControl::StartRecording { name, target_samples } => {
                    gesture_engine.start_recording(name, target_samples);
                }
                TrackerControl::CancelRecording => {
                    gesture_engine.cancel_recording();
                }
                TrackerControl::SetCustomTemplates(tmpl) => {
                    gesture_engine.set_custom_templates(tmpl);
                    last_template_count = gesture_engine.custom_templates().len();
                    let _ = templates_tx.send(gesture_engine.custom_templates().to_vec());
                }
                TrackerControl::SetActionRules(rules) => {
                    action_dispatcher.set_rules(rules);
                }
                TrackerControl::SetGesturesPaused(paused) => {
                    is_gestures_paused = paused;
                    action_dispatcher.set_gesture_control_enabled(!paused);
                    cursor_ctrl.enabled = cursor_cfg_enabled && !is_gestures_paused && !is_deep_sleep;
                }
                TrackerControl::SetDeepSleep(sleep) => {
                    is_deep_sleep = sleep;
                    if sleep {
                        is_gestures_paused = true;
                        action_dispatcher.set_gesture_control_enabled(false);
                        cursor_ctrl.enabled = false;
                    } else {
                        is_gestures_paused = false;
                        action_dispatcher.set_gesture_control_enabled(true);
                        cursor_ctrl.enabled = cursor_cfg_enabled;
                    }
                }
                TrackerControl::SetDoubleClapEnabled(enabled) => {
                    action_dispatcher.set_enable_double_clap(enabled);
                }
            }
        }

        if is_deep_sleep {
            while let Ok(_) = raw_frame_rx.try_recv() {}
            thread::sleep(std::time::Duration::from_millis(100));
            continue;
        }

        let frame = match raw_frame_rx.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok(f) => f,
            Err(_) => continue,
        };

        let start_time = Instant::now();
        let capture_latency_ms = frame.timestamp.elapsed().as_secs_f32() * 1000.0;
        let timestamp_sec = start_instant.elapsed().as_secs_f32();

        let hand_frame = if let Some(t) = &mut tracker {
            match t.process_frame(
                &frame.data,
                frame.width,
                frame.height,
                timestamp_sec,
                max_hands,
                frame.sequence,
            ) {
                Ok(hf) => hf,
                Err(e) => {
                    warn!("Inference processing error: {e}");
                    HandFrame {
                        hands: Vec::new(),
                        sequence: frame.sequence,
                    }
                }
            }
        } else {
            HandFrame {
                hands: Vec::new(),
                sequence: frame.sequence,
            }
        };

        // Run Gesture Recognition Engine across all detected hands
        let mut detected_gestures = Vec::with_capacity(hand_frame.hands.len());
        for hand in &hand_frame.hands {
            let (_features, detected) = gesture_engine.process_hand_with_time(hand, timestamp_sec);
            detected_gestures.push(detected);
        }

        // If no hands detected, reset gesture debouncers
        if hand_frame.hands.is_empty() {
            gesture_engine.reset_all();
        }

        // Process bimanual (two-hand) motion, pinch zoom, and combo gestures
        let bimanual_state = gesture_engine.update_bimanual(&hand_frame.hands, &detected_gestures, timestamp_sec);

        // Run Cursor Controller
        let tracking_hand_idx = cursor_ctrl.update_frame(&hand_frame, &detected_gestures, timestamp_sec);
        let cursor_engaged = cursor_ctrl.clutch.is_engaged();
        let interaction_box = cursor_ctrl.mapper.interaction_box_rect();

        // Run Action Dispatcher for desktop gesture bindings (including bimanual combos and pinch zoom)
        let recent_actions = action_dispatcher.update(
            &hand_frame,
            &detected_gestures,
            Some(&bimanual_state),
            timestamp_sec,
        );

        // Synchronize cursor_ctrl.enabled with action_dispatcher's live state
        // (handles double-clap small switch toggles originating from inference)
        let dispatcher_active = action_dispatcher.is_gesture_control_enabled();
        if is_gestures_paused == dispatcher_active {
            is_gestures_paused = !dispatcher_active;
            cursor_ctrl.enabled = cursor_cfg_enabled && !is_gestures_paused && !is_deep_sleep;
        }

        // If a new custom gesture finished recording, notify UI
        if gesture_engine.custom_templates().len() != last_template_count {
            last_template_count = gesture_engine.custom_templates().len();
            let _ = templates_tx.send(gesture_engine.custom_templates().to_vec());
        }

        let is_recording = gesture_engine.is_recording();
        let recording_progress = gesture_engine.recording_progress();
        let inference_latency_ms = start_time.elapsed().as_secs_f32() * 1000.0;

        let payload = FramePayload {
            frame,
            hand_frame,
            detected_gestures,
            bimanual_state,
            cursor_engaged,
            tracking_hand_idx,
            interaction_box,
            recent_actions,
            is_recording,
            recording_progress,
            timings: PipelineTimings {
                capture_latency_ms,
                inference_latency_ms,
                render_latency_ms: 0.0, // measured on UI thread
            },
        };

        // If UI thread is busy rendering, drop previous unconsumed payload
        if payload_tx.is_full() {
            let _ = payload_rx_drop.try_recv();
        }
        let _ = payload_tx.try_send(payload);
    }

    info!("Hand tracking inference worker thread exiting cleanly");
}
