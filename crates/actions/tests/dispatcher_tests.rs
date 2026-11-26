use actions::dispatcher::{
    ActionDispatcher, ActionType, GestureActionRule, HandFilter, TriggerMode,
};
use gestures::{BuiltinGesture, DetectedGesture, GestureId};
use tracker::{BoundingBox, Hand, HandFrame, Handedness, Point3};

fn dummy_hand(handedness: Handedness) -> Hand {
    Hand {
        handedness,
        landmarks: [Point3::new(0.5, 0.5, 0.0); 21],
        world_landmarks: [Point3::new(0.5, 0.5, 0.0); 21],
        bbox: BoundingBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 1.0,
            max_y: 1.0,
        },
        score: 0.95,
        hand_index: 0,
    }
}

fn dummy_gesture(builtin: BuiltinGesture, hold_frames: usize) -> DetectedGesture {
    DetectedGesture {
        id: GestureId::Builtin(builtin),
        confidence: 0.9,
        hold_frames,
        is_newly_triggered: false,
    }
}

#[test]
fn test_action_dispatcher_on_trigger_fires_once() {
    let rules = vec![GestureActionRule::new(
        "PlayPauseRule",
        "ThumbsUp",
        HandFilter::Any,
        ActionType::MediaPlayPause,
        TriggerMode::OnTrigger,
    )];

    let mut dispatcher = ActionDispatcher::new(rules);

    let hf = HandFrame {
        hands: vec![dummy_hand(Handedness::Right)],
        sequence: 1,
    };
    let gestures = vec![Some(dummy_gesture(BuiltinGesture::ThumbsUp, 3))];

    // Frame 1: Should fire once
    let dispatched1 = dispatcher.update(&hf, &gestures, None, 1.0);
    assert_eq!(dispatched1.len(), 1);
    assert_eq!(dispatched1[0].rule_name, "PlayPauseRule");

    // Frame 2: Still holding ThumbsUp, should NOT fire again
    let dispatched2 = dispatcher.update(&hf, &gestures, None, 1.033);
    assert_eq!(dispatched2.len(), 0);

    // Frame 3: Hand lowered (no hands)
    let empty_hf = HandFrame {
        hands: Vec::new(),
        sequence: 3,
    };
    let empty_gestures: Vec<Option<DetectedGesture>> = Vec::new();
    let dispatched3 = dispatcher.update(&empty_hf, &empty_gestures, None, 1.066);
    assert_eq!(dispatched3.len(), 0);

    // Frame 4: ThumbsUp made again -> should fire again!
    let dispatched4 = dispatcher.update(&hf, &gestures, None, 1.100);
    assert_eq!(dispatched4.len(), 1);
}

#[test]
fn test_action_dispatcher_repeat_while_held() {
    let rules = vec![GestureActionRule::new(
        "VolumeRule",
        "Fist",
        HandFilter::Any,
        ActionType::VolumeUp,
        TriggerMode::RepeatWhileHeld { interval_ms: 200 },
    )];

    let mut dispatcher = ActionDispatcher::new(rules);
    let hf = HandFrame {
        hands: vec![dummy_hand(Handedness::Right)],
        sequence: 1,
    };
    let gestures = vec![Some(dummy_gesture(BuiltinGesture::Fist, 5))];

    // T = 0.0s: First trigger
    let ev1 = dispatcher.update(&hf, &gestures, None, 0.0);
    assert_eq!(ev1.len(), 1);

    // T = 0.1s (100ms later): Before 200ms interval -> should NOT trigger
    let ev2 = dispatcher.update(&hf, &gestures, None, 0.1);
    assert_eq!(ev2.len(), 0);

    // T = 0.25s (250ms later): Exceeded 200ms -> should trigger!
    let ev3 = dispatcher.update(&hf, &gestures, None, 0.25);
    assert_eq!(ev3.len(), 1);
}

#[test]
fn test_action_dispatcher_hand_filter() {
    let rules = vec![GestureActionRule::new(
        "LeftOnlyRule",
        "Peace",
        HandFilter::Left,
        ActionType::TaskView,
        TriggerMode::OnTrigger,
    )];

    let mut dispatcher = ActionDispatcher::new(rules);

    // Right hand makes Peace sign -> should NOT trigger
    let hf_right = HandFrame {
        hands: vec![dummy_hand(Handedness::Right)],
        sequence: 1,
    };
    let gestures = vec![Some(dummy_gesture(BuiltinGesture::Peace, 3))];
    let ev_right = dispatcher.update(&hf_right, &gestures, None, 1.0);
    assert_eq!(ev_right.len(), 0);

    // Left hand makes Peace sign -> SHOULD trigger!
    let hf_left = HandFrame {
        hands: vec![dummy_hand(Handedness::Left)],
        sequence: 2,
    };
    let ev_left = dispatcher.update(&hf_left, &gestures, None, 1.1);
    assert_eq!(ev_left.len(), 1);
    assert_eq!(ev_left[0].action, ActionType::TaskView);
}

#[test]
fn test_action_dispatcher_none_gesture_never_triggers() {
    let rules = vec![GestureActionRule::new(
        "DisabledRule",
        "(None)",
        HandFilter::Any,
        ActionType::MediaPlayPause,
        TriggerMode::OnTrigger,
    )];

    let mut dispatcher = ActionDispatcher::new(rules);
    let hf = HandFrame {
        hands: vec![dummy_hand(Handedness::Right)],
        sequence: 1,
    };
    let gestures = vec![Some(dummy_gesture(BuiltinGesture::ThumbsUp, 5))];

    let ev = dispatcher.update(&hf, &gestures, None, 1.0);
    assert_eq!(ev.len(), 0);
}

#[test]
fn test_bimanual_pinch_zoom_continuous() {
    let rules = vec![GestureActionRule::new(
        "MagnifierZoom",
        "BimanualPinchZoom",
        HandFilter::Both,
        ActionType::ContinuousZoom { mode: actions::dispatcher::ZoomMode::Magnifier },
        TriggerMode::OnTrigger,
    )];

    let mut dispatcher = ActionDispatcher::new(rules);
    let hf = HandFrame {
        hands: vec![dummy_hand(Handedness::Left), dummy_hand(Handedness::Right)],
        sequence: 1,
    };
    let gestures = vec![
        Some(dummy_gesture(BuiltinGesture::Pinch, 3)),
        Some(dummy_gesture(BuiltinGesture::Pinch, 3)),
    ];

    let mut bi_state = gestures::BimanualMotionState {
        both_hands_present: true,
        is_bimanual_pinch: true,
        zoom_ticks: 1, // pulling away -> Zoom In!
        confidence: 0.95,
        ..Default::default()
    };

    // Pulling away -> zoom in tick
    let ev1 = dispatcher.update(&hf, &gestures, Some(&bi_state), 1.0);
    assert_eq!(ev1.len(), 1);
    assert!(ev1[0].gesture_name.contains("Zoom In"));

    // Pushing together -> zoom out tick
    bi_state.zoom_ticks = -1;
    let ev2 = dispatcher.update(&hf, &gestures, Some(&bi_state), 1.05);
    assert_eq!(ev2.len(), 1);
    assert!(ev2[0].gesture_name.contains("Zoom Out"));
}

#[test]
fn test_bimanual_combination_opens_terminal() {
    let rules = vec![GestureActionRule::new(
        "DualHandComboTerminal",
        "LeftFistRightPoint",
        HandFilter::Both,
        ActionType::OpenTerminal,
        TriggerMode::OnTrigger,
    )];

    let mut dispatcher = ActionDispatcher::new(rules);
    let hf = HandFrame {
        hands: vec![dummy_hand(Handedness::Left), dummy_hand(Handedness::Right)],
        sequence: 1,
    };
    let gestures = vec![
        Some(dummy_gesture(BuiltinGesture::Fist, 3)),
        Some(dummy_gesture(BuiltinGesture::Point, 3)),
    ];

    let bi_state = gestures::BimanualMotionState {
        both_hands_present: true,
        left_gesture: Some("Fist".into()),
        right_gesture: Some("Point".into()),
        detected_bimanual_gesture: Some("LeftFistRightPoint".into()),
        confidence: 0.90,
        ..Default::default()
    };

    let ev = dispatcher.update(&hf, &gestures, Some(&bi_state), 1.0);
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].action, ActionType::OpenTerminal);
}

#[test]
fn test_double_clap_and_pause_resume() {
    let rules = vec![GestureActionRule::new(
        "PlayPauseRule",
        "ThumbsUp",
        HandFilter::Any,
        ActionType::MediaPlayPause,
        TriggerMode::OnTrigger,
    )];

    let mut dispatcher = ActionDispatcher::new(rules);
    assert!(dispatcher.is_gesture_control_enabled());

    let hf = HandFrame {
        hands: vec![dummy_hand(Handedness::Left), dummy_hand(Handedness::Right)],
        sequence: 1,
    };
    let gestures = vec![
        Some(dummy_gesture(BuiltinGesture::ThumbsUp, 3)),
        Some(dummy_gesture(BuiltinGesture::ThumbsUp, 3)),
    ];

    // Simulate double-clap state from bimanual tracker
    let clap_state = gestures::BimanualMotionState {
        both_hands_present: true,
        is_double_clap: true,
        detected_bimanual_gesture: Some("DoubleClap".into()),
        confidence: 0.95,
        ..Default::default()
    };

    // First double clap pauses gesture control
    let ev1 = dispatcher.update(&hf, &gestures, Some(&clap_state), 1.0);
    assert!(!dispatcher.is_gesture_control_enabled(), "Double clap should pause gesture control");
    assert!(ev1.iter().any(|e| e.action == ActionType::ToggleGestureControl));

    // While paused, normal rules (like ThumbsUp) must NOT fire
    let normal_state = gestures::BimanualMotionState::default();
    let ev2 = dispatcher.update(&hf, &gestures, Some(&normal_state), 1.5);
    assert!(ev2.is_empty(), "Normal actions must not fire when gesture control is paused");

    // Second double clap resumes gesture control
    let _ev3 = dispatcher.update(&hf, &gestures, Some(&clap_state), 2.0);
    assert!(dispatcher.is_gesture_control_enabled(), "Second double clap should resume gesture control");
}
