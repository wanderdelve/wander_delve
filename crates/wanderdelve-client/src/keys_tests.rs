use std::collections::BTreeMap;

use egui::{Key, Modifiers};

use crate::keys::{ACTIONS, BAR_COUNT, BAR_SLOTS, Bound, KeyBindings, combo_of, is_modifier, label_of};

#[test]
fn combos_name_the_modifiers_then_the_key_where_it_sits() {
    assert_eq!(combo_of(Key::W, Modifiers::NONE).unwrap(), "KeyW");
    assert_eq!(combo_of(Key::Num1, Modifiers::SHIFT).unwrap(), "Shift+Digit1");
    let held = Modifiers {
        ctrl: true,
        alt: true,
        ..Modifiers::NONE
    };
    assert_eq!(combo_of(Key::Equals, held).unwrap(), "Ctrl+Alt+Equal");
    assert_eq!(combo_of(Key::F5, Modifiers::NONE).unwrap(), "F5");
    assert_eq!(combo_of(Key::Escape, Modifiers::NONE), None);
}

#[test]
fn modifiers_on_their_own_wait_for_a_key() {
    for key in [Key::ShiftLeft, Key::ControlRight, Key::AltLeft, Key::SuperLeft] {
        assert!(is_modifier(key), "{key:?}");
    }
    assert!(!is_modifier(Key::Num1));
    assert!(!is_modifier(Key::Escape));
}

#[test]
fn labels_read_as_people_say_them() {
    assert_eq!(label_of("KeyW"), "W");
    assert_eq!(label_of("Shift+Digit1"), "Shift 1");
    assert_eq!(label_of("Alt+Minus"), "Alt -");
    assert_eq!(label_of("Numpad4"), "Num 4");
    assert_eq!(label_of("Space"), "Space");
    assert_eq!(label_of(""), "");
}

#[test]
fn the_actions_are_the_browser_clients_and_key_settings() {
    assert_eq!(ACTIONS.len(), 30 + 19 + BAR_COUNT * BAR_SLOTS);
    let keys = KeyBindings::default();
    assert_eq!(keys.key_of("forward"), "KeyW");
    assert_eq!(keys.key_of("keySettings"), "KeyK");
    assert_eq!(keys.key_of("bar1.1"), "Digit1");
    assert_eq!(keys.key_of("bar2.12"), "Shift+Equal");
    assert_eq!(keys.key_of("bar3.10"), "Alt+Digit0");
    assert_eq!(keys.key_of("bar4.1"), "");
    assert_eq!(keys.key_of("markMenu"), "Ctrl+Backquote");
    assert_eq!(keys.key_of("mark.9"), "Ctrl+Digit9");
    assert_eq!(keys.key_of("mark.skull"), "Ctrl+Shift+Digit1");
    assert_eq!(keys.key_of("mark.flame"), "Ctrl+Shift+Digit6");
    assert_eq!(keys.key_of("mark.attack"), "");
    assert_eq!(keys.key_of("nothing"), "");
}

#[test]
fn binding_a_taken_key_takes_it_from_the_other_action() {
    let mut keys = KeyBindings::default();
    let bound = keys.bind("jump", "KeyW");
    assert_eq!(
        bound,
        Bound::Bound {
            moved_from: ACTIONS.iter().find(|a| a.id == "forward")
        }
    );
    assert_eq!(keys.key_of("jump"), "KeyW");
    assert_eq!(keys.key_of("forward"), "");
    assert_eq!(keys.action_for("KeyW").unwrap().id, "jump");
    assert_eq!(keys.action_for("Space"), None);
}

#[test]
fn escape_and_unknown_actions_never_bind() {
    let mut keys = KeyBindings::default();
    assert_eq!(keys.bind("jump", "Shift+Escape"), Bound::Refused);
    assert_eq!(keys.bind("fly", "KeyF"), Bound::Refused);
    assert_eq!(keys.bind("jump", ""), Bound::Refused);
    assert!(keys.changes().is_empty());
}

#[test]
fn only_changes_are_kept_and_resets_drop_them() {
    let mut keys = KeyBindings::default();
    keys.bind("map", "KeyH");
    keys.clear("bags");
    keys.bind("jump", "Space");
    let kept: Vec<_> = keys
        .changes()
        .iter()
        .map(|(a, k)| (a.as_str(), k.as_str()))
        .collect();
    assert_eq!(kept, [("bags", ""), ("map", "KeyH")]);

    keys.reset("map");
    assert_eq!(keys.key_of("map"), "KeyM");
    assert!(keys.is_default("map"));
    keys.reset_all();
    assert!(keys.changes().is_empty());
}

#[test]
fn kept_changes_for_actions_there_arent_are_dropped() {
    let changes = BTreeMap::from([
        ("map".to_owned(), "KeyH".to_owned()),
        ("teleport".to_owned(), "KeyT".to_owned()),
    ]);
    let keys = KeyBindings::with_changes(changes);
    assert_eq!(keys.changes().len(), 1);
    assert_eq!(keys.key_of("map"), "KeyH");
}
