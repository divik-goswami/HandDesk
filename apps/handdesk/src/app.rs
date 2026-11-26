//! Main application state and eframe update loop.

use camera::{CameraConfig, DeviceInfo};
use egui::{Color32, CornerRadius, Frame, Margin, Stroke};
use gestures::{CustomGestureTemplate, DetectedGesture};
use std::time::Instant;
use tracker::HandFrame;
use tracing::info;

use crate::config::{
    load_config, load_custom_templates, save_config, save_custom_templates, AppConfig,
};
use crate::pipeline::{CameraControl, CameraStatus, PipelineHandle, PipelineTimings, TrackerControl};
use crate::ui::{CanvasRenderer, GestureStudioUi, HudOverlay, SettingsPanel, WebsiteLibraryUi};

pub struct HandDeskApp {
    config: AppConfig,
    pipeline: PipelineHandle,
    canvas_renderer: CanvasRenderer,
    hud: HudOverlay,
    settings: SettingsPanel,
    studio: GestureStudioUi,
    website_library: WebsiteLibraryUi,
    tray: Option<crate::tray::TrayHandle>,
    is_paused: bool,
    is_deep_sleep: bool,
    last_auto_profile_check: Instant,

    available_devices: Vec<DeviceInfo>,
    camera_status: CameraStatus,
    current_hand_frame: HandFrame,
    custom_templates: Vec<CustomGestureTemplate>,
    detected_gestures: Vec<Option<DetectedGesture>>,
    bimanual_state: gestures::BimanualMotionState,
    cursor_engaged: bool,
    tracking_hand_idx: Option<usize>,
    interaction_box: [f32; 4],
    recent_action_toasts: Vec<(actions::DispatchedEvent, Instant)>,
    is_recording: bool,
    recording_progress: Option<f32>,
    timings: PipelineTimings,
    video_aspect: f32,
}

impl HandDeskApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        info!("Initializing HandDesk Desktop Application");
        let config = load_config();
        let custom_templates = load_custom_templates();

        let initial_camera_config = CameraConfig {
            device_index: config.camera_index,
            width: config.width,
            height: config.height,
            fps: config.fps,
        };

        let cursor_cfg = config.to_cursor_pipeline_config();

        let pipeline = PipelineHandle::new(
            initial_camera_config,
            config.smoothing,
            config.max_hands,
            custom_templates.clone(),
            config.gesture_match_threshold,
            cursor_cfg,
            config.action_rules.clone(),
        );

        let _ = pipeline
            .tracker_control_tx
            .send(TrackerControl::SetDoubleClapEnabled(config.enable_double_clap_toggle));

        let tray = Some(crate::tray::TrayHandle::new());

        Self {
            config,
            pipeline,
            canvas_renderer: CanvasRenderer::new(),
            hud: HudOverlay::new(),
            settings: SettingsPanel::new(),
            studio: GestureStudioUi::new(),
            website_library: WebsiteLibraryUi::new(),
            tray,
            is_paused: false,
            is_deep_sleep: false,
            last_auto_profile_check: Instant::now(),
            available_devices: Vec::new(),
            camera_status: CameraStatus::Starting,
            current_hand_frame: HandFrame::default(),
            custom_templates,
            detected_gestures: Vec::new(),
            bimanual_state: gestures::BimanualMotionState::default(),
            cursor_engaged: false,
            tracking_hand_idx: None,
            interaction_box: [0.175, 0.175, 0.65, 0.65],
            recent_action_toasts: Vec::new(),
            is_recording: false,
            recording_progress: None,
            timings: PipelineTimings::default(),
            video_aspect: 4.0 / 3.0,
        }
    }

    pub fn toggle_pause(&mut self) {
        self.set_paused(!self.is_paused);
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.is_paused = paused;
        let _ = self.pipeline.tracker_control_tx.send(TrackerControl::SetGesturesPaused(paused));
        if let Some(tray) = &self.tray {
            tray.update_status(self.is_paused, self.is_deep_sleep);
        }
    }

    pub fn toggle_deep_sleep(&mut self) {
        self.set_deep_sleep(!self.is_deep_sleep);
    }

    pub fn set_deep_sleep(&mut self, sleep: bool) {
        self.is_deep_sleep = sleep;
        if sleep {
            self.is_paused = true;
            // Stop camera hardware to free GPU/CPU completely
            let _ = self.pipeline.control_tx.send(CameraControl::Pause);
            let _ = self.pipeline.tracker_control_tx.send(TrackerControl::SetDeepSleep(true));
            if let Some(tray) = &self.tray {
                tray.update_status(true, true);
                tray.show_notification(
                    "HandDesk Deep Sleep (0% GPU)",
                    "Camera powered down and neural models suspended for gaming.",
                );
            }
        } else {
            self.is_paused = false;
            // Re-open camera hardware
            let cam_cfg = CameraConfig {
                device_index: self.config.camera_index,
                width: self.config.width,
                height: self.config.height,
                fps: self.config.fps,
            };
            let _ = self.pipeline.control_tx.send(CameraControl::Resume(cam_cfg));
            let _ = self.pipeline.tracker_control_tx.send(TrackerControl::SetDeepSleep(false));
            if let Some(tray) = &self.tray {
                tray.update_status(false, false);
            }
        }
    }
}

impl eframe::App for HandDeskApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let render_start = Instant::now();

        // 0. Intercept close request for Close-to-Tray
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.config.close_to_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                if let Some(tray) = &self.tray {
                    tray.show_notification(
                        "HandDesk Minimized to System Tray",
                        "Gestures continue running in background. Right-click tray icon to manage or exit.",
                    );
                }
            }
        }

        // Drain any pending tray events
        let mut tray_events = Vec::new();
        if let Some(tray) = &self.tray {
            while let Ok(ev) = tray.event_rx.try_recv() {
                tray_events.push(ev);
            }
        }
        for ev in tray_events {
            match ev {
                crate::tray::TrayEvent::ShowWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                crate::tray::TrayEvent::TogglePause => {
                    self.toggle_pause();
                }
                crate::tray::TrayEvent::ToggleDeepSleep => {
                    self.toggle_deep_sleep();
                }
                crate::tray::TrayEvent::ExitApp => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // 1. Drain any pending messages from background threads
        while let Ok(devices) = self.pipeline.devices_rx.try_recv() {
            self.available_devices = devices;
        }

        while let Ok(status) = self.pipeline.status_rx.try_recv() {
            self.camera_status = status;
        }

        while let Ok(templates) = self.pipeline.templates_rx.try_recv() {
            save_custom_templates(&templates);
            self.custom_templates = templates;
        }

        if let Ok(payload) = self.pipeline.payload_rx.try_recv() {
            let width = payload.frame.width;
            let height = payload.frame.height;
            if height > 0 {
                self.video_aspect = width as f32 / height as f32;
            }

            self.canvas_renderer.update_frame(
                ctx,
                &payload.frame.data,
                width,
                height,
                self.config.mirror,
            );

            self.current_hand_frame = payload.hand_frame;
            self.detected_gestures = payload.detected_gestures;
            self.bimanual_state = payload.bimanual_state;
            self.cursor_engaged = payload.cursor_engaged;
            self.tracking_hand_idx = payload.tracking_hand_idx;
            self.interaction_box = payload.interaction_box;
            let now = Instant::now();
            for act in payload.recent_actions {
                if act.action == actions::ActionType::DeepSleep {
                    if !self.is_deep_sleep {
                        self.set_deep_sleep(true);
                    }
                } else if act.action == actions::ActionType::ToggleGestureControl {
                    self.is_paused = !self.is_paused;
                    if let Some(tray) = &self.tray {
                        tray.update_status(self.is_paused, self.is_deep_sleep);
                    }
                }
                self.recent_action_toasts.push((act, now));
            }
            self.recent_action_toasts.retain(|(_, t)| now.duration_since(*t).as_secs_f32() < 2.5);
            self.is_recording = payload.is_recording;
            self.recording_progress = payload.recording_progress;
            self.timings = payload.timings;
        }

        // 2. Top Header Bar
        egui::TopBottomPanel::top("top_panel")
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(18, 20, 26))
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        egui::RichText::new("🖐 HandDesk")
                            .color(Color32::from_rgb(240, 240, 255))
                            .strong(),
                    );
                    ui.label(
                        egui::RichText::new("v0.5.0 (Gesture Studio & Control)")
                            .color(Color32::from_gray(140))
                            .small(),
                    );

                    ui.add_space(8.0);

                    // Prominent Studio Button in Header
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("➕ Add Gesture / Studio")
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(Color32::from_rgb(30, 110, 220))
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Open 6-step Gesture Mapping & Configuration Studio wizard")
                        .clicked()
                    {
                        self.studio.open_create(&self.config.active_profile);
                    }

                    // Website Shortcuts Quick Button
                    if ui
                        .add(
                            egui::Button::new("🔗 Websites")
                                .fill(Color32::from_rgb(45, 55, 75))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Manage custom website shortcuts and URLs")
                        .clicked()
                    {
                        self.website_library.is_open = true;
                    }

                    // ✨ Astral Animation Checkbox (Instagram Reels effect)
                    ui.add_space(4.0);
                    let mut astral_active = self.config.enable_astral_animation;
                    let astral_text = egui::RichText::new("✨ Astral FX")
                        .color(if astral_active { Color32::from_rgb(140, 240, 255) } else { Color32::from_gray(180) })
                        .strong();
                    if ui.checkbox(&mut astral_active, astral_text)
                        .on_hover_text("Toggle Instagram Reel-style astral animation: glowing stardust particle trails, sacred palm mandalas, and fingertip energy")
                        .changed()
                    {
                        self.config.enable_astral_animation = astral_active;
                        save_config(&self.config);
                    }
                    ui.add_space(4.0);

                    // Small Switch: Gestures Active / Paused
                    let pause_btn_text = if self.is_paused {
                        egui::RichText::new("⏸ Paused (Clap 2x)")
                            .color(Color32::from_rgb(255, 205, 80))
                            .strong()
                    } else {
                        egui::RichText::new("▶ Gestures Active")
                            .color(Color32::from_rgb(90, 240, 140))
                            .strong()
                    };
                    if ui
                        .add(
                            egui::Button::new(pause_btn_text)
                                .fill(if self.is_paused { Color32::from_rgb(60, 45, 20) } else { Color32::from_rgb(20, 50, 35) })
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Small Switch: Double-clap in front of camera or click to toggle gesture control")
                        .clicked()
                    {
                        self.toggle_pause();
                    }

                    // Absolute Switch: Deep Sleep (0% GPU / Game Mode)
                    let sleep_btn_text = if self.is_deep_sleep {
                        egui::RichText::new("💤 Deep Sleep: ON (0% GPU)")
                            .color(Color32::from_rgb(255, 110, 110))
                            .strong()
                    } else {
                        egui::RichText::new("💤 Deep Sleep")
                            .color(Color32::from_gray(190))
                    };
                    if ui
                        .add(
                            egui::Button::new(sleep_btn_text)
                                .fill(if self.is_deep_sleep { Color32::from_rgb(70, 20, 20) } else { Color32::from_rgb(38, 42, 54) })
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Absolute Switch: Power down camera hardware & neural networks completely (0% GPU) for gaming")
                        .clicked()
                    {
                        self.toggle_deep_sleep();
                    }

                    ui.add_space(4.0);

                    // Profile Selector Pill
                    ui.label(egui::RichText::new("Profile:").small().color(Color32::from_gray(160)));
                    let active_prof_text = self
                        .config
                        .profiles
                        .iter()
                        .find(|p| p.id == self.config.active_profile)
                        .map(|p| format!("{} {}", p.icon, p.name))
                        .unwrap_or_else(|| self.config.active_profile.clone());

                    egui::ComboBox::from_id_salt("header_profile_select")
                        .selected_text(active_prof_text)
                        .show_ui(ui, |ui| {
                            for prof in &self.config.profiles {
                                let text = format!("{} {}", prof.icon, prof.name);
                                if ui.selectable_label(self.config.active_profile == prof.id, text).clicked() {
                                    self.config.active_profile = prof.id.clone();
                                    save_config(&self.config);
                                    let _ = self.pipeline.tracker_control_tx.send(
                                        TrackerControl::SetActionRules(self.config.action_rules.clone()),
                                    );
                                }
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let toggle_text = if self.settings.is_open {
                            "Hide Controls ✕"
                        } else {
                            "⚙ Controls & Gestures"
                        };
                        if ui.button(toggle_text).clicked() {
                            self.settings.is_open = !self.settings.is_open;
                        }

                        // Status pill
                        match &self.camera_status {
                            CameraStatus::Streaming { width, height, fps } => {
                                ui.label(
                                    egui::RichText::new(format!("● Live {}x{} @ {}fps", width, height, fps))
                                        .color(Color32::from_rgb(80, 240, 120))
                                        .small(),
                                );
                            }
                            CameraStatus::Starting => {
                                ui.label(
                                    egui::RichText::new("◌ Connecting...")
                                        .color(Color32::from_rgb(250, 200, 60))
                                        .small(),
                                );
                            }
                            CameraStatus::Error(err) => {
                                ui.label(
                                    egui::RichText::new(format!("⚠ Camera: {}", err))
                                        .color(Color32::from_rgb(250, 80, 80))
                                        .small(),
                                );
                            }
                        }
                    });
                });
            });

        // 3. Settings Side Panel (Collapsible)
        if self.settings.is_open {
            egui::SidePanel::right("settings_panel")
                .frame(
                    Frame::NONE
                        .fill(Color32::from_rgb(24, 26, 34))
                        .stroke(Stroke::new(1.0f32, Color32::from_rgb(38, 42, 54)))
                        .inner_margin(Margin::same(14)),
                )
                .min_width(280.0)
                .default_width(320.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let changed = self.settings.render(
                            ui,
                            &mut self.config,
                            &self.available_devices,
                            &mut self.custom_templates,
                            &self.detected_gestures,
                            &self.current_hand_frame,
                            self.cursor_engaged,
                            self.is_recording,
                            self.recording_progress,
                            &self.pipeline.control_tx,
                            &self.pipeline.tracker_control_tx,
                            &mut self.studio,
                            &mut self.website_library,
                        );
                        if changed {
                            save_config(&self.config);
                        }
                    });
                });
        }

        // 4. Central Canvas Area
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(12, 14, 18))
                    .inner_margin(Margin::same(8)),
            )
            .show(ctx, |ui| {
                if self.is_deep_sleep {
                    ui.centered_and_justified(|ui| {
                        Frame::NONE
                            .fill(Color32::from_rgb(18, 22, 32))
                            .stroke(Stroke::new(1.5f32, Color32::from_rgb(60, 130, 240)))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::same(32))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.heading(
                                        egui::RichText::new("💤 Deep Sleep / Game Mode (0% GPU)")
                                            .color(Color32::from_rgb(130, 190, 255))
                                            .size(24.0)
                                            .strong(),
                                    );
                                    ui.add_space(10.0);
                                    ui.label(
                                        egui::RichText::new("Webcam hardware is released and ONNX vision inference is suspended.")
                                            .color(Color32::from_gray(210)),
                                    );
                                    ui.label(
                                        egui::RichText::new("100% of GPU & CPU processing power is reserved for games and heavy workloads.")
                                            .color(Color32::from_rgb(100, 240, 160)),
                                    );
                                    ui.add_space(20.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("⚡ Wake Up HandDesk")
                                                    .color(Color32::WHITE)
                                                    .size(16.0)
                                                    .strong(),
                                            )
                                            .fill(Color32::from_rgb(30, 120, 230))
                                            .corner_radius(CornerRadius::same(8))
                                            .min_size(egui::vec2(190.0, 44.0)),
                                        )
                                        .clicked()
                                    {
                                        self.set_deep_sleep(false);
                                    }
                                    ui.add_space(10.0);
                                    ui.label(
                                        egui::RichText::new("Tip: You can also wake up by right-clicking the system tray icon.")
                                            .color(Color32::from_gray(140))
                                            .small(),
                                    );
                                });
                            });
                    });
                } else if let CameraStatus::Error(msg) = &self.camera_status {
                    ui.centered_and_justified(|ui| {
                        Frame::NONE
                            .fill(Color32::from_rgb(36, 22, 22))
                            .stroke(Stroke::new(1.0f32, Color32::from_rgb(160, 40, 40)))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(24))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.heading(
                                        egui::RichText::new("📷 Camera Unavailable")
                                            .color(Color32::from_rgb(255, 100, 100)),
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        egui::RichText::new(msg)
                                            .color(Color32::from_gray(200)),
                                    );
                                    ui.add_space(14.0);
                                    ui.label("Ensure your webcam is plugged in and not in use by another app.");
                                    ui.add_space(8.0);
                                    if ui.button("⟳ Retry Camera Connection").clicked() {
                                        let _ = self.pipeline.control_tx.send(CameraControl::Reconfigure(CameraConfig {
                                            device_index: self.config.camera_index,
                                            width: self.config.width,
                                            height: self.config.height,
                                            fps: self.config.fps,
                                        }));
                                    }
                                });
                            });
                    });
                } else {
                    let canvas_rect = self.canvas_renderer.render(
                        ui,
                        &self.current_hand_frame,
                        &self.detected_gestures,
                        &self.bimanual_state,
                        self.cursor_engaged,
                        self.tracking_hand_idx,
                        self.interaction_box,
                        &self.recent_action_toasts,
                        self.is_recording,
                        self.recording_progress,
                        &self.config,
                        self.video_aspect,
                    );

                    // Render HUD on top of canvas
                    self.hud.render(
                        ui,
                        canvas_rect,
                        &self.timings,
                        &self.current_hand_frame,
                        &self.detected_gestures,
                        self.cursor_engaged,
                    );

                    // If gestures are paused (Small Switch), render banner over canvas
                    if self.is_paused {
                        let banner_pos = egui::pos2(canvas_rect.center().x - 170.0, canvas_rect.min.y + 16.0);
                        egui::Area::new(egui::Id::new("paused_floating_banner"))
                            .fixed_pos(banner_pos)
                            .show(ctx, |ui| {
                                Frame::NONE
                                    .fill(Color32::from_rgba_premultiplied(28, 22, 10, 235))
                                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(255, 190, 60)))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(14, 8))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("⏸ Gestures Paused")
                                                    .color(Color32::from_rgb(255, 210, 90))
                                                    .strong(),
                                            );
                                            ui.label(
                                                egui::RichText::new("• Double-clap 👏 to resume")
                                                    .color(Color32::from_gray(210)),
                                            );
                                            if ui.small_button("▶ Resume").clicked() {
                                                self.set_paused(false);
                                            }
                                        });
                                    });
                            });
                    }
                }
            });

        // 5. Auto-profile switching check
        #[cfg(windows)]
        if self.config.auto_profile_switching && self.last_auto_profile_check.elapsed().as_millis() > 800 {
            self.last_auto_profile_check = Instant::now();
            if let Some(title) = actions::get_foreground_window_title() {
                let lower_title = title.to_lowercase();
                for prof in &self.config.profiles {
                    if prof.id != self.config.active_profile {
                        for trigger in &prof.auto_app_triggers {
                            if lower_title.contains(&trigger.to_lowercase()) {
                                self.config.active_profile = prof.id.clone();
                                save_config(&self.config);
                                let _ = self.pipeline.tracker_control_tx.send(
                                    TrackerControl::SetActionRules(self.config.action_rules.clone()),
                                );
                                break;
                            }
                        }
                    }
                }
            }
        }

        // 6. Render Gesture Studio & Website Library Modal Windows
        let studio_changed = self.studio.render(
            ctx,
            &mut self.config,
            &mut self.custom_templates,
            &self.detected_gestures,
            &self.pipeline.tracker_control_tx,
            self.is_recording,
            self.recording_progress,
        );
        let web_changed = self.website_library.render_modal(ctx, &mut self.config);

        if studio_changed || web_changed {
            save_config(&self.config);
            if studio_changed {
                let _ = self.pipeline.tracker_control_tx.send(
                    TrackerControl::SetActionRules(self.config.action_rules.clone()),
                );
            }
        }

        // Calculate UI render latency
        self.timings.render_latency_ms = render_start.elapsed().as_secs_f32() * 1000.0;

        // Repaint continuously for high frame-rate video presentation
        ctx.request_repaint();
    }
}
