use serde_json::json;

use crate::Editing;
use crate::cli_tests::hills;
use crate::dungeons::{DungeonChange, new_dungeon};
use crate::graph::SectionChange;
use crate::testing::fields;

/// The hills' Land, open.
fn open() -> (tempfile::TempDir, Editing) {
    let dir = hills();
    let e = Editing::open(dir.path(), Some("main")).unwrap();
    (dir, e)
}

#[test]
fn a_flow_stands_at_a_point_on_the_ground_or_one_given_and_is_renamed() {
    let (_dir, mut e) = open();
    let keep = e.add_flow(" Old Keep ", &[100.0, 100.0]).unwrap();
    assert_eq!((keep.id.as_str(), keep.name.as_str()), ("old-keep", "Old Keep"));
    assert_eq!(Some(keep.at[1]), e.terrain.height_at(100.0, 100.0));
    let deep = e.add_flow("Old Keep", &[100.0, -40.0, 100.0]).unwrap();
    assert_ne!(deep.id, keep.id);
    assert_eq!(deep.at, [100.0, -40.0, 100.0]);
    assert_eq!(e.flows().len(), 2);
    assert!(e.add_flow(" ", &[100.0, 100.0]).is_err());
    assert!(e.add_flow("Far", &[1e9, 100.0]).is_err(), "no ground there");

    let renamed = e
        .change_flow(&keep.id, Some("Upper Keep"), Some("the top floors"))
        .unwrap();
    assert_eq!(renamed.name, "Upper Keep");
    assert_eq!(renamed.note.as_deref(), Some("the top floors"));
    assert!(e.change_flow("nowhere", Some("x"), None).is_err());
}

#[test]
fn an_old_dungeon_is_one_flow_and_has_no_flows_of_its_own() {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let mut e = Editing::open_dungeon(dir.path(), "cellar").unwrap();
    assert!(e.add_flow("Keep", &[0.0, 0.0, 0.0]).is_err());
    e.add_graph_section("Main floor", &SectionChange::default())
        .unwrap();
    assert_eq!(e.graph().unwrap().sections.len(), 1);
}

#[test]
fn a_land_s_graph_is_in_the_flow_picked_and_each_flow_has_its_own() {
    let (_dir, mut e) = open();
    let why = e
        .add_graph_section("Main floor", &SectionChange::default())
        .unwrap_err();
    assert!(why.contains("--flow"), "{why}");
    assert!(e.pick_flow(Some("lower")).is_err(), "there's no such flow yet");

    e.add_flow("Lower", &[100.0, 100.0]).unwrap();
    e.add_flow("Upper", &[200.0, 100.0]).unwrap();
    e.pick_flow(Some("lower")).unwrap();
    let floor = e
        .add_graph_section("Main floor", &SectionChange::default())
        .unwrap();
    let rows: Vec<_> = e.package.lands["main"]
        .records
        .of(crate::graph::SECTIONS)
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1["flow"], "lower", "it names its flow");

    e.pick_flow(Some("upper")).unwrap();
    assert!(
        e.graph().unwrap().sections.is_empty(),
        "Upper sees none of Lower's"
    );
    let other = e
        .add_graph_section("Main floor", &SectionChange::default())
        .unwrap();
    assert_ne!(other.id, floor.id, "ids are the Land's, across flows");
    assert!(
        e.remove_graph_section(&floor.id).is_err(),
        "Lower's isn't Upper's to remove"
    );

    e.pick_flow(Some("lower")).unwrap();
    assert_eq!(e.graph().unwrap().sections, vec![floor]);
}

#[test]
fn a_flow_moves_only_while_it_holds_just_a_graph_and_goes_only_when_empty() {
    let (_dir, mut e) = open();
    e.add_flow("Keep", &[100.0, 100.0]).unwrap();
    e.pick_flow(Some("keep")).unwrap();
    let floor = e
        .add_graph_section("Main floor", &SectionChange::default())
        .unwrap();
    let moved = e.move_flow("keep", &[150.0, 120.0]).unwrap();
    assert_eq!((moved.at[0], moved.at[2]), (150.0, 120.0));

    let mass = fields(json!({"name": "Hall", "flow": "keep"}));
    let land = e.package.lands.get_mut("main").unwrap();
    land.records.insert(crate::masses::MASSES, "hall", mass).unwrap();
    let why = e.move_flow("keep", &[100.0, 100.0]).unwrap_err();
    assert!(why.contains("masses hall"), "{why}");

    let why = e.remove_flow("keep").unwrap_err();
    assert!(why.contains("holds 2 records"), "{why}");
    let land = e.package.lands.get_mut("main").unwrap();
    land.records.remove(crate::masses::MASSES, "hall").unwrap();
    e.remove_graph_section(&floor.id).unwrap();
    e.remove_flow("keep").unwrap();
    assert!(e.flows().is_empty());
    assert_eq!(e.flow(), None, "it's no longer worked in");
}
