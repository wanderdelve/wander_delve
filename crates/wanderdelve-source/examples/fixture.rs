//! Writes the fixture package, `testdata/package`, that the tests read: one Land of 2 x 2 chunks,
//! flat at 40 ft but for a hill, a painted patch, a pond with a stream running into it, a few trees
//! and a chair, and a small cave with a lamp in it.
//!
//!   cargo run -p wanderdelve-source --example fixture

use serde_json::{Map, Value, json};
use std::path::Path;
use wanderdelve_source::grid::{CELLS, Paint, Water};
use wanderdelve_source::placements::Blocking;
use wanderdelve_source::{Cave, Chunk, Dependency, Land, Manifest, Package, Placement, Span, Voxels};

fn object(v: Value) -> Map<String, Value> {
    v.as_object().expect("an object").clone()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/package");
    // Written over the fixture there, so a record that hasn't changed keeps its file and stamp.
    let mut p = Package::new(Manifest::new("fixture", "Fixture"));
    // Its quest names the stock items' oat cake.
    p.manifest.dependencies.push(Dependency {
        slug: "stock-gameplay".into(),
        version: Some("1.0".parse().expect("a version")),
        hash: None,
    });
    p.records
        .insert("world", "settings", object(json!({"name": "Fixture"})))
        .unwrap();
    p.records
        .insert(
            "creatures",
            "wolf-pup",
            object(json!({"id": "wolf-pup", "name": "Wolf Pup", "body": "wolf", "levels": [1, 2]})),
        )
        .unwrap();
    p.records
        .insert(
            "items",
            "custom_items/iron-ring",
            object(json!({"id": "custom_items/iron-ring", "name": "Iron Ring", "quality": "common", "itemLevel": 25, "slot": "finger"})),
        )
        .unwrap();
    p.records
        .insert(
            "npcs",
            "warden",
            object(json!({"id": "warden", "name": "Warden", "look": {}})),
        )
        .unwrap();
    p.records
        .insert("lore", "the-sleeper", object(json!({"slug": "the-sleeper", "title": "The Sleeper", "status": "canon", "body": "It dreams below."})))
        .unwrap();

    let mut land = Land::new("verdant").unwrap();
    land.settings = object(json!({"name": "Verdant", "score": "stock/open-vale"}));
    land.records
        .insert("quests", "tbfetch1", object(json!({"id": "tbfetch1", "name": "Fetch", "giver": "elsa0001", "objectives": [{"bring": "stock-gameplay:oat-cake", "count": 1}]})))
        .unwrap();
    land.records
        .insert(
            "spawns",
            "elsa0001",
            object(json!({"id": "elsa0001", "npc": "warden", "name": "Elsa", "at": [120, 40, 140]})),
        )
        .unwrap();
    land.records
        .insert(
            "cave-networks",
            "old-mine",
            object(json!({"slug": "old-mine", "hewn": true, "origin": [0, 0, 0], "box": [400, 100, 400, 416, 140, 408], "entrances": [{"id": "e1", "style": "mine", "width": 18, "length": 64, "slope": "down", "yaw": 180, "mouth": [408, 159.5, 410], "locked": false}]})),
        )
        .unwrap();

    for (cx, cz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        land.ground.insert(cx, cz, Chunk::flat(160));
    }
    // A hill in chunk (0, 0), off its edges.
    for gz in 100..200i64 {
        for gx in 100..200i64 {
            let d = (((gx - 150).pow(2) + (gz - 150).pow(2)) as f64).sqrt();
            let rise = (200.0 - d * 4.0).max(0.0) as i32;
            land.ground.set_height(gx, gz, 160 + rise);
        }
    }
    for gx in 300..310 {
        land.ground.set_terrain(gx, 300, 17 * 16 + 2);
    }
    land.ground
        .change(0, 0, wanderdelve_source::grid::Layer::Paint, |c| {
            let mut p = Paint::none();
            p.looks = [4, 11, Paint::NONE, Paint::NONE];
            p.patches[0] = 30;
            p.weights[0] = std::array::from_fn(|i| (i % 16) as u8);
            c.paint.set(64 * 2 + 3, p);
            c.blends.insert(
                (2 * 8 + 1) as u32 * CELLS as u32 + 3 * 8 + 2,
                std::array::from_fn(|i| (i * 100) as u16),
            );
        });
    land.ground
        .change(0, 0, wanderdelve_source::grid::Layer::Seeds, |c| {
            for i in 0..64 {
                c.seeds.set(64 * 10 + i, 17 * 16);
            }
        });
    land.ground
        .change(1, 1, wanderdelve_source::grid::Layer::Water, |c| {
            c.water.set(
                5,
                Water {
                    kind: 3,
                    level: 150,
                    wet: 0x00FF_FF00_0000_0000,
                },
            );
            c.water.set(
                6,
                Water {
                    kind: 5,
                    level: 156,
                    wet: u64::MAX,
                },
            );
            c.flows
                .insert(6, std::array::from_fn(|i| (16 * 64 + 8 + i % 2) as u16));
        });

    // Its own objects, each definition keeping its size, as a package's objects do.
    for (id, name, rect, height) in [
        ("oak", "Oak", [9.0, 9.0], 32.0),
        ("pine", "Pine", [6.0, 6.0], 40.0),
        ("chair", "Chair", [2.0, 2.0], 3.0),
        ("lamp", "Lamp", [1.0, 1.0], 2.0),
    ] {
        let definition = json!({
            "palette": [{"color": "#8a6a44", "param": true, "name": "wood"}],
            "pieces": [{"type": "box", "size": [rect[0], height, rect[1]], "at": [0, height / 2.0, 0], "turn": [0, 0, 0], "color": 0}],
            "footprint": {"rect": rect},
            "height": height,
        });
        let asset = wanderdelve_source::assets::Asset {
            meta: object(json!({"name": name, "tags": []})),
            file: format!("{id}.object.json"),
            bytes: (serde_json::to_string_pretty(&definition).unwrap() + "\n").into_bytes(),
            written: None,
        };
        p.assets.insert("objects", id, asset).unwrap();
    }

    let mut oak = Placement::new("oak", 1200.0, 1210.5);
    oak.turn = 45.0;
    oak.scale = 1.2311444133449163;
    land.placements.add(oak).unwrap();
    let mut pine = Placement::new("pine", 5000.25, 5000.0);
    pine.lift = -0.5;
    land.placements.add(pine).unwrap();
    let mut chair = Placement::new("chair", 4100.0, 300.0);
    chair.at = vec![4100.0, 41.5, 300.0];
    chair.by_hand = true;
    chair.blocking = Some(Blocking::None);
    chair.id = Some("objpfz92".to_string());
    chair.settings = Some(object(json!({"template": "bfur0035", "plain": false})));
    land.placements.add(chair).unwrap();

    let mut air = Voxels::empty([0, 0, 0], [400, 100, 400], [416, 140, 408]);
    for (i, col) in air.columns.iter_mut().enumerate() {
        *col = vec![Span {
            floor: 1,
            height: 4,
            open: i == 2,
        }];
    }
    let mut lamp = Placement::new("lamp", 404.0, 404.0);
    lamp.at = vec![404.0, 104.0, 404.0];
    land.caves
        .insert(
            "old-mine",
            Cave {
                decals: Vec::new(),
                regions: Vec::new(),
                voxels: air,
                objects: vec![lamp],
            },
        )
        .unwrap();

    p.lands.insert("verdant".to_string(), land);
    p.write(&root).unwrap();
    println!("wrote {}", root.display());
}
