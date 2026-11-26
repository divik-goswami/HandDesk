//! Heads-Up Display (HUD) overlay for real-time telemetry and performance profiling.

use crate::pipeline::PipelineTimings;
use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, Stroke, Ui};
use gestures::DetectedGesture;
use std::collections::VecDeque;
use std::time::Instant;
use tracker::HandFrame;

pub struct HudOverlay {
    frame_times: VecDeque<Instant>,
    smoothed_fps: f32,
    last_update: Instant,
}

impl HudOverlay {
    pub fn new() -> Self {
        Self {
            frame_times: VecDeque::with_capacity(60),
            smoothed_fps: 0.0,
            last_update: Instant::now(),
        }
    }

    /// Record a rendered frame and update the rolling FPS metric.
    pub fn record_frame(&mut self) {
        let now = Instant::now();
        self.frame_times.push_back(now);

        // Keep timestamps within the last 1.0 second
        while let Some(&front) = self.frame_times.front() {
            if now.duration_since(front).as_secs_f32() > 1.0 {
                self.frame_times.pop_front();
            } else {
                break;
            }
        }

        // Smooth FPS calculation
        if now.duration_since(self.last_update).as_secs_f32() > 0.1 {
            let count = self.frame_times.len();
            if count > 1 {
                if let Some(&first) = self.frame_times.front() {
                    let elapsed = now.duration_since(first).as_secs_f32();
                    if elapsed > 0.0 {
                        let instant_fps = (count - 1) as f32 / elapsed;
                        self.smoothed_fps = self.smoothed_fps * 0.8 + instant_fps * 0.2;
                    }
                }
            }
            self.last_update = now;
        }
    }

    #[allow(dead_code)]
    pub fn fps(&self) -> f32 {
        self.smoothed_fps
    }

    /// Render HUD overlay in the top-left corner of the canvas.
    pub fn render(
        &mut self,
        ui: &mut Ui,
        canvas_rect: Rect,
        timings: &PipelineTimings,
        hand_frame: &HandFrame,
        detected_gestures: &[Option<DetectedGesture>],
        cursor_engaged: bool,
    ) {
        self.record_frame();

        let hud_pos = Pos2::new(canvas_rect.min.x + 14.0, canvas_rect.min.y + 14.0);

        egui::Area::new(egui::Id::new("hud_overlay_area"))
            .fixed_pos(hud_pos)
            .interactable(false)
            .show(ui.ctx(), |ui| {
                Frame::NONE
                    .fill(Color32::from_black_alpha(190))
                    .stroke(Stroke::new(1.0f32, Color32::from_white_alpha(40)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_max_width(240.0);

                        // FPS Counter & Cursor indicator
                        ui.horizontal(|ui| {
                            let fps_color = if self.smoothed_fps >= 28.0 {
                                Color32::from_rgb(80, 240, 120) // Green
                            } else if self.smoothed_fps >= 18.0 {
                                Color32::from_rgb(250, 200, 60) // Yellow
                            } else {
                                Color32::from_rgb(250, 70, 70) // Red
                            };

                            ui.label(
                                egui::RichText::new(format!("{:4.1} FPS", self.smoothed_fps))
                                    .color(fps_color)
                                    .strong()
                                    .monospace(),
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if cursor_engaged {
                                    ui.label(
                                        egui::RichText::new("● CURSOR ACTIVE")
                                            .color(Color32::from_rgb(80, 255, 120))
                                            .small()
                                            .strong(),
                                    );
                                } else {
                                    ui.label(
                                        egui::RichText::new("◌ Standby")
                                            .color(Color32::from_gray(140))
                                            .small(),
                                    );
                                }
                            });
                        });

                        ui.separator();

                        // Stage Latencies
                        ui.label(
                            egui::RichText::new("Latency Breakdown:")
                                .color(Color32::from_gray(180))
                                .small(),
                        );
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Cap: {:3.1}ms | Inf: {:3.1}ms | Ren: {:3.1}ms",
                                    timings.capture_latency_ms,
                                    timings.inference_latency_ms,
                                    timings.render_latency_ms
                                ))
                                .color(Color32::from_gray(210))
                                .small()
                                .monospace(),
                            );
                        });

                        let total_ms = timings.capture_latency_ms
                            + timings.inference_latency_ms
                            + timings.render_latency_ms;
                        ui.label(
                            egui::RichText::new(format!("Total: {:4.1}ms", total_ms))
                                .color(Color32::from_gray(160))
                                .small()
                                .monospace(),
                        );

                        ui.separator();

                        // Hand Tracking Status
                        let hand_count = hand_frame.hands.len();
                        ui.label(
                            egui::RichText::new(format!("Hands Tracked: {}", hand_count))
                                .color(Color32::WHITE)
                                .small(),
                        );

                        if hand_count == 0 {
                            ui.label(
                                egui::RichText::new("Searching for hands...")
                                    .color(Color32::from_gray(150))
                                    .italics()
                                    .small(),
                            );
                        } else {
                            for (idx, hand) in hand_frame.hands.iter().enumerate() {
                                let hand_color = match hand.handedness {
                                    tracker::Handedness::Left => Color32::from_rgb(0, 220, 255),
                                    tracker::Handedness::Right => Color32::from_rgb(255, 120, 0),
                                };

                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "• {} Hand (conf: {:.0}%)",
                                            hand.handedness.label(),
                                            hand.score * 100.0
                                        ))
                                        .color(hand_color)
                                        .small(),
                                    );
                                });

                                if let Some(Some(g)) = detected_gestures.get(idx) {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "  └ Gesture: {} ({:.0}%)",
                                            g.id.display_name(),
                                            g.confidence * 100.0
                                        ))
                                        .color(Color32::from_rgb(120, 255, 160))
                                        .strong()
                                        .small(),
                                    );
                                }
                            }
                        }
                    });
            });
    }
}

impl Default for HudOverlay {
    fn default() -> Self {
        Self::new()
    }
}
