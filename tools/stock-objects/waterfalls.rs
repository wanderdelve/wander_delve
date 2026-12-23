//! Waterfalls: falls of every shape and height, their lips, pools, mist and rapids. The water is
//! kept as it was tuned, read from `waterfalls.json` with the rock each fall had. The rock is
//! dressed to the style guide: weathered rock, moss along the dry ends of a fall's lip and on its
//! high stones, dark wet boulders round its pool.

use crate::kit::*;
use serde_json::{Map, Value};

const OLD: &str = include_str!("waterfalls.json");

const WATER: Paint = Paint::Fixed("#4f7f8f");
const FOAM: Paint = Paint::Fixed("#eef3f2");
const ROCK: Paint = Paint::Fixed("#6f6a62");
const MOUTH: Paint = Paint::Fixed("#1c1f21");
const WET: Paint = Paint::Fixed("#55514b");

pub fn build() -> Vec<Made> {
    let old: Map<String, Value> = serde_json::from_str(OLD).expect("waterfalls.json parses");
    old.iter().map(|(name, o)| fall(name, o)).collect()
}

/// A piece type from the old file, as the kit names it.
fn kind(t: &str) -> &'static str {
    match t {
        "flowingSurface" => "flowingSurface",
        "cloud" => "cloud",
        "sphere" => "sphere",
        "box" => "box",
        "dodecahedron" => "dodecahedron",
        _ => panic!("no piece type {t}"),
    }
}

fn three(v: &[Value]) -> [f64; 3] {
    [0, 1, 2].map(|i| v[i].as_f64().expect("a number"))
}

/// The old fall `name`: its water as it was, its rock dressed, its palette and flags kept.
fn fall(name: &str, o: &Value) -> Made {
    let h = o["height"].as_f64().expect("a height");
    let palette = o["palette"].as_array().expect("a palette");
    let paints: Vec<Paint> = [WATER, FOAM, ROCK, MOUTH][..palette.len()].to_vec();
    let water: Vec<Piece> = o["water"]
        .as_array()
        .expect("water")
        .iter()
        .map(|p| {
            let get = |k: &str| p[k].as_array().expect("three numbers").as_slice();
            let mut piece = Piece::new(
                kind(p["type"].as_str().expect("a type")),
                three(get("size")),
                three(get("at")),
                paints[p["color"].as_u64().expect("a colour") as usize],
            )
            .turned(three(get("turn")));
            for (k, v) in p.as_object().expect("a piece") {
                if !["type", "size", "at", "turn", "color"].contains(&k.as_str()) {
                    piece = piece.with(k, v.clone());
                }
            }
            piece
        })
        .collect();
    let mut rocks: Vec<Piece> = o["rock"]
        .as_array()
        .expect("rock")
        .iter()
        .map(|r| {
            let r = r.as_array().expect("a rock");
            let size = three(&r[1..4]);
            let every = (size.iter().cloned().fold(0., f64::max) / 6.).clamp(2., 5.);
            Piece::new(kind(r[0].as_str().expect("a type")), size, three(&r[4..7]), ROCK)
                .turned(three(&r[7..10]))
                .wearing(Material::Rock, every)
        })
        .collect();
    let room = 32 - water.len();
    while rocks.len() > room {
        let smallest = (0..rocks.len())
            .min_by(|&a, &b| {
                let v = |p: &Piece| p.size.iter().product::<f64>();
                v(&rocks[a]).total_cmp(&v(&rocks[b]))
            })
            .expect("a rock");
        rocks.remove(smallest);
    }
    let mut extra = vec![];
    let wide = water
        .iter()
        .filter(|p| p.kind == "flowingSurface")
        .map(|p| p.size[0])
        .fold(0., f64::max);
    for r in &rocks {
        let top = r.at[1] + r.size[1] / 2.;
        if r.kind == "box" && top >= 0.75 * h && r.size[0] > wide + 0.8 {
            let end = (r.size[0] - wide) / 2.;
            for s in [-1., 1.] {
                extra.push(
                    cuboid(
                        [end * 0.9, 0.25, r.size[2] * 0.92],
                        [r.at[0] + s * (r.size[0] / 2. - end * 0.45), top + 0.05, r.at[2]],
                        Paint::Moss,
                    )
                    .turned(r.turn),
                );
            }
        }
    }
    if h > 6. {
        let mut high: Vec<&Piece> = rocks
            .iter()
            .filter(|r| r.kind == "dodecahedron" && r.at[1] + r.size[1] / 2. >= 0.6 * h)
            .collect();
        high.sort_by(|a, b| (b.at[1] + b.size[1] / 2.).total_cmp(&(a.at[1] + a.size[1] / 2.)));
        for r in high.into_iter().take(2) {
            let top = r.at[1] + r.size[1] / 2.;
            extra.push(sphere(
                [r.size[0] * 0.6, 0.3, r.size[2] * 0.6],
                [r.at[0], top - 0.1, r.at[2]],
                Paint::Moss,
            ));
        }
    }
    let pool = water
        .iter()
        .find(|p| p.kind == "flowingSurface" && p.at[1] < 1.5 && p.fields.contains_key("patch"));
    if let (Some(pool), true) = (pool, h > 6.) {
        let radius = pool.fields["patch"]["radius"]
            .as_f64()
            .unwrap_or(pool.size[0] / 2.);
        for (k, (a, share)) in [(15., 1.), (165., 0.75), (200., 0.85), (340., 0.6)]
            .into_iter()
            .enumerate()
        {
            let (sa, ca) = f64::to_radians(a).sin_cos();
            let s = (radius * 0.4 * share).clamp(0.9, 6.);
            let [x, z] = [pool.at[0] + ca * radius * 0.95, pool.at[2] + sa * radius * 0.95];
            extra.push(
                dodecahedron([s, s * 0.7, s * 0.9], [x, s * 0.2, z], WET)
                    .turned([a, 0., 0.])
                    .wearing(Material::Rock, 2.),
            );
            if k == 0 {
                extra.push(sphere([s * 0.6, 0.25, s * 0.55], [x, s * 0.53, z], Paint::Moss));
            }
        }
    }
    let mut pieces = water;
    pieces.extend(rocks);
    let room = 32 - pieces.len();
    pieces.extend(extra.into_iter().take(room));
    let mut m = made(name, pieces).first(&paints);
    for (k, v) in o["fields"].as_object().expect("fields") {
        m = m.with(k, v.clone());
    }
    let drawn = m.definition().expect("a definition");
    let mut kept = palette.clone();
    kept.extend(
        drawn["palette"].as_array().expect("a palette")[palette.len()..]
            .iter()
            .cloned(),
    );
    m.with("palette", Value::Array(kept))
}
