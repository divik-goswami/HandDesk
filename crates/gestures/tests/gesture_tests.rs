//! Unit tests for gesture feature extraction, classification, recording, and debouncing.

use gestures::*;
use tracker::Point3;

/// Helper to generate a baseline synthetic hand with straight extended fingers.
fn make_extended_hand() -> [Point3; 21] {
    let mut lm = [Point3::default(); 21];
    // Wrist at origin
    lm[0] = Point3::new(0.5, 0.8, 0.0);

    // Thumb extending up-left
    lm[1] = Point3::new(0.46, 0.75, 0.0);
    lm[2] = Point3::new(0.42, 0.70, 0.0);
    lm[3] = Point3::new(0.38, 0.65, 0.0);
    lm[4] = Point3::new(0.34, 0.60, 0.0);

    // Index finger extending straight up
    lm[5] = Point3::new(0.47, 0.65, 0.0);
    lm[6] = Point3::new(0.47, 0.55, 0.0);
    lm[7] = Point3::new(0.47, 0.45, 0.0);
    lm[8] = Point3::new(0.47, 0.35, 0.0);

    // Middle finger extending straight up
    lm[9] = Point3::new(0.50, 0.63, 0.0);
    lm[10] = Point3::new(0.50, 0.52, 0.0);
    lm[11] = Point3::new(0.50, 0.42, 0.0);
    lm[12] = Point3::new(0.50, 0.32, 0.0);

    // Ring finger extending straight up
    lm[13] = Point3::new(0.53, 0.65, 0.0);
    lm[14] = Point3::new(0.53, 0.55, 0.0);
    lm[15] = Point3::new(0.53, 0.46, 0.0);
    lm[16] = Point3::new(0.53, 0.37, 0.0);

    // Pinky finger extending straight up
    lm[17] = Point3::new(0.56, 0.68, 0.0);
    lm[18] = Point3::new(0.56, 0.60, 0.0);
    lm[19] = Point3::new(0.56, 0.52, 0.0);
    lm[20] = Point3::new(0.56, 0.44, 0.0);

    lm
}

/// Helper to curl a specific finger chain in-place.
fn curl_finger(lm: &mut [Point3; 21], mcp: usize, pip: usize, dip: usize, tip: usize) {
    let mcp_pt = lm[mcp];
    // Curl TIP back towards MCP
    lm[pip] = Point3::new(mcp_pt.x + 0.02, mcp_pt.y + 0.03, -0.02);
    lm[dip] = Point3::new(mcp_pt.x + 0.01, mcp_pt.y + 0.06, -0.01);
    lm[tip] = Point3::new(mcp_pt.x, mcp_pt.y + 0.04, 0.0);
}

#[test]
fn test_open_palm_classification() {
    let landmarks = make_extended_hand();
    let features = extract_hand_features(&landmarks);

    assert_eq!(features.curls[Finger::Index as usize], FingerCurl::Open);
    assert_eq!(features.curls[Finger::Middle as usize], FingerCurl::Open);
    assert!(features.open_finger_count >= 4);

    let result = classify_builtin_gesture(&features, &landmarks);
    assert!(result.is_some());
    let (gesture, conf) = result.unwrap();
    assert_eq!(gesture, BuiltinGesture::OpenPalm);
    assert!(conf > 0.85);
}

#[test]
fn test_point_gesture_classification() {
    let mut landmarks = make_extended_hand();
    // Curl middle, ring, pinky
    curl_finger(&mut landmarks, 9, 10, 11, 12);
    curl_finger(&mut landmarks, 13, 14, 15, 16);
    curl_finger(&mut landmarks, 17, 18, 19, 20);

    let features = extract_hand_features(&landmarks);
    assert_eq!(features.curls[Finger::Index as usize], FingerCurl::Open);
    assert_eq!(features.curls[Finger::Middle as usize], FingerCurl::Curled);
    assert_eq!(features.curls[Finger::Ring as usize], FingerCurl::Curled);
    assert_eq!(features.curls[Finger::Pinky as usize], FingerCurl::Curled);

    let result = classify_builtin_gesture(&features, &landmarks);
    assert!(result.is_some());
    let (gesture, conf) = result.unwrap();
    assert_eq!(gesture, BuiltinGesture::Point);
    assert!(conf > 0.85);
}

#[test]
fn test_peace_sign_classification() {
    let mut landmarks = make_extended_hand();
    // Curl ring and pinky
    curl_finger(&mut landmarks, 13, 14, 15, 16);
    curl_finger(&mut landmarks, 17, 18, 19, 20);

    let features = extract_hand_features(&landmarks);
    assert_eq!(features.curls[Finger::Index as usize], FingerCurl::Open);
    assert_eq!(features.curls[Finger::Middle as usize], FingerCurl::Open);
    assert_eq!(features.curls[Finger::Ring as usize], FingerCurl::Curled);
    assert_eq!(features.curls[Finger::Pinky as usize], FingerCurl::Curled);

    let result = classify_builtin_gesture(&features, &landmarks);
    assert!(result.is_some());
    let (gesture, _) = result.unwrap();
    assert_eq!(gesture, BuiltinGesture::Peace);
}

#[test]
fn test_pinch_classification() {
    let mut landmarks = make_extended_hand();
    // Touch index tip (8) and thumb tip (4) together
    landmarks[4] = Point3::new(0.44, 0.45, 0.0);
    landmarks[8] = Point3::new(0.44, 0.45, 0.0);

    let features = extract_hand_features(&landmarks);
    let result = classify_builtin_gesture(&features, &landmarks);
    assert!(result.is_some());
    let (gesture, conf) = result.unwrap();
    assert_eq!(gesture, BuiltinGesture::Pinch);
    assert!(conf > 0.90);
}

#[test]
fn test_custom_gesture_recording_and_matching() {
    let landmarks = make_extended_hand();
    let features = extract_hand_features(&landmarks);

    let mut recorder = GestureRecorder::new("CustomSpread", 10);
    for _ in 0..10 {
        recorder.add_sample(&features);
    }
    assert!(recorder.is_complete());

    let template = recorder.finish().expect("Must finalize template");
    assert_eq!(template.name, "CustomSpread");

    // Match exact same features against the template
    let templates = [template];
    let matched = match_custom_gestures(&features, &templates, 0.85);
    assert!(matched.is_some());
    let (name, score) = matched.unwrap();
    assert_eq!(name, "CustomSpread");
    assert!(score > 0.95);
}

#[test]
fn test_debouncer_eliminates_transient_flicker() {
    let mut debouncer = GestureDebouncer::new(3, 2);
    let gesture = GestureId::Builtin(BuiltinGesture::Fist);

    // Frame 1: Candidate seen once -> should NOT trigger yet
    let out1 = debouncer.update(Some(gesture.clone()), 0.9);
    assert!(out1.is_none());

    // Frame 2: Candidate seen twice -> should NOT trigger yet
    let out2 = debouncer.update(Some(gesture.clone()), 0.9);
    assert!(out2.is_none());

    // Frame 3: Candidate seen 3 times -> triggers!
    let out3 = debouncer.update(Some(gesture.clone()), 0.9);
    assert!(out3.is_some());
    let det = out3.unwrap();
    assert_eq!(det.id, gesture);
    assert!(det.is_newly_triggered);

    // Frame 4: Temporary 1-frame drop -> should stay active due to release hysteresis
    let out4 = debouncer.update(None, 0.0);
    assert!(out4.is_some(), "Single-frame drop should be sustained by debouncer");

    // Frame 5: Second drop frame -> now releases
    let out5 = debouncer.update(None, 0.0);
    assert!(out5.is_none(), "Double-frame drop should release gesture");
}

#[test]
fn test_fist_classification_not_pinch() {
    let mut landmarks = make_extended_hand();
    // Curl all four fingers
    curl_finger(&mut landmarks, 5, 6, 7, 8);
    curl_finger(&mut landmarks, 9, 10, 11, 12);
    curl_finger(&mut landmarks, 13, 14, 15, 16);
    curl_finger(&mut landmarks, 17, 18, 19, 20);

    // Place thumb tip near the curled index finger (as in a natural fist)
    landmarks[4] = Point3::new(landmarks[8].x + 0.02, landmarks[8].y + 0.01, 0.0);

    let features = extract_hand_features(&landmarks);
    assert_eq!(features.curls[Finger::Index as usize], FingerCurl::Curled);
    assert_eq!(features.curls[Finger::Middle as usize], FingerCurl::Curled);
    assert_eq!(features.curls[Finger::Ring as usize], FingerCurl::Curled);
    assert_eq!(features.curls[Finger::Pinky as usize], FingerCurl::Curled);

    let result = classify_builtin_gesture(&features, &landmarks);
    assert!(result.is_some());
    let (gesture, conf) = result.unwrap();
    // Must be Fist, NOT Pinch
    assert_eq!(gesture, BuiltinGesture::Fist);
    assert!(conf >= 0.90);
}

fn make_test_hand(handedness: tracker::Handedness, palm_center_x: f32, is_pinch: bool) -> tracker::Hand {
    let mut lm = make_extended_hand();
    // Translate hand X
    let dx = palm_center_x - lm[9].x;
    for pt in &mut lm {
        pt.x += dx;
    }
    if is_pinch {
        // Bring thumb tip (4) and index tip (8) close together
        lm[4] = Point3::new(lm[9].x - 0.01, lm[9].y - 0.10, 0.0);
        lm[8] = Point3::new(lm[9].x + 0.01, lm[9].y - 0.10, 0.0);
    }
    tracker::Hand {
        hand_index: if handedness == tracker::Handedness::Left { 0 } else { 1 },
        handedness,
        score: 0.95,
        bbox: tracker::BoundingBox::new(palm_center_x - 0.1, 0.2, palm_center_x + 0.1, 0.8),
        landmarks: lm,
        world_landmarks: lm,
    }
}

#[test]
fn test_bimanual_pinch_zoom_detection() {
    let mut tracker = BimanualMotionTracker::new();

    // Frame 1: Left hand at 0.35, Right hand at 0.65, both pinching
    let hand_l = make_test_hand(tracker::Handedness::Left, 0.35, true);
    let hand_r = make_test_hand(tracker::Handedness::Right, 0.65, true);
    let hands = vec![hand_l, hand_r];
    let gestures = vec![
        Some(DetectedGesture {
            id: GestureId::Builtin(BuiltinGesture::Pinch),
            confidence: 0.9,
            hold_frames: 2,
            is_newly_triggered: false,
        }),
        Some(DetectedGesture {
            id: GestureId::Builtin(BuiltinGesture::Pinch),
            confidence: 0.9,
            hold_frames: 2,
            is_newly_triggered: false,
        }),
    ];

    let state1 = tracker.update(&hands, &gestures, 0.0);
    assert!(state1.both_hands_present);
    assert!(state1.is_bimanual_pinch);
    assert_eq!(state1.detected_bimanual_gesture.as_deref(), Some("BimanualPinchZoom"));

    // Frame 2: Pull hands apart (separation increases to 0.25 and 0.75)
    let hand_l2 = make_test_hand(tracker::Handedness::Left, 0.25, true);
    let hand_r2 = make_test_hand(tracker::Handedness::Right, 0.75, true);
    let hands2 = vec![hand_l2, hand_r2];
    let state2 = tracker.update(&hands2, &gestures, 0.033);

    assert!(state2.is_bimanual_pinch);
    assert!(state2.distance_delta > 0.0, "Hands moved apart");
    assert!(state2.zoom_ticks > 0, "Pulling away should trigger zoom in ticks");

    // Frame 3: Push hands together (separation shrinks to 0.40 and 0.60)
    let hand_l3 = make_test_hand(tracker::Handedness::Left, 0.40, true);
    let hand_r3 = make_test_hand(tracker::Handedness::Right, 0.60, true);
    let hands3 = vec![hand_l3, hand_r3];
    let state3 = tracker.update(&hands3, &gestures, 0.066);

    assert!(state3.distance_delta < 0.0, "Hands moved closer together");
    assert!(state3.zoom_ticks < 0, "Pushing together should trigger zoom out ticks");
}

#[test]
fn test_single_hand_motion_tracker_volume_ticks() {
    let mut motion = SingleHandMotionTracker::new();

    // T = 0: Initial pose held at Y = 0.50
    let hand0 = make_test_hand(tracker::Handedness::Right, 0.5, false);
    let (y0, x0) = motion.update(Some(&hand0), true);
    assert_eq!((y0, x0), (0, 0));

    // Move hand up: Y changes from 0.50 to 0.40 (in camera coords, 0 is top, so 0.40 is UP)
    let mut hand_up = hand0.clone();
    hand_up.landmarks[9].y = 0.40;
    let (y_up, _) = motion.update(Some(&hand_up), true);
    assert!(y_up > 0, "Moving hand upward should produce positive Y ticks");

    // Move hand down: Y changes to 0.60 (DOWN)
    let mut hand_down = hand0.clone();
    hand_down.landmarks[9].y = 0.60;
    let (y_down, _) = motion.update(Some(&hand_down), true);
    assert!(y_down < 0, "Moving hand downward should produce negative Y ticks");
}

#[test]
fn test_bimanual_double_clap_detection() {
    let mut tracker = BimanualMotionTracker::new();
    let gestures = vec![None, None];

    // Clap 1 - Approach: Hands start separated at D = 0.40
    let hand_l0 = make_test_hand(tracker::Handedness::Left, 0.30, false);
    let hand_r0 = make_test_hand(tracker::Handedness::Right, 0.70, false);
    let _ = tracker.update(&[hand_l0, hand_r0], &gestures, 0.0);

    // Clap 1 - Contact: Hands close rapidly into physical contact (D = 0.04 < 0.11)
    let hand_l1 = make_test_hand(tracker::Handedness::Left, 0.48, false);
    let hand_r1 = make_test_hand(tracker::Handedness::Right, 0.52, false);
    let s1 = tracker.update(&[hand_l1, hand_r1], &gestures, 0.08);
    assert!(!s1.is_double_clap);

    // Clap 1 - Rebound: Hands separate back out (D = 0.30 > 0.16) -> Clap 1 recorded!
    let hand_l2 = make_test_hand(tracker::Handedness::Left, 0.35, false);
    let hand_r2 = make_test_hand(tracker::Handedness::Right, 0.65, false);
    let s2 = tracker.update(&[hand_l2, hand_r2], &gestures, 0.16);
    assert!(!s2.is_double_clap);

    // Clap 2 - Contact: Hands close rapidly into physical contact again (D = 0.04)
    let hand_l3 = make_test_hand(tracker::Handedness::Left, 0.48, false);
    let hand_r3 = make_test_hand(tracker::Handedness::Right, 0.52, false);
    let s3 = tracker.update(&[hand_l3, hand_r3], &gestures, 0.38);
    assert!(!s3.is_double_clap);

    // Clap 2 - Rebound: Hands separate back out (D = 0.30 > 0.16) -> Double Clap fires!
    let hand_l4 = make_test_hand(tracker::Handedness::Left, 0.35, false);
    let hand_r4 = make_test_hand(tracker::Handedness::Right, 0.65, false);
    let s4 = tracker.update(&[hand_l4, hand_r4], &gestures, 0.46);
    assert!(s4.is_double_clap, "Two sharp claps within 1.15s must trigger double clap");
    assert_eq!(s4.detected_bimanual_gesture.as_deref(), Some("DoubleClap"));
}

#[test]
fn test_resting_hands_never_trigger_clap() {
    let mut tracker = BimanualMotionTracker::new();
    let gestures = vec![None, None];

    // Simulate hands resting on desk / keyboard with small natural jitter
    for i in 0..30 {
        let t = (i as f32) * 0.05;
        let jitter = if i % 2 == 0 { 0.01 } else { -0.01 };
        let hand_l = make_test_hand(tracker::Handedness::Left, 0.40 + jitter, false);
        let hand_r = make_test_hand(tracker::Handedness::Right, 0.60 - jitter, false);
        let s = tracker.update(&[hand_l, hand_r], &gestures, t);
        assert!(!s.is_double_clap, "Resting hands must NEVER false-trigger a clap");
    }
}
