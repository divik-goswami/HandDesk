//! Integration test verifying HandTracker initialization and inference execution.

use std::path::PathBuf;
use filter::OneEuroParams;
use tracker::HandTracker;

#[test]
fn test_hand_tracker_init_and_process_frame() {
    let palm_path = PathBuf::from("../../models/palm_detection.onnx");
    let landmark_path = PathBuf::from("../../models/hand_landmark.onnx");

    assert!(palm_path.exists(), "Palm model must exist at {:?}", palm_path);
    assert!(landmark_path.exists(), "Landmark model must exist at {:?}", landmark_path);

    let mut tracker = HandTracker::new(&palm_path, &landmark_path, OneEuroParams::default())
        .expect("HandTracker must initialize successfully with DirectML / CPU");

    // Dummy 640x480 RGB frame (all black)
    let dummy_rgb = vec![0u8; 640 * 480 * 3];
    let result = tracker.process_frame(&dummy_rgb, 640, 480, 0.0, 2, 1)
        .expect("Processing frame must not error");

    // On a pure black frame, 0 hands should be detected without panic
    assert_eq!(result.hands.len(), 0);
}
