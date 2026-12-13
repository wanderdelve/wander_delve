use std::sync::Arc;

use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::placements::Placement;
use wanderdelve_source::{Manifest, Package};
use wanderdelve_world::professions::Node;

use crate::Editing;
use crate::gathering::NodeProfession;
use crate::zones::ZoneChange;

/// A flat Land with herbalism read, and a zone of levels 1-4 a thousand feet square.
fn open() -> (tempfile::TempDir, Editing, String) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    let node = |id: &str, level| Node {
        id: id.into(),
        name: id.into(),
        level,
        ..Node::default()
    };
    editing.plans.professions = Some(Arc::new(vec![NodeProfession {
        id: "herbalism".into(),
        name: "Herbalism".into(),
        nodes: vec![node("sage", 1), node("burdock", 3), node("comfrey", 20)],
    }]));
    let square = [[0.0, 0.0], [1024.0, 0.0], [1024.0, 1024.0], [0.0, 1024.0]];
    let zone = editing.add_zone("Glen", &square).unwrap().zone.id;
    let levels = ZoneChange {
        levels: Some(Some([1, 4])),
        ..ZoneChange::default()
    };
    editing.change_zone(&zone, &levels).unwrap();
    (dir, editing, zone)
}

#[test]
fn a_fill_places_a_zone_s_points_keeps_hand_placed_ones_and_sets_its_target() {
    let (_dir, mut editing, zone) = open();
    editing
        .place_object(Placement::new("hills:rock", 500.0, 500.0))
        .unwrap();
    let hand = editing
        .add_gather_point("herbalism", [100.0, 100.0], &["sage".into()])
        .unwrap();
    assert!(
        editing
            .add_gather_point("herbalism", [100.0, 100.0], &["nope".into()])
            .is_err()
    );
    assert!(editing.add_gather_point("mining", [100.0, 100.0], &[]).is_err());
    let report = editing.fill_gathering("herbalism", &zone, 7).unwrap();
    // 4 squares of 512 ft at 0.5 nodes each keep 2 nodes up, 8 points.
    assert_eq!((report.target, report.points, report.kept), (2, 8, 1));
    let points = editing.gather_points();
    assert_eq!(points.len(), 8);
    for p in points.iter().filter(|p| p.filled) {
        assert!((0.0..=1024.0).contains(&p.at[0]) && (0.0..=1024.0).contains(&p.at[1]));
        assert!(
            (p.at[0] - 500.0).hypot(p.at[1] - 500.0) > 3.0,
            "clear of the rock"
        );
        assert_eq!(p.nodes, ["sage", "burdock"], "the kinds of its bands that fit");
    }
    let targets = editing.gather_targets();
    assert_eq!((targets.len(), targets[0].count), (1, 2));
    assert_eq!(
        editing.fill_gathering("herbalism", &zone, 7).unwrap(),
        report,
        "filling again makes the same"
    );
    assert_eq!(editing.gather_points().len(), 8, "the old filled points go");

    let coverage = editing.gather_coverage("herbalism", &zone).unwrap();
    assert_eq!(
        (coverage.target, coverage.wanted, coverage.points, coverage.hand),
        (2, 8, 8, 1)
    );
    assert_eq!(coverage.bands.len(), 1);
    assert_eq!(
        coverage.bands[0]
            .kinds
            .iter()
            .map(|k| k.points)
            .collect::<Vec<_>>(),
        [8, 7]
    );

    assert_eq!(editing.clear_gathering("herbalism", &zone, true).unwrap(), 7);
    assert_eq!(
        editing.gather_targets()[0].count,
        1,
        "what the hand-placed point holds"
    );
    assert_eq!(editing.clear_gathering("herbalism", &zone, false).unwrap(), 1);
    assert!(editing.gather_targets().is_empty());
    assert!(
        editing
            .remove_gather_points(std::slice::from_ref(&hand.id))
            .is_err(),
        "already gone"
    );
}

#[test]
fn a_zone_without_levels_isn_t_filled() {
    let (_dir, mut editing, zone) = open();
    let none = ZoneChange {
        levels: Some(None),
        ..ZoneChange::default()
    };
    editing.change_zone(&zone, &none).unwrap();
    assert!(
        editing
            .fill_gathering("herbalism", &zone, 1)
            .unwrap_err()
            .contains("levels")
    );
}

#[test]
fn a_fill_works_out_on_another_thread_the_same_as_in_place() {
    let (_dir, mut editing, zone) = open();
    editing.end_stroke();
    let filling = editing.filling("herbalism", &zone, 7).unwrap();
    let done = std::thread::spawn(move || filling.work()).join().unwrap();
    let report = editing.fill_with(done).unwrap();
    let points = editing.gather_points();
    editing.end_stroke();
    editing.undo();
    assert!(editing.gather_points().is_empty(), "one change to undo");
    assert_eq!(editing.fill_gathering("herbalism", &zone, 7).unwrap(), report);
    assert_eq!(editing.gather_points(), points);
}
