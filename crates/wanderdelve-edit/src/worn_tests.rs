use serde_json::json;
use wanderdelve_ground::road_cells::RoadCells;
use wanderdelve_source::Package;

use crate::Editing;
use crate::cli_tests::hills;
use crate::roads::WORN;
use crate::worn::MOST_CORNERS;

const YARD: [[f64; 2]; 4] = [[0.0, 0.0], [64.0, 0.0], [64.0, 64.0], [0.0, 64.0]];

#[test]
fn worn_ground_is_drawn_changed_saved_and_undone() {
    let dir = hills();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    let w = editing.add_worn(&YARD, "cobbles").unwrap();
    assert!(w.id.len() == 8 && w.id.starts_with("worn"), "{}", w.id);
    let twin = editing.add_worn(&YARD, "earth").unwrap();
    assert_ne!(w.id, twin.id);
    editing.remove_worn(&twin.id).unwrap();

    let mut changed = w.clone();
    changed.surface = "trodden".into();
    changed.rest.insert("fray".into(), json!(3));
    editing.put_worn(&changed).unwrap();
    editing.end_stroke();
    editing.save().unwrap();

    let saved = Package::read(dir.path()).unwrap();
    let rows: Vec<_> = saved.lands["main"]
        .records
        .of(WORN)
        .map(|(id, r)| (id.to_string(), json!(r)))
        .collect();
    assert_eq!((rows.len(), &rows[0].1["fray"]), (1, &json!(3)));
    let cells = RoadCells::read(Vec::new(), rows).tile(0, 0).unwrap();
    assert_eq!(
        (cells[0], cells[8]),
        (5, 0),
        "trodden inside, and nothing past it"
    );

    editing.undo();
    assert!(editing.worn().is_empty());
}

#[test]
fn worn_ground_needs_an_outline_and_a_surface() {
    let dir = hills();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    let why = editing.add_worn(&YARD, "lava").unwrap_err();
    assert_eq!(why, "its surface is one of earth, trodden, cobbles");
    assert!(editing.add_worn(&YARD[..2], "earth").is_err());
    let round: Vec<[f64; 2]> = (0..=MOST_CORNERS)
        .map(|n| (n as f64 / (MOST_CORNERS + 1) as f64 * std::f64::consts::TAU).sin_cos())
        .map(|(s, c)| [300.0 + 200.0 * s, 300.0 + 200.0 * c])
        .collect();
    let why = editing.add_worn(&round, "earth").unwrap_err();
    assert_eq!(why, "its outline has 64 corners at most");
    assert!(editing.worn().is_empty());
    assert!(
        editing
            .remove_worn("worn0000")
            .unwrap_err()
            .contains("no worn ground")
    );
}

#[test]
fn worn_ground_drawn_goes_over_what_it_overlaps_and_what_is_under_is_put_on_top() {
    let dir = hills();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    let mut last = editing.add_worn(&YARD, "earth").unwrap().id;
    let first = last.clone();
    for n in 1..8 {
        let within = YARD.map(|p| p.map(|v| v * 0.9_f64.powi(n)));
        let now = editing.add_worn(&within, "cobbles").unwrap().id;
        assert!(now > last, "{now} shows over {last}");
        last = now;
    }
    assert!(editing.worn_under(&first) && !editing.worn_under(&last));

    let raised = editing.raise_worn(&first).unwrap();
    assert!(raised.id > last);
    assert_eq!(
        (raised.surface.as_str(), raised.outline),
        ("earth", YARD.to_vec())
    );
    assert!(editing.worn_ground(&first).is_err());
    assert_eq!(editing.worn().len(), 8);
    let again = editing.raise_worn(&raised.id).unwrap();
    assert_eq!(again.id, raised.id, "it's on top already");

    let aside = YARD.map(|[x, z]| [x + 64.0, z]);
    let aside = editing.add_worn(&aside, "earth").unwrap();
    assert!(
        !editing.worn_under(&aside.id),
        "sharing an edge isn't overlapping"
    );
}
