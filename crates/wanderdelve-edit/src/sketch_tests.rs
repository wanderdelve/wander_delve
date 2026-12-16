use serde_json::{Map, Value, json};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::sketch::{Leg, PinChange};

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

fn fields(v: Value) -> Map<String, Value> {
    let Value::Object(m) = v else { unreachable!() };
    m
}

#[test]
fn hubs_dungeons_and_camps_are_pinned_changed_and_removed() {
    let (dir, mut editing) = open();
    let hub = editing
        .add_pin(
            "hubs",
            "Ashford",
            [500.0, 500.0],
            &fields(json!({"type": "town", "levels": [1, 3]})),
        )
        .unwrap();
    assert!(editing.pin_shown("hubs", &hub));
    assert!(
        editing
            .add_pin("hubs", "Nowhere", [500.0, 500.0], &Map::new())
            .unwrap_err()
            .contains("type")
    );
    assert!(
        editing
            .add_pin("hubs", "Bad", [500.0, 500.0], &fields(json!({"type": "castle"})))
            .unwrap_err()
            .contains("one of")
    );
    assert!(
        editing
            .add_pin("dungeons", "Far", [9000.0, 0.0], &fields(json!({"kind": "raid"})))
            .is_err()
    );
    assert!(
        editing
            .add_pin("barriers", "Wall", [0.0, 0.0], &Map::new())
            .is_err()
    );
    let camp = editing
        .add_pin("camps", "Kobold mine", [900.0, 900.0], &Map::new())
        .unwrap();
    assert!(
        !editing.pin_shown("camps", &camp),
        "camps are off the map unless they say"
    );
    let camp = editing
        .change_pin(
            "camps",
            &camp.id,
            &PinChange {
                shown: Some(true),
                fields: fields(json!({"theme": "kobolds"})),
                ..PinChange::default()
            },
        )
        .unwrap();
    assert_eq!(
        (camp.shown, camp.rest["theme"].as_str()),
        (Some(true), Some("kobolds"))
    );
    let hub = editing
        .change_pin(
            "hubs",
            &hub.id,
            &PinChange {
                name: Some("Ashford Cross".into()),
                at: Some([520.0, 500.0]),
                shown: Some(true),
                fields: fields(json!({"levels": null, "goal": 1.3})),
            },
        )
        .unwrap();
    assert_eq!(
        (hub.shown, hub.rest.get("levels")),
        (None, None),
        "shown as hubs are anyway"
    );
    assert!(
        editing
            .change_pin(
                "hubs",
                &hub.id,
                &PinChange {
                    fields: fields(json!({"type": null})),
                    ..PinChange::default()
                }
            )
            .is_err()
    );
    assert!(
        editing
            .change_pin(
                "hubs",
                &hub.id,
                &PinChange {
                    fields: fields(json!({"theme": "x"})),
                    ..PinChange::default()
                }
            )
            .unwrap_err()
            .contains("no field")
    );
    editing.end_stroke();
    editing.save().unwrap();
    let saved = Package::read(dir.path()).unwrap();
    assert_eq!(
        saved.lands["main"].records.get("hubs", &hub.id).unwrap()["name"],
        "Ashford Cross"
    );
    editing
        .remove_pins("camps", std::slice::from_ref(&camp.id))
        .unwrap();
    assert!(editing.pins("camps").unwrap().is_empty());
}

#[test]
fn a_zone_s_route_runs_through_its_hubs_in_order() {
    let (_dir, mut editing) = open();
    let glen = editing
        .add_zone(
            "Glen",
            &[[0.0, 0.0], [2000.0, 0.0], [2000.0, 2000.0], [0.0, 2000.0]],
        )
        .unwrap()
        .zone;
    let town = fields(json!({"type": "town"}));
    let a = editing.add_pin("hubs", "A", [200.0, 200.0], &town).unwrap().id;
    let b = editing.add_pin("hubs", "B", [800.0, 800.0], &town).unwrap().id;
    let c = editing.add_pin("hubs", "C", [1500.0, 300.0], &town).unwrap().id;
    let leg = Leg {
        from: a.clone(),
        to: b.clone(),
        points: vec![[400.0, 600.0]],
    };
    let route = editing
        .set_route(
            &glen.id,
            &[a.clone(), b.clone(), c.clone()],
            std::slice::from_ref(&leg),
        )
        .unwrap();
    assert_eq!(route.hubs.len(), 3);
    let again = editing.set_route(&glen.id, &[b.clone(), a.clone()], &[]).unwrap();
    assert_eq!(
        (again.id, editing.routes().len()),
        (route.id, 1),
        "one route a zone"
    );
    assert!(
        editing
            .set_route(&glen.id, &[a.clone(), a.clone()], &[])
            .unwrap_err()
            .contains("twice")
    );
    assert!(editing.set_route("nozone", &[], &[]).is_err());
    let bad = Leg {
        from: c.clone(),
        to: a.clone(),
        points: Vec::new(),
    };
    assert!(
        editing
            .set_route(&glen.id, &[a.clone(), b.clone()], &[bad])
            .unwrap_err()
            .contains("leg")
    );
    // A hub taken away leaves the route.
    editing
        .set_route(&glen.id, &[a.clone(), b.clone(), c.clone()], &[leg])
        .unwrap();
    editing.remove_pins("hubs", std::slice::from_ref(&b)).unwrap();
    let route = &editing.routes()[0];
    assert_eq!((route.hubs.clone(), route.legs.len()), (vec![a, c], 0));
    editing.remove_route(&glen.id).unwrap();
    assert!(editing.routes().is_empty());
    assert!(editing.remove_route(&glen.id).is_err());
}

#[test]
fn a_route_is_reordered_and_bent_keeping_the_bends_it_can() {
    let (_dir, mut e) = open();
    let square = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0], [0.0, 1000.0]];
    let zone = e.add_zone("Vale", &square).unwrap().zone.id;
    let town = fields(json!({"type": "town"}));
    let [a, b, c] = [100.0, 300.0, 500.0].map(|x| e.add_pin("hubs", "Hub", [x, 100.0], &town).unwrap().id);
    let order = |e: &Editing| e.routes().first().map(|r| r.hubs.clone()).unwrap_or_default();
    assert!(e.bend_route(&zone, &a, &[]).is_err() && e.route_lines(&zone).is_empty());
    e.route_after(&zone, &a, None).unwrap();
    e.route_after(&zone, &b, Some(&a)).unwrap();
    e.bend_route(&zone, &a, &[[200.0, 200.0]]).unwrap();
    e.route_after(&zone, &c, Some(&b)).unwrap();
    assert_eq!(order(&e), [a.clone(), b.clone(), c.clone()]);
    let lines: Vec<_> = e.route_lines(&zone).into_iter().map(|l| l.points).collect();
    assert_eq!(
        lines,
        [
            vec![[100.0, 100.0], [200.0, 200.0], [300.0, 100.0]],
            vec![[300.0, 100.0], [500.0, 100.0]]
        ]
    );
    assert!(e.bend_route(&zone, &c, &[]).is_err(), "nothing comes after it");
    // C between them parts A from B, and its bend goes.
    e.route_after(&zone, &c, Some(&a)).unwrap();
    assert_eq!(order(&e), [a.clone(), c.clone(), b.clone()]);
    assert!(e.routes()[0].legs.is_empty());
    e.bend_route(&zone, &a, &[[200.0, 200.0]]).unwrap();
    e.bend_route(&zone, &a, &[]).unwrap();
    assert!(e.routes()[0].legs.is_empty(), "straight again");
    assert!(e.route_after(&zone, &b, Some("nope")).is_err() && e.unroute(&zone, "nope").is_err());
    for hub in [&a, &b, &c] {
        e.unroute(&zone, hub).unwrap();
    }
    assert!(e.routes().is_empty(), "with none left it's gone");
    assert!(e.reroute(&zone, &[]).is_ok() && e.reroute("nope", &[]).is_err());
}
