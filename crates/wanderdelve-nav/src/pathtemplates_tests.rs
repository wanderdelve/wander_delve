//! The stock bridges, placed on the plate world's ground as /create places a template
//! (placedTemplate), turned, and walked: a search finds a way onto each of their floors that a fine
//! flood fill of steps a walker takes gets to, with room there for its body. Ported from the Go
//! server's pathtemplates_test.go.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::ground::{NavGround, StrideGround};
use crate::moves::horizontal;
use crate::pathing::{PATH_FAR_FT, find_path, walk_line};
use crate::pathmeshes::{PathMeshes, meshes_of};
use crate::testing::*;

/// On gentle ground, clear of the plate world's own slabs and caves.
const TEMPLATE_ANCHOR: [f64; 2] = [290.0, 470.0];

/// The slabs of the game's stock template with this id, as written.
fn stock_template(id: &str) -> Vec<Value> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/stock/templates.json");
    let collections: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in &collections {
        for t in c["templates"].as_array().into_iter().flatten() {
            if t["id"] == id {
                return t["slabs"].as_array().cloned().unwrap_or_default();
            }
        }
    }
    panic!("no stock template {id}");
}

/// The plate world with a stock template's slabs placed at TEMPLATE_ANCHOR, on the ground there,
/// turned by `turn` degrees, as placedTemplate places them; and where it's anchored.
fn template_world(id: &str, turn: f64) -> (StrideGround<TestWorld>, [f64; 3]) {
    let anchor = ground_at(&mesh_world(), TEMPLATE_ANCHOR[0], TEMPLATE_ANCHOR[1]);
    let r = turn.to_radians();
    let (c, s) = (r.cos(), r.sin());
    let mut placed = Vec::new();
    for (i, mut slab) in stock_template(id).into_iter().enumerate() {
        let at: Vec<f64> = slab["at"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let spin: Vec<f64> = slab["turn"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let (u, y, v) = (at[0], at[1], at[2]);
        slab["id"] = json!(format!("tmpl{i:04}"));
        slab["at"] = json!([
            anchor[0] + u * c + v * s,
            anchor[1] + y,
            anchor[2] - u * s + v * c
        ]);
        slab["turn"] = json!([spin[0] + turn, spin[1], spin[2]]);
        placed.push(slab);
    }
    let w = plate_world_with(|files| {
        edit_placed(files, |file| {
            let slabs = file["slabs"].as_array_mut().unwrap();
            slabs.extend(placed);
        });
    });
    (
        StrideGround {
            ground: w,
            stride: 3.0,
            radius: 1.5,
            mob: false,
        },
        anchor,
    )
}

/// How far apart a flood fill's places are.
const FLOOD_FT: f64 = 1.0;

/// Every place a walker gets to from `from` by steps FLOOD_FT across, each as walk_line walks it,
/// within `within` of `around`.
fn flood(g: &dyn NavGround, from: [f64; 3], around: [f64; 3], within: f64) -> Vec<[f64; 3]> {
    let key = |p: [f64; 3]| {
        (
            ((p[0] - from[0]) / FLOOD_FT).round() as i64,
            ((p[2] - from[2]) / FLOOD_FT).round() as i64,
            (p[1] / 0.5).round() as i64,
        )
    };
    let mut seen = HashSet::from([key(from)]);
    let (mut todo, mut out) = (vec![from], vec![from]);
    while let Some(at) = todo.pop() {
        for dx in [-1.0, 0.0, 1.0] {
            for dz in [-1.0, 0.0, 1.0] {
                let next = [at[0] + dx * FLOOD_FT, at[1], at[2] + dz * FLOOD_FT];
                if dx == 0.0 && dz == 0.0 || horizontal(next, around) > within {
                    continue;
                }
                let (end, ok, _) = walk_line(g, at, next);
                if ok && seen.insert(key(end)) {
                    todo.push(end);
                    out.push(end);
                }
            }
        }
    }
    out
}

/// Whether the pieces under `at` hold a body `radius` round it, not just its feet, as on the top of
/// a post.
fn room_on(m: &PathMeshes, at: [f64; 3], radius: f64) -> bool {
    [
        [0.0, 0.0],
        [radius, 0.0],
        [-radius, 0.0],
        [0.0, radius],
        [0.0, -radius],
    ]
    .iter()
    .all(|d| m.spot([at[0] + d[0], at[1], at[2] + d[1]]).is_some())
}

#[test]
fn paths_onto_stock_bridges() {
    for id in ["bstru018", "bstru095", "bstru096", "bstru097"] {
        for turn in [0.0, 37.0] {
            let (g, anchor) = template_world(id, turn);
            let from = ground_at(&g, anchor[0] - 45.0, anchor[2]);
            let meshes = meshes_of(&g);
            let mut decks: Vec<[f64; 3]> = flood(&g, from, anchor, 50.0)
                .into_iter()
                .filter(|&p| room_on(&meshes, p, 1.5))
                .collect();
            assert!(
                !decks.is_empty(),
                "{id} turned {turn}: the flood fill gets onto none of its floors"
            );
            decks.sort_by(|a, b| horizontal(*a, from).total_cmp(&horizontal(*b, from)));
            for k in 0..8 {
                let to = decks[k * (decks.len() - 1) / 7];
                let path = find_path(&g, from, to, 0.0, PATH_FAR_FT).unwrap_or_default();
                assert_eq!(
                    path.last(),
                    Some(&to),
                    "{id} turned {turn}: no way to {to:?}, which the flood fill gets to"
                );
                walkable(&g, from, &path);
            }
        }
    }
}
