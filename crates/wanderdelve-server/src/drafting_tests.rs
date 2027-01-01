use serde_json::json;
use wanderdelve_source::land::Land;
use wanderdelve_world::masses::{Mark, Mass};

use super::{Asked, draft};

fn mass(v: serde_json::Value) -> Mass {
    serde_json::from_value(v).unwrap()
}

fn mark(id: &str, kind: &str, a: &str, pa: [f64; 3], b: &str, pb: [f64; 3]) -> Mark {
    serde_json::from_value(json!({"id": id, "kind": kind,
        "from": {"mass": a, "at": pa}, "to": {"mass": b, "at": pb}}))
    .unwrap()
}

#[test]
fn the_server_drafts_a_dungeons_structure_and_cave_masses_as_the_editor_does() {
    // A hall and a tower on the ground, and two caverns under a hill 200 ft high, a door between
    // each pair, and a door from the hall down to the first cavern.
    let masses = vec![
        mass(
            json!({"id": "hall", "name": "Keep", "space": "hall", "at": [0, 0, 0], "size": [40, 20], "height": 16}),
        ),
        mass(
            json!({"id": "tower", "name": "Keep", "space": "tower", "at": [32, 0, 0], "size": [20, 20], "height": 16}),
        ),
        mass(
            json!({"id": "den", "name": "Den", "type": "cave", "at": [900, 8, 800], "size": [80, 60], "height": 32}),
        ),
        mass(
            json!({"id": "pit", "name": "Pit", "type": "cave", "at": [1010, 8, 800], "size": [40, 40], "height": 24}),
        ),
    ];
    let marks = vec![
        mark(
            "hall-tower",
            "door",
            "hall",
            [19.0, 0.0, 0.0],
            "tower",
            [23.0, 0.0, 0.0],
        ),
        mark(
            "den-pit",
            "door",
            "den",
            [940.0, 8.0, 800.0],
            "pit",
            [990.0, 8.0, 800.0],
        ),
        mark(
            "hall-den",
            "door",
            "hall",
            [0.0, 0.0, -10.0],
            "den",
            [860.0, 8.0, 800.0],
        ),
    ];
    let mut land = Land::new("deep").unwrap();
    let hill = |_: f64, _: f64| Some(200.0);
    let asked = Asked {
        wall: 2.0,
        usual: "Keep",
        net: "warren",
        seed: 1,
        density: 0.3,
    };
    let made = draft(&mut land, &hill, &masses, &marks, &asked).unwrap();
    assert_eq!(made.plans.len(), 1, "{}", made.said());
    let plan = &made.plans[0].plan;
    assert!(
        !plan["floors"][0]["areas"].as_array().unwrap().is_empty(),
        "{plan}"
    );
    assert!(land.caves.get("warren").is_some(), "its cave network's carved");
    for id in ["den", "pit"] {
        assert!(land.records.get("cave-points", id).is_some(), "a point for {id}");
    }
    assert_eq!(
        made.caves["passages"].as_array().map(Vec::len),
        Some(1),
        "{}",
        made.said()
    );
    assert_eq!(
        made.joins,
        vec!["hall-den".to_string()],
        "the join to the keep is left to lay"
    );

    // With no cave masses, no network.
    let mut bare = Land::new("bare").unwrap();
    let made = draft(&mut bare, &hill, &masses[..2], &marks[..1], &asked).unwrap();
    assert!(made.caves.is_null() && bare.caves.get("warren").is_none());
}
