use std::f64::consts::PI;

use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::arrivals::{ArrivalChange, KIND};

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
fn a_land_keeps_several_arrivals_each_facing_its_own_way() {
    let (dir, mut editing) = open();
    let gate = editing
        .add_arrival("North Gate", [100.0, 200.0], -PI / 2.0)
        .unwrap();
    assert!((gate.yaw - 1.5 * PI).abs() < 1e-9, "turned into 0..2π");
    let dock = editing.add_arrival("", [150.0, 50.0], 0.0).unwrap();
    assert_ne!(gate.id, dock.id);
    assert!(editing.add_arrival("Far", [9000.0, 0.0], 0.0).is_err());
    let turned = ArrivalChange {
        yaw: Some(PI),
        at: Some([110.0, 210.0]),
        ..ArrivalChange::default()
    };
    let gate = editing.change_arrival(&gate.id, &turned).unwrap();
    assert_eq!(
        (gate.at, gate.yaw, gate.name.as_str()),
        ([110.0, 210.0], PI, "North Gate")
    );
    editing.end_stroke();
    editing.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].records.get(KIND, &gate.id).unwrap()["yaw"], PI);
    editing.remove_arrival(&dock.id).unwrap();
    assert_eq!(editing.arrivals().len(), 1);
    editing.end_stroke();
    editing.undo();
    assert_eq!(editing.arrivals().len(), 2);
}
