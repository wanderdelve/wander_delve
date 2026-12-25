use std::f64::consts::{FRAC_PI_2, PI};

use serde_json::json;

use crate::Editing;
use crate::portals::PortalChange;
use crate::testing::{fields, flat, hills, opened};

/// Two rooms 64 by 32 ft, a doorway 8 wide and 11 high out through the north wall, 44 to 52 ft
/// along it from its east end, and one 12 to 20 ft along the wall between the rooms.
fn rooms() -> (tempfile::TempDir, Editing) {
    let mut package = hills();
    let plan = json!({"id": "rooms", "version": 1, "name": "Two rooms", "ground": "ground",
        "floors": [{"id": "ground", "y": 0, "height": 13,
            "areas": [[[0, 0], [64, 0], [64, 32], [0, 32]]],
            "walls": [
                {"from": [0, 0], "to": [64, 0]},
                {"from": [64, 0], "to": [64, 32]},
                {"from": [64, 32], "to": [0, 32], "openings": [{"kind": "doorway", "along": 44, "width": 8, "height": 11}]},
                {"from": [0, 32], "to": [0, 0]},
                {"from": [32, 0], "to": [32, 32], "openings": [{"kind": "doorway", "along": 12, "width": 8, "height": 11}]}]}]});
    package
        .records
        .insert("structures", "rooms", fields(plan))
        .unwrap();
    opened(package, flat(2))
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
}

#[test]
fn every_doorway_stands_on_its_walls_middle_line_turned_with_its_structure() {
    let (_dir, mut e) = rooms();
    e.place_structure("rooms", &[100.0, 200.0], 0.0).unwrap();
    let doors = e.portal_doorways();
    assert_eq!(doors.len(), 2);
    let out = &doors[0];
    assert!(near(out.at, [116.0, 10.0, 232.0]), "{:?}", out.at);
    assert!((out.width, out.height) == (8.0, 11.0));
    // Square to its wall, which runs west: it faces north or south.
    assert!(out.yaw.sin().abs() < 1e-9, "{}", out.yaw);
    assert!(near(doors[1].at, [132.0, 10.0, 216.0]), "{:?}", doors[1].at);
    let turned = {
        let (_d, mut t) = rooms();
        t.place_structure("rooms", &[100.0, 200.0], 90.0).unwrap();
        t.portal_doorways().remove(0)
    };
    // A quarter turn takes (16, 32) from its anchor to (-32, 16).
    assert!(near(turned.at, [68.0, 10.0, 216.0]), "{:?}", turned.at);
    assert!(
        turned.yaw.cos().abs() < 1e-9,
        "it faces east or west: {}",
        turned.yaw
    );
}

#[test]
fn an_end_dropped_near_a_doorway_is_fitted_into_it_facing_the_nearer_way_through() {
    let (_dir, mut e) = rooms();
    e.place_structure("rooms", &[100.0, 200.0], 0.0).unwrap();
    // Dropped facing a little west of south, it faces south through it.
    let facing = PortalChange {
        yaw: Some(PI - 0.3),
        ..PortalChange::default()
    };
    let p = e.add_portal("cellar", [115.0, 230.0], &facing).unwrap();
    assert!(near(p.at, [116.0, 10.0, 232.0]), "{:?}", p.at);
    assert_eq!((p.width, p.height), (8.0, 11.0));
    assert!((p.yaw - PI).abs() < 1e-9, "{}", p.yaw);
    // Moved to the inner doorway, it fits that one.
    let inner = PortalChange {
        at: Some([131.0, 217.0]),
        ..PortalChange::default()
    };
    let p = e.change_portal(&p.id, &inner).unwrap();
    assert!(near(p.at, [132.0, 10.0, 216.0]), "{:?}", p.at);
    assert!((p.yaw - FRAC_PI_2).abs() < 1e-9 || (p.yaw - 3.0 * FRAC_PI_2).abs() < 1e-9);
    // Far from any, or sized as it's put, it stays where it's put.
    let away = PortalChange {
        at: Some([150.0, 300.0]),
        ..PortalChange::default()
    };
    let p = e.change_portal(&p.id, &away).unwrap();
    assert_eq!([p.at[0], p.at[2]], [150.0, 300.0]);
    let sized = PortalChange {
        at: Some([115.0, 230.0]),
        size: Some([6.0, 9.0]),
        ..PortalChange::default()
    };
    let p = e.change_portal(&p.id, &sized).unwrap();
    assert_eq!(([p.at[0], p.at[2]], p.width), ([115.0, 230.0], 6.0));
}

#[test]
fn an_end_off_its_doorway_or_through_a_wall_isnt_ready() {
    let (_dir, mut e) = rooms();
    e.place_structure("rooms", &[100.0, 200.0], 0.0).unwrap();
    let whys = |e: &mut Editing| {
        let found = e.portal_places_not_ready();
        found.into_iter().map(|f| f.why).collect::<Vec<_>>()
    };
    // Sized as it's put, so it isn't fitted: 2 ft into the room from the doorway, as The Two
    // Rooms' was.
    let off = PortalChange {
        at: Some([116.0, 230.0]),
        size: Some([8.0, 10.0]),
        yaw: Some(PI),
        ..PortalChange::default()
    };
    let p = e.add_portal("cellar", [116.0, 230.0], &off).unwrap();
    assert_eq!(whys(&mut e), ["offdoor"]);
    // Fitted into it, it's ready.
    let fit = PortalChange {
        at: Some([116.0, 231.0]),
        ..PortalChange::default()
    };
    e.change_portal(&p.id, &fit).unwrap();
    assert!(whys(&mut e).is_empty());
    // Standing across the west wall, far from a doorway, it cuts through it.
    let across = PortalChange {
        at: Some([100.0, 210.0]),
        size: Some([8.0, 10.0]),
        yaw: Some(0.0),
        ..PortalChange::default()
    };
    e.change_portal(&p.id, &across).unwrap();
    assert_eq!(whys(&mut e), ["inwall"]);
    // Out on the lawn, it's nothing to do with the rooms.
    let lawn = PortalChange {
        at: Some([300.0, 300.0]),
        ..PortalChange::default()
    };
    e.change_portal(&p.id, &lawn).unwrap();
    assert!(whys(&mut e).is_empty());
}
