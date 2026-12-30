//! The Go server's structures_test.go and plinth_test.go, on the same testdata/structures.json.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::*;
use crate::max_climb;

fn testdata() -> serde_json::Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn structure(value: &serde_json::Value) -> Structure {
    let mut s = Structure::deserialize(value).unwrap();
    s.wear(Some(crate::structures::StructureLooks::stock()));
    s
}

fn placed(s: &Structure, at: [f64; 3], turn: f64) -> PlacedStructure {
    place(Arc::new(prepare(s)), at, turn)
}

/// The cases client/src/world/structures/walk.test.js runs too.
#[test]
fn structure_cases() {
    #[derive(Deserialize)]
    struct Placing {
        at: [f64; 3],
        turn: f64,
    }
    #[derive(Deserialize)]
    struct Footholds {
        at: [f64; 2],
        steepest: f64,
    }
    #[derive(Deserialize)]
    struct Hits {
        at: [f64; 2],
        radius: f64,
        ground: f64,
        top: f64,
    }
    #[derive(Deserialize)]
    struct Enters {
        from: [f64; 3],
        to: [f64; 3],
    }
    #[derive(Deserialize)]
    struct Footprint {
        at: [f64; 2],
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        structure: String,
        placement: Option<Placing>,
        footholds: Option<Footholds>,
        hits: Option<Hits>,
        enters: Option<Enters>,
        footprint: Option<Footprint>,
        want: serde_json::Value,
    }
    let file = testdata();
    let cases: Vec<Case> = Vec::deserialize(&file["cases"]).unwrap();
    assert!(!cases.is_empty());
    for c in cases {
        let (at, turn) = c.placement.map_or(([0.0; 3], 0.0), |p| (p.at, p.turn));
        let p = placed(&structure(&file["structures"][&c.structure]), at, turn);
        let name = &c.name;
        if let Some(f) = c.footholds {
            let want: Vec<f64> = Vec::deserialize(&c.want).unwrap();
            let got = p.footholds(f.at[0], f.at[1], f.steepest);
            assert!(
                got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| (g - w).abs() <= 1e-6),
                "{name}: footholds {got:?}, want {want:?}"
            );
        } else if let Some(h) = c.hits {
            let got = p.hits_trunk(h.at[0], h.at[1], h.radius, h.ground, h.top);
            assert_eq!(Some(got), c.want.as_bool(), "{name}: hits");
        } else if let Some(f) = c.footprint {
            let got = p.in_footprint(f.at[0], f.at[1]);
            assert_eq!(Some(got), c.want.as_bool(), "{name}: in footprint");
        } else if let Some(e) = c.enters {
            let got = p.enters(e.from, e.to, Through::Sight);
            assert_eq!(Some(got), c.want.as_bool(), "{name}: enters");
        }
    }
}

/// Translucent glass stops sight as well, and only light goes through it.
#[test]
fn translucent_glass_lets_only_light_through() {
    let mut cottage = structure(&testdata()["structures"]["cottage"]);
    for o in cottage.floors[0].walls.iter_mut().flat_map(|w| &mut w.openings) {
        o.translucent = o.glass;
    }
    let p = placed(&cottage, [0.0; 3], 0.0);
    let (a, b) = ([14.0, 6.0, -3.0], [14.0, 6.0, 3.0]);
    assert!(p.enters(a, b, Through::Walking) && p.enters(a, b, Through::Sight));
    assert!(!p.enters(a, b, Through::Light));
}

/// A walker's move stops at a glass window, though sight goes through it.
#[test]
fn glass_stops_moves_but_not_sight() {
    let p = placed(&structure(&testdata()["structures"]["cottage"]), [0.0; 3], 0.0);
    let (a, b) = ([14.0, 6.0, -3.0], [14.0, 6.0, 3.0]);
    assert!(p.enters(a, b, Through::Walking), "walked through glass");
    assert!(!p.enters(a, b, Through::Sight), "couldn't see through glass");
}

/// A dungeon's size of plan: n by n rooms of 16 ft on 3 floors, every inner wall with a doorway.
fn large_structure(n: usize) -> Structure {
    const ROOM: f64 = 16.0;
    let mut walls = Vec::new();
    let door = vec![StructureOpening {
        kind: "doorway".into(),
        along: ROOM / 2.0 - 3.0,
        width: 6.0,
        height: 9.0,
        ..Default::default()
    }];
    for i in 0..=n {
        for j in 0..n {
            let (a, b) = (i as f64 * ROOM, j as f64 * ROOM);
            let mut v = StructureWall {
                from: [a, b],
                to: [a, b + ROOM],
                ..Default::default()
            };
            let mut h = StructureWall {
                from: [b, a],
                to: [b + ROOM, a],
                ..Default::default()
            };
            if i > 0 && i < n {
                v.openings = door.clone();
                h.openings = door.clone();
            }
            walls.push(v);
            walls.push(h);
        }
    }
    let side = n as f64 * ROOM;
    let mut s = Structure {
        id: "dung0001".into(),
        ..Default::default()
    };
    for k in 0..3u8 {
        s.floors.push(StructureFloor {
            id: char::from(b'a' + k).to_string(),
            y: k as f64 * 15.0,
            height: 14.0,
            areas: vec![vec![
                vec![0.0, 0.0],
                vec![side, 0.0],
                vec![side, side],
                vec![0.0, side],
            ]],
            walls: walls.clone(),
            ..Default::default()
        });
    }
    s
}

/// Questions about a big plan look only at what's near, so they stay quick: walls stop you but for
/// their doorways, which a line through them all passes.
#[test]
fn large_structures_answer_quickly() {
    let p = placed(&large_structure(40), [0.0; 3], 0.0);
    assert!(
        p.hits_trunk(16.2, 2.0, 1.0, 1.5, 5.5)
            && !p.hits_trunk(8.0, 8.0, 1.0, 1.5, 5.5)
            && !p.hits_trunk(16.2, 8.0, 1.0, 1.5, 5.5),
        "walls in the wrong place"
    );
    assert!(
        p.enters([8.0, 2.0, 2.0], [108.0, 2.0, 2.0], Through::Walking)
            && !p.enters([8.0, 2.0, 8.0], [108.0, 2.0, 8.0], Through::Walking),
        "sight through a big plan is wrong"
    );
}

/// A roof over a big round hall has only the faces it needs, so it's worked out and walked quickly.
#[test]
fn large_round_roofs() {
    let round = vec![vec![0.0, -300.0, 180.0], vec![0.0, 300.0, 180.0]];
    let roofed = |style: &str, pitch: f64, overhang: f64| Structure {
        roofs: vec![StructureRoof {
            outline: round.clone(),
            y: 10.0,
            style: style.into(),
            pitch,
            overhang,
            ..Default::default()
        }],
        ..Default::default()
    };
    for style in ["hip", "gable", "shed", "cone", "dome"] {
        let start = Instant::now();
        let p = prepare(&roofed(style, 30.0, 2.0));
        assert!(
            !p.roofs.is_empty() && p.roofs.len() <= 3000,
            "a {style} roof has {} faces",
            p.roofs.len()
        );
        let took = start.elapsed();
        assert!(
            took <= Duration::from_secs(20),
            "a {style} roof took {took:?} to work out"
        );
    }
    let dome = prepare(&roofed("dome", 0.0, 0.0));
    let got = dome.footholds(0.0, 0.0, max_climb());
    assert!(
        got.len() == 1 && (got[0] - 311.0).abs() <= 1e-6,
        "a dome's top {got:?}, want [311]"
    );
}

/// A plinth is walked as client/src/world/structures/walk.test.js has it, with the same numbers: the
/// cottage on a plinth 2 ft out, its steps 1.2 ft deep, at its doorway 12 to 20 along its north wall.
#[test]
fn plinth() {
    let file = testdata();
    let read = |extra: &str| {
        let mut s = file["structures"]["cottage"].clone();
        if !extra.is_empty() {
            let extra: serde_json::Value = serde_json::from_str(extra).unwrap();
            for (k, v) in extra.as_object().unwrap() {
                s[k] = v.clone();
            }
        }
        prepare(&structure(&s))
    };
    let (plinth, plain) = (read(r#"{"plinth":{"out":2,"tread":1.2}}"#), read(""));
    let added = |p: &PreparedStructure, x: f64, z: f64| -> Vec<f64> {
        let own = plain.footholds(x, z, 1.0);
        p.footholds(x, z, 1.0)
            .into_iter()
            .filter(|y| !own.iter().any(|o| (o - y).abs() < 1e-9))
            .collect()
    };
    assert_eq!(added(&plinth, 5.0, -1.0), vec![0.0], "on the band");
    assert!(added(&plinth, 5.0, -2.5).is_empty(), "past the band");
    assert!(added(&plinth, 8.0, 12.0).is_empty(), "inside");
    for (z, want) in [(26.5, -0.75), (27.5, -1.5)] {
        let got = added(&plinth, 16.0, z);
        let highest = got.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            !got.is_empty() && (highest - want).abs() <= 1e-9,
            "steps at z {z}: {got:?}, want the highest {want}"
        );
    }
    assert_eq!(added(&plinth, 16.0, 26.5).len(), 8, "steps under the first");
    assert!(added(&plinth, 5.0, 26.5).is_empty(), "beside the door");
    // Stilts' own posts aren't under (5, -1), so anything here would be the plinth's.
    let stilted = read(r#"{"plinth":{"out":2},"foundation":"stilts"}"#);
    assert!(added(&stilted, 5.0, -1.0).is_empty(), "on stilts");
}

/// A hip stopped at a height is a skirt: sloped from its eaves up to there, open above.
#[test]
fn a_topped_hip_stops_where_its_told_open_above() {
    let roofed = |top: Option<f64>| {
        prepare(&Structure {
            roofs: vec![StructureRoof {
                outline: vec![vec![0.0, 0.0], vec![40.0, 0.0], vec![40.0, 40.0], vec![0.0, 40.0]],
                y: 10.0,
                style: "hip".into(),
                pitch: 45.0,
                top,
                ..Default::default()
            }],
            ..Default::default()
        })
    };
    let highest = |p: &PreparedStructure, x: f64, z: f64| {
        p.footholds(x, z, max_climb())
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let (plain, topped) = (roofed(None), roofed(Some(16.0)));
    assert!(
        (highest(&topped, 3.0, 20.0) - highest(&plain, 3.0, 20.0)).abs() < 1e-6,
        "its slopes stay"
    );
    for (x, z) in [(20.0, 20.0), (8.0, 20.0), (20.0, 32.0)] {
        assert_eq!(highest(&topped, x, z), f64::NEG_INFINITY, "open at ({x}, {z})");
    }
    assert!(highest(&plain, 20.0, 20.0) > 29.0, "a plain hip peaks");
}

#[test]
fn whats_over_a_spot_is_its_highest_floor_or_roof() {
    let data = testdata();
    let cottage = prepare(&structure(&data["structures"]["cottage"]));
    let over = cottage.cover_at(16.0, 12.0);
    let floors = cottage.footholds(16.0, 12.0, 0.0);
    assert!(
        over > *floors.last().unwrap(),
        "the roof's over its top floor: {over} {floors:?}"
    );
    assert_eq!(cottage.cover_at(-40.0, -40.0), f64::NEG_INFINITY);
    let b = cottage.bounds();
    assert!(b[0] <= 0.0 && b[3] >= 32.0 && b[4] >= over, "{b:?}");
    let empty = prepare(&Structure::default());
    assert_eq!(empty.bounds()[0], f64::INFINITY);
}

#[test]
fn a_tilted_object_in_a_structure_stands_in_the_way_where_it_leans() {
    let file = testdata();
    let with_post = |tilt: f64| {
        let mut s = file["structures"]["cottage"].clone();
        let post = serde_json::json!({"type": "post", "at": [8, 12], "yaw": 0, "tilt": tilt,
            "scale": 1, "footprint": {"rect": [1, 1]}, "height": 20});
        s["floors"][0]["objects"] = serde_json::json!([post]);
        placed(&structure(&s), [0.0, 0.0, 0.0], 0.0)
    };
    // Walking along x past it, z ft from the structure's anchor; the post stands at z 12.
    let crosses = |p: &PlacedStructure, z: f64| {
        let t = p.objects().next().expect("the post");
        t.stops(t.y, [3.0, t.y, z], [13.0, t.y, z])
    };
    let (upright, leaning) = (with_post(0.0), with_post(60f64.to_radians()));
    assert!(crosses(&upright, 12.0), "at its foot");
    assert!(!crosses(&upright, 16.0) && !crosses(&upright, 18.0));
    assert!(
        crosses(&leaning, 16.0) && crosses(&leaning, 18.0),
        "where it leans"
    );
    assert!(!crosses(&leaning, 8.0), "not behind");
}

#[test]
fn an_object_in_a_structure_stands_in_the_way_at_its_scale() {
    let file = testdata();
    let with_bed = |scale: f64| {
        let mut s = file["structures"]["cottage"].clone();
        let bed = serde_json::json!({"type": "bed", "at": [8, 12], "yaw": 0, "scale": scale,
            "footprint": {"rect": [2, 2]}, "height": 2});
        s["floors"][0]["objects"] = serde_json::json!([bed]);
        placed(&structure(&s), [0.0, 0.0, 0.0], 0.0)
    };
    let bed = |p: &PlacedStructure| p.objects().next().expect("the bed");
    // Walking along x past it, 1.5 ft off its middle: inside a 4 ft bed, outside a 2 ft one.
    let crosses = |p: &PlacedStructure| {
        let t = bed(p);
        t.stops(t.y, [3.0, t.y, 13.5], [13.0, t.y, 13.5])
    };
    let (small, big) = (with_bed(1.0), with_bed(2.0));
    assert!(!crosses(&small) && crosses(&big));
    assert_eq!(bed(&big).height, 4.0);
}

#[test]
fn a_floor_is_walked_on_where_it_s_clear() {
    let s = structure(&serde_json::json!({
        "theme": "brick",
        "floors": [{"id": "g", "y": 0, "height": 10, "areas": [[[0, 0], [10, 0], [10, 10], [0, 10]]]},
            {"id": "u", "y": 12, "height": 10, "areas": [[[0, 0], [10, 0], [10, 10], [0, 10]]],
            "clear": [[[2, 2], [5, 2], [5, 5], [2, 5]]]}]
    }));
    let p = placed(&s, [0.0, 0.0, 0.0], 0.0);
    let up = |x: f64, z: f64| {
        p.footholds(x, z, max_climb())
            .into_iter()
            .fold(f64::MIN, f64::max)
    };
    assert_eq!(up(3.5, 3.5), up(7.5, 7.5), "no one falls through it");
    assert!(up(3.5, 3.5) > 10.0);
}
