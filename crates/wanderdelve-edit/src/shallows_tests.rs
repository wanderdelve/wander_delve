use wanderdelve_source::grid::Water;
use wanderdelve_source::land::{Chunk, Ground};

use crate::draft::{Draft, SEA, cell_at};
use crate::ops::{Changes, Op};

/// A chunk of sea floor 100 ft deep, with land 10 ft up over its western 512 ft and a pit that's
/// dry inland.
fn coast() -> Ground {
    let mut g = Ground::default();
    g.insert(0, 0, Chunk::flat(-400));
    for gz in 0..=512 {
        for gx in 0..=64 {
            g.set_height(gx, gz, 40);
        }
    }
    for gz in 200..=210 {
        for gx in 20..=30 {
            g.set_height(gx, gz, -80);
        }
    }
    let sea = Water {
        kind: SEA,
        level: 0,
        wet: u64::MAX,
    };
    for sz in 0..64 {
        for sx in 8..64 {
            g.set_water(sx, sz, sea);
        }
    }
    g
}

fn op(value: serde_json::Value) -> Op {
    let mut op = serde_json::json!({"op": "shallows"});
    op.as_object_mut()
        .unwrap()
        .extend(value.as_object().unwrap().clone());
    serde_json::from_value(op).unwrap()
}

#[test]
fn shallows_shelve_from_the_shore_to_the_deep_and_leave_the_land() {
    let mut g = coast();
    let c = op(serde_json::json!({"at": [512, 2048], "radius": 1000, "width": 1200}))
        .changes(&g)
        .unwrap();
    assert!(c.water.is_empty(), "the coast stays put");
    assert!(
        c.heights.iter().all(|&((gx, _), h)| gx > 64 && h <= -4),
        "only under the sea"
    );
    c.make(&mut g, &mut Default::default());
    let row: Vec<i32> = (66..240).map(|gx| g.height(gx, 256).unwrap()).collect();
    assert!(
        (-44..=-28).contains(&row[0]),
        "8 ft deep by the shore: {}",
        row[0]
    );
    assert!(row.windows(2).all(|w| w[1] <= w[0]), "{row:?}");
    assert_eq!(row[row.len() - 1], -400, "the deep");
    assert_eq!(g.height(25, 205), Some(-80), "the dry pit");
    assert_eq!(g.height(70, 2), Some(-400), "past its fade");
}

#[test]
fn shallows_in_an_outline_ease_out_inside_its_edge() {
    let g = coast();
    let ring = serde_json::json!([[400, 1000], [2000, 1000], [2000, 3000], [400, 3000]]);
    let heights = |fade: f64| {
        let c = op(serde_json::json!({"points": ring.clone(), "fade": fade}))
            .changes(&g)
            .unwrap();
        let mut g = g.clone();
        c.make(&mut g, &mut Default::default());
        (
            g.height(80, 126).unwrap(),
            g.height(80, 250).unwrap(),
            g.height(80, 120).unwrap(),
        )
    };
    let (edge, middle, out) = heights(500.0);
    assert!(edge < middle && middle > -250, "{edge} {middle}");
    assert_eq!(out, -400);
    let (edge, middle, _) = heights(0.0);
    assert_eq!(edge, middle, "no fade, no easing");
}

#[test]
fn what_cant_be_shallows_is_refused() {
    let no = |says: &str, value: serde_json::Value| {
        let e = op(value).check().unwrap_err();
        assert!(e.contains(says), "{e}");
    };
    let at = [0, 0];
    no("width", serde_json::json!({"at": at, "radius": 9, "width": 0}));
    no("depth", serde_json::json!({"at": at, "radius": 9, "depth": 100}));
    no("fade", serde_json::json!({"at": at, "radius": 9, "fade": -1}));
    no("give points", serde_json::json!({"at": at}));
    no("3 points", serde_json::json!({"points": [at, at]}));
}

#[test]
fn water_is_touched_up_by_hand_but_never_the_sea() {
    let mut g = coast();
    let lake = Water {
        kind: 2,
        level: 60,
        wet: 0b1,
    };
    g.set_water(4, 4, lake);
    let run = |g: &mut Ground, value: serde_json::Value| -> Result<Changes, String> {
        let op: Op = serde_json::from_value(value).unwrap();
        let c = op.changes(g)?;
        c.make(g, &mut Default::default());
        Ok(c)
    };
    let whole = serde_json::json!([[0, 0], [1000, 0], [1000, 1000], [0, 1000]]);
    run(
        &mut g,
        serde_json::json!({"op": "wet", "at": [268, 260], "radius": 9, "wet": true}),
    )
    .unwrap();
    assert_eq!(g.water(4, 4).unwrap().wet, 0b111 | 1 << 9);
    assert_eq!(g.water(5, 4).unwrap().wet, 0, "no water there to level with");

    let flow = |way: f64, speed: f64| serde_json::json!({"op": "water_flow", "points": whole.clone(), "direction": way, "speed": speed});
    let c = run(&mut g, flow(90.0, 2.0)).unwrap();
    assert_eq!(c.flows.len(), 1, "not the sea's");
    assert_eq!(g.flows(4, 4).unwrap()[0], 16 * 64 + 8);
    run(&mut g, flow(0.0, 0.0)).unwrap();
    assert_eq!(g.flows(4, 4), None);

    run(
        &mut g,
        serde_json::json!({"op": "wet", "points": whole.clone(), "wet": false}),
    )
    .unwrap();
    assert_eq!(g.water(4, 4), Some(Water::default()));
    assert_eq!(Draft::new(&g).wet(cell_at([800.0, 800.0])).unwrap().kind, SEA);
    assert!(run(&mut g, flow(0.0, 2.0)).unwrap_err().contains("no water"));
    let fast = serde_json::from_value::<Op>(flow(0.0, 20.0)).unwrap();
    assert!(fast.check().unwrap_err().contains("speed"));
}

#[test]
fn a_lake_stays_inside_its_outline_and_dries_what_it_replaces() {
    let mut g = coast();
    // A bowl 10 ft down with a closed-off hollow beside it.
    for gz in 100..=110 {
        for gx in (10..=20).chain(26..=30) {
            g.set_height(gx, gz, 0);
        }
    }
    let lake = |more: serde_json::Value| -> Op {
        let mut op =
            serde_json::json!({"op": "lake", "points": [[40, 760], [280, 760], [280, 920], [40, 920]]});
        op.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value(op).unwrap()
    };
    let run = |g: &mut Ground, op: &Op| op.changes(g).unwrap().make(g, &mut Default::default());
    let wet = |g: &Ground, gx: i64| Draft::new(g).wet((gx, 105)).map(|w| (w.kind, w.level));
    run(&mut g, &lake(serde_json::json!({"level": 8, "kind": "pond"})));
    assert_eq!(
        (wet(&g, 15), wet(&g, 28), wet(&g, 23)),
        (Some((3, 32)), None, None)
    );
    run(&mut g, &lake(serde_json::json!({"level": 4, "at": [228, 844]})));
    assert_eq!((wet(&g, 15), wet(&g, 28)), (None, Some((2, 16))));

    let Op::Lake(l) = lake(serde_json::json!({"level": 4})) else {
        unreachable!()
    };
    let m = l.measure(&Draft::new(&g)).unwrap();
    assert_eq!((m.lowest, m.highest, m.rim), (Some(0.0), Some(10.0), Some(10.0)));
    assert_eq!((m.deepest, m.average, m.area), (4.0, 4.0, m.cells as f64 * 64.0));
    let bare = crate::water::Lake { level: None, ..l };
    assert_eq!(bare.measure(&Draft::new(&g)).unwrap().cells, 0);
    assert!(bare.check().is_err());

    run(&mut g, &lake(serde_json::json!({"dry": true})));
    assert_eq!(wet(&g, 28), None);
    assert!(
        lake(serde_json::json!({"dry": true, "level": 2}))
            .check()
            .is_err()
    );
    let sea = Op::Lake(crate::water::Lake {
        points: vec![[400.0, 100.0], [900.0, 100.0], [900.0, 300.0]],
        level: Some(2.0),
        ..bare
    });
    assert!(sea.changes(&g).unwrap_err().contains("which has sea"));
}
