use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use super::Editing;

/// A package's source folder in a temp dir, with Lands `lands`, each one flat chunk at 10 ft.
fn package(lands: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    for key in lands {
        let mut land = Land::new(key).unwrap();
        land.ground.insert(0, 0, Chunk::flat(40));
        package.lands.insert(key.to_string(), land);
    }
    package.write(dir.path()).unwrap();
    dir
}

#[test]
fn a_package_opens_at_its_only_land_or_the_one_named() {
    let one = package(&["main"]);
    let editing = Editing::open(one.path(), None).unwrap();
    assert_eq!((editing.slug(), editing.land()), ("hills", "main"));
    assert_eq!(editing.terrain().bounds(), Some([0.0, 0.0, 4096.0, 4096.0]));

    let two = package(&["east", "west"]);
    let refused = Editing::open(two.path(), None).err().unwrap();
    assert!(refused.contains("more than one Land"), "{refused}");
    assert_eq!(Editing::open(two.path(), Some("west")).unwrap().land(), "west");
    assert!(Editing::open(two.path(), Some("north")).is_err());
    assert!(Editing::open(package(&[]).path(), None).is_err());
}

#[test]
fn a_stroke_undoes_whole_and_saving_writes_what_changed() {
    let dir = package(&["main"]);
    let mut editing = Editing::open(dir.path(), None).unwrap();
    assert!(!editing.changed() && !editing.can_undo());

    editing.set_height((10, 10), 80);
    editing.set_height((11, 10), 80);
    editing.end_stroke();
    editing.set_height((10, 10), 120);
    assert!(editing.changed() && editing.can_undo());
    editing.undo();
    let height = |e: &Editing, gx, gz| e.terrain().read(|g| g.height(gx, gz));
    assert_eq!(
        height(&editing, 10, 10),
        Some(80),
        "the open stroke ends and is undone"
    );
    editing.undo();
    assert_eq!(
        (height(&editing, 10, 10), height(&editing, 11, 10)),
        (Some(40), Some(40))
    );
    editing.redo();
    assert!(editing.can_redo());

    editing.save().unwrap();
    assert!(!editing.changed());
    let read = Package::read(dir.path()).unwrap();
    let ground = &read.lands["main"].ground;
    assert_eq!(
        (
            ground.height(10, 10),
            ground.height(11, 10),
            ground.height(12, 10)
        ),
        (Some(80), Some(80), Some(40))
    );
    assert!(editing.can_undo(), "saving keeps what can be undone");
}

#[test]
fn a_brush_runs_as_part_of_the_stroke_and_undoes_with_it() {
    let dir = package(&["main"]);
    let mut editing = Editing::open(dir.path(), None).unwrap();
    let raise = crate::ops::Op::Raise {
        at: [800.0, 800.0],
        radius: 40.0,
        height: 10.0,
    };
    let changed = editing.apply(&raise).unwrap();
    assert!(changed > 1);
    editing.apply(&raise).unwrap();
    assert_eq!(editing.terrain().height_at(800.0, 800.0), Some(30.0));
    editing.end_stroke();
    editing.undo();
    assert_eq!(
        editing.terrain().height_at(800.0, 800.0),
        Some(10.0),
        "both dabs go at once"
    );
    let refused = crate::ops::Op::Raise {
        at: [0.0, 0.0],
        radius: 0.0,
        height: 1.0,
    };
    assert!(editing.apply(&refused).is_err());
}

#[test]
fn water_runs_as_part_of_the_stroke_and_undoes_with_it() {
    let dir = package(&["main"]);
    let mut editing = Editing::open(dir.path(), None).unwrap();
    editing
        .apply(&crate::ops::Op::Lower {
            at: [800.0, 800.0],
            radius: 80.0,
            height: 30.0,
        })
        .unwrap();
    editing.end_stroke();
    let fill = crate::ops::Op::Fill {
        at: [800.0, 800.0],
        level: 0.0,
        kind: crate::water::Kind::Lake,
    };
    assert!(editing.apply(&fill).unwrap() > 20);
    editing.end_stroke();
    assert_eq!(editing.terrain().water_at(800.0, 800.0), Some(0.0));
    assert!(
        editing.terrain().take_changed().contains(&(1, 1)),
        "its tile is drawn again"
    );
    editing.undo();
    assert_eq!(editing.terrain().water_at(800.0, 800.0), None);
    assert!(
        editing.terrain().height_at(800.0, 800.0).unwrap() < 0.0,
        "the ground stays lowered"
    );
}

#[test]
fn a_tool_replaces_its_stroke_from_the_ground_before_it_and_undoes_it_whole() {
    use crate::ops::Op;
    let dir = package(&["main"]);
    let mut editing = Editing::open(dir.path(), None).unwrap();
    let height = |e: &Editing, gx, gz| e.terrain().read(|g| g.height(gx, gz));
    let raise = |x: f64| Op::Raise {
        at: [x, 800.0],
        radius: 40.0,
        height: 20.0,
    };
    editing.replace_stroke(Some(&raise(800.0))).unwrap();
    assert_eq!(height(&editing, 100, 100), Some(120));
    assert_eq!(editing.height_before_stroke(800.0, 800.0), Some(10.0));
    editing.replace_stroke(Some(&raise(1200.0))).unwrap();
    assert_eq!(height(&editing, 100, 100), Some(40), "the first taken back");
    assert_eq!(height(&editing, 150, 100), Some(120), "not raised twice");

    let bad = Op::Raise {
        at: [0.0, 0.0],
        radius: 9000.0,
        height: 1.0,
    };
    assert!(editing.replace_stroke(Some(&bad)).is_err());
    assert_eq!(height(&editing, 150, 100), Some(120), "left as it was");

    editing.end_stroke();
    editing.undo();
    assert_eq!(height(&editing, 150, 100), Some(40));
    assert!(!editing.can_undo());

    editing.replace_stroke(Some(&raise(800.0))).unwrap();
    editing.replace_stroke(None).unwrap();
    assert_eq!(height(&editing, 100, 100), Some(40));
    assert!(editing.can_redo(), "nothing left to keep, so the redo stays");
}

#[test]
fn erosion_in_the_background_ends_as_one_undo_step() {
    let dir = package(&["main"]);
    let mut editing = Editing::open(dir.path(), None).unwrap();
    editing.set_height((10, 10), 400);
    let job = editing.erode(
        None,
        crate::erosion::Pass::Erode(crate::erosion::Style::Hills),
        5,
        Box::new(|| {}),
    );
    editing.finish_job(job).unwrap();
    let height = |e: &Editing| e.terrain().read(|g| g.height(10, 10));
    assert!(height(&editing) < Some(400), "the spike wears down");
    editing.undo();
    assert_eq!(
        height(&editing),
        Some(400),
        "one undo takes back the erosion alone"
    );
    editing.undo();
    assert_eq!(height(&editing), Some(40));
}

#[test]
fn whats_placed_is_kept_by_tile_and_saved_with_the_ground() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let tree = wanderdelve_source::placements::Placement::new("stock-objects:oak", 600.0, 100.0);
    land.placements.add(tree.clone()).unwrap();
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let mut editing = Editing::open(dir.path(), None).unwrap();
    assert_eq!(editing.terrain().placed_in(1, 0), std::slice::from_ref(&tree));
    assert!(editing.terrain().placed_in(0, 0).is_empty());
    editing.set_height((10, 10), 80);
    editing.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].placements.chunk(0, 0), [tree]);
}

#[test]
fn land_quests_share_terrain_history_and_save_only_on_the_open_land() {
    let dir = package(&["east", "west"]);
    let mut e = Editing::open(dir.path(), Some("east")).unwrap();
    e.set_height((10, 10), 80);
    e.end_stroke();
    let id = e.new_quest("Find the ford").unwrap();
    e.end_stroke();
    e.undo();
    assert_eq!(e.land_rows("quests").count(), 0);
    assert_eq!(e.terrain().read(|g| g.height(10, 10)), Some(80));
    e.undo();
    assert_eq!(e.terrain().read(|g| g.height(10, 10)), Some(40));
    e.redo();
    e.redo();
    e.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["east"].ground.height(10, 10), Some(80));
    assert_eq!(
        read.lands["east"].records.get("quests", &id).unwrap()["name"],
        "Find the ford"
    );
    assert!(read.lands["west"].records.get("quests", &id).is_none());
    e.edit_quest(&id, None).unwrap();
    e.end_stroke();
    e.undo();
    assert_eq!(e.land_rows("quests").count(), 1);
}

#[test]
fn a_quest_taken_away_goes_from_those_after_it_and_undo_brings_both_back() {
    let dir = package(&["east"]);
    let mut e = Editing::open(dir.path(), None).unwrap();
    let first = e.new_quest("First").unwrap();
    let other = e.new_quest("Other").unwrap();
    let then = e.new_quest("Then").unwrap();
    let mut row = e
        .land_rows("quests")
        .find(|(id, _)| *id == then)
        .unwrap()
        .1
        .clone();
    row.insert("after".into(), serde_json::json!([first, other]));
    e.edit_quest(&then, Some(row)).unwrap();
    e.end_stroke();
    let after = |e: &Editing| e.land_rows("quests").find(|(id, _)| *id == then).unwrap().1["after"].clone();
    e.edit_quest(&first, None).unwrap();
    e.end_stroke();
    assert_eq!(after(&e), serde_json::json!([other]));
    e.undo();
    assert_eq!(after(&e), serde_json::json!([first, other]));
    assert_eq!(e.land_rows("quests").count(), 3);
}
