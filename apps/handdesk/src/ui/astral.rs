//! Astral animation engine for Instagram Reel-style finger energy, ribbon trails, and mystic mandalas.

use egui::{Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::time::Instant;
use tracker::{HandFrame, FINGERTIP_INDICES};
use gestures::DetectedGesture;
use crate::config::{AppConfig, AstralTheme};

#[derive(Debug, Clone, Copy, PartialEq)]
enum AstralSparkType {
    Dust,
    StarCross,
    RunicSpark,
}

#[derive(Debug, Clone)]
struct AstralParticle {
    pos: Pos2,
    vel: egui::Vec2,
    life: f32, // 1.0 down to 0.0
    max_life: f32,
    size: f32,
    color: Color32,
    spark_type: AstralSparkType,
    rotation: f32,
    rot_speed: f32,
}

#[derive(Debug, Clone)]
struct AstralShockwave {
    center: Pos2,
    radius: f32,
    max_radius: f32,
    life: f32,
    color: Color32,
}

#[derive(Debug, Clone)]
struct FingertipTrail {
    history: VecDeque<(Pos2, Instant)>,
    last_pos: Option<Pos2>,
    velocity: egui::Vec2,
}

impl FingertipTrail {
    fn new() -> Self {
        Self {
            history: VecDeque::with_capacity(30),
            last_pos: None,
            velocity: egui::Vec2::ZERO,
        }
    }
}

/// Fast uniform pseudo-random generator in [0.0, 1.0).
fn rng_next_f32(rng: &mut u64) -> f32 {
    *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let val = ((*rng >> 32) as u32) as f32;
    val / (u32::MAX as f32)
}

fn rng_next_range(rng: &mut u64, min: f32, max: f32) -> f32 {
    min + rng_next_f32(rng) * (max - min)
}

pub struct AstralAnimationSystem {
    particles: Vec<AstralParticle>,
    shockwaves: Vec<AstralShockwave>,
    trails: Vec<FingertipTrail>,
    rotation_angle: f32,
    pulse_time: f32,
    last_update: Instant,
    rng_state: u64,
}

impl AstralAnimationSystem {
    pub fn new() -> Self {
        let mut trails = Vec::with_capacity(10);
        for _ in 0..10 {
            trails.push(FingertipTrail::new());
        }

        Self {
            particles: Vec::with_capacity(320),
            shockwaves: Vec::with_capacity(16),
            trails,
            rotation_angle: 0.0,
            pulse_time: 0.0,
            last_update: Instant::now(),
            rng_state: 0x9E3779B97F4A7C15,
        }
    }

    /// Retrieve colors for the selected Astral Theme
    pub fn theme_colors(theme: AstralTheme) -> (Color32, Color32, Color32, Color32) {
        match theme {
            AstralTheme::CosmicNebula => (
                Color32::from_rgb(0, 245, 255),    // Celestial Cyan
                Color32::from_rgb(180, 50, 255),   // Cosmic Violet
                Color32::from_rgb(255, 60, 180),   // Astral Magenta
                Color32::from_rgb(255, 255, 255),  // Star White
            ),
            AstralTheme::EldritchMagic => (
                Color32::from_rgb(255, 195, 30),   // Sorcerer Gold
                Color32::from_rgb(255, 120, 20),   // Runic Amber
                Color32::from_rgb(255, 70, 10),    // Fiery Spark
                Color32::from_rgb(255, 255, 220),  // Solar Core
            ),
            AstralTheme::CyberNeon => (
                Color32::from_rgb(255, 20, 147),   // Hot Pink
                Color32::from_rgb(0, 225, 255),    // Cyber Cyan
                Color32::from_rgb(190, 40, 255),   // Neon Violet
                Color32::from_rgb(255, 255, 255),  // Pure White
            ),
            AstralTheme::CelestialAurora => (
                Color32::from_rgb(30, 255, 160),   // Emerald Aurora
                Color32::from_rgb(50, 220, 240),   // Northern Teal
                Color32::from_rgb(140, 255, 210),  // Ethereal Mint
                Color32::from_rgb(245, 255, 250),  // Polar Starlight
            ),
        }
    }

    /// Update physics simulation and render all astral layers onto the canvas.
    pub fn update_and_render(
        &mut self,
        painter: &Painter,
        canvas_rect: Rect,
        hand_frame: &HandFrame,
        config: &AppConfig,
        detected_gestures: &[Option<DetectedGesture>],
    ) {
        let now = Instant::now();
        let dt = (now - self.last_update).as_secs_f32().clamp(0.001, 0.05);
        self.last_update = now;

        self.rotation_angle = (self.rotation_angle + dt * 1.6) % (2.0 * PI);
        self.pulse_time = (self.pulse_time + dt * 3.5) % (2.0 * PI);

        let (c_primary, c_secondary, c_accent, c_white) = Self::theme_colors(config.astral_theme);
        let density = config.astral_particle_density.clamp(0.2, 3.0);
        let rot_angle = self.rotation_angle;
        let pulse_time = self.pulse_time;

        let to_screen = |pt: &tracker::Point3| -> Pos2 {
            let norm_x = if config.mirror { 1.0 - pt.x } else { pt.x };
            Pos2::new(
                canvas_rect.min.x + norm_x * canvas_rect.width(),
                canvas_rect.min.y + pt.y * canvas_rect.height(),
            )
        };

        // 1. Process Hand Skeletons & Emit Particles from Fingertips
        for (hand_idx, hand) in hand_frame.hands.iter().enumerate().take(2) {
            let gesture = detected_gestures.get(hand_idx).and_then(|g| g.as_ref());
            let is_open_palm = gesture.map(|g| g.id.display_name() == "Open Palm").unwrap_or(false);
            let is_pinch = gesture.map(|g| g.id.display_name() == "Pinch" || g.id.display_name() == "OkSign").unwrap_or(false);
            let is_point = gesture.map(|g| g.id.display_name() == "Point").unwrap_or(false);

            let screen_pts: Vec<Pos2> = hand.landmarks.iter().map(to_screen).collect();
            if screen_pts.len() < 21 {
                continue;
            }

            let wrist_pt = screen_pts[0];
            let middle_mcp_pt = screen_pts[9];
            let palm_center = Pos2::new(
                (wrist_pt.x + middle_mcp_pt.x) * 0.5,
                (wrist_pt.y + middle_mcp_pt.y) * 0.5,
            );
            let hand_span = (wrist_pt - middle_mcp_pt).length().max(30.0);

            // 1.1 Render Sacred Geometry Palm Mandala (Dr. Strange / Astral Shield)
            if config.astral_mandalas {
                Self::draw_palm_mandala(
                    painter,
                    palm_center,
                    hand_span,
                    is_open_palm,
                    rot_angle,
                    pulse_time,
                    c_primary,
                    c_secondary,
                    c_accent,
                    c_white,
                );
            }

            // Trigger Shockwave when Open Palm is active
            if is_open_palm && rng_next_f32(&mut self.rng_state) < 0.12 * density {
                self.shockwaves.push(AstralShockwave {
                    center: palm_center,
                    radius: hand_span * 0.5,
                    max_radius: hand_span * 2.8,
                    life: 1.0,
                    color: c_primary,
                });
            }

            // 1.2 Inter-Fingertip Constellation Energy Webbing
            if config.astral_constellations {
                Self::draw_constellation_web(
                    painter,
                    &screen_pts,
                    palm_center,
                    pulse_time,
                    c_primary,
                    c_secondary,
                    c_white,
                );
            }

            // 1.3 Fingertip Light Trails & Emitters
            for (f_i, &landmark_idx) in FINGERTIP_INDICES.iter().enumerate() {
                let trail_idx = hand_idx * 5 + f_i;
                if trail_idx >= self.trails.len() || landmark_idx >= screen_pts.len() {
                    continue;
                }

                let tip_pos = screen_pts[landmark_idx];

                // Update trail tracking
                let (trail_vel, speed) = {
                    let trail = &mut self.trails[trail_idx];
                    if let Some(prev) = trail.last_pos {
                        trail.velocity = (tip_pos - prev) / dt;
                    }
                    trail.last_pos = Some(tip_pos);
                    trail.history.push_back((tip_pos, now));

                    // Prune old history points (0.35s maximum trail lifetime)
                    while let Some(&(_, t)) = trail.history.front() {
                        if now.duration_since(t).as_secs_f32() > 0.35 {
                            trail.history.pop_front();
                        } else {
                            break;
                        }
                    }

                    (trail.velocity, trail.velocity.length())
                };

                let spawn_boost = ((speed / 140.0) * density).clamp(1.0, 5.0) as usize;

                // Spawn stardust particles from fingertips
                if self.particles.len() < 300 {
                    for _ in 0..spawn_boost {
                        let angle = rng_next_f32(&mut self.rng_state) * 2.0 * PI;
                        let spread = rng_next_range(&mut self.rng_state, 10.0, 60.0);
                        let vel_bias = -trail_vel * 0.22;
                        let p_vel = egui::vec2(angle.cos() * spread + vel_bias.x, angle.sin() * spread + vel_bias.y);

                        let p_color = if rng_next_f32(&mut self.rng_state) > 0.5 {
                            c_primary
                        } else if rng_next_f32(&mut self.rng_state) > 0.5 {
                            c_secondary
                        } else {
                            c_accent
                        };

                        let spark_type = if rng_next_f32(&mut self.rng_state) < 0.25 {
                            AstralSparkType::StarCross
                        } else if rng_next_f32(&mut self.rng_state) < 0.45 {
                            AstralSparkType::RunicSpark
                        } else {
                            AstralSparkType::Dust
                        };

                        let max_life = rng_next_range(&mut self.rng_state, 0.35, 0.95);
                        let size = rng_next_range(&mut self.rng_state, 2.0, 5.5);
                        let rotation = rng_next_f32(&mut self.rng_state) * 2.0 * PI;
                        let rot_speed = rng_next_range(&mut self.rng_state, -6.0, 6.0);

                        self.particles.push(AstralParticle {
                            pos: tip_pos,
                            vel: p_vel,
                            life: 1.0,
                            max_life,
                            size,
                            color: p_color,
                            spark_type,
                            rotation,
                            rot_speed,
                        });
                    }
                }

                // Render glowing ribbon trail
                Self::draw_ribbon_trail(painter, &self.trails[trail_idx].history, now, c_primary, c_secondary, c_white, density);

                // Render Fingertip Star Flare
                Self::draw_fingertip_flare(painter, tip_pos, c_primary, c_white, f_i, pulse_time);
            }

            // 1.4 Special Gesture Visuals
            if is_pinch {
                // Intense astral singularity orb between thumb (4) and index (8)
                let p_thumb = screen_pts[4];
                let p_index = screen_pts[8];
                let pinch_mid = Pos2::new((p_thumb.x + p_index.x) * 0.5, (p_thumb.y + p_index.y) * 0.5);
                Self::draw_singularity_orb(painter, pinch_mid, rot_angle, pulse_time, c_primary, c_accent, c_white);
            }

            if is_point {
                // Directed astral beam from index finger tip (8) aligned with bone (7 -> 8)
                let p_pip = screen_pts[7];
                let p_tip = screen_pts[8];
                let dir = (p_tip - p_pip).normalized();
                let beam_end = Pos2::new(p_tip.x + dir.x * 120.0, p_tip.y + dir.y * 120.0);
                painter.line_segment([p_tip, beam_end], Stroke::new(4.0_f32, Color32::from_rgba_premultiplied(c_primary.r(), c_primary.g(), c_primary.b(), 90)));
                painter.line_segment([p_tip, beam_end], Stroke::new(1.8_f32, Color32::from_rgba_premultiplied(c_white.r(), c_white.g(), c_white.b(), 220)));
            }
        }

        // 2. Update and Draw Expanding Astral Shockwaves
        self.update_and_draw_shockwaves(painter, dt);

        // 3. Update and Draw Stardust Particles
        self.update_and_draw_particles(painter, dt, c_white);

        // 4. Render Decorative Astral Watermark Badge in top corner
        Self::draw_astral_banner(painter, canvas_rect, config.astral_theme);
    }

    /// Draw glowing tapered ribbon trailing behind fingertips (light-painting aesthetic).
    fn draw_ribbon_trail(
        painter: &Painter,
        history: &VecDeque<(Pos2, Instant)>,
        now: Instant,
        primary: Color32,
        secondary: Color32,
        white: Color32,
        density: f32,
    ) {
        if history.len() < 2 {
            return;
        }

        let total_pts = history.len();
        for i in 0..(total_pts - 1) {
            let (p1, t1) = history[i];
            let (p2, _t2) = history[i + 1];

            let age = now.duration_since(t1).as_secs_f32();
            let progress = (1.0 - (age / 0.35)).clamp(0.0, 1.0); // 1.0 at fingertip, 0.0 at oldest

            let alpha = (progress * 220.0) as u8;
            let width = (progress * 3.8 * density).max(1.0);

            // Outer ethereal glow
            let outer_alpha = (alpha as f32 * 0.28) as u8;
            painter.line_segment(
                [p1, p2],
                Stroke::new(width * 2.8, Color32::from_rgba_premultiplied(primary.r(), primary.g(), primary.b(), outer_alpha)),
            );

            // Inner vibrant light ribbon
            let inner_alpha = (alpha as f32 * 0.85) as u8;
            painter.line_segment(
                [p1, p2],
                Stroke::new(width * 1.3, Color32::from_rgba_premultiplied(secondary.r(), secondary.g(), secondary.b(), inner_alpha)),
            );

            // White-hot core filament
            painter.line_segment(
                [p1, p2],
                Stroke::new(width * 0.45, Color32::from_rgba_premultiplied(white.r(), white.g(), white.b(), alpha)),
            );
        }
    }

    /// Draw sparkling 4-pointed star flare at fingertip.
    fn draw_fingertip_flare(
        painter: &Painter,
        pos: Pos2,
        primary: Color32,
        white: Color32,
        f_idx: usize,
        pulse_time: f32,
    ) {
        let pulse = 1.0 + (pulse_time + f_idx as f32 * 1.2).sin() * 0.25;
        let flare_len = 11.0 * pulse;

        // Outer glow circle
        painter.circle_filled(pos, 8.0 * pulse, Color32::from_rgba_premultiplied(primary.r(), primary.g(), primary.b(), 65));
        painter.circle_filled(pos, 4.0 * pulse, Color32::from_rgba_premultiplied(primary.r(), primary.g(), primary.b(), 180));
        painter.circle_filled(pos, 2.0, white);

        // 4-point cross flare spikes
        let stroke = Stroke::new(1.2_f32, Color32::from_rgba_premultiplied(white.r(), white.g(), white.b(), 200));
        painter.line_segment([Pos2::new(pos.x - flare_len, pos.y), Pos2::new(pos.x + flare_len, pos.y)], stroke);
        painter.line_segment([Pos2::new(pos.x, pos.y - flare_len), Pos2::new(pos.x, pos.y + flare_len)], stroke);
    }

    /// Sacred geometry mandala rotating over the palm (Dr. Strange mystic shield / Astral reel effect).
    fn draw_palm_mandala(
        painter: &Painter,
        center: Pos2,
        hand_span: f32,
        is_open_palm: bool,
        rot: f32,
        pulse_time: f32,
        primary: Color32,
        secondary: Color32,
        accent: Color32,
        white: Color32,
    ) {
        let expansion = if is_open_palm { 1.38 } else { 0.95 };
        let radius = hand_span * 0.72 * expansion;

        let primary_trans = Color32::from_rgba_premultiplied(primary.r(), primary.g(), primary.b(), if is_open_palm { 190 } else { 120 });
        let secondary_trans = Color32::from_rgba_premultiplied(secondary.r(), secondary.g(), secondary.b(), if is_open_palm { 210 } else { 135 });
        let accent_trans = Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), if is_open_palm { 170 } else { 100 });

        // 1. Outer Runic Perimeter Ring
        painter.circle_stroke(center, radius, Stroke::new(1.8_f32, primary_trans));
        painter.circle_stroke(center, radius + 4.0, Stroke::new(1.0_f32, accent_trans));

        // Outer solar ticks (12 rays around circumference)
        for i in 0..12 {
            let angle = rot + (i as f32 * (2.0 * PI / 12.0));
            let (sin_a, cos_a) = angle.sin_cos();
            let p_start = Pos2::new(center.x + cos_a * (radius - 2.0), center.y + sin_a * (radius - 2.0));
            let p_end = Pos2::new(center.x + cos_a * (radius + 8.0), center.y + sin_a * (radius + 8.0));
            painter.line_segment([p_start, p_end], Stroke::new(1.4_f32, secondary_trans));
        }

        // 2. Octagram: Two interlocking squares forming an 8-pointed sacred star
        let r_poly = radius * 0.78;
        for sq in 0..2 {
            let offset = rot + (sq as f32 * (PI / 4.0));
            let mut corners = Vec::with_capacity(4);
            for k in 0..4 {
                let a = offset + (k as f32 * (PI / 2.0));
                let (sin_a, cos_a) = a.sin_cos();
                corners.push(Pos2::new(center.x + cos_a * r_poly, center.y + sin_a * r_poly));
            }
            for k in 0..4 {
                let next = (k + 1) % 4;
                painter.line_segment([corners[k], corners[next]], Stroke::new(1.5_f32, primary_trans));
            }
        }

        // 3. Counter-Rotating Inner Ring with Hexagram Arcs
        let r_inner = radius * 0.52;
        let rot_inner = -rot * 1.35;
        painter.circle_stroke(center, r_inner, Stroke::new(1.4_f32, secondary_trans));

        for i in 0..6 {
            let a1 = rot_inner + (i as f32 * (2.0 * PI / 6.0));
            let a2 = a1 + (PI / 3.0);
            let (sin_1, cos_1) = a1.sin_cos();
            let (sin_2, cos_2) = a2.sin_cos();
            let p1 = Pos2::new(center.x + cos_1 * r_inner, center.y + sin_1 * r_inner);
            let p2 = Pos2::new(center.x + cos_2 * r_inner, center.y + sin_2 * r_inner);
            painter.line_segment([p1, p2], Stroke::new(1.2_f32, accent_trans));
        }

        // 4. Central Mystic Core Orb & Rune Diamond
        let r_core = radius * 0.22;
        painter.circle_filled(center, r_core, Color32::from_rgba_premultiplied(primary.r(), primary.g(), primary.b(), 80));
        painter.circle_stroke(center, r_core, Stroke::new(1.2_f32, white));

        // Core pulsating star
        let p_core_star = 3.5 + (pulse_time * 2.0).sin() * 1.5;
        painter.circle_filled(center, p_core_star, white);
    }

    /// Electric constellation filaments connecting fingertips into an astral network.
    fn draw_constellation_web(
        painter: &Painter,
        pts: &[Pos2],
        palm_center: Pos2,
        pulse_time: f32,
        primary: Color32,
        secondary: Color32,
        white: Color32,
    ) {
        let tips = [pts[4], pts[8], pts[12], pts[16], pts[20]];

        // Connect adjacent fingertips with oscillating energy filaments
        for i in 0..4 {
            let p1 = tips[i];
            let p2 = tips[i + 1];
            let mid = Pos2::new((p1.x + p2.x) * 0.5, (p1.y + p2.y) * 0.5);

            // Sine-wave displacement for electric lightning vibe
            let normal = egui::vec2(-(p2.y - p1.y), p2.x - p1.x).normalized();
            let disp = (pulse_time * 4.0 + i as f32 * 1.5).sin() * 4.0;
            let p_mid_curved = Pos2::new(mid.x + normal.x * disp, mid.y + normal.y * disp);

            let web_color = Color32::from_rgba_premultiplied(primary.r(), primary.g(), primary.b(), 105);
            painter.line_segment([p1, p_mid_curved], Stroke::new(1.2_f32, web_color));
            painter.line_segment([p_mid_curved, p2], Stroke::new(1.2_f32, web_color));

            // Small stardust junction node at mid
            painter.circle_filled(p_mid_curved, 2.0, Color32::from_rgba_premultiplied(white.r(), white.g(), white.b(), 180));
        }

        // Faint ethereal threads connecting each fingertip back to the palm core
        let palm_thread_color = Color32::from_rgba_premultiplied(secondary.r(), secondary.g(), secondary.b(), 40);
        for &tip in &tips {
            painter.line_segment([palm_center, tip], Stroke::new(1.0_f32, palm_thread_color));
        }
    }

    /// Swirling glowing singularity core created when pinching fingers together.
    fn draw_singularity_orb(
        painter: &Painter,
        center: Pos2,
        rot: f32,
        pulse_time: f32,
        primary: Color32,
        accent: Color32,
        white: Color32,
    ) {
        let pulse = 1.0 + (pulse_time * 3.0).sin() * 0.3;
        let r_outer = 22.0 * pulse;
        let r_inner = 8.0 * pulse;

        painter.circle_filled(center, r_outer, Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), 60));
        painter.circle_filled(center, r_outer * 0.6, Color32::from_rgba_premultiplied(primary.r(), primary.g(), primary.b(), 140));
        painter.circle_filled(center, r_inner, white);
        painter.circle_stroke(center, r_outer, Stroke::new(1.5_f32, white));

        // Spiral sparks around the singularity
        for i in 0..4 {
            let angle = rot * 2.5 + (i as f32 * (PI / 2.0));
            let r_orbit = r_outer * 1.15;
            let (sin_a, cos_a) = angle.sin_cos();
            let p_orb = Pos2::new(center.x + cos_a * r_orbit, center.y + sin_a * r_orbit);
            painter.circle_filled(p_orb, 3.0, white);
        }
    }

    /// Update physics and render expanding astral shockwaves.
    fn update_and_draw_shockwaves(&mut self, painter: &Painter, dt: f32) {
        for wave in &mut self.shockwaves {
            wave.radius += (wave.max_radius - wave.radius) * 6.0 * dt;
            wave.life -= 1.8 * dt;

            let alpha = (wave.life.clamp(0.0, 1.0) * 180.0) as u8;
            if alpha > 0 {
                let col = Color32::from_rgba_premultiplied(wave.color.r(), wave.color.g(), wave.color.b(), alpha);
                painter.circle_stroke(wave.center, wave.radius, Stroke::new(2.2_f32, col));
                painter.circle_stroke(wave.center, wave.radius * 0.88, Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(col.r(), col.g(), col.b(), alpha / 2)));
            }
        }
        self.shockwaves.retain(|w| w.life > 0.0);
    }

    /// Update physics and draw stardust particles (nebula sparks).
    fn update_and_draw_particles(&mut self, painter: &Painter, dt: f32, white: Color32) {
        for p in &mut self.particles {
            p.pos.x += p.vel.x * dt;
            p.pos.y += p.vel.y * dt;

            // Fluid drag and gentle ethereal upward float
            p.vel.x *= (1.0 - 1.8 * dt).max(0.0);
            p.vel.y = p.vel.y * (1.0 - 1.5 * dt).max(0.0) - 22.0 * dt;

            p.rotation += p.rot_speed * dt;
            p.life -= dt / p.max_life;

            let life_clamp = p.life.clamp(0.0, 1.0);
            let alpha = (life_clamp * 240.0) as u8;
            if alpha == 0 {
                continue;
            }

            let cur_color = if life_clamp > 0.75 {
                Color32::from_rgba_premultiplied(white.r(), white.g(), white.b(), alpha)
            } else {
                Color32::from_rgba_premultiplied(p.color.r(), p.color.g(), p.color.b(), alpha)
            };

            match p.spark_type {
                AstralSparkType::Dust => {
                    painter.circle_filled(p.pos, p.size * life_clamp, cur_color);
                }
                AstralSparkType::StarCross => {
                    let r = p.size * 2.2 * life_clamp;
                    let stroke = Stroke::new(1.0_f32, cur_color);
                    painter.line_segment([Pos2::new(p.pos.x - r, p.pos.y), Pos2::new(p.pos.x + r, p.pos.y)], stroke);
                    painter.line_segment([Pos2::new(p.pos.x, p.pos.y - r), Pos2::new(p.pos.x, p.pos.y + r)], stroke);
                    painter.circle_filled(p.pos, p.size * 0.6 * life_clamp, white);
                }
                AstralSparkType::RunicSpark => {
                    let r = p.size * 1.6 * life_clamp;
                    let (sin_r, cos_r) = p.rotation.sin_cos();
                    let dx = cos_r * r;
                    let dy = sin_r * r;
                    let corners = [
                        Pos2::new(p.pos.x - dy, p.pos.y + dx),
                        Pos2::new(p.pos.x + dx, p.pos.y + dy),
                        Pos2::new(p.pos.x + dy, p.pos.y - dx),
                        Pos2::new(p.pos.x - dx, p.pos.y - dy),
                    ];
                    let stroke = Stroke::new(1.0_f32, cur_color);
                    for k in 0..4 {
                        painter.line_segment([corners[k], corners[(k + 1) % 4]], stroke);
                    }
                }
            }
        }

        self.particles.retain(|p| p.life > 0.0);
    }

    /// Subtle HUD watermark indicating that Astral Animation is actively streaming.
    fn draw_astral_banner(painter: &Painter, canvas_rect: Rect, theme: AstralTheme) {
        let label = format!("✨ ASTRAL REELS FX • {}", theme.display_name());
        let font_id = FontId::proportional(11.0);
        let galley = painter.layout_no_wrap(label, font_id, Color32::from_rgb(180, 240, 255));

        let badge_pos = Pos2::new(canvas_rect.max.x - galley.size().x * 0.5 - 16.0, canvas_rect.min.y + 18.0);
        let badge_bg = Rect::from_center_size(badge_pos, egui::vec2(galley.size().x + 20.0, galley.size().y + 8.0));

        painter.rect_filled(badge_bg, 5.0, Color32::from_rgba_premultiplied(12, 20, 36, 180));
        painter.rect_stroke(badge_bg, 5.0, Stroke::new(1.0_f32, Color32::from_rgb(0, 220, 255)), StrokeKind::Inside);
        painter.galley(
            Pos2::new(badge_pos.x - galley.size().x * 0.5, badge_pos.y - galley.size().y * 0.5),
            galley,
            Color32::from_rgb(220, 250, 255),
        );
    }
}

impl Default for AstralAnimationSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_astral_theme_colors() {
        for theme in [
            AstralTheme::CosmicNebula,
            AstralTheme::EldritchMagic,
            AstralTheme::CyberNeon,
            AstralTheme::CelestialAurora,
        ] {
            let (primary, secondary, accent, white) = AstralAnimationSystem::theme_colors(theme);
            assert!(primary.a() > 0);
            assert!(secondary.a() > 0);
            assert!(accent.a() > 0);
            assert!(white.r() >= 240 && white.g() >= 240 && white.b() >= 200);
            assert!(!theme.display_name().is_empty());
        }
    }

    #[test]
    fn test_astral_system_init_and_rng() {
        let mut system = AstralAnimationSystem::new();
        assert_eq!(system.trails.len(), 10);
        assert!(system.particles.is_empty());
        assert!(system.shockwaves.is_empty());

        for _ in 0..100 {
            let val = rng_next_f32(&mut system.rng_state);
            assert!((0.0..1.0).contains(&val));
        }
    }
}
