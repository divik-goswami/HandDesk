//! Custom gesture recording, template storage, and matching engine.

use crate::features::HandFeatures;

/// Recorded custom hand gesture template.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CustomGestureTemplate {
    pub name: String,
    pub feature_vector: [f32; 15],
    pub sample_count: usize,
    pub created_at_epoch_sec: u64,
}

impl CustomGestureTemplate {
    pub fn new(name: impl Into<String>, feature_vector: [f32; 15], sample_count: usize) -> Self {
        let created_at_epoch_sec = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        Self {
            name: name.into(),
            feature_vector,
            sample_count,
            created_at_epoch_sec,
        }
    }
}

/// Compute robust similarity between live features and a template [0.0..1.0].
///
/// Feature vector layout:
/// [0..5]   : Finger curl ratios (Thumb, Index, Middle, Ring, Pinky), each in [0.0..1.0]
/// [5..9]   : Thumb-to-fingertip distances (Index, Middle, Ring, Pinky), in palm-scale units
/// [9..14]  : Wrist-to-fingertip distances (Thumb, Index, Middle, Ring, Pinky), in palm-scale units
/// [14]     : Index-to-pinky hand spread distance, in palm-scale units
pub fn compute_template_similarity(live: &[f32; 15], template: &[f32; 15]) -> f32 {
    // 1. Pose Curvature Score (Finger Curls 0..5):
    // The flexion of each finger is the primary identifier of a hand pose.
    let mut weighted_curl_diff = 0.0f32;
    for i in 0..5 {
        let diff = (live[i] - template[i]).abs();
        // Give higher weight to index, middle, pinky as key expressive fingers
        let w = match i {
            1 => 1.3, // Index
            2 => 1.2, // Middle
            4 => 1.2, // Pinky
            _ => 1.0,
        };
        weighted_curl_diff += diff * w;
    }
    let mean_curl_diff = weighted_curl_diff / 5.7;
    // An average curl difference of 0.04 (tremor) -> 0.90; difference of 0.25 (wrong finger curled) -> 0.49
    let curl_similarity = (-2.7 * mean_curl_diff).exp();

    // 2. Fingertip-to-Thumb Touch & Proximity Score (5..9):
    // Crucial for identifying pinches, OK signs, finger touches, and fist compacting.
    let mut thumb_prox_diff = 0.0f32;
    for i in 5..9 {
        let diff = (live[i] - template[i]).abs();
        thumb_prox_diff += diff;
    }
    let mean_thumb_diff = thumb_prox_diff / 4.0;
    let thumb_similarity = (-1.8 * mean_thumb_diff).exp();

    // 3. Global Extension and Spread Topology (9..15):
    // Wrist distances and lateral finger spread (index to pinky)
    let mut spread_diff = 0.0f32;
    for i in 9..15 {
        let diff = (live[i] - template[i]).abs();
        spread_diff += diff;
    }
    let mean_spread_diff = spread_diff / 6.0;
    let spread_similarity = (-1.4 * mean_spread_diff).exp();

    // 4. Combined weighted geometric similarity:
    // 50% curl pose + 28% thumb touch configuration + 22% overall spread
    let blended = curl_similarity * 0.50 + thumb_similarity * 0.28 + spread_similarity * 0.22;

    blended.clamp(0.0, 1.0)
}

/// Match live hand features against a slice of registered custom templates.
/// Returns the best matching template name and similarity score if exceeding threshold.
pub fn match_custom_gestures<'a>(
    features: &HandFeatures,
    templates: &'a [CustomGestureTemplate],
    match_threshold: f32,
) -> Option<(&'a str, f32)> {
    let mut best_match: Option<(&'a str, f32)> = None;

    for template in templates {
        let sim = compute_template_similarity(&features.vector, &template.feature_vector);
        if sim >= match_threshold {
            match best_match {
                Some((_, best_sim)) if sim > best_sim => {
                    best_match = Some((&template.name, sim));
                }
                None => {
                    best_match = Some((&template.name, sim));
                }
                _ => {}
            }
        }
    }

    best_match
}

/// In-progress gesture recording session state.
#[derive(Debug, Clone)]
pub struct GestureRecorder {
    target_name: String,
    samples: Vec<[f32; 15]>,
    target_samples: usize,
}

impl GestureRecorder {
    pub fn new(target_name: impl Into<String>, target_samples: usize) -> Self {
        Self {
            target_name: target_name.into(),
            samples: Vec::with_capacity(target_samples),
            target_samples: target_samples.max(10),
        }
    }

    /// Add a sampled hand feature vector. Returns true when recording is complete.
    pub fn add_sample(&mut self, features: &HandFeatures) -> bool {
        self.samples.push(features.vector);
        self.is_complete()
    }

    pub fn is_complete(&self) -> bool {
        self.samples.len() >= self.target_samples
    }

    pub fn progress(&self) -> f32 {
        (self.samples.len() as f32 / self.target_samples as f32).clamp(0.0, 1.0)
    }

    pub fn current_sample_count(&self) -> usize {
        self.samples.len()
    }

    /// Finalize and compute the calibrated template using an outlier-trimmed mean.
    pub fn finish(self) -> Option<CustomGestureTemplate> {
        if self.samples.is_empty() {
            return None;
        }

        // If we have enough samples (>= 20), discard the first few frames
        // (when the hand is still settling into position)
        let usable_samples = if self.samples.len() >= 20 {
            &self.samples[4..]
        } else {
            &self.samples[..]
        };

        let mut final_vector = [0.0f32; 15];
        for i in 0..15 {
            let mut col: Vec<f32> = usable_samples.iter().map(|s| s[i]).collect();
            col.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

            // Trim top and bottom 15% to eliminate outlier twitches
            let trim_count = (col.len() as f32 * 0.15).floor() as usize;
            let start = trim_count;
            let end = (col.len() - trim_count).max(start + 1);
            let slice = &col[start..end];
            let sum: f32 = slice.iter().sum();
            final_vector[i] = sum / slice.len() as f32;
        }

        Some(CustomGestureTemplate::new(
            self.target_name,
            final_vector,
            self.samples.len(),
        ))
    }
}
