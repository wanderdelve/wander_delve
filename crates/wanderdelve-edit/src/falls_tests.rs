use std::path::Path;

use serde_json::json;
use wanderdelve_source::grid::Water;

use super::Editing;
use crate::ops::Op;
use crate::river::River;

/// Adds falls to the "bio" package in `installed`: plunges 10 and 40 ft high, a fan, and a piece.
fn falls(installed: &Path) {
    let folder = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&folder).unwrap();
    for (id, tags, height) in [
        ("low", ["water", "waterfall", "plunge"], 10.0),
        ("high", ["water", "waterfall", "plunge"], 40.0),
        ("wide", ["water", "waterfall", "fan"], 10.0),
        ("spray", ["water", "waterfall", "mist"], 8.0),
        ("rock", ["stone", "grey", "plunge"], 12.0),
    ] {
        let file = format!("{id}.object.json");
        let meta = json!({"name": id, "collection": "falls", "tags": tags, "file": file});
        std::fs::write(folder.join(format!("{id}.json")), meta.to_string()).unwrap();
        let object = json!({"name": id, "height": height, "parts": []});
        std::fs::write(folder.join(file), object.to_string()).unwrap();
    }
}

/// Flat ground at 10 ft with a channel 8 ft down, dropping to a pond at -10 ft from x = 1024.
pub(crate) fn stepped(editing: &mut Editing) {
    editing.terrain().edit(|g| {
        for gz in 96..=160 {
            for gx in 0..=200 {
                if gx >= 128 {
                    g.set_height(gx, gz, -80);
                } else if (120..=136).contains(&gz) {
                    g.set_height(gx, gz, 8);
                }
            }
        }
        for sz in 12..20 {
            for sx in 16..25 {
                let pond = Water {
                    kind: 3,
                    level: -40,
                    wet: u64::MAX,
                };
                g.set_water(sx, sz, pond);
            }
        }
        vec![]
    });
}

#[test]
fn a_fall_is_the_one_nearest_the_drop_scaled_to_it_where_the_river_lands() {
    let (dir, installed) = crate::surface_tests::package();
    falls(&installed);
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let objects = editing.objects().unwrap();
    assert_eq!(objects.fall_shapes(), ["fan", "plunge"]);
    let kind = |drop: f64| objects.fall_for("plunge", drop).unwrap();
    assert_eq!((kind(12.0).kind.as_str(), kind(12.0).scale), ("bio:low", 1.2));
    assert_eq!((kind(25.0).kind.as_str(), kind(25.0).scale), ("bio:high", 0.63));

    stepped(&mut editing);
    let river: River = serde_json::from_value(json!({
        "points": [[300, 1024], [1100, 1024]], "reach": 60, "level": 4
    }))
    .unwrap();
    assert!(
        editing
            .fall_at(&river, "curtain")
            .unwrap_err()
            .contains("there's fan, plunge")
    );
    editing.apply(&Op::River(river.clone())).unwrap();
    let fall = editing.fall_at(&river, "plunge").unwrap();
    let fall = editing.place_object(fall).unwrap();
    assert_eq!(
        (fall.kind.as_str(), fall.scale, fall.turn),
        ("bio:low", 1.4, 90.0)
    );
    assert_eq!((fall.y(), fall.z()), (Some(-10.0), 1024.0));
    assert!(fall.x() > 1024.0 && fall.x() < 1050.0, "{}", fall.x());
    assert_eq!(editing.objects_near([fall.x(), fall.z()], 10.0).len(), 1);

    let level = River {
        points: vec![[300.0, 1024.0], [800.0, 1024.0]],
        ..river
    };
    assert!(
        editing
            .fall_at(&level, "plunge")
            .unwrap_err()
            .contains("doesn't drop")
    );
}
