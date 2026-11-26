//! Core data structures representing tracked hands, 3D joints, and skeleton topology.

/// 3D point in normalized coordinates [0.0, 1.0] or pixel space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Point3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Point3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn to_array(&self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    pub fn from_array(arr: [f32; 3]) -> Self {
        Self {
            x: arr[0],
            y: arr[1],
            z: arr[2],
        }
    }
}

/// Handedness classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Handedness {
    Left,
    Right,
}

impl Handedness {
    pub fn label(&self) -> &'static str {
        match self {
            Handedness::Left => "Left",
            Handedness::Right => "Right",
        }
    }
}

/// A 2D bounding box in pixel or normalized coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BoundingBox {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl BoundingBox {
    pub fn new(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn width(&self) -> f32 {
        self.max_x - self.min_x
    }

    pub fn height(&self) -> f32 {
        self.max_y - self.min_y
    }

    pub fn center(&self) -> [f32; 2] {
        [
            (self.min_x + self.max_x) * 0.5,
            (self.min_y + self.max_y) * 0.5,
        ]
    }
}

/// A detected hand with 21 tracked 3D landmarks, handedness, and confidence score.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Hand {
    /// Hand index (0 for primary hand, 1 for secondary hand)
    pub hand_index: usize,
    /// Predicted handedness (Left or Right)
    pub handedness: Handedness,
    /// Overall detection & tracking confidence [0.0, 1.0]
    pub score: f32,
    /// Bounding box of the hand in image space
    pub bbox: BoundingBox,
    /// 21 3D landmarks in normalized image coordinates (x, y in [0.0, 1.0], z relative depth)
    pub landmarks: [Point3; 21],
    /// 21 3D metric landmarks in camera world space (meters)
    pub world_landmarks: [Point3; 21],
}

/// A container of all hands detected in a single video frame.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HandFrame {
    /// Detected hands in the frame (up to max_hands, typically 1 or 2)
    pub hands: Vec<Hand>,
    /// Frame sequence number matching Camera Frame sequence
    pub sequence: u64,
}

// MediaPipe 21 Hand Landmark indices:
// 0: Wrist
// 1: Thumb CMC, 2: Thumb MCP, 3: Thumb IP, 4: Thumb TIP
// 5: Index MCP, 6: Index PIP, 7: Index DIP, 8: Index TIP
// 9: Middle MCP, 10: Middle PIP, 11: Middle DIP, 12: Middle TIP
// 13: Ring MCP, 14: Ring PIP, 15: Ring DIP, 16: Ring TIP
// 17: Pinky MCP, 18: Pinky PIP, 19: Pinky DIP, 20: Pinky TIP

/// Standard skeleton connections (joint_a, joint_b) for drawing bones.
pub const SKELETON_CONNECTIONS: &[(usize, usize)] = &[
    // Palm connections
    (0, 1),   // Wrist to Thumb CMC
    (0, 5),   // Wrist to Index MCP
    (0, 17),  // Wrist to Pinky MCP
    (5, 9),   // Index MCP to Middle MCP
    (9, 13),  // Middle MCP to Ring MCP
    (13, 17), // Ring MCP to Pinky MCP

    // Thumb chain
    (1, 2),
    (2, 3),
    (3, 4),

    // Index finger chain
    (5, 6),
    (6, 7),
    (7, 8),

    // Middle finger chain
    (9, 10),
    (10, 11),
    (11, 12),

    // Ring finger chain
    (13, 14),
    (14, 15),
    (15, 16),

    // Pinky finger chain
    (17, 18),
    (18, 19),
    (19, 20),
];

/// Indices of the 5 fingertips (Thumb, Index, Middle, Ring, Pinky).
pub const FINGERTIP_INDICES: &[usize] = &[4, 8, 12, 16, 20];
