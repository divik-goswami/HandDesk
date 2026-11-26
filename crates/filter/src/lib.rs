//! One Euro Filter implementation for high-responsiveness, low-jitter signal smoothing.
//!
//! Based on the paper:
//! "1€ Filter: A Simple Speed-based Low-pass Filter for Noisy Input in Human-Computer Interfaces"
//! by Géry Casiez, Nicolas Roussel, and Daniel Vogel (CHI 2012).

use std::f32::consts::PI;

/// A simple low-pass filter with exponential smoothing.
#[derive(Debug, Clone)]
pub struct LowPassFilter {
    hat_x_prev: Option<f32>,
}

impl LowPassFilter {
    pub fn new() -> Self {
        Self { hat_x_prev: None }
    }

    pub fn filter(&mut self, x: f32, alpha: f32) -> f32 {
        let hat_x = match self.hat_x_prev {
            Some(prev) => alpha * x + (1.0 - alpha) * prev,
            None => x,
        };
        self.hat_x_prev = Some(hat_x);
        hat_x
    }

    pub fn last_value(&self) -> Option<f32> {
        self.hat_x_prev
    }

    pub fn reset(&mut self) {
        self.hat_x_prev = None;
    }
}

impl Default for LowPassFilter {
    fn default() -> Self {
        Self::new()
    }
}

/// Compute smoothing factor alpha from sample period `te` (seconds) and cutoff frequency `fc` (Hz).
#[inline]
pub fn compute_alpha(te: f32, fc: f32) -> f32 {
    if fc <= 0.0 || te <= 0.0 {
        return 1.0;
    }
    let tau = 1.0 / (2.0 * PI * fc);
    1.0 / (1.0 + tau / te)
}

/// Configuration parameters for the One Euro Filter.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OneEuroParams {
    /// Minimum cutoff frequency in Hz (controls jitter at low speeds).
    /// Typically 0.5 - 2.0 Hz. Lower = smoother when stationary.
    pub min_cutoff: f32,
    /// Speed coefficient beta (controls lag during fast motion).
    /// Typically 0.001 - 0.1. Higher = less lag when moving quickly.
    pub beta: f32,
    /// Derivative cutoff frequency in Hz (controls noise in speed estimation).
    /// Typically 1.0 Hz.
    pub d_cutoff: f32,
}

impl Default for OneEuroParams {
    fn default() -> Self {
        Self {
            min_cutoff: 0.8,
            beta: 2.0,
            d_cutoff: 1.0,
        }
    }
}

/// 1D One Euro Filter.
#[derive(Debug, Clone)]
pub struct OneEuroFilter {
    params: OneEuroParams,
    x_prev: Option<f32>,
    t_prev: Option<f32>,
    x_filter: LowPassFilter,
    dx_filter: LowPassFilter,
}

impl OneEuroFilter {
    pub fn new(params: OneEuroParams) -> Self {
        Self {
            params,
            x_prev: None,
            t_prev: None,
            x_filter: LowPassFilter::new(),
            dx_filter: LowPassFilter::new(),
        }
    }

    pub fn set_params(&mut self, params: OneEuroParams) {
        self.params = params;
    }

    pub fn params(&self) -> OneEuroParams {
        self.params
    }

    /// Reset internal state.
    pub fn reset(&mut self) {
        self.x_prev = None;
        self.t_prev = None;
        self.x_filter.reset();
        self.dx_filter.reset();
    }

    /// Filter sample `x` at timestamp `t` (seconds).
    pub fn filter(&mut self, x: f32, t: f32) -> f32 {
        let (te, dx) = match (self.t_prev, self.x_prev) {
            (Some(tp), Some(xp)) => {
                let dt = (t - tp).max(1e-5);
                let rate = (x - xp) / dt;
                (dt, rate)
            }
            _ => (1.0 / 30.0, 0.0), // fallback for initial frame (approx 30 fps)
        };

        self.t_prev = Some(t);
        self.x_prev = Some(x);

        // Filter the derivative using d_cutoff
        let alpha_d = compute_alpha(te, self.params.d_cutoff);
        let edx = self.dx_filter.filter(dx, alpha_d);

        // Compute dynamic cutoff frequency based on velocity magnitude
        let cutoff = self.params.min_cutoff + self.params.beta * edx.abs();

        // Filter original signal using the dynamic cutoff
        let alpha = compute_alpha(te, cutoff);
        self.x_filter.filter(x, alpha)
    }
}

/// 3D One Euro Filter for smoothing spatial coordinates [x, y, z].
#[derive(Debug, Clone)]
pub struct OneEuroFilter3D {
    x: OneEuroFilter,
    y: OneEuroFilter,
    z: OneEuroFilter,
}

impl OneEuroFilter3D {
    pub fn new(params: OneEuroParams) -> Self {
        Self {
            x: OneEuroFilter::new(params),
            y: OneEuroFilter::new(params),
            z: OneEuroFilter::new(params),
        }
    }

    pub fn set_params(&mut self, params: OneEuroParams) {
        self.x.set_params(params);
        self.y.set_params(params);
        self.z.set_params(params);
    }

    pub fn reset(&mut self) {
        self.x.reset();
        self.y.reset();
        self.z.reset();
    }

    pub fn filter(&mut self, point: [f32; 3], t: f32) -> [f32; 3] {
        [
            self.x.filter(point[0], t),
            self.y.filter(point[1], t),
            self.z.filter(point[2], t),
        ]
    }
}

/// Smoother for the 21 landmarks of a single hand.
#[derive(Debug, Clone)]
pub struct HandLandmarkSmoother {
    filters: Vec<OneEuroFilter3D>,
}

impl HandLandmarkSmoother {
    pub fn new(params: OneEuroParams) -> Self {
        let filters = (0..21).map(|_| OneEuroFilter3D::new(params)).collect();
        Self { filters }
    }

    pub fn set_params(&mut self, params: OneEuroParams) {
        for f in &mut self.filters {
            f.set_params(params);
        }
    }

    pub fn reset(&mut self) {
        for f in &mut self.filters {
            f.reset();
        }
    }

    /// Filter all 21 3D landmarks at timestamp `t` (seconds).
    pub fn filter(&mut self, landmarks: &[[f32; 3]; 21], t: f32) -> [[f32; 3]; 21] {
        let mut smoothed = [[0.0f32; 3]; 21];
        for (i, pt) in landmarks.iter().enumerate() {
            smoothed[i] = self.filters[i].filter(*pt, t);
        }
        smoothed
    }
}
