//! Reading placed plans into the floor plan view.

use serde_json::json;

use super::{colour_rooms, label_spots, plans_of, points, scene, stair_lines};
use wanderdelve_render::plans::PlanStair;

/// A plan of two floors: a 40 by 20 ft ground floor whose south wall has a 10 ft doorway in its
/// middle, a room over all of it, and stairs up to a floor 12 ft higher.
fn plan() -> serde_json::Value {
    json!({
        "name": "Keep",
        "floors": [
            {"id": "f1", "name": "Ground", "y": 0.0,
             "areas": [[[-20.0, 0.0], [20.0, 0.0], [20.0, -20.0], [-20.0, -20.0]]],
             "walls": [{"from": [-20.0, 0.0], "to": [20.0, 0.0], "width": 2.0,
                        "openings": [{"kind": "doorway", "along": 15.0, "width": 10.0, "height": 8.0}]}],
             "rooms": [{"name": "Hall", "outline": [[-20.0, 0.0], [20.0, 0.0], [20.0, -20.0], [-20.0, -20.0]],
                        "mass": "hall"}]},
            {"id": "f2", "y": 12.0, "areas": [[[-20.0, -10.0], [0.0, -10.0], [0.0, -20.0]]], "walls": [],
             "rooms": [{"name": "Loft", "outline": [[-20.0, -10.0], [0.0, -10.0], [0.0, -20.0]]}]}
        ],
        "connections": [
            {"kind": "stairs", "lower": "f1", "upper": "f2", "foot": [10.0, -15.0], "head": [-8.0, -15.0], "width": 4.0},
            {"kind": "ladder", "lower": "f1", "upper": "f2", "foot": [0.0, 0.0], "head": [0.0, 0.0], "width": 2.0}
        ]
    })
}

#[test]
fn a_placed_plan_is_moved_and_turned_into_the_dungeons_feet_its_walls_split_at_openings() {
    let plans = plans_of(&plan(), "Keep", [100.0, 30.0, 50.0], 90.0);
    assert_eq!(plans.floors.len(), 2);
    let ground = &plans.floors[0];
    assert_eq!(
        (ground.structure.as_str(), ground.name.as_str(), ground.y),
        ("Keep", "Ground", 30.0)
    );
    assert_eq!(plans.floors[1].name, "f2", "a floor with no name goes by its id");
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    // Turned 90°, the plan's x runs along the dungeon's z.
    assert!(
        near(ground.areas[0][0], [100.0, 30.0]),
        "{:?}",
        ground.areas[0][0]
    );
    assert_eq!(ground.walls.len(), 2, "the wall either side of its doorway");
    assert!(near(ground.walls[0][1], [100.0, 45.0]) && near(ground.walls[1][0], [100.0, 55.0]));
    assert_eq!(ground.rooms[0].mass.as_deref(), Some("hall"));
    assert_eq!(plans.stairs.len(), 1, "a ladder isn't drawn as stairs");
    let s = &plans.stairs[0];
    assert_eq!((s.foot[1], s.head[1], s.width), (30.0, 42.0, 4.0));
    let spots = label_spots(&plans);
    assert_eq!(spots[0].0, "Hall");
    assert_eq!(spots[0].1[1], 31.0, "just over its floor");
    assert!(
        points(&plans).iter().any(|p| p[1] == 34.0),
        "the walls' tops are fitted too"
    );
}

#[test]
fn rooms_take_the_colour_of_their_masses_space_and_are_labelled_in_the_scene() {
    let mut plans = plans_of(&plan(), "Keep", [0.0; 3], 0.0);
    let mass: crate::masses::Mass = serde_json::from_value(json!({"id": "hall", "name": "Hall",
        "space": "great-hall", "at": [0.0, 0.0, 0.0], "size": [40.0, 20.0], "height": 20.0}))
    .unwrap();
    colour_rooms(&mut plans, &[mass]);
    let hues: Vec<_> = plans
        .floors
        .iter()
        .flat_map(|f| &f.rooms)
        .map(|r| r.hue)
        .collect();
    assert_eq!(
        hues,
        [Some(0.0), Some(137.508)],
        "the hall's space first, then the loft's own name"
    );
    let drawn = scene(&plans);
    assert_eq!(drawn.labels.len(), 2);
    assert_eq!(drawn.labels[0].info[0], "Keep, Ground");
    assert_eq!(drawn.labels[0].info[2], "800 sq ft");
    assert!(drawn.labels[0].info.contains(&"from mass hall".to_string()));
    assert_eq!(
        drawn.faces.iter().filter(|f| f.label == Some(1)).count(),
        1,
        "the loft's own face"
    );
    assert!(drawn.lines.len() > 2, "the stairs' sides and treads");
}

#[test]
fn stairs_are_two_sides_and_a_tread_for_every_two_feet_they_climb() {
    let s = PlanStair {
        foot: [0.0, 0.0, 0.0],
        head: [0.0, 9.0, -12.0],
        width: 6.0,
    };
    let lines = stair_lines(&s);
    assert_eq!(lines.len(), 2 + 6, "five steps of under 2 ft make six treads");
    assert_eq!(lines[0].0, [-3.0, 0.0, 0.0], "a side half the width out");
    assert_eq!(lines[1].1, [3.0, 9.0, -12.0]);
}
