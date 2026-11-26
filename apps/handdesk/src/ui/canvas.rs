//! Canvas rendering for camera video feed and skeleton overlay.

use egui::{Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui};
use gestures::DetectedGesture;
use tracker::{HandFrame, FINGERTIP_INDICES, SKELETON_CONNECTIONS};
use crate::config::AppConfig;

/// In-place horizontal mirroring of a packed RGB24 image buffer.
pub fn mirror_rgb24_in_place(buf: &mut [u8], width: usize) {
    let row_stride = width * 3;
    for row in buf.chunks_exact_mut(row_stride) {
        for col in 0..(width / 2) {
            let left_idx = col * 3;
            let right_idx = (width - 1 - col) * 3;
            row.swap(left_idx, right_idx);
            row.swap(left_idx + 1, right_idx + 1);
            row.swap(left_idx + 2, right_idx + 2);
        }
    }
}

pub struct CanvasRenderer {
    texture: Option<TextureHandle>,
    mirrored_buffer: Vec<u8>,
    pub astral_system: super::astral::AstralAnimationSystem,
}

impl CanvasRenderer {
    pub fn new() -> Self {
        Self {
            texture: None,
            mirrored_buffer: Vec::new(),
            astral_system: super::astral::AstralAnimationSystem::new(),
        }
    }

    /// Upload a new camera frame into the GPU texture, mirroring if enabled.
    pub fn update_frame(
        &mut self,
        ctx: &egui::Context,
        rgb_data: &[u8],
        width: u32,
        height: u32,
        mirror: bool,
    ) {
        let (w, h) = (width as usize, height as usize);
        let expected_len = w * h * 3;
        if rgb_data.len() < expected_len {
            return;
        }

        let slice_to_upload: &[u8] = if mirror {
            if self.mirrored_buffer.len() != expected_len {
                self.mirrored_buffer.resize(expected_len, 0);
            }
            self.mirrored_buffer.copy_from_slice(&rgb_data[..expected_len]);
            mirror_rgb24_in_place(&mut self.mirrored_buffer, w);
            &self.mirrored_buffer
        } else {
            &rgb_data[..expected_len]
        };

        let color_image = ColorImage::from_rgb([w, h], slice_to_upload);

        if let Some(tex) = &mut self.texture {
            tex.set(color_image, TextureOptions::LINEAR);
        } else {
            self.texture = Some(ctx.load_texture("camera_feed", color_image, TextureOptions::LINEAR));
        }
    }

    /// Draw the video feed and skeleton overlays within the allocated UI region.
    pub fn render(
        &mut self,
        ui: &mut Ui,
        hand_frame: &HandFrame,
        detected_gestures: &[Option<DetectedGesture>],
        bimanual_state: &gestures::BimanualMotionState,
        cursor_engaged: bool,
        tracking_hand_idx: Option<usize>,
        interaction_box: [f32; 4],
        recent_action_toasts: &[(actions::DispatchedEvent, std::time::Instant)],
        is_recording: bool,
        recording_progress: Option<f32>,
        config: &AppConfig,
        video_aspect: f32,
    ) -> Rect {
        let available_size = ui.available_size();
        let target_size = if video_aspect > 0.0 {
            let mut size = available_size;
            if size.x / size.y > video_aspect {
                size.x = size.y * video_aspect;
            } else {
                size.y = size.x / video_aspect;
            }
            size
        } else {
            available_size
        };

        // Center the video canvas within available UI space
        let (rect, _response) = ui.allocate_exact_size(target_size, egui::Sense::hover());
        let painter = ui.painter_at(rect);

        // 1. Draw Background (Video feed or dark canvas)
        if config.show_camera_feed {
            if let Some(tex) = &self.texture {
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.rect_filled(rect, 4.0, Color32::from_rgb(20, 20, 25));
            }
        } else {
            painter.rect_filled(rect, 4.0, Color32::from_rgb(15, 18, 24));
        }

        // 2. Draw Active Interaction Box overlay if cursor control is enabled
        if config.enable_cursor_control {
            let norm_box_x = if config.mirror {
                1.0 - (interaction_box[0] + interaction_box[2])
            } else {
                interaction_box[0]
            };
            let box_rect = Rect::from_min_size(
                Pos2::new(
                    rect.min.x + norm_box_x * rect.width(),
                    rect.min.y + interaction_box[1] * rect.height(),
                ),
                egui::vec2(
                    interaction_box[2] * rect.width(),
                    interaction_box[3] * rect.height(),
                ),
            );

            let (stroke_color, badge_text, badge_color) = if cursor_engaged {
                (
                    Color32::from_rgb(80, 255, 120),
                    "● CURSOR ENGAGED",
                    Color32::from_rgb(80, 255, 120),
                )
            } else {
                (
                    Color32::from_rgba_premultiplied(120, 160, 220, 80),
                    "◌ Active Interaction Box",
                    Color32::from_gray(160),
                )
            };

            painter.rect_stroke(
                box_rect,
                8.0,
                Stroke::new(if cursor_engaged { 2.0f32 } else { 1.0f32 }, stroke_color),
                StrokeKind::Inside,
            );

            // Badge in top corner of interaction box
            let badge_pos = Pos2::new(box_rect.min.x + 8.0, box_rect.min.y + 8.0);
            let galley = painter.layout_no_wrap(
                badge_text.into(),
                FontId::proportional(11.0),
                badge_color,
            );
            let badge_bg = Rect::from_min_size(
                badge_pos,
                egui::vec2(galley.size().x + 8.0, galley.size().y + 4.0),
            );
            painter.rect_filled(badge_bg, 4.0, Color32::from_rgba_premultiplied(10, 14, 22, 200));
            painter.galley(
                Pos2::new(badge_pos.x + 4.0, badge_pos.y + 2.0),
                galley,
                badge_color,
            );
        }

        // 3. Draw Hand Skeletons & Gesture Badges
        for (idx, hand) in hand_frame.hands.iter().enumerate() {
            let hand_color = match hand.handedness {
                tracker::Handedness::Left => Color32::from_rgb(
                    config.left_hand_color[0],
                    config.left_hand_color[1],
                    config.left_hand_color[2],
                ),
                tracker::Handedness::Right => Color32::from_rgb(
                    config.right_hand_color[0],
                    config.right_hand_color[1],
                    config.right_hand_color[2],
                ),
            };

            let gesture_opt = detected_gestures.get(idx).and_then(|g| g.as_ref());
            let is_primary_cursor_hand = cursor_engaged && tracking_hand_idx == Some(idx);
            self.draw_skeleton(&painter, rect, hand, hand_color, gesture_opt, is_primary_cursor_hand, config);
        }

        // 3.5. Draw Bimanual Pinch-to-Zoom Laser & HUD Overlay
        if bimanual_state.is_bimanual_pinch {
            if let (Some(l_pos), Some(r_pos)) = (bimanual_state.left_pinch_pos, bimanual_state.right_pinch_pos) {
                let to_screen = |pt: &tracker::Point3| -> Pos2 {
                    let norm_x = if config.mirror { 1.0 - pt.x } else { pt.x };
                    Pos2::new(
                        rect.min.x + norm_x * rect.width(),
                        rect.min.y + pt.y * rect.height(),
                    )
                };

                let l_pt = to_screen(&l_pos);
                let r_pt = to_screen(&r_pos);
                let mid_pt = Pos2::new((l_pt.x + r_pt.x) * 0.5, (l_pt.y + r_pt.y) * 0.5);

                // Laser connection line between pinch contacts
                let laser_color = if bimanual_state.zoom_ticks > 0 {
                    Color32::from_rgb(80, 255, 140) // Green (Zooming in)
                } else if bimanual_state.zoom_ticks < 0 {
                    Color32::from_rgb(255, 180, 60) // Amber (Zooming out)
                } else {
                    Color32::from_rgb(80, 220, 255) // Cyan (Holding)
                };

                painter.line_segment([l_pt, r_pt], Stroke::new(3.0_f32, laser_color));

                // Glowing rings at pinch contact points
                painter.circle_stroke(l_pt, 14.0, Stroke::new(2.5_f32, laser_color));
                painter.circle_filled(l_pt, 4.0, Color32::WHITE);
                painter.circle_stroke(r_pt, 14.0, Stroke::new(2.5_f32, laser_color));
                painter.circle_filled(r_pt, 4.0, Color32::WHITE);

                // Dynamic HUD Zoom Status Badge at midpoint
                let (badge_text, text_color) = if bimanual_state.zoom_ticks > 0 {
                    ("🔍 ZOOM IN (PULLING APART)", Color32::from_rgb(100, 255, 160))
                } else if bimanual_state.zoom_ticks < 0 {
                    ("🔍 ZOOM OUT (PUSHING TOGETHER)", Color32::from_rgb(255, 200, 100))
                } else {
                    ("🔍 TWO-HAND PINCH ZOOM", Color32::from_rgb(220, 240, 255))
                };

                let font_id = FontId::proportional(13.0);
                let galley = painter.layout_no_wrap(badge_text.into(), font_id, text_color);
                let badge_bg = Rect::from_center_size(
                    Pos2::new(mid_pt.x, mid_pt.y - 20.0),
                    egui::vec2(galley.size().x + 20.0, galley.size().y + 10.0),
                );

                painter.rect_filled(badge_bg, 6.0, Color32::from_rgba_premultiplied(12, 18, 28, 225));
                painter.rect_stroke(badge_bg, 6.0, Stroke::new(1.5_f32, laser_color), StrokeKind::Inside);
                painter.galley(
                    Pos2::new(badge_bg.center().x - galley.size().x * 0.5, badge_bg.center().y - galley.size().y * 0.5),
                    galley,
                    text_color,
                );
            }
        } else if let Some(combo) = &bimanual_state.detected_bimanual_gesture {
            // Draw dual-hand combo banner
            let combo_label = format!("🤲 DUAL-HAND COMBO: {}", combo);
            let font_id = FontId::proportional(12.0);
            let galley = painter.layout_no_wrap(combo_label, font_id, Color32::from_rgb(180, 240, 255));
            let badge_pos = Pos2::new(rect.center().x, rect.min.y + 68.0);
            let badge_bg = Rect::from_center_size(
                badge_pos,
                egui::vec2(galley.size().x + 24.0, galley.size().y + 8.0),
            );

            painter.rect_filled(badge_bg, 6.0, Color32::from_rgba_premultiplied(15, 24, 38, 220));
            painter.rect_stroke(badge_bg, 6.0, Stroke::new(1.0_f32, Color32::from_rgb(60, 140, 220)), StrokeKind::Inside);
            painter.galley(
                Pos2::new(badge_pos.x - galley.size().x * 0.5, badge_pos.y - galley.size().y * 0.5),
                galley,
                Color32::from_rgb(220, 240, 255),
            );
        }

        // 3.6 Draw Astral Finger Animation & Reel FX if enabled
        if config.enable_astral_animation {
            self.astral_system.update_and_render(
                &painter,
                rect,
                hand_frame,
                config,
                detected_gestures,
            );
        }

        // 3. Draw Recording Studio Banner if active
        if is_recording {
            let banner_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + 20.0, rect.min.y + 16.0),
                egui::vec2(rect.width() - 40.0, 48.0),
            );
            painter.rect_filled(banner_rect, 8.0, Color32::from_rgba_premultiplied(30, 10, 10, 220));
            painter.rect_stroke(banner_rect, 8.0, Stroke::new(1.5f32, Color32::from_rgb(255, 60, 60)), StrokeKind::Inside);

            let text_pos = Pos2::new(banner_rect.min.x + 16.0, banner_rect.center().y - 4.0);
            painter.text(
                text_pos,
                Align2::LEFT_CENTER,
                "● RECORDING GESTURE — Hold hand pose steady in frame...",
                FontId::proportional(14.0),
                Color32::from_rgb(255, 200, 200),
            );

            // Progress bar
            let progress = recording_progress.unwrap_or(0.0);
            let bar_bg = Rect::from_min_size(
                Pos2::new(banner_rect.min.x + 16.0, banner_rect.max.y - 10.0),
                egui::vec2(banner_rect.width() - 32.0, 4.0),
            );
            painter.rect_filled(bar_bg, 2.0, Color32::from_gray(60));
            let bar_fill = Rect::from_min_size(
                bar_bg.min,
                egui::vec2(bar_bg.width() * progress, 4.0),
            );
            painter.rect_filled(bar_fill, 2.0, Color32::from_rgb(255, 80, 80));
        }

        // 4. Draw Action Dispatch Notification Toast if recently triggered
        if let Some((latest, time)) = recent_action_toasts.last() {
            let elapsed = time.elapsed().as_secs_f32();
            if elapsed < 2.0 {
                let alpha = ((2.0 - elapsed) / 0.5).clamp(0.0, 1.0);
                let toast_text = format!("⚡ Triggered: {}  ({})", latest.action.display_name(), latest.gesture_name);
                let font_id = FontId::proportional(14.0);
                let galley = painter.layout_no_wrap(toast_text, font_id, Color32::WHITE);
                let toast_pos = Pos2::new(rect.center().x, rect.min.y + 24.0);
                let toast_bg = Rect::from_center_size(
                    toast_pos,
                    egui::vec2(galley.size().x + 28.0, galley.size().y + 14.0),
                );

                painter.rect_filled(
                    toast_bg,
                    8.0,
                    Color32::from_rgba_premultiplied(16, 24, 38, (230.0 * alpha) as u8),
                );
                painter.rect_stroke(
                    toast_bg,
                    8.0,
                    Stroke::new(1.5f32, Color32::from_rgba_premultiplied(80, 240, 180, (255.0 * alpha) as u8)),
                    StrokeKind::Inside,
                );
                painter.galley(
                    Pos2::new(toast_pos.x - galley.size().x * 0.5, toast_pos.y - galley.size().y * 0.5),
                    galley,
                    Color32::from_rgba_premultiplied(240, 255, 250, (255.0 * alpha) as u8),
                );
            }
        }

        rect
    }

    fn draw_skeleton(
        &self,
        painter: &Painter,
        canvas_rect: Rect,
        hand: &tracker::Hand,
        color: Color32,
        gesture: Option<&DetectedGesture>,
        is_primary_cursor_hand: bool,
        config: &AppConfig,
    ) {
        // Transform normalized [0.0..1.0] landmark coordinates to screen pixel positions
        let to_screen = |pt: &tracker::Point3| -> Pos2 {
            let norm_x = if config.mirror { 1.0 - pt.x } else { pt.x };
            Pos2::new(
                canvas_rect.min.x + norm_x * canvas_rect.width(),
                canvas_rect.min.y + pt.y * canvas_rect.height(),
            )
        };

        let screen_pts: Vec<Pos2> = hand.landmarks.iter().map(to_screen).collect();

        // 1. Draw Bones (lines connecting joints)
        let bone_stroke = Stroke::new(config.bone_thickness, color.linear_multiply(0.85));
        for &(a, b) in SKELETON_CONNECTIONS {
            if a < screen_pts.len() && b < screen_pts.len() {
                painter.line_segment([screen_pts[a], screen_pts[b]], bone_stroke);
            }
        }

        // 2. Draw Joints (dots)
        for (idx, &pos) in screen_pts.iter().enumerate() {
            let is_fingertip = FINGERTIP_INDICES.contains(&idx);
            let radius = if is_fingertip {
                config.fingertip_radius
            } else {
                config.joint_radius
            };

            let joint_color = if is_fingertip {
                Color32::WHITE
            } else {
                color
            };

            painter.circle_filled(pos, radius, joint_color);
            painter.circle_stroke(pos, radius, Stroke::new(1.0f32, Color32::BLACK));
        }

        // 3. Highlight Cursor Anchor with targeting reticle if cursor is actively engaged
        if is_primary_cursor_hand {
            let anchor_idx = match config.cursor_anchor {
                actions::cursor::CursorAnchor::IndexTip => 8,
                actions::cursor::CursorAnchor::PalmCenter => 0, // or 9
            };
            if anchor_idx < screen_pts.len() {
                let anchor_pt = screen_pts[anchor_idx];
                // Outer pulsing reticle
                painter.circle_stroke(
                    anchor_pt,
                    14.0,
                    Stroke::new(2.0f32, Color32::from_rgb(80, 255, 120)),
                );
                // Crosshairs
                painter.line_segment(
                    [Pos2::new(anchor_pt.x - 18.0, anchor_pt.y), Pos2::new(anchor_pt.x - 10.0, anchor_pt.y)],
                    Stroke::new(2.0f32, Color32::from_rgb(80, 255, 120)),
                );
                painter.line_segment(
                    [Pos2::new(anchor_pt.x + 10.0, anchor_pt.y), Pos2::new(anchor_pt.x + 18.0, anchor_pt.y)],
                    Stroke::new(2.0f32, Color32::from_rgb(80, 255, 120)),
                );
                painter.line_segment(
                    [Pos2::new(anchor_pt.x, anchor_pt.y - 18.0), Pos2::new(anchor_pt.x, anchor_pt.y - 10.0)],
                    Stroke::new(2.0f32, Color32::from_rgb(80, 255, 120)),
                );
                painter.line_segment(
                    [Pos2::new(anchor_pt.x, anchor_pt.y + 10.0), Pos2::new(anchor_pt.x, anchor_pt.y + 18.0)],
                    Stroke::new(2.0f32, Color32::from_rgb(80, 255, 120)),
                );
            }
        }

        // 4. Draw Gesture Recognition Badge above Wrist or Hand Center
        if let Some(g) = gesture {
            let wrist_pos = screen_pts[0];
            let badge_pos = Pos2::new(wrist_pos.x, wrist_pos.y + 24.0);
            let text = format!("{}  {:.0}%", g.id.display_name(), g.confidence * 100.0);
            let galley = painter.layout_no_wrap(text, FontId::proportional(13.0), Color32::WHITE);

            let bg_rect = Rect::from_center_size(
                badge_pos,
                egui::vec2(galley.size().x + 16.0, galley.size().y + 8.0),
            );
            painter.rect_filled(bg_rect, 6.0, Color32::from_rgba_premultiplied(10, 15, 25, 220));
            painter.rect_stroke(bg_rect, 6.0, Stroke::new(1.0f32, color), StrokeKind::Inside);
            painter.galley(
                Pos2::new(badge_pos.x - galley.size().x * 0.5, badge_pos.y - galley.size().y * 0.5),
                galley,
                Color32::WHITE,
            );
        }
    }
}

impl Default for CanvasRenderer {
    fn default() -> Self {
        Self::new()
    }
}
