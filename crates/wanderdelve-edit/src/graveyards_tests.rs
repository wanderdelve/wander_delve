use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::graveyards::KIND;

fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

#[test]
fn graveyards_are_placed_renamed_moved_and_removed_as_land_records() {
    let (dir, mut editing) = open();
    let g = editing
        .add_graveyard("Hillside Graveyard", [100.0, 200.0])
        .unwrap();
    assert!(
        editing
            .add_graveyard(" ", [100.0, 200.0])
            .unwrap_err()
            .contains("name")
    );
    assert!(
        editing
            .add_graveyard("Far", [9000.0, 0.0])
            .unwrap_err()
            .contains("no ground")
    );
    let moved = editing
        .change_graveyard(&g.id, Some([120.0, 220.0]), Some("Glen"))
        .unwrap();
    assert_eq!((moved.name.as_str(), moved.at), ("Glen", [120.0, 220.0]));
    assert!(
        editing
            .change_graveyard(&g.id, Some([9000.0, 0.0]), None)
            .is_err()
    );
    editing.end_stroke();
    editing.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    let saved = read.lands["main"].records.get(KIND, &g.id).unwrap();
    assert_eq!(saved["name"], "Glen");
    editing.remove_graveyard(&g.id).unwrap();
    assert!(editing.graveyards().is_empty());
    editing.end_stroke();
    editing.undo();
    assert_eq!(editing.graveyards()[0].at, [120.0, 220.0]);
}
