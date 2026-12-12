//! Line of sight on the cases client/src/play/sight.test.js runs too (the Go server's
//! testdata/sight.json), and through solids.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use wanderdelve_ground::{
    Footprint, ObjectSolid, SIGHT_CHEST_FT, SIGHT_EYE_FT, SightSolid, Slab, SolidRecipe, Thing, sight_clear,
};

fn testdata(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/");
    std::fs::read_to_string(format!("{dir}{name}")).unwrap()
}

#[derive(Deserialize)]
struct Ridge {
    x: f64,
    half: f64,
    top: f64,
    air: Option<[f64; 2]>,
}

#[derive(Deserialize)]
struct CaseThing {
    at: [f64; 2],
    #[serde(default)]
    yaw: f64,
    #[serde(default)]
    footprint: Footprint,
    #[serde(default)]
    height: f64,
    #[serde(default)]
    bottom: f64,
    #[serde(default)]
    scale: f64,
    solid: Option<SolidRecipe>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    clear: bool,
    #[serde(default)]
    feet: f64,
    from: Option<[f64; 3]>,
    to: Option<[f64; 3]>,
    ridge: Option<Ridge>,
    #[serde(default)]
    things: Vec<CaseThing>,
    #[serde(default)]
    slabs: Vec<String>,
}

#[test]
fn sight_cases() {
    let file: Value = serde_json::from_str(&testdata("sight.json")).unwrap();
    let named: HashMap<&str, Slab> = ["wall", "floor", "holed"]
        .into_iter()
        .map(|n| (n, Slab::read(file[n].clone()).unwrap()))
        .collect();
    let cases: Vec<Case> = serde_json::from_value(file["cases"].clone()).unwrap();
    assert!(!cases.is_empty());
    // Slabs have no holes now, so the case looking through one is left out.
    for c in cases
        .into_iter()
        .filter(|c| !c.slabs.iter().any(|s| s == "holed"))
    {
        let from = c.from.unwrap_or([0.0, c.feet, 0.0]);
        let to = c.to.unwrap_or([100.0, c.feet, 0.0]);
        let rock = |x: f64, y: f64, _z: f64| {
            Ok(match &c.ridge {
                Some(r) if (x - r.x).abs() <= r.half && y < r.top => {
                    r.air.is_none_or(|air| y < air[0] || y > air[1])
                }
                _ => y < 0.0,
            })
        };
        let solids: Vec<SightSolid> = c
            .things
            .iter()
            .map(|th| SightSolid {
                thing: Thing {
                    x: th.at[0],
                    z: th.at[1],
                    yaw: th.yaw,
                    footprint: th.footprint.clone(),
                    height: th.height,
                    scale: th.scale,
                    solid: th.solid.as_ref().map(|r| Arc::new(ObjectSolid::from_recipe(r))),
                    ..Default::default()
                },
                bottom: th.bottom,
            })
            .collect();
        let slabs: Vec<&Slab> = c.slabs.iter().map(|n| &named[n.as_str()]).collect();
        let a = [from[0], from[1] + SIGHT_EYE_FT, from[2]];
        let b = [to[0], to[1] + SIGHT_CHEST_FT, to[2]];
        assert_eq!(
            sight_clear(a, b, &rock, &solids, &slabs, &[]).unwrap(),
            c.clear,
            "{}",
            c.name
        );
    }
}

/// An object with a solid blocks sight by it, a doorway's opening letting it through.
#[test]
fn sight_by_solids() {
    let file: Value = serde_json::from_str(&testdata("solids.json")).unwrap();
    let recipe: SolidRecipe = serde_json::from_value(file["objects"]["doorway"].clone()).unwrap();
    let wall = SightSolid {
        thing: Thing {
            solid: Some(Arc::new(ObjectSolid::from_recipe(&recipe))),
            ..Default::default()
        },
        bottom: 0.0,
    };
    let no_rock = |_: f64, _: f64, _: f64| Ok(false);
    for (x, want) in [(0.0, true), (4.0, false)] {
        let got = sight_clear(
            [x, 3.0, -5.0],
            [x, 3.0, 5.0],
            &no_rock,
            std::slice::from_ref(&wall),
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(got, want, "at x {x}");
    }
}

/// Built objects say whether they're seen through: stock ones as their kinds have them, a World's own as
/// it defines them.
#[test]
fn seen_through_by_kind() {
    use wanderdelve_source::testing;
    let mut world = testing::bare();
    testing::own_kind(
        &mut world,
        "obj00001",
        serde_json::json!({"footprint": {"rect": [2, 4]}, "height": 6, "sink": 0}),
    );
    testing::own_kind(
        &mut world,
        "obj00002",
        serde_json::json!({"footprint": {"open": 1}, "height": 1, "sink": 0, "blocksSight": false}),
    );
    let (_dir, _, set) = testing::set_with(&mut world);
    let source = wanderdelve_world::source::Source::package(set, "bare").unwrap();
    let g = wanderdelve_ground::Ground::of(Arc::new(source), "main");
    for (id, want) in [
        ("stock-objects:b0042di0", true),
        ("stock-objects:b001devo", false),
        ("obj00002", true),
        ("obj00001", false),
    ] {
        assert_eq!(g.seen_through(id).unwrap(), want, "{id}");
    }
    assert!(!g.seen_through("boulder").unwrap());
}
