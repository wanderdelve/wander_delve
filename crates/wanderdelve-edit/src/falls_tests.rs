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

/// Adds a step cascade whose water falls 12 ft to the "bio" package in `installed`, in two variants 8 ft wide,
/// and with `wide`, two 24 ft wide too.
fn steps(installed: &Path, wide: bool) {
    let folder = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&folder).unwrap();
    let mut kinds = vec![("stepa", "step", 8.0), ("stepb", "step", 8.0)];
    if wide {
        kinds.extend([("widea", "wide", 24.0), ("wideb", "wide", 24.0)]);
    }
    for (id, set, across) in kinds {
        let file = format!("{id}.object.json");
        let meta = json!({"name": id, "collection": "falls", "set": set, "file": file,
            "tags": ["water", "waterfall", "step"]});
        std::fs::write(folder.join(format!("{id}.json")), meta.to_string()).unwrap();
        // Its water falls 12 ft, though a stone on its lip stands a foot higher.
        let water = json!({"type": "flowingSurface", "size": [across, 12.0, 4.0], "at": [0.0, 6.0, 0.0],
            "strips": [[[0.0, 6.0, -2.0, across], [0.0, -6.0, 2.0, across]]]});
        let object = json!({"name": id, "height": 13.0, "step": [across, 0.0, 0.0], "pieces": [water]});
        std::fs::write(folder.join(file), object.to_string()).unwrap();
    }
}

/// The row of step cascades at the foot of a river down the channel `stepped` cuts.
fn step_row(wide: bool) -> Vec<wanderdelve_source::placements::Placement> {
    let (dir, installed) = crate::surface_tests::package();
    steps(&installed, wide);
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    stepped(&mut editing);
    let river: River = serde_json::from_value(json!({
        "points": [[300, 1024], [1100, 1024]], "reach": 60, "level": 4
    }))
    .unwrap();
    editing.fall_at(&river, "step").unwrap()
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
    assert_eq!(fall.len(), 1, "a plunge stands alone");
    let fall = editing.place_object(fall[0].clone()).unwrap();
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

#[test]
fn a_repeating_fall_stands_in_sections_across_the_stretch_its_variants_taking_turns() {
    let row = step_row(false);
    // 14 ft down: the 12 ft cascade at 1.17, its sections 9.36 ft apart across the 128 ft channel.
    assert!(row.len() >= 12 && row.len() <= 15, "{} sections", row.len());
    // Each sits a little forward or back and turns a little, so the lips don't line up.
    let x = row.iter().map(|p| p.x()).sum::<f64>() / row.len() as f64;
    assert!(
        row.iter()
            .all(|p| (p.x() - x).abs() < 1.9 && (p.turn - 90.0).abs() <= 4.0)
    );
    assert!(row.iter().any(|p| (p.x() - x).abs() > 0.05), "every lip lines up");
    assert!(row.iter().all(|p| p.scale == 1.17));
    let zs: Vec<f64> = row.iter().map(|p| p.z()).collect();
    let middle = zs.iter().sum::<f64>() / zs.len() as f64;
    assert!((middle - 1024.0).abs() < 5.0, "the row's middle is at {middle}");
    assert!(zs.iter().all(|z| (960.0..=1088.0).contains(z)), "{zs:?}");
    for w in row.windows(2) {
        assert!(((w[1].z() - w[0].z()).abs() - 9.36).abs() < 0.01);
        assert_ne!(w[0].kind, w[1].kind, "neighbours are different variants");
    }
}

#[test]
fn a_row_takes_wider_pieces_where_they_fit_side_by_side_with_sections() {
    let row = step_row(true);
    let across = |p: &wanderdelve_source::placements::Placement| {
        if p.kind.contains("wide") { 3.0 } else { 1.0 }
    };
    assert!(row.iter().any(|p| across(p) == 3.0), "no wide pieces");
    let covered: f64 = row.iter().map(across).sum();
    assert!((12.0..=15.0).contains(&covered), "{covered} sections' worth");
    // They meet edge to edge, none overlapping and none leaving a gap.
    for w in row.windows(2) {
        let apart = (w[1].z() - w[0].z()).abs();
        let edge = (across(&w[0]) + across(&w[1])) / 2.0 * 9.36;
        assert!((apart - edge).abs() < 0.01, "{apart} apart, not {edge}");
    }
}
