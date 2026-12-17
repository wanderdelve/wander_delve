use std::path::Path;

use serde_json::json;
use wanderdelve_source::placements::Placement;

use super::Editing;
use crate::falls_tests::stepped;
use crate::ops::Op;
use crate::river::River;

/// Round the river's end, short of the pond's other edges.
const ROUND: [[f64; 2]; 4] = [[600.0, 800.0], [1500.0, 800.0], [1500.0, 1250.0], [600.0, 1250.0]];

/// Adds falls to the "bio" package in `installed`, 18 and 40 ft high, each with a lip 120 ft wide
/// whose back's 5 ft behind its foot, and one with nothing solid.
fn falls(installed: &Path) {
    let folder = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&folder).unwrap();
    for (id, height, solid) in [("low", 18.0, true), ("high", 40.0, true), ("loose", 18.0, false)] {
        let file = format!("{id}.object.json");
        let meta = json!({"name": id, "collection": "falls", "tags": ["waterfall", "plunge"], "file": file});
        std::fs::write(folder.join(format!("{id}.json")), meta.to_string()).unwrap();
        let mut object = json!({"name": id, "height": height, "parts": []});
        if solid {
            let lip = json!({"type": "box", "size": [120, 2, 2], "at": [0, height - 1.0, -4]});
            object["solid"] = json!({"pieces": [lip]});
        }
        std::fs::write(folder.join(file), object.to_string()).unwrap();
    }
}

/// What hangs, each its name, what's wrong in a word and in a sentence.
fn hanging(editing: &mut Editing) -> Vec<(String, String, String)> {
    let found = editing.hanging_water(&ROUND);
    found.into_iter().map(|f| (f.name, f.why, f.say)).collect()
}

#[test]
fn water_hangs_where_nothing_holds_it_or_takes_it_over() {
    let (dir, installed) = crate::surface_tests::package();
    falls(&installed);
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    assert!(hanging(&mut editing).is_empty(), "its falls aren't known yet");
    editing.read_biomes(&[installed]).unwrap();
    stepped(&mut editing);
    // The pond's bank, level with the ground and the channel's bed.
    editing.terrain().edit(|g| {
        for gz in 96..=160 {
            let bed = (120..=136).contains(&gz);
            g.set_height(128, gz, if bed { 8 } else { 40 });
        }
        vec![]
    });
    assert_eq!(hanging(&mut editing), [], "a pond in its bed");

    // A river that ends in the air, 6 ft over its bed and 18 over the pond.
    let river: River = serde_json::from_value(json!({
        "points": [[300, 1024], [1100, 1024]], "reach": 80, "level": 8
    }))
    .unwrap();
    editing.apply(&Op::River(river)).unwrap();
    let [(name, why, say)] = &hanging(&mut editing)[..] else {
        panic!("one edge")
    };
    assert_eq!((name.as_str(), why.as_str()), ("water", "over"));
    assert!(say.contains("up to 6 ft over the ground"), "{say}");

    // A fall facing +x from the river's end takes it over.
    let fall = |kind: &str, x: f64| Placement {
        at: vec![x, -10.0, 1024.0],
        turn: 90.0,
        ..Placement::new(kind, x, 1024.0)
    };
    let mut stood = |kind: &str, x: f64| {
        let p = editing.place_object(fall(kind, x)).unwrap();
        let found = hanging(&mut editing);
        editing.remove_objects(&[p]).unwrap();
        found
    };
    assert_eq!(stood("bio:low", 1028.0), []);
    // Further out no water reaches it, and the river ends in the air again.
    let whys =
        |found: Vec<(String, String, String)>| -> Vec<String> { found.into_iter().map(|f| f.1).collect() };
    assert_eq!(whys(stood("bio:low", 1068.0)), ["unfed", "over"]);
    // One whose lip is far over the ground behind it hangs.
    let found = stood("bio:high", 1068.0);
    assert!(
        found[0].2.contains("its lip is at 30 ft with nothing behind it"),
        "{found:?}"
    );
    assert_eq!(whys(found), ["hangs", "over"]);
    assert_eq!(
        whys(stood("bio:loose", 1028.0)),
        ["over"],
        "where its lip is isn't known"
    );
}
