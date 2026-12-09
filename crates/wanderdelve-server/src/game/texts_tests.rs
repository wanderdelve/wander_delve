//! readables_test.go's and secrets_test.go's tests: reading placed objects, the Library, finding
//! secrets, and discovering locations.

use serde_json::Value;
use wanderdelve_ground::lootables::{Readable, Secret};

use super::Game;
use super::tests::{Conn, at, character, enter, test_world};

/// Ada beside a sign at (100, 200) on main, a grave a long way off, and a secret note.
fn reading() -> (Game, Conn) {
    let mut game = Game::new(test_world(), None).without_ground();
    let sign = Readable {
        id: "obj00001".into(),
        r#type: "sign".into(),
        x: 100.0,
        z: 205.0,
        edge: 1.0,
        text: "Welcome.".into(),
        in_library: true,
        set: "Signs".into(),
        label: "A Sign".into(),
        ..Readable::default()
    };
    let note = Readable {
        id: "obj00002".into(),
        text: "Look under the stone.".into(),
        x: 102.0,
        z: 200.0,
        secret: true,
        ..Readable::default()
    };
    let grave = Readable {
        id: "obj00003".into(),
        text: "Here lies Wren.".into(),
        x: 900.0,
        z: 900.0,
        in_library: true,
        set: "Signs".into(),
        ..Readable::default()
    };
    let t = &mut game.combat.state.texts;
    t.readables.insert("main".into(), vec![sign, note, grave]);
    t.secrets.insert(
        "main".into(),
        vec![Secret {
            id: "obj00002".into(),
            r#type: "note".into(),
            x: 102.0,
            z: 200.0,
            counted: true,
            ..Secret::default()
        }],
    );
    let (_, mut a) = enter(
        &mut game,
        wanderdelve_protocol::rails::Character {
            position: at("main", 100.0, 200.0),
            ..character(1, "Ada")
        },
    );
    let heard = a.heard();
    assert_eq!(
        of_type(&heard, "readables")[0]["readables"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(of_type(&heard, "secrets")[0]["secrets"][0]["found"], false);
    (game, a)
}

fn of_type(heard: &[Value], t: &str) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == t).cloned().collect()
}

#[test]
fn reading_a_sign_shows_it_and_keeps_it_in_the_library() {
    let (mut game, mut a) = reading();
    game.read_object(1, "read:obj00001");
    let shown = of_type(&a.heard(), "readText");
    assert_eq!(
        (&shown[0]["text"], &shown[0]["look"]),
        (&Value::from("Welcome."), &Value::from("parchment"))
    );
    game.read_object(1, "read:obj00003");
    let heard = a.heard();
    assert_eq!(
        of_type(&heard, "log")[0]["text"],
        "You're too far away to read that."
    );
    game.read_object(1, "read:nope");
    assert_eq!(of_type(&a.heard(), "log")[0]["text"], "You can't read that.");
    game.send_library(1);
    let lib = &of_type(&a.heard(), "library")[0];
    assert_eq!(lib["readables"][0]["readable"], "object:main:obj00001");
    assert_eq!(
        (&lib["sets"][0]["read"], &lib["sets"][0]["of"]),
        (&Value::from(1), &Value::from(2))
    );
}

#[test]
fn reading_a_secret_note_finds_it_once() {
    let (mut game, mut a) = reading();
    game.read_object(1, "read:obj00002");
    assert_eq!(of_type(&a.heard(), "secretFound")[0]["id"], "obj00002");
    game.read_object(1, "read:obj00002");
    assert!(of_type(&a.heard(), "secretFound").is_empty());
    game.send_found_secrets(1);
    let zones = &of_type(&a.heard(), "foundSecrets")[0]["zones"];
    assert_eq!(
        (&zones[0]["found"], &zones[0]["of"]),
        (&Value::from(1), &Value::from(1))
    );
    assert_eq!(
        zones[0]["secrets"][0]["readable"]["text"],
        "Look under the stone."
    );
}

#[test]
fn a_location_is_discovered_once() {
    let (mut game, mut a) = reading();
    assert!(game.check_location(1, "loc1", "The Old Mill"));
    let shown = &of_type(&a.heard(), "discovered")[0];
    assert_eq!(
        (&shown["locations"][0], &shown["name"]),
        (&Value::from("loc1"), &Value::from("The Old Mill"))
    );
    assert!(!game.check_location(1, "loc1", "The Old Mill"));
    assert!(a.heard().is_empty());
}
