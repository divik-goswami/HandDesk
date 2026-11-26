//! Geometric hand landmark feature extraction and normalization.

use tracker::Point3;

/// 5 fingers of the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Finger {
    Thumb = 0,
    Index = 1,
    Middle = 2,
    Ring = 3,
    Pinky = 4,
}

/// Finger curl state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FingerCurl {
    Open,
    HalfCurled,
    Curled,
}

/// Complete geometric invariant feature descriptor for a single hand.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HandFeatures {
    /// Categorical curl state for each of the 5 fingers [Thumb, Index, Middle, Ring, Pinky]
    pub curls: [FingerCurl; 5],
    /// Normalized curl ratio (1.0 = fully straight/extended, 0.0 = completely curled)
    pub curl_ratios: [f32; 5],
    /// Distances from thumb tip to other fingertips [Index, Middle, Ring, Pinky] (normalized by palm scale)
    pub thumb_to_fingertip_dists: [f32; 4],
    /// Distances from wrist to fingertips [Thumb, Index, Middle, Ring, Pinky] (normalized by palm scale)
    pub wrist_to_fingertip_dists: [f32; 5],
    /// Scale of the palm (Euclidean distance between Wrist and Middle MCP)
    pub palm_scale: f32,
    /// Number of fingers classified as Open
    pub open_finger_count: usize,
    /// 15-dimensional invariant feature vector for custom template recording and cosine matching
    pub vector: [f32; 15],
}

/// Compute Euclidean distance between two 3D points.
#[inline]
pub fn dist3d(a: &Point3, b: &Point3) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Extract scale- and translation-invariant geometric features from 21 MediaPipe hand landmarks.
pub fn extract_hand_features(landmarks: &[Point3; 21]) -> HandFeatures {
    let wrist = landmarks[0];
    let middle_mcp = landmarks[9];

    // Palm scale: wrist (0) to middle MCP (9)
    let palm_scale = dist3d(&wrist, &middle_mcp).max(1e-4);
    let inv_scale = 1.0 / palm_scale;

    // Finger joint indices: [MCP, PIP, DIP, TIP]
    let finger_chains: [(usize, usize, usize, usize); 5] = [
        (1, 2, 3, 4),    // Thumb: CMC, MCP, IP, TIP
        (5, 6, 7, 8),    // Index: MCP, PIP, DIP, TIP
        (9, 10, 11, 12), // Middle: MCP, PIP, DIP, TIP
        (13, 14, 15, 16),// Ring: MCP, PIP, DIP, TIP
        (17, 18, 19, 20),// Pinky: MCP, PIP, DIP, TIP
    ];

    let mut curls = [FingerCurl::Curled; 5];
    let mut curl_ratios = [0.0f32; 5];
    let mut open_finger_count = 0;

    for (i, &(mcp_idx, pip_idx, dip_idx, tip_idx)) in finger_chains.iter().enumerate() {
        let mcp = landmarks[mcp_idx];
        let pip = landmarks[pip_idx];
        let dip = landmarks[dip_idx];
        let tip = landmarks[tip_idx];

        // Total bone chain segment lengths
        let segment_sum = dist3d(&mcp, &pip) + dist3d(&pip, &dip) + dist3d(&dip, &tip);
        let direct_dist = dist3d(&mcp, &tip);

        // Extension ratio: direct distance divided by full chain length
        let ratio = if segment_sum > 1e-4 {
            (direct_dist / segment_sum).clamp(0.0, 1.0)
        } else {
            0.0
        };

        curl_ratios[i] = ratio;

        // Thumb has different mechanics than the 4 fingers
        if i == 0 {
            // Thumb
            let thumb_extended_dist = dist3d(&tip, &landmarks[17]) * inv_scale; // distance to pinky base
            if ratio > 0.80 && thumb_extended_dist > 0.95 {
                curls[i] = FingerCurl::Open;
                open_finger_count += 1;
            } else if ratio > 0.65 {
                curls[i] = FingerCurl::HalfCurled;
            } else {
                curls[i] = FingerCurl::Curled;
            }
        } else {
            // Index, Middle, Ring, Pinky
            if ratio > 0.73 {
                curls[i] = FingerCurl::Open;
                open_finger_count += 1;
            } else if ratio > 0.52 {
                curls[i] = FingerCurl::HalfCurled;
            } else {
                curls[i] = FingerCurl::Curled;
            }
        }
    }

    // Fingertip proximities to thumb tip (Landmark 4)
    let thumb_tip = landmarks[4];
    let thumb_to_fingertip_dists = [
        dist3d(&thumb_tip, &landmarks[8]) * inv_scale,  // Thumb -> Index
        dist3d(&thumb_tip, &landmarks[12]) * inv_scale, // Thumb -> Middle
        dist3d(&thumb_tip, &landmarks[16]) * inv_scale, // Thumb -> Ring
        dist3d(&thumb_tip, &landmarks[20]) * inv_scale, // Thumb -> Pinky
    ];

    // Wrist to fingertip distances
    let wrist_to_fingertip_dists = [
        dist3d(&wrist, &landmarks[4]) * inv_scale,  // Wrist -> Thumb tip
        dist3d(&wrist, &landmarks[8]) * inv_scale,  // Wrist -> Index tip
        dist3d(&wrist, &landmarks[12]) * inv_scale, // Wrist -> Middle tip
        dist3d(&wrist, &landmarks[16]) * inv_scale, // Wrist -> Ring tip
        dist3d(&wrist, &landmarks[20]) * inv_scale, // Wrist -> Pinky tip
    ];

    // Pack into 15-dimensional invariant descriptor vector:
    // [0..5]: curl ratios (Thumb, Index, Middle, Ring, Pinky)
    // [5..9]: thumb-to-fingertip distances (Index, Middle, Ring, Pinky)
    // [9..14]: wrist-to-fingertip distances (Thumb, Index, Middle, Ring, Pinky)
    // [14]: ratio of index tip to pinky tip distance (hand spread width)
    let index_to_pinky_dist = dist3d(&landmarks[8], &landmarks[20]) * inv_scale;

    let vector = [
        curl_ratios[0],
        curl_ratios[1],
        curl_ratios[2],
        curl_ratios[3],
        curl_ratios[4],
        thumb_to_fingertip_dists[0],
        thumb_to_fingertip_dists[1],
        thumb_to_fingertip_dists[2],
        thumb_to_fingertip_dists[3],
        wrist_to_fingertip_dists[0],
        wrist_to_fingertip_dists[1],
        wrist_to_fingertip_dists[2],
        wrist_to_fingertip_dists[3],
        wrist_to_fingertip_dists[4],
        index_to_pinky_dist,
    ];

    HandFeatures {
        curls,
        curl_ratios,
        thumb_to_fingertip_dists,
        wrist_to_fingertip_dists,
        palm_scale,
        open_finger_count,
        vector,
    }
}
