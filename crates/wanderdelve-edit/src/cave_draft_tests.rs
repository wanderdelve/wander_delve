use serde_json::{Value, json};
use wanderdelve_ground::joins::Into;

use crate::Editing;
use crate::cave_draft::shape_for;
use crate::cave_ops::POINT;
use crate::graph::{SectionChange, SpaceChange};
use crate::masses::{MarkChange, MarkEnd, MarkKind, MassChange, MassType};

/// The hills in a flow, with the hill east of 800 raised to 50 ft and the ground past it at 10, and
/// masses in it: caves Den, under the hill, Pit beside it and Below under Den, and surface Yard
/// east of the hill.
fn flow() -> (tempfile::TempDir, Editing) {
    let dir = crate::cli_tests::hills();
    let mut e = crate::testing::in_flow(dir.path(), "Warren");
    for x in 101..=135 {
        for z in 90..=125 {
            e.set_height((x, z), 200);
        }
    }
    e.end_stroke();
    e.add_graph_section("Deep", &SectionChange::default()).unwrap();
    e.add_graph_space("deep", "Den", &SpaceChange::default()).unwrap();
    let mass = |kind: MassType, at: [f64; 3], size: [f64; 2], height: f64| MassChange {
        kind: Some(kind),
        at: Some(at.to_vec()),
        size: Some(size),
        height: (kind != MassType::Surface).then_some(height),
        ..MassChange::default()
    };
    let den = MassChange {
        space: Some("den".into()),
        ..mass(MassType::Cave, [900.0, 8.0, 800.0], [80.0, 60.0], 32.0)
    };
    e.add_mass("Den", &den).unwrap();
    e.add_mass(
        "Pit",
        &mass(MassType::Cave, [1010.0, 8.0, 800.0], [40.0, 40.0], 24.0),
    )
    .unwrap();
    e.add_mass(
        "Below",
        &mass(MassType::Cave, [900.0, -40.0, 800.0], [48.0, 48.0], 20.0),
    )
    .unwrap();
    e.add_mass(
        "Yard",
        &mass(MassType::Surface, [1110.0, 0.0, 800.0], [30.0, 30.0], 0.0),
    )
    .unwrap();
    let end = |mass: &str, at: [f64; 3]| MarkEnd {
        mass: mass.into(),
        at,
    };
    let mark = |kind| MarkChange {
        kind: Some(kind),
        ..MarkChange::default()
    };
    let marks = [
        (
            end("den", [940.0, 8.0, 800.0]),
            end("pit", [990.0, 8.0, 800.0]),
            MarkKind::Door,
        ),
        (
            end("den", [900.0, 8.0, 790.0]),
            end("below", [900.0, -20.0, 790.0]),
            MarkKind::Hole,
        ),
        (
            end("yard", [1096.0, 10.0, 800.0]),
            end("pit", [1030.0, 8.0, 800.0]),
            MarkKind::Stairs,
        ),
    ];
    for (from, to, kind) in marks {
        e.add_mark(from, to, &mark(kind)).unwrap();
    }
    e.end_stroke();
    (dir, e)
}

fn draft(e: &mut Editing) -> Result<Value, String> {
    let done = e.cave_op(&json!({"op": "caveDraft", "net": "warren"}));
    e.end_stroke();
    done
}

/// The air over (x, z), [floor, roof] each, feet.
fn spans(e: &Editing, x: f64, z: f64) -> Vec<[f64; 2]> {
    let caves = &e.package.lands["main"].caves;
    wanderdelve_ground::baking::Network::of(&caves.get("warren").unwrap().voxels)
        .spans_at(x, z)
        .iter()
        .map(|s| [s.floor as f64, s.ceiling as f64])
        .collect()
}

#[test]
fn a_flows_cave_masses_draft_into_caverns_joined_as_their_markings_say() {
    let (_dir, mut e) = flow();
    let done = draft(&mut e).unwrap();
    let shapes = &done["caverns"];
    assert_eq!(
        shapes[0],
        json!({"mass": "below", "shape": shape_for([48.0, 20.0, 48.0])})
    );
    assert_eq!(shapes[1]["shape"], shape_for([80.0, 32.0, 60.0]));
    assert_eq!(done["passages"].as_array().unwrap().len(), 1, "{done}");
    assert_eq!(done["passages"][0]["style"], "winding");
    assert_eq!(done["passages"][0]["found"], true);
    assert_eq!(done["shafts"], json!(["den-below"]));
    assert_eq!(done["unsettled"], json!([]), "{done}");
    // Each cavern's air is there, and the shaft runs from Below's roof up into Den.
    for (x, y) in [(900.0, 8.0), (1010.0, 8.0), (880.0, -40.0)] {
        let air = spans(&e, x, 810.0);
        assert!(
            air.iter().any(|[f, r]| *f <= y + 4.0 && *r > y + 8.0),
            "at {x}: {air:?}"
        );
    }
    let shaft = spans(&e, 900.0, 790.0);
    assert!(shaft.iter().any(|[f, r]| *f <= -24.0 && *r >= 12.0), "{shaft:?}");
    // Each is a cave point, with its mass's graph space.
    let land = &e.package.lands["main"];
    let den = land.records.get(POINT, "den").unwrap();
    assert_eq!(
        (den["net"].clone(), den["space"].clone()),
        (json!("warren"), json!("den"))
    );
    assert!(land.records.get(POINT, "below").unwrap().get("space").is_none());
    // Yard's stairs open onto it from Pit.
    let joins = e.cave_joins();
    assert_eq!(joins.len(), 1);
    assert_eq!(joins[0].ends[0].into, Into::Open(true));
    assert_eq!(done["joins"], json!([{"mark": "yard-pit", "join": joins[0].id}]));
    assert!(
        draft(&mut e)
            .unwrap_err()
            .contains("there's a cave warren already")
    );
}

#[test]
fn a_cave_mass_drafts_in_the_shape_it_names() {
    let (_dir, mut e) = flow();
    let named = MassChange {
        cavern: Some("cathedral".into()),
        ..MassChange::default()
    };
    e.change_mass("den", &named).unwrap();
    let wrong = MassChange {
        cavern: Some("teacup".into()),
        ..MassChange::default()
    };
    assert!(
        e.change_mass("den", &wrong)
            .unwrap_err()
            .contains("no cavern shape teacup")
    );
    let done = draft(&mut e).unwrap();
    assert_eq!(done["caverns"][1], json!({"mass": "den", "shape": "cathedral"}));
}

#[test]
fn shapes_are_picked_by_their_proportions() {
    assert_eq!(shape_for([96.0, 40.0, 80.0]), "dome");
    assert_eq!(shape_for([40.0, 20.0, 240.0]), "track");
    assert_eq!(shape_for([56.0, 96.0, 56.0]), "shaft");
}

#[test]
fn a_door_from_a_cave_mass_to_a_structures_drafts_a_join_from_its_doorway() {
    let dir = crate::cli_tests::hills();
    let mut e = crate::testing::in_flow(dir.path(), "Warren");
    for x in 101..=135 {
        for z in 90..=125 {
            e.set_height((x, z), 200);
        }
    }
    e.end_stroke();
    let den = MassChange {
        kind: Some(MassType::Cave),
        at: Some(vec![900.0, 8.0, 800.0]),
        size: Some([80.0, 60.0]),
        height: Some(32.0),
        ..MassChange::default()
    };
    e.add_mass("Den", &den).unwrap();
    let cellar = MassChange {
        kind: Some(MassType::Structure),
        at: Some(vec![972.0, 18.0, 800.0]),
        size: Some([24.0, 24.0]),
        height: Some(11.0),
        ..MassChange::default()
    };
    e.add_mass("Cellar", &cellar).unwrap();
    let end = |mass: &str, at: [f64; 3]| MarkEnd {
        mass: mass.into(),
        at,
    };
    let door = MarkChange {
        kind: Some(MarkKind::Door),
        ..MarkChange::default()
    };
    e.add_mark(
        end("den", [940.0, 8.0, 800.0]),
        end("cellar", [960.0, 18.0, 800.0]),
        &door,
    )
    .unwrap();
    // Unsettled till a structure stands there.
    let said = e.cave_op(&json!({"op": "caveDraft", "net": "warren"})).unwrap();
    e.end_stroke();
    assert!(
        said["unsettled"][0]["why"]
            .as_str()
            .unwrap()
            .contains("draft the structures first"),
        "{said}"
    );
    e.cave_op(&json!({"op": "caveRemove", "net": "warren"})).unwrap();
    e.end_stroke();
    let Value::Object(house) = json!({"id": "house", "version": 1, "name": "House", "foundation": "solid", "floors": [
        {"id": "ground", "y": 0, "height": 11, "areas": [[[0, 0], [24, 0], [24, 24], [0, 24]]],
         "walls": [{"from": [0, 24], "to": [0, 0], "openings": [{"kind": "doorway", "along": 12, "width": 6, "height": 8}]}]}]})
    else {
        unreachable!()
    };
    e.package.records.insert("structures", "house", house).unwrap();
    let Value::Object(placed) = json!({"id": "home", "structure": "house", "at": [960, 18, 788], "turn": 0})
    else {
        unreachable!()
    };
    let land = e.package.lands.get_mut("main").unwrap();
    land.records.insert("placed-structures", "home", placed).unwrap();
    e.show_structures();
    let done = draft(&mut e).unwrap();
    assert_eq!(done["unsettled"], json!([]), "{done}");
    let joins = e.cave_joins();
    assert_eq!(joins[0].ends[0].into, Into::Structure("home".into()));
    assert_eq!(joins[0].nets().collect::<Vec<_>>(), ["warren"]);
}
