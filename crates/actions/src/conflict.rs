//! Conflict detection engine for gesture rules and custom gesture templates.

use crate::dispatcher::{GestureActionRule, HandFilter, TriggerMode};
use gestures::{compute_template_similarity, CustomGestureTemplate};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappingConflict {
    pub rule_a_id: String,
    pub rule_a_name: String,
    pub rule_b_id: String,
    pub rule_b_name: String,
    pub gesture_name: String,
    pub severity: ConflictSeverity,
    pub message: String,
    pub resolution_hint: String,
}

/// Detect conflicting gesture-to-action rules and ambiguous custom templates.
pub fn detect_rule_conflicts(
    rules: &[GestureActionRule],
    custom_templates: &[CustomGestureTemplate],
    active_profile: &str,
) -> Vec<MappingConflict> {
    let mut conflicts = Vec::new();

    // 1. Check pairwise rule collisions
    for i in 0..rules.len() {
        let a = &rules[i];
        if !a.enabled || a.gesture_name == "(None)" || a.gesture_name == "None" || a.gesture_name.is_empty() {
            continue;
        }

        // Check profile match
        let a_in_profile = a.profile_id.is_empty() || active_profile.is_empty() || a.profile_id == active_profile;
        if !a_in_profile {
            continue;
        }

        for j in (i + 1)..rules.len() {
            let b = &rules[j];
            if !b.enabled || b.gesture_name == "(None)" || b.gesture_name == "None" || b.gesture_name.is_empty() {
                continue;
            }

            let b_in_profile = b.profile_id.is_empty() || active_profile.is_empty() || b.profile_id == active_profile;
            if !b_in_profile {
                continue;
            }

            // Same gesture?
            let same_gesture = a.gesture_name == b.gesture_name
                || (a.gesture_name == "OkSign" && b.gesture_name == "Pinch")
                || (a.gesture_name == "Pinch" && b.gesture_name == "OkSign");

            // Hand overlap: HandFilter::Both only overlaps with another HandFilter::Both
            let hand_overlap = if a.hand == HandFilter::Both || b.hand == HandFilter::Both {
                a.hand == b.hand
            } else {
                a.hand == HandFilter::Any || b.hand == HandFilter::Any || a.hand == b.hand
            };

            if same_gesture && hand_overlap {
                let is_continuous_clash = matches!(a.trigger_mode, TriggerMode::RepeatWhileHeld { .. })
                    && matches!(b.trigger_mode, TriggerMode::RepeatWhileHeld { .. });

                let (sev, msg, hint) = if is_continuous_clash {
                    (
                        ConflictSeverity::Error,
                        format!("Multiple continuous repeating actions assigned to '{}' on the same hand.", a.gesture_name),
                        "Change one rule's hand to Left or Right, or choose a different gesture.".into(),
                    )
                } else {
                    (
                        ConflictSeverity::Warning,
                        format!("'{}' is assigned to both '{}' and '{}' in profile '{}'.", a.gesture_name, a.name, b.name, if active_profile.is_empty() { "General" } else { active_profile }),
                        "Assign one to a different hand (e.g. Left Hand), or use a different gesture.".into(),
                    )
                };

                conflicts.push(MappingConflict {
                    rule_a_id: a.id.clone(),
                    rule_a_name: a.name.clone(),
                    rule_b_id: b.id.clone(),
                    rule_b_name: b.name.clone(),
                    gesture_name: a.gesture_name.clone(),
                    severity: sev,
                    message: msg,
                    resolution_hint: hint,
                });
            }
        }
    }

    // 2. Check Custom Gesture Template Similarity
    for i in 0..custom_templates.len() {
        for j in (i + 1)..custom_templates.len() {
            let sim = compute_template_similarity(
                &custom_templates[i].feature_vector,
                &custom_templates[j].feature_vector,
            );
            if sim > 0.88 {
                conflicts.push(MappingConflict {
                    rule_a_id: custom_templates[i].name.clone(),
                    rule_a_name: custom_templates[i].name.clone(),
                    rule_b_id: custom_templates[j].name.clone(),
                    rule_b_name: custom_templates[j].name.clone(),
                    gesture_name: format!("{:.0}% similarity", sim * 100.0),
                    severity: ConflictSeverity::Warning,
                    message: format!(
                        "Custom gestures '{}' and '{}' are very similar ({:.0}% match).",
                        custom_templates[i].name, custom_templates[j].name, sim * 100.0
                    ),
                    resolution_hint: "Re-record one gesture with a more distinct finger pose.".into(),
                });
            }
        }
    }

    conflicts
}
