//! Unit tests for coordinate transforms, cropping, and inverse mapping.

use std::f32::consts::PI;
use tracker::crop::{compute_rotation_angle, extract_oriented_crop, transform_landmark_back};

#[test]
fn test_rotation_angle_computation() {
    // Upright hand: wrist at (100, 200), middle knuckle at (100, 100)
    // dy = -100 (in image space, y increases downwards, so middle knuckle is ABOVE wrist)
    // dx = 0
    // Expected rotation: 0 radians (fingers naturally pointing up)
    let wrist = [100.0, 200.0];
    let middle_base = [100.0, 100.0];
    let angle = compute_rotation_angle(wrist, middle_base);
    assert!(
        angle.abs() < 1e-4,
        "Upright hand should have near-zero rotation angle, got {angle}"
    );

    // Hand pointing right: wrist at (100, 100), middle knuckle at (200, 100)
    // dx = 100, dy = 0
    let wrist_r = [100.0, 100.0];
    let middle_r = [200.0, 100.0];
    let angle_r = compute_rotation_angle(wrist_r, middle_r);
    // Needs 90 deg (PI/2) rotation
    assert!(
        (angle_r - PI * 0.5).abs() < 1e-4,
        "Hand pointing right should rotate ~PI/2, got {angle_r}"
    );

    // Hand pointing upside down: wrist at (100, 100), middle knuckle at (100, 200)
    let wrist_down = [100.0, 100.0];
    let middle_down = [100.0, 200.0];
    let angle_down = compute_rotation_angle(wrist_down, middle_down);
    assert!(
        (angle_down.abs() - PI).abs() < 1e-4,
        "Hand pointing downwards should rotate ~PI, got {angle_down}"
    );
}

#[test]
fn test_transform_landmark_back_center_mapping() {
    // Landmark at the center of the crop (112.0, 112.0) on a 224x224 crop
    // Should map back precisely to the box center in normalized coordinates
    let center = [320.0, 240.0];
    let box_size = 200.0;
    let rotation = 0.45; // arbitrary angle
    let frame_w = 640.0;
    let frame_h = 480.0;

    let [fx, fy, _fz] = transform_landmark_back(
        112.0,
        112.0,
        0.0,
        center,
        box_size,
        rotation,
        224.0,
        frame_w,
        frame_h,
    );

    let expected_x = center[0] / frame_w;
    let expected_y = center[1] / frame_h;

    assert!(
        (fx - expected_x).abs() < 1e-4,
        "fx={fx} should match expected_x={expected_x}"
    );
    assert!(
        (fy - expected_y).abs() < 1e-4,
        "fy={fy} should match expected_y={expected_y}"
    );
}

#[test]
fn test_oriented_crop_extraction_dimensions() {
    let w = 320;
    let h = 240;
    let mut image = vec![128u8; w * h * 3];
    // Put a bright spot in the center
    let center_idx = (120 * w + 160) * 3;
    image[center_idx] = 255;
    image[center_idx + 1] = 255;
    image[center_idx + 2] = 255;

    let mut crop_buf = vec![0.0f32; 224 * 224 * 3];
    extract_oriented_crop(
        &image,
        w as u32,
        h as u32,
        [160.0, 120.0],
        100.0,
        0.0,
        224,
        &mut crop_buf,
    );

    // Center pixel of crop (112, 112) should have high value
    let crop_center_idx = (112 * 224 + 112) * 3;
    assert!(
        crop_buf[crop_center_idx] > 0.5,
        "Crop center should sample bright central spot"
    );
}
