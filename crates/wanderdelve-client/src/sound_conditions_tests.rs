//! Which of an ability's sounds play here.

use serde_json::json;
use wanderdelve_protocol::messages::ShownStatus;

use crate::looks::SoundLook;
use crate::sound_conditions::{Facts, heard, holds, sounds_heard, stacks_from};

fn sound(v: serde_json::Value) -> SoundLook {
    serde_json::from_value(v).unwrap()
}

fn facts(mine: bool) -> Facts {
    Facts {
        mine,
        on_self: [("fury".to_string(), 2)].into(),
        on_target: [("marked".to_string(), 1)].into(),
        resources: [("rage".to_string(), 30.0)].into(),
        max: [("rage".to_string(), 100.0)].into(),
    }
}

#[test]
fn statuses_count_only_the_casters_own() {
    let held = [
        ShownStatus {
            status: "fury".into(),
            from: 1,
            stacks: 2,
            ..Default::default()
        },
        ShownStatus {
            status: "calm".into(),
            from: 1,
            stacks: 0,
            ..Default::default()
        },
        ShownStatus {
            status: "fury".into(),
            from: 9,
            stacks: 5,
            ..Default::default()
        },
    ];
    let stacks = stacks_from(&held, 1);
    assert_eq!(stacks.get("fury"), Some(&2));
    assert_eq!(stacks.get("calm"), Some(&1));
    assert_eq!(stacks.len(), 2);
}

#[test]
fn conditions_read_statuses_resources_not_and_any_of() {
    let f = facts(true);
    assert!(holds(&json!({"status": "fury"}), &f));
    assert!(holds(&json!({"status": "fury", "stacks": 2}), &f));
    assert!(!holds(&json!({"status": "fury", "stacks": 3}), &f));
    assert!(holds(&json!({"status": "marked", "on": "target"}), &f));
    assert!(!holds(&json!({"status": "marked"}), &f));
    assert!(holds(&json!({"not": {"status": "calm"}}), &f));
    assert!(holds(
        &json!({"anyOf": [{"status": "calm"}, {"status": "fury"}]}),
        &f
    ));
    assert!(!holds(&json!({"anyOf": []}), &f));
    assert!(holds(&json!({"resource": "rage", "above": 20, "below": 40}), &f));
    assert!(!holds(&json!({"resource": "rage", "above": 30}), &f));
    assert!(holds(
        &json!({"resource": "rage", "percent": true, "below": 31}),
        &f
    ));
    assert!(!holds(&json!({"resource": "mana", "below": 100}), &f));
    let empty = Facts {
        max: Default::default(),
        ..f.clone()
    };
    assert!(!holds(
        &json!({"resource": "rage", "percent": true, "below": 100}),
        &empty
    ));
    assert!(holds(&json!({}), &f));
}

#[test]
fn the_caster_hears_theirs_and_others_theirs() {
    let plain = sound(json!({"sound": "a", "when": "cast"}));
    let mine = sound(json!({"sound": "b", "when": "cast", "ifMine": [{"resource": "rage", "above": 10}]}));
    let others = sound(json!({"sound": "c", "when": "cast", "ifNotMine": []}));
    let both = sound(json!({"sound": "d", "when": "cast", "if": [{"status": "fury"}]}));
    for s in [&plain, &mine, &both] {
        assert!(heard(s, &facts(true)), "{}", s.sound.sound);
    }
    assert!(!heard(&others, &facts(true)));
    assert!(heard(&others, &facts(false)));
    assert!(!heard(&mine, &facts(false)));
    let kept = sounds_heard(&[plain, mine, others, both], &facts(true));
    let names: Vec<&str> = kept.iter().map(|s| s.sound.sound.as_str()).collect();
    assert_eq!(names, ["a", "b", "d"]);
    assert!(kept.iter().all(|s| !s.conditional()));
}
