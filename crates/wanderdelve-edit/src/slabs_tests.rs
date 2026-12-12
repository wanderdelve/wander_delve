use serde_json::json;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::building::Identified;
use crate::slab_shapes::Stuff;
use crate::slabs::{Draw, SlabChange};
use crate::templates::SLABS;

/// A Land of two flat chunks at 10 ft.
fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    land.ground.insert(1, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

fn brick() -> Stuff {
    Stuff {
        thickness: 1.0,
        surface: json!("brick"),
    }
}

#[test]
fn a_floor_saves_as_slab_records_and_undoes() {
    let (dir, mut editing) = open();
    let floor = Draw::Floor {
        a: [100.0, 10.0, 100.0],
        b: [400.0, 10.0, 130.0],
        yaw: 0.0,
    };
    let added = editing.draw_slabs(&floor, &brick()).unwrap();
    assert_eq!(added.len(), 2, "cut at 160 ft");
    assert!(added.iter().all(|s| s.id().len() == 8));
    assert_eq!(added[0].at, [100.0, 11.0, 100.0]);
    editing.end_stroke();
    editing.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].records.of(SLABS).count(), 2);
    assert_eq!(editing.slabs_at(110.0, 110.0).len(), 1);
    assert!(editing.slabs_at(90.0, 110.0).is_empty());
    assert_eq!(editing.slabs_near([95.0, 100.0], 10.0).len(), 1);
    editing.undo();
    assert!(editing.slabs().is_empty());
    editing.redo();
    assert_eq!(editing.slabs().len(), 2);
}

#[test]
fn a_slab_that_cant_be_is_refused_saying_why() {
    let (_dir, mut editing) = open();
    let line = Draw::Floor {
        a: [0.0, 10.0, 0.0],
        b: [20.0, 10.0, 0.0],
        yaw: 0.0,
    };
    assert!(
        editing
            .draw_slabs(&line, &brick())
            .unwrap_err()
            .contains("no slab")
    );
    let lava = Stuff {
        thickness: 1.0,
        surface: json!("lava"),
    };
    let floor = Draw::Floor {
        a: [0.0, 10.0, 0.0],
        b: [20.0, 10.0, 20.0],
        yaw: 0.0,
    };
    let why = editing.draw_slabs(&floor, &lava).unwrap_err();
    assert!(why.contains("would have surface \"lava\""), "{why}");
    let steep = Draw::Stairs {
        a: [0.0, 10.0, 0.0],
        b: [4.0, 10.0, 0.0],
        run: 2.0,
        rise: 6.0,
        steps: None,
        risers: None,
    };
    assert!(
        editing
            .draw_slabs(&steep, &brick())
            .unwrap_err()
            .contains("pitch")
    );
    assert!(editing.slabs().is_empty());
    assert!(!editing.changed());
}

#[test]
fn ramps_and_stairs_climb_to_a_deck() {
    let (_dir, mut editing) = open();
    let s = brick();
    let deck = Draw::Polygon {
        points: vec![[0.0, 12.0], [10.0, 12.0], [10.0, 30.0], [0.0, 30.0]],
        top: 18.0,
    };
    let stairs = Draw::Stairs {
        a: [0.0, 10.0, 0.0],
        b: [10.0, 10.0, 0.0],
        run: 12.0,
        rise: 8.0,
        steps: None,
        risers: None,
    };
    let ramp = Draw::Ramp {
        a: [20.0, 10.0, 0.0],
        b: [30.0, 10.0, 0.0],
        c: [20.0, 18.0, 16.0],
        d: [30.0, 18.0, 16.0],
    };
    for draw in [deck, stairs, ramp] {
        assert_eq!(editing.draw_slabs(&draw, &s).unwrap().len(), 1);
    }
    let [flight] = editing.slabs_at(5.0, 6.0).try_into().unwrap();
    assert_eq!(flight.kind.as_deref(), Some("stairs"));
    assert_eq!(flight.steps, Some(13));
}

#[test]
fn slabs_move_turn_change_and_go() {
    let (_dir, mut editing) = open();
    let floor = Draw::Floor {
        a: [0.0, 10.0, 0.0],
        b: [20.0, 10.0, 20.0],
        yaw: 0.0,
    };
    let [f] = editing.draw_slabs(&floor, &brick()).unwrap().try_into().unwrap();
    let picked = vec![f.id().to_string()];
    let [moved] = editing
        .move_slabs(&picked, [5.0, 1.0, 0.0], 0.0)
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(moved.at, [5.0, 12.0, 0.0]);
    let [turned] = editing
        .move_slabs(&picked, [0.0; 3], 90.0)
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(turned.turn[0], 90.0);
    assert_eq!(turned.at, moved.at, "alone, it turns about itself");
    let change = SlabChange {
        surface: Some(json!({"preset": "brick", "color": "#a05050"})),
        ..SlabChange::default()
    };
    let [changed] = editing
        .change_slabs(&picked, &change)
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(changed.surface["color"], "#a05050");
    let thick = SlabChange {
        thickness: Some(40.0),
        ..SlabChange::default()
    };
    assert!(
        editing
            .change_slabs(&picked, &thick)
            .unwrap_err()
            .contains("thickness")
    );
    assert!(editing.remove_slabs(&["nothing0".to_string()]).is_err());
    editing.remove_slabs(&picked).unwrap();
    assert!(editing.slabs().is_empty());
}

#[test]
fn the_slabs_are_handed_to_whatever_draws_them_as_they_change() {
    let (_dir, mut editing) = open();
    let terrain = editing.terrain().clone();
    terrain.take_changed_plates();
    let floor = Draw::Floor {
        a: [100.0, 10.0, 100.0],
        b: [120.0, 10.0, 120.0],
        yaw: 0.0,
    };
    let [f] = editing.draw_slabs(&floor, &brick()).unwrap().try_into().unwrap();
    assert_eq!(terrain.plate_slabs(0, 0).len(), 1);
    assert_eq!(terrain.take_changed_plates(), [(0, 0)]);
    editing
        .move_slabs(&[f.id().to_string()], [4096.0, 0.0, 0.0], 0.0)
        .unwrap();
    assert!(terrain.plate_slabs(0, 0).is_empty());
    assert_eq!(terrain.plate_slabs(1, 0).len(), 1);
    assert_eq!(terrain.take_changed_plates(), [(0, 0), (1, 0)]);
    editing.end_stroke();
    editing.undo();
    assert_eq!(terrain.plate_slabs(0, 0).len(), 0, "the whole stroke undoes");
    assert!(terrain.take_changed_plates().contains(&(1, 0)));
}
