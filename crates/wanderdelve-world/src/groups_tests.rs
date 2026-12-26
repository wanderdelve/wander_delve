//! A group's difficulty, what makes one unable to be, and the names groups and patrols get.

use serde_json::{Map, json};

use crate::groups::{Difficulty, Group, name_stem};

fn group() -> Group {
    Group {
        id: "hall-1".into(),
        name: "Hall 1".into(),
        named: false,
        masses: vec!["hall".into()],
        at: [10.0, 0.0, 20.0],
        radius: 30.0,
        difficulty: Difficulty::Hard,
        tags: vec!["wolves".into(), "swarm".into()],
        path: Vec::new(),
        note: None,
        rest: Map::new(),
    }
}

#[test]
fn a_difficulty_is_one_of_four_words() {
    assert_eq!(Difficulty::named(" deadly "), Ok(Difficulty::Deadly));
    let why = Difficulty::named("brutal").unwrap_err();
    assert!(why.contains("easy, normal, hard or deadly"), "{why}");
    assert_eq!(Difficulty::default(), Difficulty::Normal);
}

#[test]
fn a_group_keeps_what_it_is_as_its_record_says() {
    let g = group();
    let v = serde_json::to_value(&g).unwrap();
    assert_eq!(
        v,
        json!({"id": "hall-1", "name": "Hall 1", "masses": ["hall"], "at": [10.0, 0.0, 20.0],
            "radius": 30.0, "difficulty": "hard", "tags": ["wolves", "swarm"]})
    );
    assert_eq!(serde_json::from_value::<Group>(v).unwrap(), g);
    assert!(!g.is_patrol());
}

#[test]
fn a_patrol_is_a_group_with_a_path() {
    let g = Group {
        path: vec![[50.0, 0.0, 20.0], [50.0, 0.0, 60.0]],
        ..group()
    };
    assert!(g.is_patrol());
    assert_eq!(
        g.points(),
        vec![[10.0, 0.0, 20.0], [50.0, 0.0, 20.0], [50.0, 0.0, 60.0]]
    );
}

#[test]
fn a_group_needs_a_name_numbers_and_a_radius() {
    assert_eq!(group().refusal(), None);
    let nameless = Group {
        name: " ".into(),
        ..group()
    };
    assert!(nameless.refusal().unwrap().contains("name"));
    let lost = Group {
        path: vec![[f64::NAN, 0.0, 0.0]],
        ..group()
    };
    assert!(lost.refusal().unwrap().contains("numbers"));
    let tight = Group {
        radius: 0.0,
        ..group()
    };
    assert!(tight.refusal().unwrap().contains("radius"));
}

#[test]
fn a_group_is_named_for_its_mass_and_a_patrol_for_its_ends() {
    assert_eq!(name_stem(false, &["Courtyard"]), "Courtyard");
    assert_eq!(name_stem(false, &[]), "Group");
    assert_eq!(name_stem(true, &[]), "Patrol");
    assert_eq!(name_stem(true, &["Hall"]), "Hall patrol");
    assert_eq!(name_stem(true, &["Chapel", "Barracks"]), "Chapel-barracks patrol");
    assert_eq!(
        name_stem(true, &["Chapel", "Hall", "Barracks"]),
        "Chapel-barracks patrol"
    );
    assert_eq!(name_stem(true, &["Chapel", "Hall", "Chapel"]), "Chapel patrol");
    let wide = ["Chapel", "Hall", "Stair", "Barracks"];
    assert_eq!(name_stem(true, &wide), "Wide patrol");
}
