//! Cave networks joined to each other, and to a building's cellar: standing, moving, seeing and
//! finding a way through a join, and the rock round it.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use wanderdelve_ground::Ground;
use wanderdelve_source::caves::{Cave, Span, Voxels};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package, PackageSet};
use wanderdelve_world::source::Source;

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// A room of air from `low` to `high`, feet.
fn room(low: [i32; 3], high: [i32; 3]) -> Cave {
    let pad = [low[0] - 8, low[1], low[2] - 8];
    let mut v = Voxels::empty([0, 0, 0], pad, [high[0] + 8, high[1], high[2] + 8]);
    let (w, d) = v.size();
    for k in 2..d - 2 {
        for i in 2..w - 2 {
            v.columns[k * w + i] = vec![Span {
                floor: 0,
                height: ((high[1] - low[1]) / 4) as u16,
                open: false,
            }];
        }
    }
    Cave {
        decals: Vec::new(),
        regions: Vec::new(),
        voxels: v,
        objects: vec![],
    }
}

/// A Land of flat ground at 40 ft with rooms `west` and `east` 40 ft apart, whose floors are at
/// -20 and -12 ft, joined where `joined`; and a house at (800, 40, 800), 24 ft square, its cellar's
/// floor 12 ft down with a doorway in its east wall.
fn land(joins: &[Value]) -> (TempDir, Ground) {
    let mut p = Package::new(Manifest::new("pair", "Pair"));
    p.records
        .insert("world", "settings", map(json!({"name": "Pair"})))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(160));
    let rooms = [
        ("west", room([400, -20, 400], [460, 4, 460])),
        ("east", room([500, -12, 400], [560, 12, 460])),
        ("under", room([860, 12, 780], [920, 28, 840])),
        ("below", room([780, -20, 780], [920, 4, 840])),
    ];
    for (net, cave) in rooms {
        land.caves.insert(net, cave).unwrap();
        land.records
            .insert("cave-networks", net, map(json!({"slug": net})))
            .unwrap();
    }
    for j in joins {
        land.records
            .insert("cave-joins", j["id"].as_str().unwrap(), map(j.clone()))
            .unwrap();
    }
    let square = json!([[[0, 0], [24, 0], [24, 24], [0, 24]]]);
    let wall =
        |from: [i32; 2], to: [i32; 2], openings: Value| json!({"from": from, "to": to, "openings": openings});
    let round = |door: Value| {
        json!([
            wall([0, 0], [24, 0], json!([])),
            wall([24, 0], [24, 24], door),
            wall([24, 24], [0, 24], json!([])),
            wall([0, 24], [0, 0], json!([]))
        ])
    };
    let door = json!([{"kind": "doorway", "along": 12, "width": 6, "height": 8}]);
    let house = json!({"id": "house", "version": 1, "name": "House", "foundation": "solid", "plinth": {}, "floors": [
        {"id": "cellar", "y": -12, "height": 11, "areas": square, "walls": round(door)},
        {"id": "ground", "y": 0, "height": 10, "areas": square, "walls": round(json!([]))}]});
    p.records.insert("structures", "house", map(house)).unwrap();
    let placed = json!({"id": "home", "structure": "house", "at": [800, 40, 800], "turn": 0});
    land.records
        .insert("placed-structures", "home", map(placed))
        .unwrap();
    p.lands.insert("main".into(), land);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pair");
    p.write(&path).unwrap();
    let set = Arc::new(PackageSet::open(&[path]).unwrap());
    let g = Ground::of(Arc::new(Source::package(set, "pair").unwrap()), "main");
    (dir, g)
}

fn between(style: &str) -> Value {
    json!({"id": "j1", "width": 12, "height": 12, "style": style,
        "ends": [{"net": "west", "at": [456, -20, 430]}, {"net": "east", "at": [504, -12, 430]}]})
}

fn cellar() -> Value {
    json!({"id": "j2", "width": 8, "height": 9, "style": "timbered",
        "ends": [{"structure": "home", "at": [823.5, 28, 812]}, {"net": "under", "at": [864, 12, 812]}]})
}

/// Walks from `from` toward (x, z) a foot at a time, as moves are checked: where it got to.
fn walk(g: &Ground, from: [f64; 3], [x, z]: [f64; 2]) -> [f64; 3] {
    let mut at = from;
    let steps = (x - from[0]).hypot(z - from[2]).ceil();
    let (dx, dz) = ((x - from[0]) / steps, (z - from[2]) / steps);
    for _ in 0..steps as usize {
        let (nx, nz) = (at[0] + dx, at[2] + dz);
        let Some(stand) = g.at(nx, nz).unwrap().stand(at[1], 2.0) else {
            return at;
        };
        let to = [nx, stand.at, nz];
        if (to[1] - at[1]).abs() > 2.0 || g.enters(at, to).unwrap().is_some() {
            return at;
        }
        at = to;
    }
    at
}

#[test]
fn you_walk_and_see_from_one_network_into_another_through_a_join() {
    for style in ["crack", "arch", "timbered"] {
        let (_dir, g) = land(&[between(style)]);
        let there = walk(&g, [430.0, -20.0, 430.0], [530.0, 430.0]);
        assert!(
            (there[0] - 530.0).abs() < 0.1 && (there[1] + 12.0).abs() < 0.5,
            "{style}: {there:?}"
        );
        let back = walk(&g, there, [430.0, 430.0]);
        assert!(
            (back[0] - 430.0).abs() < 0.1 && (back[1] + 20.0).abs() < 0.5,
            "{style}: {back:?}"
        );
        assert!(
            g.sees([450.0, -20.0, 430.0], [505.0, -12.0, 430.0]).unwrap(),
            "{style}"
        );
        assert!(
            !g.sees([450.0, -20.0, 410.0], [510.0, -12.0, 410.0]).unwrap(),
            "{style}: through rock"
        );
        assert_eq!(g.cave_net(470.0, -15.0, 430.0).unwrap().as_deref(), Some("west"));
        assert_eq!(g.cave_net(490.0, -11.0, 430.0).unwrap().as_deref(), Some("east"));
    }
}

#[test]
fn rock_stands_between_a_cave_and_the_ground_over_it_but_not_across_a_join() {
    let (_dir, g) = land(&[between("arch")]);
    let up = g.height_at(450.0, 430.0).unwrap().unwrap() + 5.0;
    let along = g.height_at(450.0, 300.0).unwrap().unwrap() + 5.0;
    assert!(
        g.rock_between([450.0, up, 430.0], [450.0, -16.5, 430.0]).unwrap(),
        "the ceiling"
    );
    assert!(
        !g.rock_between([450.0, -14.5, 430.0], [505.0, -8.5, 430.0])
            .unwrap(),
        "the join"
    );
    assert!(
        g.rock_between([450.0, -14.5, 410.0], [510.0, -8.5, 410.0])
            .unwrap(),
        "the wall"
    );
    assert!(
        !g.rock_between([450.0, up, 430.0], [450.0, along, 300.0]).unwrap(),
        "over the ground"
    );
}

#[test]
fn rooms_with_no_join_are_shut_off() {
    let (_dir, g) = land(&[]);
    let there = walk(&g, [430.0, -20.0, 430.0], [530.0, 430.0]);
    assert!(there[0] < 462.0, "{there:?}");
    assert!(!g.sees([450.0, -20.0, 430.0], [505.0, -12.0, 430.0]).unwrap());
}

#[test]
fn a_joins_block_stands_in_the_way_beside_its_way_through() {
    let (_dir, g) = land(&[between("arch")]);
    // Its near end stands 4 ft out from the wall, 18 ft wide with the way 12 ft of it.
    let there = walk(&g, [440.0, -20.0, 437.5], [470.0, 437.5]);
    assert!((454.0..457.0).contains(&there[0]), "{there:?}");
}

#[test]
fn a_path_leads_over_a_joins_floor() {
    let (_dir, g) = land(&[between("timbered")]);
    let start = g.mesh_at(430.0, -20.0, 430.0).unwrap().expect("the west floor");
    let end = g.mesh_at(530.0, -12.0, 430.0).unwrap().expect("the east floor");
    let reach = |start, character: bool| {
        let (mut seen, mut todo) = (std::collections::HashSet::from([start]), vec![start]);
        while let Some(s) = todo.pop() {
            for step in g.mesh_steps(s).unwrap() {
                if !step.off && (step.character_walkable || !character) && seen.insert(step.to) {
                    todo.push(step.to);
                }
            }
        }
        seen
    };
    assert!(reach(start, true).contains(&end), "west to east");
    assert!(reach(end, true).contains(&start), "east to west");
}

#[test]
fn a_join_leads_from_a_cellars_doorway_into_a_cave() {
    let (_dir, g) = land(&[cellar()]);
    let there = walk(&g, [812.0, 28.0, 812.0], [890.0, 812.0]);
    assert!(
        (there[0] - 890.0).abs() < 0.1 && (there[1] - 12.0).abs() < 0.5,
        "{there:?}"
    );
    let back = walk(&g, there, [812.0, 812.0]);
    assert!(
        (back[0] - 812.0).abs() < 0.1 && (back[1] - 28.0).abs() < 0.5,
        "{back:?}"
    );
    assert!(g.sees([815.0, 28.0, 812.0], [830.0, 26.0, 812.0]).unwrap());
    let ways = g.entrances_near(812.0, 812.0, 20.0).unwrap();
    let door = ways
        .iter()
        .find(|e| e.inside[1] < 30.0)
        .expect("the cellar's doorway");
    assert!((door.outside[1] - 28.0).abs() < 1.0, "{door:?}");
    assert!(
        g.mesh_at(door.outside[0], door.outside[1], door.outside[2])
            .unwrap()
            .is_some()
    );
}

#[test]
fn you_walk_through_a_cave_under_a_building() {
    let (_dir, g) = land(&[]);
    let there = walk(&g, [790.0, -20.0, 812.0], [900.0, 812.0]);
    assert!(
        (there[0] - 900.0).abs() < 0.1 && (there[1] + 20.0).abs() < 0.5,
        "{there:?}"
    );
}
