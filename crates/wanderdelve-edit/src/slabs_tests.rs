use serde_json::json;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::building::Identified;
use crate::slab_shapes::{Roof, SlabShape, Stuff};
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

fn ids(list: &[SlabShape]) -> Vec<String> {
    list.iter().map(|s| s.id().to_string()).collect()
}

fn extent(s: &SlabShape) -> [f64; 4] {
    let top = s.top();
    let r = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
    [
        r(top.iter().map(|p| p[0]).fold(f64::MAX, f64::min)),
        r(top.iter().map(|p| p[0]).fold(f64::MIN, f64::max)),
        r(top.iter().map(|p| p[2]).fold(f64::MAX, f64::min)),
        r(top.iter().map(|p| p[2]).fold(f64::MIN, f64::max)),
    ]
}

#[test]
fn a_floor_saves_as_slab_records_and_undoes() {
    let (dir, mut editing) = open();
    let floor = Draw::Floor {
        a: [100.0, 10.0, 100.0],
        b: [400.0, 10.0, 130.0],
        yaw: 0.0,
    };
    let added = editing.draw_slabs(&floor, &brick(), true).unwrap();
    assert_eq!(added.len(), 2, "cut at 160 ft");
    assert!(
        added
            .iter()
            .all(|s| s.id().len() == 8 && s.rest["hull"] == json!(true))
    );
    assert_eq!(added[0].at, [100.0, 11.0, 100.0]);
    editing.end_stroke();
    editing.save().unwrap();
    let read = Package::read(dir.path()).unwrap();
    assert_eq!(read.lands["main"].records.of(SLABS).count(), 2);
    assert_eq!(editing.slabs_at(110.0, 110.0).len(), 1);
    assert!(editing.slabs_at(90.0, 110.0).is_empty());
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
            .draw_slabs(&line, &brick(), false)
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
    let why = editing.draw_slabs(&floor, &lava, false).unwrap_err();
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
            .draw_slabs(&steep, &brick(), false)
            .unwrap_err()
            .contains("pitch")
    );
    assert!(editing.slabs().is_empty());
    assert!(!editing.changed());
}

#[test]
fn floors_fit_inside_the_walls_they_run_into_new_or_old() {
    let (_dir, mut editing) = open();
    let s = brick();
    editing
        .draw_slabs(
            &Draw::Wall {
                from: [10.0, 10.0, 10.0],
                to: [30.0, 10.0, 10.0],
                height: 10.0,
            },
            &s,
            false,
        )
        .unwrap();
    editing
        .draw_slabs(
            &Draw::Wall {
                from: [10.0, 10.0, 30.0],
                to: [10.0, 10.0, 10.0],
                height: 10.0,
            },
            &s,
            false,
        )
        .unwrap();
    let floor = Draw::Polygon {
        points: vec![[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]],
        top: 11.0,
    };
    let [fitted] = editing.draw_slabs(&floor, &s, false).unwrap().try_into().unwrap();
    assert_eq!(extent(&fitted), [11.0, 30.0, 11.0, 30.0]);
    assert_eq!(editing.slabs().len(), 3);

    let (_dir, mut editing) = open();
    let [old] = editing.draw_slabs(&floor, &s, false).unwrap().try_into().unwrap();
    editing
        .draw_slabs(
            &Draw::Wall {
                from: [10.0, 10.0, 10.0],
                to: [30.0, 10.0, 10.0],
                height: 10.0,
            },
            &s,
            false,
        )
        .unwrap();
    let now = editing.slab(old.id()).unwrap();
    assert_eq!(extent(&now)[2], 11.0, "the old floor fits round the new wall");
    assert_eq!(editing.slabs().len(), 2);
}

#[test]
fn a_room_stands_on_the_ground_and_a_roof_raises_the_walls_under_it() {
    let (_dir, mut editing) = open();
    let s = brick();
    let room = Draw::Room {
        a: [0.0, 10.0, 0.0],
        b: [20.0, 10.0, 30.0],
        yaw: 0.0,
        height: 10.0,
        roof: None,
    };
    let added = editing.draw_slabs(&room, &s, false).unwrap();
    assert_eq!(added.len(), 5);
    let walls: Vec<&SlabShape> = added.iter().filter(|s| s.turn[1] == -90.0).collect();
    assert!(walls.iter().all(|w| w.at[1] == 10.0), "their feet on the ground");
    let roof = Roof {
        style: "gable".into(),
        pitch: 30.0,
        overhang: 1.0,
        ridge: None,
        rising: None,
    };
    editing
        .draw_slabs(
            &Draw::Roof {
                a: [0.0, 21.0, 0.0],
                b: [20.0, 21.0, 30.0],
                yaw: 0.0,
                roof,
            },
            &s,
            false,
        )
        .unwrap();
    let peaks: Vec<f64> = ids(&walls.into_iter().cloned().collect::<Vec<_>>())
        .iter()
        .map(|id| {
            editing
                .slab(id)
                .unwrap()
                .top()
                .iter()
                .map(|p| p[1])
                .fold(f64::MIN, f64::max)
        })
        .collect();
    assert_eq!(
        peaks.iter().filter(|&&y| y > 25.0).count(),
        2,
        "the gable ends rise: {peaks:?}"
    );
}

#[test]
fn cut_slabs_get_holes_and_notches_and_lose_them() {
    let (_dir, mut editing) = open();
    let wall = Draw::Wall {
        from: [10.0, 10.0, 10.0],
        to: [30.0, 10.0, 10.0],
        height: 10.0,
    };
    let [w] = editing
        .draw_slabs(&wall, &brick(), false)
        .unwrap()
        .try_into()
        .unwrap();
    let window = [[10.0, 4.0], [13.0, 4.0], [13.0, 7.0], [10.0, 7.0]];
    let [holed] = editing.cut_slab(w.id(), &window).unwrap().try_into().unwrap();
    assert_eq!(holed.id(), w.id());
    assert_eq!(holed.holes.as_ref().unwrap().len(), 1);
    let door = [[2.0, -1.0], [5.0, -1.0], [5.0, 7.0], [2.0, 7.0]];
    editing.cut_slab(w.id(), &door).unwrap();
    let across = [[16.0, -1.0], [17.0, -1.0], [17.0, 11.0], [16.0, 11.0]];
    assert_eq!(editing.cut_slab(w.id(), &across).unwrap().len(), 2);
    assert_eq!(editing.slabs().len(), 2);
    let cleared = editing.clear_holes(&[w.id().to_string()]).unwrap();
    assert!(cleared[0].holes.is_none());
    assert!(editing.cut_slab("nothing0", &door).is_err());
}

#[test]
fn slabs_move_turn_change_and_go() {
    let (_dir, mut editing) = open();
    let floor = Draw::Floor {
        a: [0.0, 10.0, 0.0],
        b: [20.0, 10.0, 20.0],
        yaw: 0.0,
    };
    let [f] = editing
        .draw_slabs(&floor, &brick(), false)
        .unwrap()
        .try_into()
        .unwrap();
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
        hull: Some(true),
        ..SlabChange::default()
    };
    let [changed] = editing
        .change_slabs(&picked, &change)
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(changed.rest["hull"], json!(true));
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
    editing.remove_slabs(&picked).unwrap();
    assert!(editing.slabs().is_empty());
}

#[test]
fn picked_walls_rise_to_a_picked_roof_or_say_why_not() {
    let (_dir, mut editing) = open();
    let s = brick();
    let [near] = editing
        .draw_slabs(
            &Draw::Wall {
                from: [0.0, 10.0, 0.0],
                to: [20.0, 10.0, 0.0],
                height: 10.0,
            },
            &s,
            false,
        )
        .unwrap()
        .try_into()
        .unwrap();
    let [far] = editing
        .draw_slabs(
            &Draw::Wall {
                from: [0.0, 10.0, 40.0],
                to: [20.0, 10.0, 40.0],
                height: 10.0,
            },
            &s,
            false,
        )
        .unwrap()
        .try_into()
        .unwrap();
    let flat = Draw::Polygon {
        points: vec![[-5.0, -5.0], [25.0, -5.0], [25.0, 5.0], [-5.0, 5.0]],
        top: 25.0,
    };
    let [roof] = editing.draw_slabs(&flat, &s, false).unwrap().try_into().unwrap();
    assert!(
        editing.raise_walls(&[near.id().to_string()]).is_err(),
        "no roof picked"
    );
    let raised = editing
        .raise_walls(&[near.id().to_string(), far.id().to_string(), roof.id().to_string()])
        .unwrap();
    assert_eq!(raised.raised.len(), 1);
    assert_eq!(
        raised.raised[0]
            .top()
            .iter()
            .map(|p| p[1])
            .fold(f64::MIN, f64::max),
        24.0
    );
    assert_eq!(raised.problems[0][0], far.id());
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
    let [f] = editing
        .draw_slabs(&floor, &brick(), false)
        .unwrap()
        .try_into()
        .unwrap();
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
