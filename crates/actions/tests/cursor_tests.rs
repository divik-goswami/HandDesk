//! Unit tests for cursor clutch, coordinate mapping, and mouse state machines.

use actions::cursor::*;
use filter::OneEuroParams;
use gestures::{BuiltinGesture, DetectedGesture, GestureId};
use tracker::{BoundingBox, Hand, Handedness, Point3};

fn make_dummy_hand(anchor_x: f32, anchor_y: f32) -> Hand {
    let mut landmarks = [Point3::default(); 21];
    // Index tip (8)
    landmarks[8] = Point3::new(anchor_x, anchor_y, 0.0);
    // Wrist (0) and Middle MCP (9)
    landmarks[0] = Point3::new(anchor_x, anchor_y + 0.1, 0.0);
    landmarks[9] = Point3::new(anchor_x, anchor_y, 0.0);

    Hand {
        landmarks,
        world_landmarks: landmarks,
        handedness: Handedness::Right,
        score: 0.95,
        hand_index: 0,
        bbox: BoundingBox::new(anchor_x - 0.05, anchor_y - 0.05, anchor_x + 0.05, anchor_y + 0.05),
    }
}

fn make_gesture(builtin: BuiltinGesture, is_new: bool) -> DetectedGesture {
    DetectedGesture {
        id: GestureId::Builtin(builtin),
        confidence: 0.95,
        hold_frames: 1,
        is_newly_triggered: is_new,
    }
}

#[test]
fn test_clutch_state_machine_hold_mode() {
    let mut clutch = ClutchStateMachine::new(ClutchMode::Hold);
    assert!(!clutch.is_engaged());

    let point = make_gesture(BuiltinGesture::Point, true);
    let fist = make_gesture(BuiltinGesture::Fist, true);

    // Frame 1: Pointing gesture matches -> Engaged
    clutch.update(Some(&point), "Point");
    assert!(clutch.is_engaged());
    assert!(clutch.newly_engaged());

    // Frame 2: Pointing continues -> Still engaged
    let point_cont = make_gesture(BuiltinGesture::Point, false);
    clutch.update(Some(&point_cont), "Point");
    assert!(clutch.is_engaged());
    assert!(!clutch.newly_engaged());

    // Frame 3: Fist gesture -> Disengaged
    clutch.update(Some(&fist), "Point");
    assert!(!clutch.is_engaged());
    assert!(clutch.newly_disengaged());

    // Frame 4: No gesture -> Disengaged
    clutch.update(None, "Point");
    assert!(!clutch.is_engaged());
}

#[test]
fn test_clutch_state_machine_toggle_mode() {
    let mut clutch = ClutchStateMachine::new(ClutchMode::Toggle);
    assert!(!clutch.is_engaged());

    let point_new = make_gesture(BuiltinGesture::Point, true);
    let point_hold = make_gesture(BuiltinGesture::Point, false);

    // Trigger once -> Engaged
    clutch.update(Some(&point_new), "Point");
    assert!(clutch.is_engaged());

    // Holding pose doesn't un-toggle
    clutch.update(Some(&point_hold), "Point");
    assert!(clutch.is_engaged());

    // Release pose -> Remains engaged
    clutch.update(None, "Point");
    assert!(clutch.is_engaged());

    // Trigger again -> Disengaged
    clutch.update(Some(&point_new), "Point");
    assert!(!clutch.is_engaged());
}

#[test]
fn test_coordinate_mapper_bounds_and_smoothing() {
    let mut mapper = CoordinateMapper::new(
        0.60,
        1.0,
        1.0,
        CursorAnchor::IndexTip,
        false, // no mirror for straightforward coordinate check
        OneEuroParams::default(),
    );

    // Center of camera (0.5, 0.5) maps to center of 1920x1080 screen (960, 540)
    let hand_center = make_dummy_hand(0.5, 0.5);
    let (px, py) = mapper.map_to_screen(&hand_center, 0, 0, 1920, 1080, 0.0);
    assert!((px - 960).abs() <= 2);
    assert!((py - 540).abs() <= 2);

    // Reaching top-left of active box (0.5 - 0.3 = 0.2) maps to top-left of screen (0, 0)
    let hand_tl = make_dummy_hand(0.2, 0.2);
    let (px_tl, py_tl) = mapper.map_to_screen(&hand_tl, 0, 0, 1920, 1080, 1.0);
    assert!(px_tl <= 50);
    assert!(py_tl <= 50);

    // Beyond active box is clamped and does not exceed screen boundaries
    let hand_out = make_dummy_hand(0.05, 0.05);
    let (px_out, py_out) = mapper.map_to_screen(&hand_out, 0, 0, 1920, 1080, 2.0);
    assert_eq!(px_out, 0);
    assert_eq!(py_out, 0);
}

#[test]
fn test_mouse_click_and_drag_state_machine() {
    let mut mouse = MouseStateMachine::new();

    let pinch = make_gesture(BuiltinGesture::Pinch, true);
    let peace = make_gesture(BuiltinGesture::Peace, true);

    // 1. Pinch activates -> Left Mouse Down (Drag begins)
    let events1 = mouse.update(Some(&pinch), "Pinch", "Peace");
    assert_eq!(events1, vec![ClickEvent::MouseDown(actions::MouseButton::Left)]);
    assert!(mouse.left_down);
    assert!(mouse.drag_active);

    // 2. Pinch held -> No new down events (dragging continues)
    let pinch_held = make_gesture(BuiltinGesture::Pinch, false);
    let events2 = mouse.update(Some(&pinch_held), "Pinch", "Peace");
    assert!(events2.is_empty());
    assert!(mouse.left_down);

    // 3. Pinch released -> Left Mouse Up
    let events3 = mouse.update(None, "Pinch", "Peace");
    assert_eq!(events3, vec![ClickEvent::MouseUp(actions::MouseButton::Left)]);
    assert!(!mouse.left_down);

    // 4. Peace triggered -> Secondary Right Click (Down + Up)
    let events4 = mouse.update(Some(&peace), "Pinch", "Peace");
    assert_eq!(
        events4,
        vec![
            ClickEvent::MouseDown(actions::MouseButton::Right),
            ClickEvent::MouseUp(actions::MouseButton::Right),
        ]
    );

    // 5. Release all safely releases held states
    mouse.left_down = true;
    let events5 = mouse.release_all();
    assert_eq!(events5, vec![ClickEvent::MouseUp(actions::MouseButton::Left)]);
    assert!(!mouse.left_down);

    // 6. When set to "(None)", gesture does NOT trigger click
    let events6 = mouse.update(Some(&pinch), "(None)", "(None)");
    assert!(events6.is_empty());
}

#[test]
fn test_clutch_disabled_with_none_gesture() {
    let mut clutch = ClutchStateMachine::new(ClutchMode::Hold);
    let point = make_gesture(BuiltinGesture::Point, true);

    // With "(None)", point gesture should not engage
    clutch.update(Some(&point), "(None)");
    assert!(!clutch.is_engaged());

    // With empty string, point gesture should not engage
    clutch.update(Some(&point), "");
    assert!(!clutch.is_engaged());
}

#[test]
fn test_bimanual_cursor_control() {
    let mut ctrl = CursorController::new(
        true,
        ClutchMode::Hold,
        0.65,
        1.0,
        1.0,
        CursorAnchor::IndexTip,
        false,
        OneEuroParams::default(),
        CursorTrackingHand::Right,
        CursorTriggerHand::TrackingHand,
        CursorTriggerHand::Left, // Left hand triggers primary click!
        CursorTriggerHand::Left, // Left hand triggers secondary click!
        CursorTriggerHand::Any,
        "Point",
        "Pinch",
        "Peace",
        "(None)",
    );

    // Hand 0: Right hand pointing (steers cursor)
    let right_hand = make_dummy_hand(0.5, 0.5);
    // Hand 1: Left hand pinching (triggers click)
    let mut left_hand = make_dummy_hand(0.2, 0.5);
    left_hand.handedness = Handedness::Left;

    let hf = tracker::HandFrame {
        hands: vec![right_hand, left_hand],
        sequence: 1,
    };
    let gestures = vec![
        Some(make_gesture(BuiltinGesture::Point, true)),
        Some(make_gesture(BuiltinGesture::Pinch, true)),
    ];

    let tracking_idx = ctrl.update_frame(&hf, &gestures, 1.0);
    assert_eq!(tracking_idx, Some(0)); // Hand 0 (Right) is tracking
    assert!(ctrl.clutch.is_engaged());
    assert!(ctrl.mouse.left_down); // Left hand triggered left click!
}
