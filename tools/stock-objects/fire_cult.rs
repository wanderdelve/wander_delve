//! What makes a lava cave a fire cult's: the Ember Covenant's halls under a desert city, where
//! initiates walk the coals and captives are fed to the lava to wake a sleeping fire lord.
//! Obsidian idols, a great bronze brazier, stepped fire altars and pillars, coal walks, cages
//! hung over the drop, a scorched sacrifice chute, banners and hangings in red, orange and black,
//! bronze flame discs, pyres, a gong, the leader's dais and throne, the captives' pens, shackles
//! and mats, and the small things the cult leaves lying about: ash candles, offering bowls, soot
//! sigils and ash handprints, fire irons, burnt scraps, prayer strips, incense and chains.
//!
//! The lava, basalt, vents and cinders are the volcanic collection's, and the smelting the
//! foundry's.

use crate::arcane::chain;
use crate::kit::*;
use crate::remains::{bone, skull};
use crate::volcanic::{embers, plume};
use serde_json::{Value, json};
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "fire-cult";

/// Fire's outer tongues, its hot core, and a candle's small flame.
const FIRE_OUT: &str = "#e04a18";
const FIRE_CORE: &str = "#ffc23a";
const CANDLE_FIRE: &str = "#ffc860";
/// Smoke, and incense's paler thread.
const SMOKE: Paint = Paint::Fixed("#77706a");
const INCENSE: Paint = Paint::Fixed("#c8c0b4");
/// Soot on stone and floors.
const SOOT: Paint = Paint::Fixed("#3e3632");
/// Fine pale ash blown round a heap.
const FINE_ASH: Paint = Paint::Fixed("#cdc8be");
/// Wax greyed with ash.
const ASH_WAX: Paint = Paint::Fixed("#bab2a2");
/// Rust bled down a wall or onto a floor.
const RUST: Paint = Paint::Fixed("#8a5a3a");
/// An idol's eyes and seams, and carved script, glowing a hot orange.
const EYE: Paint = Paint::Shining("#ffa040", 95);

/// The cult's cloths: deep red, orange and black.
const RED: Paint = Paint::Red;
const ORANGE: Paint = Paint::Gourd;
const BLACK: Paint = Paint::Char;
/// Brass fittings.
const BRASS: Paint = Paint::Gold;
/// Coal, a blue-black lit light enough to read.
const COAL: Paint = Paint::Slate;

pub fn build() -> Vec<Made> {
    let mut all = heroes();
    all.extend(furnishings());
    all.extend(small());
    // Small bits are drawn no thinner than a piece may be.
    for m in &mut all {
        for p in &mut m.pieces {
            p.size = p.size.map(|v| v.max(THINNEST_FT));
        }
    }
    all
}

fn fire_light(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": "#ff9a40", "motion": "flicker", "radius": radius, "strength": strength, "at": at})
}

fn candle_light(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": "#ffad5c", "motion": "flicker", "radius": radius, "strength": strength, "at": at})
}

fn glow_light(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": "#ff7a30", "motion": "steady", "radius": radius, "strength": strength, "at": at})
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// Tongues of stock fire, `n` of them, rising `h` from a bed `r` round at `at`, in `hex`.
fn tongues(at: [f64; 3], r: f64, h: f64, n: usize, seed: f64, hex: &'static str, ramp: u32) -> Piece {
    let rad = (r * 1.3 / (n as f64).sqrt()).clamp(0.05, r.max(0.05));
    let all: Vec<Tube> = (0..n)
        .map(|i| {
            let k = seed + i as f64 * 3.7;
            let a = i as f64 / n as f64 * TAU + wob(k) * 0.5;
            let out = if n == 1 { 0. } else { r * 0.55 };
            let [dx, dz] = [a.cos() * out, a.sin() * out];
            let tall = h * (0.7 + 0.3 * wob(k + 1.).abs());
            tube(vec![
                [at[0] + dx, at[1], at[2] + dz, rad],
                [
                    at[0] + dx * 0.75 + wob(k + 2.) * r * 0.12,
                    at[1] + tall * 0.4,
                    at[2] + dz * 0.75,
                    rad * 0.8,
                ],
                [
                    at[0] + dx * 0.3 + wob(k + 3.) * r * 0.2,
                    at[1] + tall,
                    at[2] + dz * 0.3,
                    (rad * 0.1).max(0.02),
                ],
            ])
        })
        .collect();
    let (packed, size, mid) = wanderdelve_edit::tube_set(&all, None, None);
    Piece::new("flowingSurface", size, mid, Paint::Fixed(hex))
        .with("surface", json!("flame"))
        .with("ramp", json!(ramp))
        .with("dissolve", json!({"end": 0.55, "edges": 0.7}))
        .with("sway", json!({"reach": (r * 0.08).clamp(0.02, 0.3)}))
        .with("speed", json!(1.4 + h * 0.25))
        .with("tubes", json!(packed))
}

/// A fire on a bed `r` round at `at`, `h` tall: wide red-orange tongues round a taller yellow core.
fn fire(at: [f64; 3], r: f64, h: f64, n: usize, seed: f64) -> Vec<Piece> {
    vec![
        tongues(at, r, h * 0.8, n, seed, FIRE_OUT, 2),
        tongues(
            [at[0], at[1] + h * 0.05, at[2]],
            r * 0.5,
            h,
            (n / 2).max(1),
            seed + 20.,
            FIRE_CORE,
            3,
        ),
    ]
}

/// The small flames of candles, a tongue `tall` high at each wick in `wicks`.
fn wick_flames(wicks: &[[f64; 3]], tall: f64) -> Piece {
    let k = tall / 0.42;
    let all: Vec<Tube> = wicks
        .iter()
        .enumerate()
        .map(|(i, &[x, y, z])| {
            tube(vec![
                [x, y, z, 0.08 * k],
                [x, y + 0.14 * k, z, 0.08 * k],
                [x + wob(i as f64) * 0.03, y + tall, z, 0.02],
            ])
        })
        .collect();
    let (packed, size, at) = wanderdelve_edit::tube_set(&all, None, None);
    Piece::new("flowingSurface", size, at, Paint::Fixed(CANDLE_FIRE))
        .with("surface", json!("flame"))
        .with("ramp", json!(3))
        .with("dissolve", json!({"end": 0.55, "edges": 0.7}))
        .with("sway", json!({"reach": 0.03}))
        .with("speed", json!(1.6))
        .with("tubes", json!(packed))
}

/// A thin thread of smoke rising `h` from `at`.
fn thread(at: [f64; 3], h: f64) -> Piece {
    Piece::new("cloud", [0.6, h, 0.6], [at[0], at[1] + h / 2., at[2]], INCENSE)
        .with("puff", json!("soft"))
        .with("count", json!(8))
        .with("cycle", json!(4.0))
        .with("motion", json!("rise"))
        .with("sizes", json!([0.12, 0.8]))
        .with("opacity", json!(0.3))
}

/// A ring lying flat, `r` round and `t` thick.
fn ring([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=16)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                [x + c * r, y, z + s * r, t]
            })
            .collect(),
    )
}

/// An arc of a ring lying flat, from angle `from` to `to` degrees.
fn arc([x, y, z]: [f64; 3], r: f64, t: f64, [from, to]: [f64; 2]) -> Tube {
    let n = (((to - from).abs() / 22.5).ceil() as usize).max(2);
    tube(
        (0..=n)
            .map(|i| {
                let a = (from + (to - from) * i as f64 / n as f64).to_radians();
                [x + a.cos() * r, y, z + a.sin() * r, t]
            })
            .collect(),
    )
}

/// Links of chain along `path`, each `long` long and `t` thick, flat and standing in turn.
fn links_along(path: &[[f64; 3]], long: f64, t: f64) -> Vec<Tube> {
    let step = long * 0.8;
    let mut out = vec![];
    let mut gone = 0.;
    let mut next = step / 2.;
    for w in path.windows(2) {
        let [a, b] = [w[0], w[1]];
        let v = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let seg = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if seg < 1e-6 {
            continue;
        }
        let d = v.map(|c| c / seg);
        // Across the chain: level where it can be, else along x.
        let flat_n = (d[2] * d[2] + d[0] * d[0]).sqrt();
        let p1 = if flat_n > 0.1 {
            [-d[2] / flat_n, 0., d[0] / flat_n]
        } else {
            [1., 0., 0.]
        };
        let p2 = [
            d[1] * p1[2] - d[2] * p1[1],
            d[2] * p1[0] - d[0] * p1[2],
            d[0] * p1[1] - d[1] * p1[0],
        ];
        while next <= gone + seg {
            let f = (next - gone) / seg;
            let c = [0, 1, 2].map(|i| a[i] + v[i] * f);
            let p = if out.len() % 2 == 0 { p1 } else { p2 };
            let r = long / 2.;
            out.push(tube(
                (0..=10)
                    .map(|j| {
                        let (sn, cs) = (j as f64 * TAU / 10.).sin_cos();
                        [
                            c[0] + d[0] * cs * r + p[0] * sn * r * 0.55,
                            c[1] + d[1] * cs * r + p[1] * sn * r * 0.55,
                            c[2] + d[2] * cs * r + p[2] * sn * r * 0.55,
                            t,
                        ]
                    })
                    .collect(),
            ));
            next += step;
        }
        gone += seg;
    }
    out
}

/// A path sagging from `a` to `b`, `sag` feet below the straight at its middle, in `n` steps.
fn sagging(a: [f64; 3], b: [f64; 3], sag: f64, n: usize) -> Vec<[f64; 3]> {
    (0..=n)
        .map(|i| {
            let f = i as f64 / n as f64;
            let dip = 4. * f * (1. - f) * sag;
            [
                a[0] + (b[0] - a[0]) * f,
                a[1] + (b[1] - a[1]) * f - dip,
                a[2] + (b[2] - a[2]) * f,
            ]
        })
        .collect()
}

/// A dome `size`, its flat floor at `foot`.
fn dome(size: [f64; 3], [x, y, z]: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, [x, y + size[1] / 2., z], paint)
}

/// A flat ragged patch `w` by `d` at `at`.
fn patch(s: &mut Steady, w: f64, d: f64, at: [f64; 3], paint: Paint) -> Piece {
    let n = 9;
    let outline: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64 * 360. + s.next(-12., 12.)).to_radians();
            let r = 0.5 * s.next(0.55, 1.0);
            [r * a.cos(), r * a.sin()]
        })
        .collect();
    Piece::new("polygon", [w, 0.1, d], at, paint)
        .with("outline", json!(outline))
        .turned([s.next(0., 360.), 0., 0.])
}

/// A flat shape `w` by `d` at `at` from `outline`, shares of its box, turned `yaw`.
fn shape(outline: &[[f64; 2]], w: f64, d: f64, at: [f64; 3], yaw: f64, paint: Paint) -> Piece {
    Piece::new("polygon", [w, 0.1, d], at, paint)
        .with("outline", json!(outline))
        .turned([yaw, 0., 0.])
}

/// A lump `w` across and `h` high sitting at (x, z), a little sunk in the floor.
fn lump(s: &mut Steady, w: f64, h: f64, [x, z]: [f64; 2], paint: Paint) -> Piece {
    let (w, h) = (w.max(0.1), h.max(0.1));
    let d = (w * s.next(0.7, 1.0)).max(0.1);
    dodecahedron([w, h, d], [x, h * 0.38, z], paint).turned([
        s.next(0., 360.),
        s.next(-15., 15.),
        s.next(-15., 15.),
    ])
}

/// Where a bit of a clump lies, in a patch `w` by `d`: bunched toward its -x side when `side`,
/// or toward its middle, thinning out.
fn spot(s: &mut Steady, [w, d]: [f64; 2], side: bool) -> [f64; 2] {
    let u = s.next(0., 1.);
    if side {
        let x = (u.powf(1.8) - 0.5) * w;
        let z = s.next(-0.5, 0.5) * d * (1. - 0.5 * u);
        [x, z]
    } else {
        let [x, z] = round(u.powf(1.6) * 0.5, s.next(0., 360.));
        [x * w, z * d]
    }
}

/// A heaped bed of glowing coals `w` by `d`, its foot at `at`'s height less half its heap: hot
/// coals, black ones among them and bright spots on top.
fn coal_bed(s: &mut Steady, [w, d]: [f64; 2], [x, y, z]: [f64; 3], n: usize) -> Vec<Piece> {
    let h = (w.min(d) * 0.25).clamp(0.15, 0.9);
    let foot = y - h * 0.5;
    let mut pieces = vec![dome([w, h, d], [x, foot, z], Paint::Coals)];
    for i in 0..n {
        let [dx, dz] = round(s.next(0., 0.38), s.next(0., 360.));
        let f = (dx * dx + dz * dz).sqrt() / 0.5;
        let top = foot + h * (1. - f * f).max(0.).sqrt();
        let c = (w.min(d) * s.next(0.1, 0.2)).max(0.12);
        let paint = match i % 3 {
            0 => Paint::Crust,
            1 => Paint::Coals,
            _ => Paint::Glow,
        };
        pieces.push(
            dodecahedron([c, c * 0.6, c], [x + dx * w, top, z + dz * d], paint).turned([
                s.next(0., 360.),
                0.,
                0.,
            ]),
        );
    }
    pieces
}

/// A flame sigil's outline: a teardrop with three tips, its point toward -z.
const FLAME: [[f64; 2]; 16] = [
    [0.0, -0.5],
    [0.08, -0.28],
    [0.2, -0.36],
    [0.18, -0.12],
    [0.34, -0.2],
    [0.32, 0.05],
    [0.36, 0.22],
    [0.22, 0.42],
    [0.0, 0.5],
    [-0.22, 0.42],
    [-0.36, 0.22],
    [-0.32, 0.05],
    [-0.34, -0.2],
    [-0.18, -0.12],
    [-0.2, -0.36],
    [-0.08, -0.28],
];

/// A hand's outline, fingers toward -z and thumb toward +x.
const HAND: [[f64; 2]; 19] = [
    [-0.22, 0.5],
    [0.2, 0.5],
    [0.28, 0.18],
    [0.48, -0.02],
    [0.42, -0.08],
    [0.25, 0.02],
    [0.27, -0.3],
    [0.19, -0.33],
    [0.15, -0.05],
    [0.13, -0.47],
    [0.05, -0.48],
    [0.03, -0.06],
    [0.0, -0.43],
    [-0.08, -0.44],
    [-0.09, -0.05],
    [-0.14, -0.3],
    [-0.21, -0.29],
    [-0.25, 0.0],
    [-0.27, 0.25],
];

/// A flame emblem standing up, facing +z, `h` tall with its foot at `at`: a tall middle tongue,
/// two leaning side tongues and a round foot, all `depth` thick.
fn flame_emblem([x, y, z]: [f64; 3], h: f64, depth: f64, paint: Paint) -> Vec<Piece> {
    vec![
        sphere([h * 0.62, h * 0.48, depth], [x, y + h * 0.24, z], paint),
        pyramid([h * 0.42, h * 0.85, depth], [x, y + h * 0.55, z], paint),
        pyramid([h * 0.3, h * 0.55, depth], [x - h * 0.2, y + h * 0.42, z], paint).turned([0., 0., 22.]),
        pyramid([h * 0.3, h * 0.55, depth], [x + h * 0.2, y + h * 0.42, z], paint).turned([0., 0., -22.]),
    ]
}

/// Turned to face +x where it faced +z, as a thing hung on a wall at x = 0 is.
fn to_wall(mut p: Piece) -> Piece {
    let [x, y, z] = p.at;
    p.at = [z, y, -x];
    p.turn[0] += 90.;
    p
}

/// An iron cage hanging from a hook at `top`: a dome cap, rings, bars round to a floor plate. Bars
/// at `gap` and the next are left out for a door.
fn cage([x, top, z]: [f64; 3], r: f64, h: f64, gap: Option<usize>) -> Vec<Piece> {
    let floor = top - 1. - h;
    let n = 10;
    let bars: Vec<Tube> = (0..n)
        .filter(|&i| gap.is_none_or(|g| i != g && i != (g + 1) % n))
        .map(|i| {
            let [c, s] = round(1., i as f64 * 36.);
            tube(vec![
                [x + c * r, top - 1., z + s * r, 0.06],
                [x + c * r * 1.06, top - 1. - h * 0.5, z + s * r * 1.06, 0.06],
                [x + c * r, floor, z + s * r, 0.06],
            ])
        })
        .collect();
    vec![
        tubes(
            &[ring([x, top - 0.12, z], 0.22, 0.07)],
            Paint::Worn,
            Section::POLE,
        ),
        cone([r * 2. + 0.3, 0.8, r * 2. + 0.3], [x, top - 0.65, z], Paint::Iron),
        tubes(&bars, Paint::Iron, Section::POLE),
        tubes(
            &[
                ring([x, top - 1., z], r, 0.09),
                ring([x, top - 1. - h * 0.5, z], r * 1.06, 0.08),
                ring([x, floor + 0.1, z], r, 0.09),
            ],
            Paint::Worn,
            Section::POLE,
        ),
        post(r * 2., 0.16, [x, floor, z], Paint::Rusty),
    ]
}

// The hero pieces: what a room is built round.

fn heroes() -> Vec<Made> {
    let mut all = vec![];
    for (m, k) in set(NAME, "obsidian idol", 2, obsidian_idol).into_iter().zip(1..) {
        let m = m.first(&[Paint::Obsidian, Paint::Basalt, Paint::LightStone]);
        all.push(
            if k == 1 {
                m.with("light", fire_light(28., 1.2, [0., 7.6, 0.6]))
            } else {
                m.with("light", glow_light(22., 1.0, [0., 10.9, 1.2]))
            }
            .tagged(&["idol", "statue", "obsidian", "fire-cult", "cult", "light"]),
        );
    }
    all.push(
        great_brazier()
            .first(&[Paint::Bronze, BRASS, Paint::Coals])
            .with("light", fire_light(60., 2.2, [0., 8.5, 0.]))
            .tagged(&["brazier", "fire", "bronze", "fire-cult", "boss", "light"]),
    );
    for m in set(NAME, "fire altar", 2, fire_altar) {
        all.push(
            m.first(&[Paint::Basalt, Paint::LightStone, Paint::Bronze])
                .with("light", fire_light(32., 1.4, [0., 6., 0.]))
                .tagged(&["altar", "fire", "fire-cult", "temple", "light"]),
        );
    }
    for (m, k) in set(NAME, "coal walk", 3, coal_walk).into_iter().zip(1..) {
        let light = match k {
            1 => {
                json!({"color": "#ff9a40", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [-2.5, 1, 0], "also": [[2.5, 1, 0]]})
            }
            2 => {
                json!({"color": "#ff9a40", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [-7.5, 1, 0], "also": [[-2.5, 1, 0], [2.5, 1, 0], [7.5, 1, 0]]})
            }
            _ => {
                json!({"color": "#ff9a40", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [-4, 1, -4], "also": [[1.5, 1, -4], [1.5, 1, 1.5]]})
            }
        };
        all.push(
            m.first(&[Paint::Coals, Paint::Stone, Paint::Char])
                .with("light", light)
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&[
                    "coal walk",
                    "coals",
                    "fire-cult",
                    "initiation",
                    "built-in",
                    "floor",
                    "light",
                ]),
        );
    }
    for m in set(NAME, "hanging cage", 2, hanging_cage) {
        all.push(
            m.first(&[Paint::Iron, Paint::Worn, Paint::Rusty])
                .see_through()
                .tagged(&["cage", "hanging", "ceiling", "iron", "captive", "fire-cult"]),
        );
    }
    all.push(
        cage_gantry()
            .first(&[Paint::Wood, Paint::Worn, Paint::Iron])
            .see_through()
            .tagged(&["gantry", "cage", "crane", "ledge", "captive", "fire-cult"]),
    );
    all.push(
        sacrifice_chute()
            .first(&[Paint::Stone, Paint::LightStone, Paint::Char])
            .tagged(&["chute", "sacrifice", "stone", "ledge", "fire-cult"]),
    );
    for (m, k) in set(NAME, "cult banner", 3, cult_banner).into_iter().zip(1..) {
        let (cloth, sigil) = BANNERS[k - 1];
        all.push(m.first(&[cloth, Paint::DarkWood, sigil]).see_through().tagged(&[
            "banner",
            "cloth",
            "sigil",
            "cult",
            "fire-cult",
        ]));
    }
    for (m, k) in set(NAME, "wall hanging", 2, wall_hanging).into_iter().zip(1..) {
        let (cloth, trim, sigil) = [(RED, BLACK, ORANGE), (BLACK, RED, BRASS)][k - 1];
        all.push(m.first(&[cloth, trim, sigil]).walk_through().tagged(&[
            "hanging",
            "tapestry",
            "cloth",
            "sigil",
            "wall",
            "fire-cult",
        ]));
    }
    for (m, k) in set(NAME, "flame sigil disc", 2, sigil_disc).into_iter().zip(1..) {
        let m = m.first(&[Paint::Bronze, BRASS, Paint::Basalt]);
        all.push(if k == 1 {
            m.tagged(&["sigil", "sun disc", "bronze", "cult", "fire-cult"])
        } else {
            m.walk_through()
                .tagged(&["sigil", "sun disc", "bronze", "wall", "cult", "fire-cult"])
        });
    }
    for (m, k) in set(NAME, "flame pillar", 2, flame_pillar).into_iter().zip(1..) {
        let top = PILLARS[k - 1] + 3.;
        all.push(
            m.first(&[Paint::Basalt, Paint::LightStone, Paint::Bronze])
                .with("light", fire_light(36., 1.4, [0., top, 0.]))
                .tagged(&["pillar", "column", "fire", "fire-cult", "temple", "light"]),
        );
    }
    all.push(
        ash_altar()
            .first(&[Paint::Basalt, Paint::Ash, Paint::LightStone])
            .with("light", fire_light(10., 0.5, [0.8, 3.4, 0.3]))
            .tagged(&["altar", "ash", "offering", "fire-cult", "light"]),
    );
    for (m, k) in set(NAME, "ember urn", 3, ember_urn).into_iter().zip(1..) {
        let h = URNS[k - 1];
        all.push(
            m.first(&[Paint::Clay, Paint::Brick, BLACK])
                .with("light", fire_light(10. + h * 2., 0.7, [0., h + 0.6, 0.]))
                .tagged(&["urn", "clay", "embers", "fire-cult", "light"]),
        );
    }
    for (m, k) in set(NAME, "pyre", 2, pyre).into_iter().zip(1..) {
        all.push(if k == 1 {
            m.first(&[Paint::Bark, Paint::PaleWood, Paint::Weathered])
                .tagged(&["pyre", "wood", "stake", "sacrifice", "fire-cult"])
        } else {
            m.first(&[Paint::Char, Paint::Coals, Paint::Weathered])
                .with("light", fire_light(50., 1.9, [0., 4.5, 0.]))
                .tagged(&["pyre", "wood", "stake", "sacrifice", "fire", "fire-cult", "light"])
        });
    }
    all.push(
        offering_niche()
            .first(&[Paint::Stone, Paint::LightStone, Paint::Bronze])
            .with("light", candle_light(14., 0.6, [0.8, 3.6, 0.]))
            .tagged(&[
                "niche",
                "shrine",
                "candles",
                "offering",
                "wall",
                "built-in",
                "fire-cult",
                "light",
            ]),
    );
    all.push(
        captives_pen()
            .first(&[Paint::Weathered, Paint::Iron, Paint::Worn])
            .repeating([PEN_FT, 0., 0.])
            .see_through()
            .tagged(&["pen", "stockade", "fence", "iron", "captive", "fire-cult"]),
    );
    for m in set(NAME, "wall shackles", 2, wall_shackles) {
        all.push(
            m.first(&[Paint::Iron, Paint::Rusty, Paint::Worn])
                .walk_through()
                .see_through()
                .tagged(&["shackles", "chains", "iron", "wall", "captive", "fire-cult"]),
        );
    }
    all
}

/// An obsidian idol on a stepped basalt plinth, glossy black with glowing eyes. The first is a
/// seated figure, hands on its knees, crowned in obsidian spikes with fire burning above them;
/// the second a tall faceless pillar under a hooded head, its eyes slits and a seam glowing up
/// its front, brass bands round it.
fn obsidian_idol(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut p = vec![
        cuboid([5.6, 0.7, 5.], [0., 0.35, 0.], Paint::Basalt).wearing(Material::Blocks, 2.5),
        cuboid([4.6, 0.6, 4.2], [0., 0.98, 0.], Paint::Basalt).wearing(Material::Blocks, 2.5),
        cuboid([4.8, 0.2, 4.4], [0., 1.36, 0.], Paint::LightStone),
    ];
    let b = 1.46;
    if k == 1 {
        p.extend([
            sphere([3.9, 1.2, 2.9], [0., b + 0.5, 0.3], Paint::Obsidian),
            post(2.3, 2.6, [0., b + 2.3, -0.1], Paint::Obsidian).tapered(1.25),
            sphere([3.1, 1.0, 1.8], [0., b + 3.6, -0.1], Paint::Obsidian),
            sphere([1.4, 1.6, 1.4], [0., b + 4.6, 0.], Paint::Obsidian),
            tubes(
                &[-1., 1.].map(|side| {
                    tube(vec![
                        [side * 1.35, b + 3.5, -0.1, 0.4],
                        [side * 1.55, b + 2.3, 0.3, 0.36],
                        [side * 1.05, b + 1.35, 1.0, 0.3],
                    ])
                }),
                Paint::Obsidian,
                Section::POLE,
            ),
            sphere([0.65, 0.42, 0.7], [-1.0, b + 1.25, 1.15], Paint::Obsidian),
            sphere([0.65, 0.42, 0.7], [1.0, b + 1.25, 1.15], Paint::Obsidian),
            post(1.5, 0.3, [0., b + 5.2, 0.], BRASS),
            cuboid([0.3, 0.12, 0.1], [-0.3, b + 4.7, 0.66], EYE),
            cuboid([0.3, 0.12, 0.1], [0.3, b + 4.7, 0.66], EYE),
            cuboid([0.14, 1.8, 0.1], [0., b + 2.4, 1.2], EYE).turned([0., 6., 0.]),
        ]);
        for i in 0..5 {
            let a = i as f64 * 72. + 90.;
            let [x, z] = round(0.55, a);
            p.push(
                pyramid(
                    [0.3, 0.9 + s.next(0., 0.3), 0.3],
                    [x, b + 5.75, z],
                    Paint::Obsidian,
                )
                .turned([-a, 0., -15.]),
            );
        }
        p.extend(fire([0., b + 5.4, 0.], 0.6, 2.4, 5, 1.));
    } else {
        p.extend([
            tubes(
                &[tube(vec![
                    [0., b, 0., 1.35],
                    [0.06, b + 4., 0., 1.22],
                    [0., b + 7.6, 0., 1.08],
                ])],
                Paint::Obsidian,
                Section {
                    sides: Some(6),
                    aspect: None,
                },
            ),
            cuboid([3.3, 1.4, 2.3], [0., b + 8.0, 0.], Paint::Obsidian),
            wedge([3.3, 0.6, 2.3], [0., b + 8.95, 0.], Paint::Obsidian).turned([0., 0., 0.]),
            sphere([1.8, 2.2, 1.8], [0., b + 9.4, 0.], Paint::Obsidian),
            pyramid([1.3, 0.9, 1.3], [0., b + 10.6, -0.2], Paint::Obsidian),
            cuboid([0.42, 0.1, 0.12], [-0.32, b + 9.5, 0.86], EYE),
            cuboid([0.42, 0.1, 0.12], [0.32, b + 9.5, 0.86], EYE),
            tubes(
                &[tube(vec![
                    [0., b + 0.4, 1.16, 0.1],
                    [0.06, b + 4., 1.05, 0.1],
                    [0., b + 7.2, 0.94, 0.1],
                ])],
                EYE,
                Section::POLE,
            ),
            tubes(
                &[
                    ring([0., b + 2., 0.], 1.32, 0.1),
                    ring([0.03, b + 6.4, 0.], 1.17, 0.1),
                ],
                BRASS,
                Section::POLE,
            ),
        ]);
        for side in [-1., 1.] {
            let h = s.next(1.6, 2.4);
            p.push(
                pyramid([0.6, h, 0.5], [side * 1.9, b + h * 0.4, 1.4], Paint::Obsidian).turned([
                    s.next(0., 90.),
                    0.,
                    -side * 12.,
                ]),
            );
        }
    }
    p
}

/// A great bronze brazier, a boss's: a bowl 8 ft across on three bowed legs braced by a brass ring,
/// lion's-paw feet, heaped above its rim with coals under a big fire, embers pouring up.
fn great_brazier() -> Made {
    let mut s = Steady::named("fire-cult/great brazier");
    let mut legs = vec![];
    let mut pieces = vec![];
    for i in 0..3 {
        let [c, sn] = round(1., i as f64 * 120. + 90.);
        legs.push(tube(vec![
            [c * 4.6, 0.4, sn * 4.6, 0.38],
            [c * 4.3, 1.6, sn * 4.3, 0.34],
            [c * 3.3, 3.2, sn * 3.3, 0.32],
            [c * 2.4, 4.3, sn * 2.4, 0.34],
        ]));
        pieces.push(sphere([1.1, 0.7, 1.1], [c * 4.7, 0.3, sn * 4.7], Paint::Bronze));
    }
    pieces.splice(
        0..0,
        [
            post(4.6, 2.4, [0., 5.0, 0.], Paint::Bronze).tapered(1.75),
            tubes(&legs, Paint::Bronze, Section::POLE),
            sphere([3.2, 1.4, 3.2], [0., 3.9, 0.], Paint::Bronze),
        ],
    );
    pieces.push(tubes(
        &[
            ring([0., 6.2, 0.], 3.9, 0.22),
            ring([0., 5.0, 0.], 3.05, 0.15),
            ring([0., 1.7, 0.], 4.25, 0.14),
        ],
        BRASS,
        Section::POLE,
    ));
    pieces.push(tubes(
        &[-1., 1.].map(|side| {
            tube(
                (0..=8)
                    .map(|i| {
                        let (sn, c) = (i as f64 * std::f64::consts::PI / 8.).sin_cos();
                        [side * (3.5 + sn * 0.5), 5.3 + c * 0.5, 0., 0.1]
                    })
                    .collect(),
            )
        }),
        BRASS,
        Section::POLE,
    ));
    pieces.extend(coal_bed(&mut s, [7.2, 7.2], [0., 6.2, 0.], 9));
    pieces.extend(fire([0., 6.4, 0.], 2.6, 6., 7, 3.));
    pieces.push(embers([5., 6., 5.], [0., 10., 0.], 24));
    made("great brazier", pieces)
}

/// A fire altar: a stepped basalt pedestal with light copings and bronze corner caps. The first
/// carries a bronze fire urn burning at its mouth; the second, broader and square, a wide bronze
/// bowl heaped with coals under a bigger fire, a bronze flame plaque on its front.
fn fire_altar(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut p = vec![];
    let widths: &[f64] = if k == 1 {
        &[4.6, 3.6, 2.6]
    } else {
        &[6.2, 5.0, 3.9]
    };
    let tier = if k == 1 { 0.8 } else { 0.7 };
    let mut y = 0.;
    for (i, &w) in widths.iter().enumerate() {
        let h = if i == widths.len() - 1 { tier + 0.4 } else { tier };
        p.push(cuboid([w, h, w], [0., y + h / 2., 0.], Paint::Basalt).wearing(Material::Blocks, 2.));
        p.push(cuboid(
            [w + 0.2, 0.2, w + 0.2],
            [0., y + h + 0.1, 0.],
            Paint::LightStone,
        ));
        y += h + 0.2;
    }
    let top = y;
    let w = widths[widths.len() - 1];
    for [x, z] in [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.]] {
        p.push(cuboid(
            [0.45, 0.32, 0.45],
            [x * w / 2., top - 0.1, z * w / 2.],
            Paint::Bronze,
        ));
    }
    if k == 1 {
        p.extend([
            post(0.9, 0.3, [0., top + 0.15, 0.], Paint::Bronze),
            sphere([1.6, 1.5, 1.6], [0., top + 0.95, 0.], Paint::Bronze),
            post(0.9, 0.45, [0., top + 1.8, 0.], Paint::Bronze),
            post(1.3, 0.2, [0., top + 2.05, 0.], BRASS),
            post(1.05, 0.12, [0., top + 2.12, 0.], Paint::Coals),
        ]);
        p.extend(fire([0., top + 2.15, 0.], 0.5, 2.4, 4, 2.));
        p.push(embers([1.2, 3., 1.2], [0., top + 4., 0.], 8));
    } else {
        p.extend([
            post(1.0, 0.5, [0., top + 0.25, 0.], Paint::Bronze),
            post(2.2, 0.9, [0., top + 0.95, 0.], Paint::Bronze).tapered(1.5),
            tubes(&[ring([0., top + 1.4, 0.], 1.6, 0.12)], BRASS, Section::POLE),
        ]);
        p.extend(coal_bed(s, [3.0, 3.0], [0., top + 1.4, 0.], 5));
        p.extend(fire([0., top + 1.5, 0.], 1.0, 3.2, 6, 4.));
        p.push(embers([2.4, 4., 2.4], [0., top + 4.5, 0.], 12));
        p.extend(flame_emblem(
            [0., 0.9, widths[1] / 2. + 0.05],
            1.1,
            0.14,
            Paint::Bronze,
        ));
    }
    p
}

/// A coal walk: a trench of glowing coals sunk level with the floor, edged with runs of stone
/// kerb, the floor round it scorched, bright streaks and black lumps in the coals and embers
/// lifting off. The first is short, the second long, the third turns a corner.
fn coal_walk(s: &mut Steady, k: usize) -> Vec<Piece> {
    // Each leg: its middle, the way it runs in degrees (0 along +x, 90 along +z), its length.
    let legs: Vec<([f64; 2], f64, f64)> = match k {
        1 => vec![([0., 0.], 0., 10.)],
        2 => vec![([0., 0.], 0., 20.)],
        _ => vec![([-1.4, -4.], 0., 9.2), ([1.5, 0.6], 90., 10.6)],
    };
    let wide = 3.4;
    let inside = |legs: &[([f64; 2], f64, f64)], me: usize, [x, z]: [f64; 2]| {
        legs.iter().enumerate().any(|(j, &([cx, cz], th, len))| {
            if j == me {
                return false;
            }
            let [c, sn] = round(1., th);
            let (dx, dz) = (x - cx, z - cz);
            let u = dx * c + dz * sn;
            let v = -dx * sn + dz * c;
            u.abs() < len / 2. + 0.3 && v.abs() < wide / 2. + 0.9
        })
    };
    let mut p = vec![];
    for (i, &([cx, cz], th, len)) in legs.iter().enumerate() {
        let [c, sn] = round(1., th);
        let world = |u: f64, v: f64| [cx + u * c - v * sn, cz + u * sn + v * c];
        p.push(
            cuboid([len + 1.6, 0.1, wide + 2.4], [cx, 0., cz], Paint::Char)
                .turned([-th, 0., 0.])
                .mark(),
        );
        p.push(cuboid([len, 0.24, wide - 0.5], [cx, 0.04, cz], Paint::Coals).turned([-th, 0., 0.]));
        let runs = (len / if k == 2 { 4. } else { 3.2 }).round() as usize;
        let run = len / runs as f64;
        for side in [-1., 1.] {
            for r in 0..runs {
                let u = -len / 2. + (r as f64 + 0.5) * run;
                let v = side * (wide / 2. + 0.45);
                let ends = [world(u - run / 2., v), world(u, v), world(u + run / 2., v)];
                if ends.iter().any(|&e| inside(&legs, i, e)) {
                    continue;
                }
                let [x, z] = world(u + s.next(-0.1, 0.1), v + s.next(-0.08, 0.08));
                let h = s.next(0.45, 0.65);
                p.push(
                    cuboid([run - 0.15, h, 0.9], [x, h / 2. - 0.05, z], Paint::Stone)
                        .turned([-th + s.next(-3., 3.), 0., s.next(-2., 2.)])
                        .wearing(Material::Blocks, 2.),
                );
            }
        }
        for _ in 0..((len / 3.5).round() as usize).max(2) {
            let [x, z] = world(s.next(-len * 0.45, len * 0.45), s.next(-0.9, 0.9));
            p.push(
                sphere(
                    [s.next(0.8, 1.6), 0.12, s.next(0.4, 0.7)],
                    [x, 0.16, z],
                    Paint::Glow,
                )
                .turned([-th + s.next(-30., 30.), 0., 0.]),
            );
        }
        for _ in 0..((len / 7.).round() as usize).max(1) {
            let [x, z] = world(s.next(-len * 0.4, len * 0.4), s.next(-0.8, 0.8));
            let c = s.next(0.35, 0.5);
            p.push(dodecahedron([c, c * 0.6, c], [x, 0.17, z], Paint::Crust).turned([
                s.next(0., 360.),
                0.,
                0.,
            ]));
        }
        let [x, z] = world(0., 0.);
        let [ex, ez] = [(len * c).abs().max(wide * 0.8), (len * sn).abs().max(wide * 0.8)];
        p.push(embers([ex * 0.9, 2.5, ez * 0.9], [x, 1.4, z], 6 + len as u32 / 2));
    }
    p
}

/// A hanging cage on a chain from a ceiling plate, everything hanging below its origin at the
/// ceiling. The first is empty, its door bars gone; the second is longer and holds the bones of
/// whoever was left in it, a skull among them and an arm bone poking out through the bars.
fn hanging_cage(_s: &mut Steady, k: usize) -> Vec<Piece> {
    let links = [5, 8][k - 1];
    let top = -(links as f64 * 0.64 + 0.3);
    let (r, h) = [(1.4, 5.), (1.6, 6.)][k - 1];
    let mut p = vec![
        cuboid([0.9, 0.2, 0.9], [0., -0.1, 0.], Paint::Iron),
        tubes(
            &chain([0., -0.15, 0.], links, 0.8, 0.07),
            Paint::Iron,
            Section::POLE,
        ),
    ];
    p.extend(cage([0., top, 0.], r, h, if k == 1 { Some(2) } else { None }));
    let floor = top - 1. - h + 0.1;
    if k == 2 {
        p.extend(skull(0.7, [0.3, floor + 0.38, 0.4], 30.));
        p.extend(bone(1.2, 0.12, [-0.3, floor + 0.12, -0.2], 40.));
        p.extend(bone(0.9, 0.1, [0.2, floor + 0.12, -0.6], -20.));
        p.push(rod(
            0.12,
            1.6,
            [r + 0.1, floor + 0.5, 0.2],
            Paint::Bone,
            10.,
            -25.,
        ));
        p.push(tubes(
            &[0.35, 0.6, 0.85].map(|y| ring([-0.2, floor + y, 0.1], 0.38 - y * 0.15, 0.06)),
            Paint::Bone,
            Section::POLE,
        ));
    }
    p
}

/// A cage gantry standing on a ledge at x = 0 and reaching out over the drop along +x: a timber
/// post on a sill frame weighted with stone at its back, an arm braced out 8 ft, a pulley at its
/// end with a chain down to a cage hanging below the ledge, and a winch drum at the post's foot
/// with its chain run up and along the arm.
fn cage_gantry() -> Made {
    let mut p = vec![];
    for z in [-1.2, 1.2] {
        p.push(cuboid([7.6, 0.7, 0.7], [-3.2, 0.35, z], Paint::Wood).wearing(Material::Grain, 2.));
    }
    p.extend([
        cuboid([0.7, 0.7, 3.2], [-6.2, 1.05, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([1.9, 1.4, 2.4], [-6.1, 2.1, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([1.6, 1.0, 2.0], [-6.0, 3.3, 0.1], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([0.9, 10.6, 0.9], [-3., 6.0, 0.], Paint::Wood)
            .turned([0., 0., -1.])
            .wearing(Material::Grain, 2.5),
        cuboid([12.6, 0.8, 0.8], [2.5, 10.9, 0.], Paint::Wood)
            .turned([0., 0., 1.5])
            .wearing(Material::Grain, 2.5),
        tubes(
            &[tube(vec![[-2.6, 6., 0., 0.32], [2.6, 10.45, 0., 0.32]])],
            Paint::Wood,
            Section::plank(1.),
        ),
        tubes(
            &[tube(vec![[-3.7, 10.8, 0., 0.08], [-5.9, 3.8, 0.1, 0.08]])],
            Paint::Rope,
            Section::POLE,
        ),
        cuboid([1.05, 0.35, 1.05], [-3., 10.0, 0.], Paint::Worn),
        cuboid([1.05, 0.35, 1.05], [-3., 1.2, 0.], Paint::Worn),
        cuboid([0.35, 1.0, 1.0], [8.4, 11.1, 0.], Paint::Worn),
        cuboid([0.2, 0.9, 0.5], [8.3, 10.2, 0.], Paint::Iron),
        wheel(1.0, 0.3, [8.3, 9.85, 0.], Paint::Worn),
        tubes(&chain([8.3, 9.4, 0.], 11, 0.8, 0.07), Paint::Iron, Section::POLE),
        zrod(1.0, 1.8, [-2.0, 1.6, 0.], Paint::Wood),
        tubes(
            &[tube(vec![
                [-2.0, 1.6, 1.0, 0.07],
                [-2.0, 2.4, 1.1, 0.07],
                [-1.6, 2.4, 1.1, 0.07],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![
                [-1.6, 2.0, 0., 0.06],
                [-2.5, 10.4, 0., 0.06],
                [8.0, 10.65, 0., 0.06],
                [8.6, 10.2, 0., 0.06],
            ])],
            Paint::Iron,
            Section::POLE,
        ),
    ]);
    let top = 9.4 - 11. * 0.64 - 0.1;
    p.extend(cage([8.3, top, 0.], 1.2, 4.5, None));
    made("cage gantry", p)
}

/// A sacrifice chute: a scorched stone channel sloping down from a raised platform, reached by
/// steps at its back, to a bronze lip over the drop at its +x end. Iron stakes along its walls
/// hold chains run down the channel to open cuffs, soot blackens its foot, and embers rise from
/// what's below.
fn sacrifice_chute() -> Made {
    let slope: f64 = (3.2f64 / 10.).atan().to_degrees();
    let on = |x: f64| 0.8 + (4. - x) * 0.32;
    let mut p = vec![
        cuboid([4.5, 4., 5.], [-8.25, 2., 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([4.7, 0.3, 5.2], [-8.25, 4.1, 0.], Paint::LightStone),
        cuboid([1.4, 2.7, 3.2], [-11.2, 1.35, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([1.4, 1.35, 3.2], [-12.6, 0.68, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([10., 0.8, 4.], [-1., 0.4, 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        wedge([4., 3.2, 10.], [-1., 2.4, 0.], Paint::Stone)
            .turned([90., 0., 0.])
            .wearing(Material::Blocks, 2.5),
        cuboid([10.6, 0.12, 2.8], [-1., on(-1.) + 0.02, 0.], Paint::Char).turned([0., 0., -slope]),
        cuboid([3.5, 0.12, 2.2], [2.4, on(2.4) + 0.06, 0.], SOOT).turned([0., 0., -slope]),
        cuboid([0.12, 0.7, 2.6], [4.06, 0.45, 0.], SOOT),
        cuboid([0.9, 0.15, 2.8], [4.3, 0.85, 0.], Paint::Bronze),
    ];
    for z in [-1.7, 1.7] {
        p.push(cuboid([10.6, 0.8, 0.6], [-1., on(-1.) + 0.4, z], Paint::LightStone).turned([0., 0., -slope]));
    }
    let mut stakes = vec![];
    let mut links = vec![];
    let mut cuffs = vec![];
    for (i, x) in [-4.5f64, -1.2, 2.0].into_iter().enumerate() {
        let z = if i % 2 == 0 { -1.7 } else { 1.7 };
        let y = on(x) + 0.8;
        stakes.push(tube(vec![[x, y - 0.2, z, 0.1], [x, y + 0.6, z, 0.09]]));
        cuffs.push(ring([x, y + 0.55, z], 0.18, 0.05));
        let toward = -z.signum();
        let end = [x + 2.2, on(x + 2.2) + 0.12, z + toward * 1.1];
        links.extend(links_along(
            &[
                [x, y + 0.5, z],
                [x + 0.4, on(x + 0.4) + 0.15, z + toward * 0.5],
                end,
            ],
            0.4,
            0.05,
        ));
        cuffs.push(arc([end[0] + 0.3, end[1], end[2]], 0.22, 0.06, [0., 290.]));
    }
    p.push(tubes(&stakes, Paint::Worn, Section::POLE));
    p.push(tubes(&links, Paint::Iron, Section::POLE));
    p.push(tubes(&cuffs, Paint::Rusty, Section::POLE));
    p.push(embers([3., 6., 4.], [5.8, 1.5, 0.], 10));
    made("sacrifice chute", p)
}

/// Each banner's cloth and its sigil's colour: red with brass, orange with black, black with
/// orange.
const BANNERS: [(Paint, Paint); 3] = [(RED, BRASS), (ORANGE, BLACK), (BLACK, ORANGE)];

/// A cult banner: a tall dark pole on a basalt foot with a brass flame finial, a crossbar, and a
/// cloth hung from it with a flame sigil, edged in a third colour. The first is red with a brass
/// fringe; the second orange, cut in a swallowtail; the third black, longest, its foot in tatters.
fn cult_banner(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (cloth, sigil) = BANNERS[k - 1];
    let trim = [BLACK, RED, RED][k - 1];
    let h = [11., 13., 14.5][k - 1];
    let w = [3.2, 3.6, 2.6][k - 1];
    let long = [5.5, 6.5, 8.][k - 1];
    let bar = h - 0.8;
    let mid = w / 2. + 0.15;
    let lean = s.next(-1.5, 1.5);
    let mut p = vec![
        post(0.3, h, [0., h / 2., 0.], Paint::DarkWood)
            .turned([0., lean, 0.])
            .wearing(Material::Grain, 2.),
        cuboid([1.6, 0.8, 1.6], [0., 0.4, 0.], Paint::Basalt).wearing(Material::Blocks, 1.5),
        sphere([0.5, 0.5, 0.5], [0., h + 0.15, 0.], sigil),
        cone([0.45, 1.1, 0.45], [0., h + 0.85, 0.], BRASS),
        rod(0.18, w + 0.6, [mid, bar, 0.], Paint::DarkWood, 0., 0.),
        sphere([0.3, 0.3, 0.3], [w + 0.45, bar, 0.], BRASS),
        cuboid([w + 0.1, 0.3, 0.16], [mid, bar - 0.25, 0.], trim),
    ];
    let body = if k == 2 { long - 1.4 } else { long };
    p.push(cuboid([w, body, 0.1], [mid, bar - 0.1 - body / 2., 0.], cloth).turned([s.next(-3., 3.), 0., 0.]));
    for x in [0.25, w + 0.05] {
        p.push(cuboid([0.22, body, 0.13], [x, bar - 0.1 - body / 2., 0.], trim));
    }
    let foot = bar - 0.1 - body;
    match k {
        1 => {
            p.push(cuboid([w, 0.35, 0.14], [mid, foot - 0.1, 0.], sigil));
            let fringe: Vec<Tube> = (0..9)
                .map(|i| {
                    let x = 0.3 + i as f64 / 8. * (w - 0.3);
                    tube(vec![
                        [x, foot - 0.2, 0., 0.05],
                        [x + wob(i as f64) * 0.04, foot - 0.75, 0., 0.05],
                    ])
                })
                .collect();
            p.push(tubes(&fringe, sigil, Section::POLE));
        }
        2 => {
            for side in [-1., 1.] {
                p.push(
                    cuboid(
                        [w * 0.42, 1.6, 0.1],
                        [mid + side * w * 0.29, foot - 0.7, 0.],
                        cloth,
                    )
                    .turned([0., 0., side * 6.]),
                );
            }
        }
        _ => {
            for i in 0..5 {
                let x = 0.4 + i as f64 / 4. * (w - 0.5);
                let l = s.next(0.5, 1.6);
                p.push(
                    cuboid([s.next(0.3, 0.5), l, 0.1], [x, foot - l / 2. + 0.05, 0.], cloth).turned([
                        0.,
                        0.,
                        s.next(-6., 6.),
                    ]),
                );
            }
        }
    }
    p.extend(flame_emblem(
        [mid, bar - long * 0.62, 0.],
        long * 0.32,
        0.16,
        sigil,
    ));
    if k == 1 {
        p.push(
            Piece::new(
                "cylinder",
                [1.9, 0.12, 1.9],
                [mid, bar - long * 0.62 + long * 0.12, 0.],
                trim,
            )
            .turned([0., 90., 0.]),
        );
    }
    p
}

/// A wall hanging, hung flat against a wall at x = 0 and facing +x: a cloth on a rod held out
/// on iron brackets, edged in a second colour, a sigil on it. The first is long and red with an
/// orange flame; the second wide and black, a brass sun disc round a red flame, its foot ragged.
fn wall_hanging(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (cloth, trim, sigil) = [(RED, BLACK, ORANGE), (BLACK, RED, BRASS)][k - 1];
    let (w, long, top) = [(3., 7., 10.), (5.5, 5., 9.)][k - 1];
    let mid = top - 0.1 - long / 2.;
    let mut p = vec![
        cuboid([0.1, long, w], [0.3, mid, 0.], cloth),
        cuboid([0.12, long, 0.28], [0.32, mid, -w / 2. + 0.14], trim),
        cuboid([0.12, long, 0.28], [0.32, mid, w / 2. - 0.14], trim),
        cuboid([0.14, 0.35, w + 0.06], [0.32, top - 0.25, 0.], trim),
        zrod(0.16, w + 0.6, [0.4, top, 0.], Paint::DarkWood),
        sphere([0.28, 0.28, 0.28], [0.4, top, -w / 2. - 0.35], BRASS),
        sphere([0.28, 0.28, 0.28], [0.4, top, w / 2. + 0.35], BRASS),
    ];
    for z in [-w / 2. + 0.3, w / 2. - 0.3] {
        p.push(cuboid([0.5, 0.2, 0.2], [0.25, top + 0.12, z], Paint::Iron));
    }
    let foot = top - 0.1 - long;
    if k == 1 {
        p.push(cuboid([0.14, 0.4, w + 0.06], [0.32, foot + 0.25, 0.], trim));
        p.extend(
            flame_emblem([0., mid - 1.4, 0.38], 2.6, 0.14, sigil)
                .into_iter()
                .map(to_wall),
        );
        p.push(to_wall(
            pyramid([1.2, 0.8, 0.1], [0., foot - 0.35, 0.3], cloth).turned([0., 0., 180.]),
        ));
    } else {
        p.push(rod(2.8, 0.12, [0.37, mid + 0.2, 0.], sigil, 0., 0.));
        p.push(rod(2.2, 0.14, [0.39, mid + 0.2, 0.], BLACK, 0., 0.));
        p.extend(
            flame_emblem([0., mid - 0.65, 0.44], 1.6, 0.12, trim)
                .into_iter()
                .map(to_wall),
        );
        for i in 0..6 {
            let z = -w / 2. + 0.5 + i as f64 / 5. * (w - 1.);
            let l = s.next(0.3, 1.0);
            p.push(
                cuboid([0.1, l, s.next(0.4, 0.7)], [0.3, foot - l / 2. + 0.05, z], cloth).turned([
                    0.,
                    s.next(-8., 8.),
                    0.,
                ]),
            );
        }
    }
    p
}

/// A flame sigil disc: a bronze sunburst, a brass ring round its boss with a flame on it, and
/// wavy rays of flame round it, long and short in turn. The first stands on a basalt pier and
/// footing; the second hangs on a wall at x = 0, facing +x.
fn sigil_disc(_s: &mut Steady, k: usize) -> Vec<Piece> {
    let cy = if k == 1 { 6.6 } else { 7. };
    let z0 = if k == 1 { 0. } else { 0.3 };
    let mut face = vec![
        Piece::new("cylinder", [3.6, 0.25, 3.6], [0., cy, z0], Paint::Bronze).turned([0., 90., 0.]),
        Piece::new("cylinder", [2.7, 0.3, 2.7], [0., cy, z0 + 0.05], BRASS).turned([0., 90., 0.]),
        Piece::new("cylinder", [2.1, 0.36, 2.1], [0., cy, z0 + 0.08], Paint::Bronze).turned([0., 90., 0.]),
    ];
    face.extend(flame_emblem([0., cy - 0.75, z0 + 0.32], 1.5, 0.14, BRASS));
    for i in 0..12 {
        let phi = i as f64 * 30. + 15.;
        let long = if i % 2 == 0 { 1.7 } else { 1.1 };
        let [x, y] = round(1.6 + long / 2., phi);
        let sway = if i % 4 < 2 { 6. } else { -6. };
        face.push(
            pyramid([0.62, long, 0.18], [x, cy + y, z0], Paint::Bronze).turned([0., 0., phi - 90. + sway]),
        );
    }
    let mut p = vec![];
    if k == 1 {
        p.extend([
            cuboid([3.8, 0.8, 2.2], [0., 0.4, -0.6], Paint::Basalt).wearing(Material::Blocks, 2.),
            cuboid([0.9, 6.2, 0.7], [0., 3.9, -0.55], Paint::Basalt).wearing(Material::Blocks, 2.),
            cuboid([1.1, 0.3, 0.9], [0., 0.95, -0.55], Paint::LightStone),
        ]);
        p.extend(face);
    } else {
        p.push(cuboid([1.2, 1.2, 0.2], [0., cy, 0.1], Paint::Iron));
        p.extend(face);
        p = p.into_iter().map(to_wall).collect();
    }
    p
}

/// The flame pillars' column heights.
const PILLARS: [f64; 2] = [6., 10.];

/// A flame pillar: an eight-sided basalt column on a stepped footing, bronze bands round it, a
/// light capital and a bronze bowl of coals burning on top.
fn flame_pillar(s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = PILLARS[k - 1];
    let top = 1. + h + 1.2;
    let mut p = vec![
        cuboid([2.8, 0.6, 2.8], [0., 0.3, 0.], Paint::Basalt).wearing(Material::Blocks, 2.),
        cuboid([2.3, 0.4, 2.3], [0., 0.8, 0.], Paint::LightStone),
        post(1.7, h, [0., 1. + h / 2., 0.], Paint::Basalt).wearing(Material::Blocks, 2.),
        post(1.85, 0.3, [0., 1.5, 0.], Paint::Bronze),
        post(1.85, 0.3, [0., 1. + h - 0.35, 0.], Paint::Bronze),
        cuboid([2.3, 0.4, 2.3], [0., 1. + h + 0.2, 0.], Paint::LightStone),
        post(1.4, 0.8, [0., 1. + h + 0.8, 0.], Paint::Bronze).tapered(1.6),
        tubes(&[ring([0., top, 0.], 1.08, 0.1)], BRASS, Section::POLE),
    ];
    p.extend(coal_bed(s, [2.0, 2.0], [0., top, 0.], 5));
    p.extend(fire([0., top + 0.1, 0.], 0.8, 2.6, 5, k as f64));
    p.push(embers([1.6, 3., 1.6], [0., top + 3.5, 0.], 8));
    p
}

/// An ash altar: a low basalt slab with a light top, heaped with grey ash spilling down its front,
/// charred offerings half buried in it, two coals still red, soot up its sides and pale ash dusting
/// the floor round it.
fn ash_altar() -> Made {
    let mut s = Steady::named("fire-cult/ash altar");
    let mut p = vec![
        cuboid([5.2, 2.0, 3.0], [0., 1.0, 0.], Paint::Basalt).wearing(Material::Blocks, 2.),
        dome([4.2, 0.9, 2.4], [0., 2.3, 0.], Paint::Ash),
        cuboid([5.5, 0.3, 3.3], [0., 2.15, 0.], Paint::LightStone),
        post(7.5, 0.1, [0., 0., 0.], FINE_ASH).mark(),
        dome([1.6, 0.5, 1.1], [-1.4, 2.9, 0.3], Paint::Ash),
        wedge([1.4, 1.5, 0.6], [-0.9, 1.3, 1.8], Paint::Ash),
        wedge([1.0, 1.1, 0.5], [1.3, 1.1, 1.75], Paint::Ash),
        cuboid([0.1, 1.2, 0.9], [2.65, 1.1, 0.4], SOOT),
        cuboid([1.2, 1.4, 0.1], [0.6, 1.2, 1.55], SOOT),
        sphere([0.9, 0.5, 0.6], [0.6, 3.05, -0.3], Paint::Char).turned([30., 0., 10.]),
        sphere([0.7, 0.4, 0.5], [-0.5, 3.1, 0.4], Paint::Char).turned([-20., 0., 0.]),
        post(0.9, 0.3, [1.4, 2.95, 0.2], Paint::Bronze)
            .turned([0., 0., 20.])
            .tapered(1.4),
        sphere([0.3, 0.2, 0.3], [0.8, 3.15, 0.35], Paint::Coals),
        sphere([0.22, 0.14, 0.22], [-1.1, 3.2, -0.2], Paint::Coals),
    ];
    p.extend(bone(1.3, 0.12, [-0.2, 3.05, -0.4], 70.));
    p.extend(skull(0.6, [-1.7, 3.15, 0.1], 120.));
    for _ in 0..3 {
        let [x, z] = [s.next(-1.5, 1.5), s.next(-0.6, 0.6)];
        p.push(post(0.25, 0.1, [x, 3.1, z], BRASS).turned([0., s.next(-20., 20.), s.next(-20., 20.)]));
    }
    p.push(embers([1.2, 1.5, 0.8], [0.6, 3.9, 0.2], 3));
    made("ash altar", p)
}

/// The ember urns' heights.
const URNS: [f64; 3] = [3., 4.2, 5.4];

/// An ember urn: a tall clay urn, round-bellied on a foot, with black painted bands and flames on
/// its belly, a lighter rim, coals glowing in its mouth and low flames lapping at it. The largest
/// is cracked, soot streaked up its neck.
fn ember_urn(_s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = URNS[k - 1];
    let mut p = vec![
        sphere([h * 0.62, h * 0.62, h * 0.62], [0., h * 0.4, 0.], Paint::Clay),
        post(h * 0.32, h * 0.12, [0., h * 0.06, 0.], Paint::Clay),
        post(h * 0.5, h * 0.3, [0., h * 0.74, 0.], Paint::Clay).tapered(0.55),
        post(h * 0.27, h * 0.12, [0., h * 0.93, 0.], Paint::Clay),
        post(h * 0.36, h * 0.08, [0., h * 1.0, 0.], Paint::Brick),
        post(h * 0.28, 0.1, [0., h * 1.04, 0.], Paint::Coals),
        sphere([h * 0.14, 0.12, h * 0.14], [0., h * 1.08, 0.], Paint::Glow),
        tubes(
            &[
                ring([0., h * 0.4, 0.], h * 0.31, 0.08),
                ring([0., h * 0.6, 0.], h * 0.27, 0.06),
            ],
            BLACK,
            Section::POLE,
        ),
        tongues(
            [0., h * 1.05, 0.],
            h * 0.09,
            h * 0.25 + 0.3,
            3,
            k as f64,
            FIRE_OUT,
            3,
        ),
        embers([h * 0.3, h * 0.6, h * 0.3], [0., h * 1.4, 0.], 3 + k as u32),
    ];
    for i in 0..3 {
        let a = i as f64 * 120. + 90.;
        let [x, z] = round(h * 0.3, a);
        p.push(pyramid([h * 0.1, h * 0.17, h * 0.05], [x, h * 0.48, z], BLACK).turned([90. - a, 0., 0.]));
    }
    if k == 3 {
        p.push(cuboid([0.1, h * 0.35, 0.12], [0.2, h * 0.3, h * 0.3], SOOT).turned([0., 0., 12.]));
        p.push(cuboid([0.36, h * 0.2, 0.1], [0., h * 0.88, h * 0.14], SOOT).turned([0., -10., 0.]));
    }
    p
}

/// A pyre: a crib of logs four layers high round a tall stake, rope lashed round it at chest
/// height, kindling stacked against the crib and straw stuffed under it. The second burns: the
/// logs charred, their ends glowing, a big fire and smoke going up.
fn pyre(s: &mut Steady, k: usize) -> Vec<Piece> {
    let burning = k == 2;
    let body = if burning { Paint::Char } else { Paint::Bark };
    let ends_paint = if burning { Paint::Coals } else { Paint::PaleWood };
    let mut p = vec![];
    let mut ends = vec![];
    for layer in 0..4 {
        let y = 0.3 + layer as f64 * 0.55;
        let along_x = layer % 2 == 0;
        let logs: Vec<Tube> = [-2.5, -1.2, 1.2, 2.5]
            .into_iter()
            .enumerate()
            .map(|(i, off)| {
                let j = layer as f64 * 4. + i as f64;
                let half = 3. + wob(j) * 0.3;
                let off = off + wob(j + 9.) * 0.1;
                let (a, b) = if along_x {
                    ([-half, y, off], [half, y, off])
                } else {
                    ([off, y, -half], [off, y, half])
                };
                ends.push(tube(vec![
                    [a[0], a[1], a[2], 0.27],
                    [
                        a[0] - (b[0] - a[0]) * 0.012,
                        a[1],
                        a[2] - (b[2] - a[2]) * 0.012,
                        0.27,
                    ],
                ]));
                tube(vec![
                    [a[0], a[1], a[2], 0.3],
                    [b[0], b[1] + wob(j + 4.) * 0.06, b[2], 0.3],
                ])
            })
            .collect();
        p.push(tubes(&logs, body, Section::POLE));
    }
    p.push(tubes(&ends, ends_paint, Section::POLE));
    p.extend([
        post(0.6, 9., [0., 4.5, 0.], Paint::Weathered).turned([0., 0., s.next(-2., 2.)]),
        pyramid([0.6, 0.6, 0.6], [0., 9.3, 0.], Paint::Weathered),
        tubes(
            &[
                tube(lashing([0., 0.], 0.3, [4.6, 5.0], 2., 0.06)),
                tube(lashing([0., 0.], 0.3, [3.2, 3.5], 1.5, 0.06)),
            ],
            Paint::Rope,
            Section::POLE,
        ),
    ]);
    let sticks: Vec<Tube> = (0..10)
        .map(|i| {
            let a = i as f64 * 36. + s.next(-10., 10.);
            let [x0, z0] = round(3.9 + s.next(0., 0.4), a);
            let [x1, z1] = round(3.1, a + s.next(-6., 6.));
            tube(vec![[x0, 0.05, z0, 0.1], [x1, 1.6 + s.next(-0.3, 0.3), z1, 0.08]])
        })
        .collect();
    p.push(tubes(&sticks, body, Section::POLE));
    if burning {
        p.extend(coal_bed(s, [4.4, 4.4], [0., 0.5, 0.], 4));
        p.extend(fire([0., 1.6, 0.], 2.2, 6.5, 7, 5.));
        p.push(embers([4., 7., 4.], [0., 8., 0.], 22));
        p.push(plume([4., 10., 4.], [0., 13., 0.], SMOKE, [1.5, 6.], 0.3));
    } else {
        for i in 0..4 {
            let [x, z] = round(1.8, i as f64 * 90. + 45.);
            p.push(sphere([1.2, 0.5, 1.0], [x, 0.2, z], Paint::Straw).turned([i as f64 * 40., 0., 0.]));
        }
    }
    p
}

/// An offering niche set in a wall at x = 0, reaching out along +x: a stone surround of jambs, a
/// lintel and a pointed head over a sill, its back blackened with soot, candles burning on the
/// sill in a pool of wax with two bronze offering bowls, and soot streaked up the wall above.
fn offering_niche() -> Made {
    let mut s = Steady::named("fire-cult/offering niche");
    let mut p = vec![
        cuboid([1.2, 2.6, 3.8], [0.6, 1.3, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([0.1, 3.3, 2.6], [0.05, 4.4, 0.], SOOT),
        cuboid([1.5, 0.3, 4.2], [0.75, 2.75, 0.], Paint::LightStone),
        cuboid([1.0, 3.2, 0.7], [0.5, 4.5, -1.65], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([1.0, 3.2, 0.7], [0.5, 4.5, 1.65], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([1.2, 0.6, 4.2], [0.6, 6.4, 0.], Paint::LightStone),
        pyramid([1.0, 1.3, 3.6], [0.5, 7.35, 0.], Paint::Stone),
        cuboid([0.1, 1.6, 1.4], [0.05, 8.6, 0.2], SOOT),
        patch(&mut s, 1.1, 2.4, [0.6, 2.92, 0.], Paint::Cloth).turned([0., 0., 0.]),
        post(0.6, 0.25, [0.8, 3.02, -0.95], Paint::Bronze).tapered(1.4),
        post(0.5, 0.22, [0.6, 3.01, 1.0], Paint::Bronze).tapered(1.4),
        sphere([0.36, 0.12, 0.36], [0.8, 3.16, -0.95], Paint::Ash),
    ];
    let mut wicks = vec![];
    for i in 0..6 {
        let z = -0.55 + i as f64 * 0.22 + s.next(-0.05, 0.05);
        let x = 0.45 + s.next(0., 0.55);
        let h = s.next(0.25, 0.8);
        let wax = if i % 2 == 0 { Paint::Cloth } else { ASH_WAX };
        p.push(post(0.18, h, [x, 2.9 + h / 2., z], wax));
        wicks.push([x, 2.92 + h, z]);
    }
    p.push(wick_flames(&wicks, 0.36));
    made("offering niche", p)
}

/// How far apart a captives' pen's posts stand.
const PEN_FT: f64 = 6.;

/// A length of the captives' pen, repeating along +x: a weathered timber post with a pointed top
/// and an iron band, heavy rails top and bottom with iron bars between them, and a brace behind.
/// The last length closes with a post of its own.
fn captives_pen() -> Made {
    let bars: Vec<Tube> = (0..8)
        .map(|i| {
            let x = 0.75 + i as f64 * (PEN_FT - 1.5) / 7.;
            tube(vec![
                [x, 0.9, 0., 0.08],
                [x + wob(i as f64) * 0.05, 3.6, wob(i as f64 + 3.) * 0.03, 0.08],
                [x, 6.4, 0., 0.08],
            ])
        })
        .collect();
    let mut p = vec![];
    for end in [false, true] {
        let x = if end { PEN_FT } else { 0. };
        let mark = |q: Piece| if end { q.at_end() } else { q.each() };
        p.push(mark(
            cuboid([0.8, 7., 0.8], [x, 3.5, 0.], Paint::Weathered)
                .turned([0., 0., if end { -1. } else { 1. }])
                .wearing(Material::Grain, 2.),
        ));
        p.push(mark(pyramid([0.85, 0.7, 0.85], [x, 7.35, 0.], Paint::Weathered)));
        p.push(mark(cuboid([0.92, 0.35, 0.92], [x, 5.9, 0.], Paint::Worn)));
        p.push(mark(cuboid([0.92, 0.35, 0.92], [x, 1.4, 0.], Paint::Worn)));
    }
    p.extend([
        tubes(&bars, Paint::Iron, Section::POLE).each(),
        cuboid([PEN_FT, 0.5, 0.45], [PEN_FT / 2., 6.4, 0.], Paint::Wood)
            .wearing(Material::Grain, 2.)
            .each(),
        cuboid([PEN_FT, 0.5, 0.45], [PEN_FT / 2., 0.9, 0.], Paint::Wood)
            .wearing(Material::Grain, 2.)
            .each(),
        tubes(
            &[tube(vec![
                [0.5, 1.2, -0.42, 0.18],
                [PEN_FT - 0.5, 6.1, -0.42, 0.18],
            ])],
            Paint::Wood,
            Section::plank(1.5),
        )
        .each(),
    ]);
    made("captives' pen", p)
}

/// Wall shackles on a wall at x = 0: iron plates bolted to it, chains hanging from their rings to
/// open cuffs, rust bled down the wall under them. The first is a pair at arm's height; the
/// second three, two high and one low, its chain run out along the floor to cuffs for the ankles.
fn wall_shackles(_s: &mut Steady, k: usize) -> Vec<Piece> {
    let highs: &[(f64, f64)] = if k == 1 {
        &[(6.0, 0.)]
    } else {
        &[(6.2, -1.6), (6.2, 1.6)]
    };
    let mut p = vec![];
    let mut links = vec![];
    let mut cuffs = vec![];
    let mut bolts = vec![];
    for &(y, z) in highs {
        p.push(cuboid([0.16, 0.6, 1.4], [0.08, y, z], Paint::Iron));
        p.push(cuboid([0.1, 2.4, 0.5], [0.05, y - 1.6, z], RUST));
        for dz in [-0.45, 0.45] {
            links.extend(chain([0.3, y, z + dz], 4, 0.42, 0.05));
            cuffs.push(ring([0.3, y - 1.5, z + dz], 0.2, 0.06));
            bolts.push(sphere([0.16, 0.16, 0.16], [0.18, y + 0.18, z + dz], Paint::Worn));
        }
    }
    if k == 2 {
        p.push(cuboid([0.16, 0.5, 1.2], [0.08, 0.9, 0.], Paint::Iron));
        links.extend(links_along(
            &[
                [0.3, 0.8, 0.],
                [0.6, 0.12, 0.1],
                [1.8, 0.07, 0.4],
                [2.6, 0.07, 0.],
            ],
            0.42,
            0.05,
        ));
        cuffs.push(ring([2.9, 0.07, -0.2], 0.22, 0.06));
        cuffs.push(ring([2.9, 0.07, 0.3], 0.22, 0.06));
        p.push(
            patch(
                &mut Steady::named("fire-cult/wall shackles/rust"),
                1.6,
                1.2,
                [1.6, 0.02, 0.1],
                RUST,
            )
            .mark(),
        );
    }
    p.push(tubes(&links, Paint::Iron, Section::POLE));
    p.push(tubes(&cuffs, Paint::Rusty, Section::POLE));
    p.extend(bolts);
    p
}

// The furnishings: what the cult and its captives use day to day.

fn furnishings() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "labourers' mats", 2, labourers_mats) {
        all.push(
            m.first(&[Paint::OldStraw, Paint::Patch, Paint::Canvas])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["mat", "bedding", "captive", "labourer", "fire-cult"]),
        );
    }
    all.push(robe_rack().first(&[RED, Paint::DarkWood, BRASS]).tagged(&[
        "robes",
        "rack",
        "cloth",
        "cult",
        "fire-cult",
    ]));
    all.push(ritual_gong().first(&[Paint::Bronze, BLACK, BRASS]).tagged(&[
        "gong",
        "bronze",
        "temple",
        "cult",
        "fire-cult",
    ]));
    all.push(
        coal_heap()
            .first(&[COAL, Paint::Basalt, Paint::Wood])
            .low_blocking()
            .tagged(&["coal", "heap", "fuel", "shovel", "labourer", "fire-cult"]),
    );
    all.push(
        ladle_rack()
            .first(&[Paint::Wood, Paint::Worn, Paint::Clay])
            .tagged(&["ladle", "rack", "tools", "crucible", "fire-cult"]),
    );
    for m in set(NAME, "kneeling mats", 2, kneeling_mats) {
        all.push(
            m.first(&[RED, ORANGE])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["mats", "kneeling", "cloth", "floor", "cult", "fire-cult"]),
        );
    }
    all.push(
        ember_cauldron()
            .first(&[Paint::Rusty, Paint::Iron, Paint::Worn])
            .with("light", fire_light(30., 1.4, [0., 2.2, 0.]))
            .tagged(&["cauldron", "coals", "fire", "fire-cult", "light"]),
    );
    all.push(
        fire_dais()
            .first(&[Paint::Basalt, Paint::LightStone, Paint::Bronze])
            .with("light", fire_light(45., 1.6, [0., 5.5, -1.2]))
            .tagged(&[
                "dais",
                "fire",
                "temple",
                "leader",
                "built-in",
                "fire-cult",
                "light",
            ]),
    );
    for (m, k) in set(NAME, "standing brazier", 2, standing_brazier)
        .into_iter()
        .zip(1..)
    {
        all.push(
            m.first(&[Paint::Bronze, BRASS, Paint::Coals])
                .with("light", fire_light(30., 1.3, [0., BRAZIERS[k - 1] + 1.5, 0.]))
                .tagged(&["brazier", "fire", "bronze", "fire-cult", "light"]),
        );
    }
    for m in set(NAME, "wall sconce", 2, wall_sconce) {
        all.push(
            m.first(&[Paint::Iron, Paint::Bronze, BRASS])
                .with("light", fire_light(26., 1.1, [1.3, 7.2, 0.]))
                .walk_through()
                .tagged(&["sconce", "fire", "bronze", "wall", "fire-cult", "light"]),
        );
    }
    for m in set(NAME, "hanging censer", 2, hanging_censer) {
        all.push(
            m.first(&[Paint::Bronze, BRASS, Paint::Iron])
                .with("light", glow_light(8., 0.5, [0., -3.6, 0.]))
                .walk_through()
                .see_through()
                .tagged(&[
                    "censer",
                    "incense",
                    "hanging",
                    "ceiling",
                    "smoke",
                    "fire-cult",
                    "light",
                ]),
        );
    }
    all.push(
        cult_throne()
            .first(&[Paint::Basalt, Paint::Bronze, RED])
            .tagged(&["throne", "seat", "leader", "obsidian", "fire-cult"]),
    );
    all.push(
        branding_irons()
            .first(&[Paint::Rusty, Paint::Iron, Paint::Wood])
            .with("light", fire_light(12., 0.7, [0., 2.4, 0.]))
            .tagged(&[
                "brand",
                "irons",
                "brazier",
                "coals",
                "initiation",
                "fire-cult",
                "light",
            ]),
    );
    for (m, k) in set(NAME, "covenant stele", 2, covenant_stele)
        .into_iter()
        .zip(1..)
    {
        all.push(
            m.first(&[Paint::Basalt, Paint::LightStone, Paint::Bronze])
                .with("light", glow_light(16., 0.8, [0.6, [4.5, 2.6][k - 1], 1.]))
                .tagged(&["stele", "tablet", "script", "sigil", "fire-cult", "light"]),
        );
    }
    all
}

/// Labourers' sleeping mats: a worn straw mat with frayed patches, a rolled cloth for a pillow and
/// a blanket heaped up as it was left, a wooden bowl beside it. The second is two mats side by
/// side, one blanket folded and one kicked off, a pair of worn shoes and a bowl.
fn labourers_mats(s: &mut Steady, k: usize) -> Vec<Piece> {
    let zs: &[f64] = if k == 1 { &[0.] } else { &[-1.5, 1.6] };
    let mut p = vec![];
    for (i, &z) in zs.iter().enumerate() {
        let yaw = s.next(-6., 6.);
        p.push(
            cuboid([6., 0.35, 2.6], [0., 0.175, z], Paint::OldStraw)
                .rounded(0.15)
                .turned([yaw, 0., 0.])
                .wearing(Material::Thatch, 1.),
        );
        p.push(patch(s, 1.0, 0.8, [2.4, 0.36, z + 0.8], Paint::Straw));
        p.push(zrod(0.6, 2.0, [-2.4, 0.42, z], Paint::Canvas).turned([yaw, 90., 0.]));
        if i == 0 {
            p.push(sphere([2.6, 0.7, 2.0], [0.8, 0.4, z + 0.1], Paint::Patch).turned([20., 0., 0.]));
            p.push(sphere([1.6, 0.55, 1.4], [-0.2, 0.32, z + 0.5], Paint::Patch).turned([-15., 0., 0.]));
        } else {
            p.push(
                cuboid([1.8, 0.4, 1.6], [1.6, 0.5, z], Paint::Patch)
                    .rounded(0.12)
                    .turned([8., 0., 0.]),
            );
            p.push(sphere([1.8, 0.4, 1.4], [-0.4, 0.12, z + 1.8], Paint::Patch).turned([30., 0., 10.]));
        }
    }
    let bz = if k == 1 { 1.8 } else { 0. };
    p.push(post(0.8, 0.3, [3.4, 0.15, bz], Paint::Wood).tapered(1.4));
    p.push(post(0.6, 0.1, [3.4, 0.27, bz], Paint::Food));
    if k == 2 {
        p.push(cuboid([0.45, 0.25, 0.9], [-3.6, 0.13, 0.4], Paint::Leather).turned([15., 0., 0.]));
        p.push(cuboid([0.45, 0.25, 0.9], [-3.9, 0.13, -0.3], Paint::Leather).turned([60., 0., 70.]));
    }
    p
}

/// A robe rack: a dark frame on splayed feet with pegs along its bar, and three ceremonial robes
/// hung from them, red, orange and black, each with a brass hem band, a stripe down its front and
/// its hood fallen back.
fn robe_rack() -> Made {
    let mut p = vec![
        cuboid([0.4, 6.6, 0.4], [-3.2, 3.3, 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([0.4, 6.6, 0.4], [3.2, 3.3, 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([0.7, 0.35, 2.2], [-3.2, 0.18, 0.], Paint::DarkWood),
        cuboid([0.7, 0.35, 2.2], [3.2, 0.18, 0.], Paint::DarkWood),
        cuboid([7.2, 0.4, 0.45], [0., 6.6, 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        pyramid([0.5, 0.5, 0.5], [-3.2, 7.05, 0.], BRASS),
        pyramid([0.5, 0.5, 0.5], [3.2, 7.05, 0.], BRASS),
    ];
    for (i, (x, cloth)) in [(-2., RED), (0., ORANGE), (2., BLACK)].into_iter().enumerate() {
        let long = [4.4, 4.0, 4.6][i];
        let top = 6.3;
        p.push(cuboid([0.16, 0.16, 0.5], [x, 6.4, 0.35], Paint::DarkWood));
        p.push(
            Piece::new("cylinder", [1.8, long, 0.8], [x, top - long / 2., 0.3], cloth)
                .tapered(0.5)
                .turned([wob(i as f64) * 6., 0., 0.]),
        );
        p.push(
            Piece::new("cylinder", [1.82, 0.28, 0.82], [x, top - long + 0.2, 0.3], BRASS).turned([
                wob(i as f64) * 6.,
                0.,
                0.,
            ]),
        );
        p.push(cuboid(
            [0.22, long * 0.8, 0.1],
            [x, top - long * 0.5, 0.72],
            BRASS,
        ));
        p.push(sphere([0.9, 0.7, 0.6], [x, top - 0.2, -0.05], cloth));
    }
    made("robe rack", p)
}

/// A ritual gong: a bronze gong hung on short chains in a black frame with brass flame finials, a
/// brass ring and boss on its face with a black flame on it, and its leather-headed mallet leaning
/// against a post.
fn ritual_gong() -> Made {
    let mut p = vec![
        Piece::new("cylinder", [4.0, 0.16, 4.0], [0., 4.2, 0.], Paint::Bronze).turned([0., 90., 0.]),
        cuboid([0.45, 7., 0.45], [-2.6, 3.5, 0.], BLACK),
        cuboid([0.45, 7., 0.45], [2.6, 3.5, 0.], BLACK),
        cuboid([1.0, 0.4, 1.8], [-2.6, 0.2, 0.], BLACK),
        cuboid([1.0, 0.4, 1.8], [2.6, 0.2, 0.], BLACK),
        cuboid([6.6, 0.45, 0.55], [0., 7.2, 0.], BLACK),
        cuboid([5.2, 0.3, 0.4], [0., 6.55, 0.], BLACK),
        cone([0.5, 1.0, 0.5], [-3.05, 7.9, 0.], BRASS),
        cone([0.5, 1.0, 0.5], [3.05, 7.9, 0.], BRASS),
        cuboid([0.55, 0.15, 0.6], [-2.6, 6.95, 0.], Paint::Bronze),
        cuboid([0.55, 0.15, 0.6], [2.6, 6.95, 0.], Paint::Bronze),
        Piece::new("cylinder", [3.1, 0.2, 3.1], [0., 4.2, 0.02], BRASS).turned([0., 90., 0.]),
        Piece::new("cylinder", [2.6, 0.24, 2.6], [0., 4.2, 0.04], Paint::Bronze).turned([0., 90., 0.]),
        Piece::new("cylinder", [1.1, 0.36, 1.1], [0., 4.2, 0.08], BRASS).turned([0., 90., 0.]),
        tubes(
            &[
                chain([-0.8, 6.4, 0.], 3, 0.4, 0.05),
                chain([0.8, 6.4, 0.], 3, 0.4, 0.05),
            ]
            .concat(),
            Paint::Worn,
            Section::POLE,
        ),
        rod(0.14, 3.2, [3.3, 1.5, 0.5], Paint::Wood, 0., 72.),
        sphere([0.5, 0.5, 0.5], [3.75, 3.0, 0.5], Paint::Leather),
    ];
    p.extend(flame_emblem([0., 3.75, 0.28], 0.9, 0.1, BLACK));
    made("ritual gong", p)
}

/// A heap of coal, black lumps heaped high with its foot fading into the floor and coal dust
/// darkening the floor round it, a few lumps rolled off, and a shovel stuck in it.
fn coal_heap() -> Made {
    let mut s = Steady::named("fire-cult/coal heap");
    let mut p = vec![
        sphere([4.4, 3.4, 3.8], [0., -0.35, 0.], COAL).blend(0.4),
        post(6.4, 0.1, [0., 0., 0.], SOOT).mark(),
    ];
    for i in 0..12 {
        let [u, v] = round(s.next(0.1, 0.85), s.next(0., 360.));
        let y = -0.35 + 1.7 * (1. - u * u - v * v).max(0.).sqrt();
        let c = s.next(0.35, 0.6);
        let paint = if i % 4 == 0 { Paint::Basalt } else { COAL };
        p.push(
            dodecahedron([c, c * 0.7, c], [u * 2.2, y, v * 1.9], paint).turned([
                s.next(0., 360.),
                s.next(-20., 20.),
                0.,
            ]),
        );
    }
    for _ in 0..5 {
        let [x, z] = round(s.next(2.4, 3.2), s.next(0., 360.));
        let w = s.next(0.3, 0.5);
        p.push(lump(&mut s, w, 0.3, [x, z], COAL));
    }
    p.extend([
        tubes(
            &[tube(vec![
                [0.7, 1.0, 0.2, 0.12],
                [1.6, 2.9, 0.45, 0.12],
                [1.85, 3.5, 0.5, 0.12],
            ])],
            Paint::Wood,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![
                [1.62, 3.5, 0.32, 0.06],
                [1.95, 3.62, 0.36, 0.06],
                [2.0, 3.55, 0.66, 0.06],
                [1.7, 3.45, 0.62, 0.06],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
        cuboid([0.9, 0.1, 0.8], [0.5, 0.8, 0.15], Paint::Worn).turned([10., 0., 65.]),
    ]);
    made("coal heap", p)
}

/// A ladle rack: a wooden frame with an iron-banded bar, long-handled iron ladles hung from it
/// with old crust in their bowls, a pair of tongs, and a small crucible on the shelf below with
/// cooled metal run down its lip.
fn ladle_rack() -> Made {
    let mut p = vec![
        cuboid([0.45, 5.6, 0.45], [-2.6, 2.8, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([0.45, 5.6, 0.45], [2.6, 2.8, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([0.8, 0.3, 1.8], [-2.6, 0.15, 0.], Paint::Wood),
        cuboid([0.8, 0.3, 1.8], [2.6, 0.15, 0.], Paint::Wood),
        cuboid([5.8, 0.4, 0.45], [0., 5.4, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([5.2, 0.25, 1.4], [0., 1.2, 0.3], Paint::Wood).wearing(Material::Across, 1.5),
        cuboid([0.5, 0.45, 0.5], [-2.6, 5.4, 0.], Paint::Worn),
        cuboid([0.5, 0.45, 0.5], [2.6, 5.4, 0.], Paint::Worn),
    ];
    let mut handles = vec![];
    for (i, x) in [-1.8f64, -0.7, 0.4, 1.4].into_iter().enumerate() {
        let low = [1.9, 2.3, 2.0, 2.6][i];
        handles.push(tube(vec![
            [x, 5.45, 0.35, 0.06],
            [x, 5.6, 0.5, 0.06],
            [x, 5.3, 0.55, 0.07],
            [x + wob(i as f64) * 0.05, low + 0.4, 0.5, 0.07],
        ]));
        p.push(sphere([0.75, 0.45, 0.75], [x, low + 0.1, 0.55], Paint::Worn));
        p.push(post(0.5, 0.1, [x, low + 0.32, 0.55], Paint::Crust));
    }
    handles.push(tube(vec![
        [2.1, 5.45, 0.3, 0.05],
        [2.1, 5.6, 0.45, 0.05],
        [2.0, 3.4, 0.5, 0.06],
        [1.95, 3.0, 0.5, 0.05],
    ]));
    handles.push(tube(vec![
        [2.25, 5.3, 0.45, 0.05],
        [2.25, 3.4, 0.5, 0.06],
        [2.3, 3.0, 0.5, 0.05],
    ]));
    p.push(tubes(&handles, Paint::Worn, Section::POLE));
    p.extend([
        post(1.0, 0.9, [-0.6, 1.78, 0.4], Paint::Clay).tapered(1.25),
        post(0.95, 0.12, [-0.6, 2.2, 0.4], Paint::Crust),
        tubes(
            &[tube(vec![
                [-0.05, 2.2, 0.45, 0.07],
                [0.0, 1.9, 0.5, 0.06],
                [-0.02, 1.55, 0.5, 0.05],
            ])],
            Paint::Crust,
            Section::POLE,
        ),
        sphere([0.7, 0.3, 0.5], [1.2, 1.45, 0.4], Paint::Crust),
    ]);
    made("ladle rack", p)
}

/// Kneeling mats in a ring about an altar placed in their middle, each a plump red mat with an
/// orange panel, turned to face in, a few askew and pale ash dusted where knees have pressed. The
/// first is six mats; the second nine in a wider ring, one rolled up.
fn kneeling_mats(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [6, 9][k - 1];
    let r = [4.5, 6.5][k - 1];
    let mut p = vec![];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-6., 6.);
        let [x, z] = round(r + s.next(-0.2, 0.3), a);
        let yaw = -a + s.next(-8., 8.);
        if k == 2 && i == 4 {
            p.push(zrod(0.5, 1.7, [x, 0.25, z], RED).turned([yaw + 90., 90., 0.]));
            continue;
        }
        p.push(
            cuboid([2.4, 0.3, 1.7], [x, 0.15, z], RED)
                .rounded(0.13)
                .turned([yaw, 0., 0.]),
        );
        p.push(
            cuboid([1.6, 0.36, 1.1], [x, 0.18, z], ORANGE)
                .rounded(0.15)
                .turned([yaw, 0., 0.]),
        );
        if i % 3 == 1 {
            let [dx, dz] = round(1.6, a);
            p.push(patch(s, 1.0, 0.7, [x - dx * 0.5, 0.37, z - dz * 0.5], FINE_ASH).mark());
        }
    }
    p
}

/// An ember cauldron: a rusty iron cauldron on three chains from the top of a tall iron tripod,
/// embers glowing in it, over a bed of coals ringed with basalt stones, flames licking its belly.
fn ember_cauldron() -> Made {
    let mut s = Steady::named("fire-cult/ember cauldron");
    let mut legs = vec![];
    let mut links = vec![];
    for i in 0..3 {
        let a = i as f64 * 120. + 30.;
        let [c, sn] = round(1., a);
        legs.push(tube(vec![
            [c * 3.2, 0., sn * 3.2, 0.16],
            [c * 0.25, 7.0, sn * 0.25, 0.14],
        ]));
        let [rx, rz] = round(1.3, a + 60.);
        links.extend(links_along(&[[0., 6.6, 0.], [rx, 3.75, rz]], 0.4, 0.05));
    }
    let mut p = vec![
        sphere([2.8, 2.2, 2.8], [0., 2.8, 0.], Paint::Rusty),
        tubes(&legs, Paint::Iron, Section::POLE),
        tubes(&links, Paint::Iron, Section::POLE),
        post(2.5, 0.25, [0., 3.75, 0.], Paint::Worn),
        tubes(&[ring([0., 6.75, 0.], 0.3, 0.08)], Paint::Worn, Section::POLE),
        post(2.2, 0.12, [0., 3.82, 0.], Paint::Coals),
        sphere([1.2, 0.2, 1.0], [0.2, 3.9, 0.1], Paint::Glow),
        embers([1.8, 2.5, 1.8], [0., 5.2, 0.], 8),
    ];
    p.extend(coal_bed(&mut s, [3.2, 3.2], [0., 0.25, 0.], 5));
    for i in 0..7 {
        let a = i as f64 * 360. / 7. + s.next(-10., 10.);
        let [x, z] = round(2.0, a);
        let w = s.next(0.7, 1.0);
        p.push(
            dodecahedron([w, w * 0.6, w], [x, w * 0.22, z], Paint::Basalt).turned([s.next(0., 360.), 0., 0.]),
        );
    }
    p.push(tongues([0., 0.4, 0.], 1.0, 1.6, 5, 7., FIRE_OUT, 2));
    made("ember cauldron", p)
}

/// The fire dais, the cult leader's, built into a hall's floor: three broad basalt tiers with light
/// copings and bronze caps on the upper corners, a square bronze-rimmed basin of coals burning at
/// the back of its top, and a brass flame inlaid on its front.
fn fire_dais() -> Made {
    let mut s = Steady::named("fire-cult/fire dais");
    let mut p = vec![];
    let tiers = [[18., 14.], [13., 10.5], [8., 7.5]];
    for (i, [w, d]) in tiers.into_iter().enumerate() {
        let y = i as f64;
        p.push(
            cuboid([w, 0.8, d], [0., y + 0.4, -(i as f64) * 0.6], Paint::Basalt)
                .wearing(Material::Blocks, 3.),
        );
        p.push(cuboid(
            [w + 0.2, 0.2, d + 0.2],
            [0., y + 0.9, -(i as f64) * 0.6],
            Paint::LightStone,
        ));
    }
    for (i, [w, d]) in tiers.into_iter().enumerate().skip(1) {
        let y = i as f64 + 0.95;
        let zc = -(i as f64) * 0.6;
        for [x, z] in [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.]] {
            p.push(cuboid(
                [0.6, 0.3, 0.6],
                [x * (w / 2. - 0.1), y, zc + z * (d / 2. - 0.1)],
                Paint::Bronze,
            ));
        }
    }
    let bz = -2.4;
    p.push(cuboid([3.4, 0.4, 3.4], [0., 3.1, bz], Paint::Bronze));
    p.extend(coal_bed(&mut s, [2.8, 2.8], [0., 3.35, bz], 4));
    p.extend(fire([0., 3.45, bz], 1.0, 3.6, 6, 8.));
    p.push(embers([2.5, 4., 2.5], [0., 6.5, bz], 12));
    p.extend(flame_emblem([0., 2.05, 2.36], 0.8, 0.12, BRASS));
    made("fire dais", p)
}

/// The standing braziers' heights to their rims.
const BRAZIERS: [f64; 2] = [3.6, 5.0];

/// A standing brazier: a bronze bowl on three splayed legs with brass feet, coals heaped in it and
/// a fire. The taller has a brass ring bracing its legs and flame finials on its rim.
fn standing_brazier(s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = BRAZIERS[k - 1];
    let mut legs = vec![];
    let mut p = vec![];
    for i in 0..3 {
        let [c, sn] = round(1., i as f64 * 120. + 90.);
        legs.push(tube(vec![
            [c * 1.5, 0.15, sn * 1.5, 0.14],
            [c * 1.25, h * 0.5, sn * 1.25, 0.13],
            [c * 0.7, h - 0.5, sn * 0.7, 0.13],
        ]));
        p.push(sphere([0.4, 0.3, 0.4], [c * 1.55, 0.15, sn * 1.55], BRASS));
    }
    p.insert(0, post(1.4, 0.8, [0., h - 0.4, 0.], Paint::Bronze).tapered(1.5));
    p.insert(1, tubes(&legs, Paint::Bronze, Section::POLE));
    let mut rings = vec![ring([0., h, 0.], 1.0, 0.1)];
    if k == 2 {
        rings.push(ring([0., h * 0.45, 0.], 1.28, 0.08));
        for i in 0..3 {
            let [x, z] = round(1.0, i as f64 * 120. + 30.);
            p.push(cone([0.25, 0.6, 0.25], [x, h + 0.3, z], BRASS));
        }
    }
    p.push(tubes(&rings, BRASS, Section::POLE));
    p.extend(coal_bed(s, [1.9, 1.9], [0., h, 0.], 4));
    p.extend(fire([0., h + 0.1, 0.], 0.75, 2.4, 5, k as f64 + 10.));
    p.push(embers([1.4, 3., 1.4], [0., h + 3., 0.], 7));
    p
}

/// A wall sconce on a wall at x = 0, reaching out along +x: an iron bracket from a plate bolted to
/// the wall, a bronze fire bowl on its end burning. The second has a bronze flame-shaped plate on
/// the wall behind its bowl, to throw the light back.
fn wall_sconce(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut p = vec![
        cuboid([0.18, 1.6, 0.8], [0.09, 5.8, 0.], Paint::Iron),
        tubes(
            &[
                tube(vec![
                    [0.15, 6.2, 0., 0.1],
                    [0.9, 6.3, 0., 0.1],
                    [1.3, 6.45, 0., 0.1],
                ]),
                tube(vec![
                    [0.15, 5.2, 0., 0.08],
                    [0.8, 5.7, 0., 0.08],
                    [1.2, 6.3, 0., 0.08],
                ]),
            ],
            Paint::Iron,
            Section::POLE,
        ),
        post(1.1, 0.6, [1.3, 6.75, 0.], Paint::Bronze).tapered(1.5),
        tubes(&[ring([1.3, 7.05, 0.], 0.8, 0.07)], BRASS, Section::POLE),
        sphere([0.14, 0.14, 0.14], [0.2, 6.4, -0.25], Paint::Worn),
        sphere([0.14, 0.14, 0.14], [0.2, 5.2, 0.25], Paint::Worn),
    ];
    p.extend(coal_bed(s, [1.3, 1.3], [1.3, 7.05, 0.], 3));
    p.extend(fire([1.3, 7.1, 0.], 0.5, 1.8, 4, k as f64 + 20.));
    if k == 2 {
        p.extend(
            flame_emblem([0., 6.4, 0.12], 3.0, 0.14, Paint::Bronze)
                .into_iter()
                .map(to_wall),
        );
        p.push(cuboid([0.1, 1.2, 0.5], [0.05, 8.6, 0.], SOOT));
    }
    p
}

/// A hanging censer, everything hanging below its origin at the ceiling: a bronze censer on a
/// chain, its brass lid pierced with glowing holes and smoke curling out. The second is three
/// censers at different heights from a bronze ring on three chains.
fn hanging_censer(_s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut p = vec![cuboid([0.7, 0.15, 0.7], [0., -0.08, 0.], Paint::Iron)];
    let mut links = vec![];
    let mut spots: Vec<([f64; 2], f64)> = vec![];
    if k == 1 {
        links.extend(chain([0., -0.1, 0.], 7, 0.5, 0.05));
        spots.push(([0., 0.], -0.1 - 7. * 0.4 - 0.2));
    } else {
        links.extend(chain([0., -0.1, 0.], 3, 0.5, 0.05));
        p.push(tubes(&[ring([0., -1.45, 0.], 1.0, 0.08)], BRASS, Section::POLE));
        for (i, n) in [2usize, 5, 3].into_iter().enumerate() {
            let [x, z] = round(1.0, i as f64 * 120.);
            links.extend(links_along(&[[0., -1.25, 0.], [x, -1.45, z]], 0.4, 0.04));
            links.extend(chain([x, -1.5, z], n, 0.45, 0.04));
            spots.push(([x, z], -1.5 - n as f64 * 0.36 - 0.15));
        }
    }
    p.push(tubes(&links, Paint::Iron, Section::POLE));
    for ([x, z], top) in spots {
        let d = if k == 1 { 1.1 } else { 0.8 };
        p.extend([
            cone([d * 0.9, d * 0.55, d * 0.9], [x, top - d * 0.3, z], BRASS),
            sphere([d, d * 0.8, d], [x, top - d * 0.8, z], Paint::Bronze),
            post(d * 0.5, 0.15, [x, top - d * 1.22, z], Paint::Bronze),
            cuboid([d * 0.95, 0.12, 0.12], [x, top - d * 0.45, z], EYE),
            cuboid([0.12, 0.12, d * 0.95], [x, top - d * 0.45, z], EYE),
            Piece::new("cloud", [0.8, 1.4, 0.8], [x, top - 0.75, z], INCENSE)
                .with("puff", json!("soft"))
                .with("count", json!(6))
                .with("cycle", json!(4.0))
                .with("motion", json!("rise"))
                .with("sizes", json!([0.15, 0.6]))
                .with("opacity", json!(0.3)),
        ]);
    }
    p
}

/// The cult leader's throne: a basalt seat on a stepped footing, its tall back crowned with a
/// great bronze flame, armrests capped in bronze, and a red cushion on the seat.
fn cult_throne() -> Made {
    let mut p = vec![
        cuboid([5.6, 0.6, 4.6], [0., 0.3, 0.], Paint::Basalt).wearing(Material::Blocks, 2.),
        cuboid([4.6, 0.4, 3.8], [0., 0.8, -0.1], Paint::LightStone),
        cuboid([3.8, 1.5, 3.0], [0., 1.75, -0.2], Paint::Basalt).wearing(Material::Blocks, 2.),
        cuboid([3.8, 5.4, 0.9], [0., 3.7, -1.5], Paint::Basalt).wearing(Material::Blocks, 2.),
        cuboid([0.8, 1.3, 2.8], [-2.2, 2.6, -0.3], Paint::Basalt),
        cuboid([0.8, 1.3, 2.8], [2.2, 2.6, -0.3], Paint::Basalt),
        cuboid([0.95, 0.25, 3.0], [-2.2, 3.35, -0.3], Paint::Bronze),
        cuboid([0.95, 0.25, 3.0], [2.2, 3.35, -0.3], Paint::Bronze),
        cuboid([3.2, 0.45, 2.4], [0., 2.7, 0.1], RED),
        cuboid([3.0, 0.2, 0.1], [0., 2.0, 1.32], BRASS),
        cuboid([4.0, 0.3, 1.1], [0., 6.5, -1.5], Paint::LightStone),
        cuboid([0.12, 0.8, 0.12], [-0.6, 4.4, -1.02], EYE),
        cuboid([0.12, 0.8, 0.12], [0.6, 4.4, -1.02], EYE),
    ];
    p.extend(flame_emblem([0., 6.6, -1.5], 3.2, 0.3, Paint::Bronze));
    p.extend(flame_emblem([0., 3.4, -1.0], 1.2, 0.12, BRASS));
    made("cult throne", p)
}

/// Branding irons: a small rusty iron fire box on four legs full of glowing coals, three long irons
/// lying in it with their heads in the coals, their wooden grips resting out over its rim, and a
/// cooled one on the floor beside it showing its flame-shaped head.
fn branding_irons() -> Made {
    let mut s = Steady::named("fire-cult/branding irons");
    let mut p = vec![
        cuboid([2.4, 0.9, 1.6], [0., 1.85, 0.], Paint::Rusty),
        cuboid([2.5, 0.15, 1.7], [0., 2.35, 0.], Paint::Worn),
    ];
    for [x, z] in [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.]] {
        p.push(cuboid([0.25, 1.5, 0.25], [x * 1.05, 0.75, z * 0.65], Paint::Iron));
    }
    p.extend(coal_bed(&mut s, [2.1, 1.3], [0., 2.35, 0.], 4));
    let mut rods = vec![];
    let mut grips = vec![];
    for (i, z) in [-0.45f64, 0., 0.45].into_iter().enumerate() {
        let yaw = (i as f64 - 1.) * 15.;
        let [ex, ez] = round(2.2, yaw);
        rods.push(tube(vec![
            [-0.5, 2.45, z, 0.07],
            [0.6 + ex * 0.4, 2.55, z + ez * 0.4, 0.07],
        ]));
        grips.push(tube(vec![
            [0.6 + ex * 0.4, 2.55, z + ez * 0.4, 0.12],
            [0.6 + ex, 2.7, z + ez, 0.12],
        ]));
        p.push(cuboid([0.3, 0.2, 0.3], [-0.6, 2.45, z], Paint::Glow));
    }
    p.push(tubes(&rods, Paint::Iron, Section::POLE));
    p.push(tubes(&grips, Paint::Wood, Section::POLE));
    p.push(tubes(
        &[tube(vec![[1.6, 0.08, 1.4, 0.07], [3.4, 0.08, 1.9, 0.07]])],
        Paint::Iron,
        Section::POLE,
    ));
    p.push(tubes(
        &[tube(vec![[3.4, 0.1, 1.9, 0.12], [4.2, 0.12, 2.1, 0.12]])],
        Paint::Wood,
        Section::POLE,
    ));
    p.push(shape(&FLAME, 0.5, 0.6, [1.45, 0.08, 1.36], 70., Paint::Worn));
    p.push(embers([1.6, 1.5, 1.2], [0., 3.4, 0.], 5));
    made("branding irons", p)
}

/// A covenant stele: a basalt slab on a stepped footing, a bronze cap on it, carved with a flame
/// sigil and lines of script that glow as if the heat were in them. The second is broken off
/// short at a slant, the fallen top lying beside it and candles burning at its foot.
fn covenant_stele(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut p = vec![
        cuboid([4.2, 0.6, 2.4], [0., 0.3, 0.], Paint::Basalt).wearing(Material::Blocks, 2.),
        cuboid([3.4, 0.3, 1.8], [0., 0.75, 0.], Paint::LightStone),
    ];
    if k == 1 {
        p.extend([
            cuboid([2.8, 6.4, 0.9], [0., 4.1, 0.], Paint::Basalt)
                .turned([0., 0., 1.])
                .wearing(Material::Rock, 3.),
            cuboid([3.1, 0.35, 1.1], [0., 7.45, 0.], Paint::Bronze),
            pyramid([3.1, 0.7, 1.1], [0., 7.95, 0.], Paint::Bronze),
        ]);
        p.extend(flame_emblem([0., 4.6, 0.46], 1.8, 0.1, EYE));
        for i in 0..5 {
            let w = s.next(1.4, 2.2);
            p.push(cuboid(
                [w, 0.12, 0.1],
                [s.next(-0.2, 0.2), 4.1 - i as f64 * 0.5, 0.46],
                EYE,
            ));
        }
    } else {
        p.extend([
            cuboid([2.8, 2.8, 0.9], [0., 2.3, 0.], Paint::Basalt).wearing(Material::Rock, 3.),
            wedge([2.8, 0.9, 0.9], [0., 4.1, 0.], Paint::Basalt).turned([90., 0., 0.]),
            cuboid([2.6, 0.9, 2.2], [2.9, 0.45, 1.6], Paint::Basalt)
                .turned([30., 0., 8.])
                .wearing(Material::Rock, 3.),
            pyramid([2.6, 0.6, 1.0], [3.9, 0.45, 2.0], Paint::Bronze).turned([30., 0., -80.]),
        ]);
        p.extend(flame_emblem([0., 1.6, 0.46], 1.2, 0.1, EYE));
        for i in 0..3 {
            let w = s.next(1.2, 2.0);
            p.push(cuboid(
                [w, 0.12, 0.1],
                [s.next(-0.2, 0.2), 3.3 - i as f64 * 0.45, 0.46],
                EYE,
            ));
        }
        let mut wicks = vec![];
        for i in 0..4 {
            let x = -1.2 + i as f64 * 0.7 + s.next(-0.1, 0.1);
            let h = s.next(0.3, 0.7);
            p.push(post(
                0.2,
                h,
                [x, 0.9 + h / 2., 0.7],
                if i % 2 == 0 { Paint::Cloth } else { ASH_WAX },
            ));
            wicks.push([x, 0.92 + h, 0.7]);
        }
        p.push(wick_flames(&wicks, 0.36));
    }
    p
}

// The small dressing: scatter, marks, edge strips, hanging things and things left lying about.

fn small() -> Vec<Made> {
    let mut all = vec![];
    let low = |m: Made| m.walk_through().see_through().low_blocking();
    for (m, k) in set(NAME, "offering bowls", 3, offering_bowls)
        .into_iter()
        .zip(1..)
    {
        let (first, what): (&[Paint], &'static str) = match k {
            1 => (&[Paint::Bronze, BRASS], "coins"),
            2 => (&[Paint::Clay, Paint::Ash, BLACK], "ash"),
            _ => (&[Paint::Bronze, Paint::Bone], "bones"),
        };
        all.push(low(m.first(first)).tagged(&["bowl", "offering", what, "fire-cult"]));
    }
    for (m, k) in set(NAME, "ash candles", 3, ash_candles).into_iter().zip(1..) {
        all.push(
            low(m.first(&[Paint::Cloth, Paint::Ash]))
                .with(
                    "light",
                    candle_light(6. + k as f64 * 3., 0.4 + k as f64 * 0.1, [0., 0.9, 0.]),
                )
                .tagged(&["candles", "wax", "ash", "fire-cult", "light"]),
        );
    }
    for m in set(NAME, "burnt robe scraps", 2, burnt_scraps) {
        all.push(low(m.first(&[RED, ORANGE, BLACK])).tagged(&[
            "cloth",
            "scraps",
            "scatter",
            "burnt",
            "fire-cult",
        ]));
    }
    for m in set(NAME, "soot sigils", 3, soot_sigils) {
        all.push(low(m).tagged(&["sigil", "soot", "mark", "floor", "cult", "fire-cult"]));
    }
    for m in set(NAME, "ash handprints", 2, ash_handprints) {
        all.push(low(m.first(&[Paint::Ash])).tagged(&["handprints", "ash", "mark", "floor", "fire-cult"]));
    }
    for m in set(NAME, "fire irons", 2, fire_irons) {
        all.push(low(m.first(&[Paint::Iron, Paint::Worn, Paint::Rusty])).tagged(&[
            "tongs",
            "poker",
            "tools",
            "iron",
            "fire-cult",
        ]));
    }
    for m in set(NAME, "charred bones", 2, charred_bones) {
        all.push(
            low(m.first(&[Paint::Bone, Paint::Coals, Paint::Crust]))
                .with("light", fire_light(8., 0.5, [0., 0.5, 0.]))
                .tagged(&["bones", "coals", "remains", "sacrifice", "fire-cult", "light"]),
        );
    }
    for m in set(NAME, "scorched shards", 2, scorched_shards) {
        all.push(low(m.first(&[Paint::Clay, BLACK, Paint::Brick])).tagged(&[
            "pottery",
            "shards",
            "scatter",
            "burnt",
            "fire-cult",
        ]));
    }
    for m in set(NAME, "prayer strips", 2, prayer_strips) {
        all.push(
            m.first(&[RED, ORANGE, Paint::Cloth])
                .walk_through()
                .see_through()
                .tagged(&[
                    "prayer strips",
                    "cloth",
                    "hanging",
                    "ceiling",
                    "cult",
                    "fire-cult",
                ]),
        );
    }
    for m in set(NAME, "incense burner", 2, incense_burner) {
        all.push(low(m.first(&[Paint::Bronze, BRASS, Paint::Ash])).tagged(&[
            "incense",
            "burner",
            "smoke",
            "bronze",
            "fire-cult",
        ]));
    }
    all.push(
        low(knapped_blades().first(&[RED, Paint::Obsidian, Paint::Stone])).tagged(&[
            "blades",
            "obsidian",
            "knives",
            "cloth",
            "fire-cult",
        ]),
    );
    for m in set(NAME, "labourers' water", 2, labourers_water) {
        all.push(
            low(m.first(&[Paint::Leather, Paint::Clay, Paint::Wood])).tagged(&[
                "water",
                "waterskin",
                "bowl",
                "labourer",
                "captive",
                "fire-cult",
            ]),
        );
    }
    all.push(
        low(broken_shackle().first(&[Paint::Rusty, Paint::Iron])).tagged(&[
            "shackle",
            "chain",
            "broken",
            "captive",
            "fire-cult",
        ]),
    );
    for m in set(NAME, "ash drift", 2, ash_drift) {
        all.push(low(m.first(&[Paint::Ash, Paint::Char, Paint::Bone])).tagged(&[
            "ash",
            "drift",
            "wall",
            "edge",
            "fire-cult",
        ]));
    }
    for m in set(NAME, "coal spill", 2, coal_spill) {
        all.push(low(m.first(&[COAL, Paint::Basalt, Paint::OldStraw])).tagged(&[
            "coal",
            "scatter",
            "spill",
            "fuel",
            "fire-cult",
        ]));
    }
    all.push(
        low(wax_drip().first(&[Paint::Cloth, Paint::Char]))
            .with("light", candle_light(8., 0.4, [-0.5, 0.6, 0.]))
            .tagged(&["wax", "drip", "candles", "ledge", "edge", "fire-cult", "light"]),
    );
    for m in set(NAME, "clay idols", 3, clay_idols) {
        all.push(low(m.first(&[Paint::Clay, BLACK, RED])).tagged(&[
            "idol",
            "figurine",
            "clay",
            "cult",
            "fire-cult",
        ]));
    }
    all.push(
        low(ritual_knife().first(&[RED, Paint::Obsidian, Paint::Bronze])).tagged(&[
            "knife",
            "obsidian",
            "bowl",
            "sacrifice",
            "fire-cult",
        ]),
    );
    for m in set(NAME, "hanging chains", 2, hanging_chains) {
        all.push(
            m.first(&[Paint::Iron, Paint::Rusty, Paint::Worn])
                .walk_through()
                .see_through()
                .tagged(&["chains", "hanging", "ceiling", "iron", "fire-cult"]),
        );
    }
    for m in set(NAME, "coal baskets", 2, coal_baskets) {
        all.push(low(m.first(&[Paint::Straw, COAL, Paint::Leather])).tagged(&[
            "basket",
            "coal",
            "labourer",
            "captive",
            "fire-cult",
        ]));
    }
    for m in set(NAME, "spent torches", 2, spent_torches) {
        all.push(low(m.first(&[Paint::Wood, Paint::Char, Paint::Ash])).tagged(&[
            "torches",
            "burnt",
            "scatter",
            "fire-cult",
        ]));
    }
    for m in set(NAME, "labourers' tools", 2, labourers_tools) {
        all.push(
            m.first(&[Paint::Wood, Paint::Worn, Paint::OldStraw])
                .walk_through()
                .see_through()
                .tagged(&["tools", "pick", "shovel", "wall", "labourer", "fire-cult"]),
        );
    }
    all
}

/// Offering bowls, each a shallow bowl and what was given in it: a bronze bowl heaped with gold
/// coins, some spilled round it; a clay bowl of ash with a charred stick in it, ash spilled over
/// the floor; a bronze bowl of small bones with a little skull on top.
fn offering_bowls(s: &mut Steady, k: usize) -> Vec<Piece> {
    let body = if k == 2 { Paint::Clay } else { Paint::Bronze };
    let mut p = vec![
        post(1.1, 0.35, [0., 0.175, 0.], body).tapered(1.5),
        tubes(
            &[ring([0., 0.35, 0.], 0.8, 0.05)],
            if k == 2 { Paint::Clay } else { BRASS },
            Section::POLE,
        ),
    ];
    match k {
        1 => {
            p.push(dome([1.2, 0.3, 1.2], [0., 0.28, 0.], BRASS));
            for i in 0..7 {
                let [x, z] = round(s.next(0.9, 1.5), s.next(-40., 80.));
                let up = i == 3;
                p.push(
                    post(0.24, 0.1, [x, if up { 0.12 } else { 0.05 }, z], BRASS).turned([
                        s.next(0., 180.),
                        0.,
                        if up { 80. } else { s.next(-8., 8.) },
                    ]),
                );
            }
        }
        2 => {
            p.push(dome([1.15, 0.28, 1.15], [0., 0.28, 0.], Paint::Ash));
            p.push(rod(0.1, 1.1, [0.25, 0.6, 0.1], BLACK, 30., 40.));
            p.push(patch(s, 1.6, 1.0, [0.9, 0.02, 0.3], FINE_ASH).mark());
        }
        _ => {
            p.push(dome([1.1, 0.2, 1.1], [0., 0.26, 0.], Paint::Bone));
            for i in 0..3 {
                let [x, z] = round(0.25, i as f64 * 120.);
                p.extend(bone(0.55, 0.1, [x, 0.42, z], i as f64 * 60. + s.next(-15., 15.)));
            }
            p.extend(skull(0.38, [0.05, 0.62, 0.], 20.));
            p.extend(bone(0.45, 0.1, [0.95, 0.06, 0.3], 50.));
        }
    }
    p
}

/// Ash candles: a cluster of candles smeared grey with ash, burned down to different heights,
/// their wax run down their sides and pooled together on the floor, ash smudged round them. The
/// first has three, the second five, the third eight, one gone out.
fn ash_candles(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 5, 8][k - 1];
    let reach = [0.4, 0.6, 0.9][k - 1];
    let mut p = vec![
        patch(s, reach * 3.2, reach * 2.6, [0., 0.02, 0.], Paint::Cloth),
        patch(s, reach * 3.6, reach * 2.2, [0.3, 0.01, 0.2], Paint::Ash).mark(),
    ];
    let mut drips = vec![];
    let mut wicks = vec![];
    let mut fire = vec![];
    for i in 0..n {
        let [x, z] = if i == 0 {
            [0., 0.]
        } else {
            round(
                reach * s.next(0.5, 1.),
                i as f64 / (n - 1) as f64 * 360. + s.next(-25., 25.),
            )
        };
        let d = s.next(0.18, 0.28);
        let h = s.next(0.2, 0.9) * if i == 0 { 1.3 } else { 1. };
        let wax = if i % 2 == 0 { ASH_WAX } else { Paint::Cloth };
        p.push(post(d, h, [x, h / 2., z], wax));
        if i < 4 {
            p.push(dome([d * 1.8, 0.1, d * 1.8], [x, 0., z], wax));
        }
        let [dx, dz] = round(d / 2., s.next(0., 360.));
        drips.push(tube(vec![
            [x + dx, h - 0.02, z + dz, 0.05],
            [x + dx * 1.15, h * 0.4, z + dz * 1.15, 0.05],
        ]));
        wicks.push(tube(vec![[x, h - 0.02, z, 0.05], [x, h + 0.08, z, 0.05]]));
        if !(k == 3 && i == n - 1) {
            fire.push([x, h + 0.06, z]);
        }
    }
    p.push(tubes(&drips, Paint::Cloth, Section::POLE));
    p.push(tubes(&wicks, Paint::Char, Section::POLE));
    p.push(wick_flames(&fire, 0.3));
    p
}

/// Burnt robe scraps: torn pieces of the cult's red and orange robes lying flat, their edges
/// burned black, bunched where they fell over a little pale ash. The second is more, with a
/// crumpled sleeve and its brass clasp.
fn burnt_scraps(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [5, 9][k - 1];
    let w = [2.4, 3.6][k - 1];
    let mut p = vec![patch(s, w * 0.5, w * 0.35, [-w * 0.2, 0.01, 0.], FINE_ASH).mark()];
    for i in 0..n {
        let [x, z] = spot(s, [w, w * 0.7], true);
        let size = s.next(0.4, 0.9);
        let cloth = if i % 3 == 1 { ORANGE } else { RED };
        let y = 0.03 + i as f64 * 0.004;
        let d = size * s.next(0.5, 0.9);
        p.push(patch(s, size, d, [x, y, z], cloth));
        if i % 2 == 0 {
            p.push(patch(
                s,
                size * 0.5,
                size * 0.4,
                [x + size * 0.3, y + 0.004, z],
                BLACK,
            ));
        }
    }
    if k == 2 {
        p.push(tubes(
            &[tube(vec![
                [0.4, 0.12, 0.5, 0.14],
                [0.9, 0.15, 0.7, 0.16],
                [1.3, 0.1, 0.5, 0.12],
            ])],
            RED,
            Section::POLE,
        ));
        p.push(sphere([0.16, 0.1, 0.16], [0.45, 0.16, 0.48], BRASS));
    }
    p
}

/// Soot sigils, flame sigils daubed in soot on the floor, lying on it as marks: a flame in a ring
/// of dashes; a flame in a triangle with a dot at each corner; a flame with rays round it, long
/// and short in turn, pale ash at its heart.
fn soot_sigils(s: &mut Steady, k: usize) -> Vec<Piece> {
    let yaw = s.next(0., 360.);
    let mut p = vec![shape(&FLAME, 1.6, 2.4, [0., 0.02, 0.], yaw, SOOT).mark()];
    match k {
        1 => {
            for i in 0..12 {
                let a = i as f64 * 30. + s.next(-4., 4.);
                let [x, z] = round(2.1, a);
                p.push(
                    cuboid([0.25, 0.1, 0.85], [x, 0.01, z], SOOT)
                        .turned([-a, 0., 0.])
                        .mark(),
                );
            }
        }
        2 => {
            let corners: Vec<[f64; 2]> = (0..3).map(|i| round(2.6, yaw + 90. + i as f64 * 120.)).collect();
            for i in 0..3 {
                let [a, b] = [corners[i], corners[(i + 1) % 3]];
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                p.push(
                    cuboid(
                        [(dx * dx + dz * dz).sqrt() * 0.9, 0.1, 0.3],
                        [(a[0] + b[0]) / 2., 0.01, (a[1] + b[1]) / 2.],
                        SOOT,
                    )
                    .turned([-dz.atan2(dx).to_degrees(), 0., 0.])
                    .mark(),
                );
                p.push(post(0.5, 0.1, [a[0] * 1.15, 0.01, a[1] * 1.15], SOOT).mark());
            }
        }
        _ => {
            p.push(shape(&FLAME, 0.6, 0.9, [0., 0.03, 0.], yaw, FINE_ASH).mark());
            for i in 0..12 {
                let a = i as f64 * 30.;
                let long = if i % 2 == 0 { 1.4 } else { 0.8 };
                let [x, z] = round(1.6 + long / 2., a);
                p.push(
                    Piece::new("polygon", [long, 0.1, 0.35], [x, 0.01, z], SOOT)
                        .with("outline", json!([[-0.5, -0.5], [0.5, 0.0], [-0.5, 0.5]]))
                        .turned([-a, 0., 0.])
                        .mark(),
                );
            }
        }
    }
    p
}

/// Ash handprints, pale prints of hands dipped in ash and pressed to the floor, lying on it as
/// marks. The first is a few in a crawling trail; the second a ring of them round a smear, left
/// hands and right.
fn ash_handprints(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut p = vec![];
    let mirrored: Vec<[f64; 2]> = HAND.iter().map(|&[x, z]| [-x, z]).collect();
    if k == 1 {
        for i in 0..5 {
            let x = -2. + i as f64 * 1.0;
            let z = if i % 2 == 0 { -0.35 } else { 0.35 } + s.next(-0.1, 0.1);
            let outline: &[[f64; 2]] = if i % 2 == 0 { &HAND } else { &mirrored };
            p.push(
                shape(
                    outline,
                    0.55,
                    0.8,
                    [x, 0.02, z],
                    -90. + s.next(-15., 15.),
                    Paint::Ash,
                )
                .mark(),
            );
        }
    } else {
        p.push(patch(s, 1.4, 1.0, [0., 0.01, 0.], Paint::Ash).mark());
        for i in 0..8 {
            let a = i as f64 * 45. + s.next(-10., 10.);
            let [x, z] = round(1.5 + s.next(-0.2, 0.3), a);
            let outline: &[[f64; 2]] = if i % 2 == 0 { &HAND } else { &mirrored };
            p.push(
                shape(
                    outline,
                    0.55,
                    0.8,
                    [x, 0.02, z],
                    -a - 90. + s.next(-20., 20.),
                    Paint::Ash,
                )
                .mark(),
            );
        }
    }
    p
}

/// Fire irons lying where they were put down: the first a pair of tongs crossed over a hooked
/// poker; the second a rusty coal scuttle with coals in it, a small shovel and a poker leaning on
/// its rim.
fn fire_irons(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut p = vec![];
    if k == 1 {
        p.push(tubes(
            &[
                tube(vec![
                    [-1.3, 0.07, 0.2, 0.06],
                    [0.5, 0.07, -0.05, 0.06],
                    [1.0, 0.07, 0.1, 0.06],
                    [1.15, 0.07, 0.02, 0.05],
                ]),
                tube(vec![
                    [-1.3, 0.07, -0.25, 0.06],
                    [0.5, 0.07, 0.05, 0.06],
                    [1.0, 0.07, -0.1, 0.06],
                    [1.15, 0.07, -0.02, 0.05],
                ]),
            ],
            Paint::Worn,
            Section::POLE,
        ));
        p.push(sphere([0.16, 0.12, 0.16], [0.5, 0.1, 0.], Paint::Iron));
        p.push(tubes(
            &[tube(vec![
                [-0.8, 0.08, -1.1, 0.07],
                [1.6, 0.08, 0.6, 0.07],
                [1.85, 0.08, 0.6, 0.06],
                [1.9, 0.08, 0.4, 0.05],
            ])],
            Paint::Iron,
            Section::POLE,
        ));
        p.push(tubes(
            &[arc([-0.95, 0.08, -1.25], 0.18, 0.05, [0., 360.])],
            Paint::Worn,
            Section::POLE,
        ));
        p.push(patch(s, 1.8, 1.0, [1.0, 0.01, 0.2], SOOT).mark());
    } else {
        p.extend([
            post(1.0, 1.0, [0., 0.5, 0.], Paint::Rusty).tapered(1.2),
            tubes(&[ring([0., 1.0, 0.], 0.6, 0.06)], Paint::Worn, Section::POLE),
            dome([1.0, 0.3, 1.0], [0., 0.85, 0.], COAL),
            tubes(
                &[tube(
                    (0..=8)
                        .map(|i| {
                            let (sn, c) = (i as f64 * std::f64::consts::PI / 8.).sin_cos();
                            [c * 0.62, 1.0 + sn * 0.5, 0., 0.05]
                        })
                        .collect(),
                )],
                Paint::Worn,
                Section::POLE,
            ),
            tubes(
                &[tube(vec![[1.6, 0.05, 0.5, 0.06], [0.45, 1.0, 0.35, 0.06]])],
                Paint::Iron,
                Section::POLE,
            ),
            tubes(
                &[tube(vec![[-0.9, 0.08, 0.8, 0.06], [0.4, 0.08, 1.4, 0.06]])],
                Paint::Wood,
                Section::POLE,
            ),
            cuboid([0.5, 0.1, 0.45], [-1.1, 0.06, 0.7], Paint::Worn).turned([-25., 0., 0.]),
            lump(s, 0.3, 0.2, [0.9, -0.3], COAL),
            lump(s, 0.25, 0.18, [-0.6, -0.8], COAL),
        ]);
    }
    p
}

/// Charred bones half sunk in a bed of coals, their ends burned black, the coals' foot fading into
/// a sooted floor, a few still glowing. The second has a skull among them, and ribs curving up out
/// of the coals.
fn charred_bones(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [2.2, 3.0][k - 1];
    let mut p = vec![
        patch(s, w * 1.6, w * 1.2, [0., 0.01, 0.], SOOT).mark(),
        dome([w, 0.35, w * 0.8], [0., -0.08, 0.], Paint::Crust).blend(0.15),
        dome([w * 0.6, 0.3, w * 0.5], [0.1, -0.05, 0.], Paint::Coals),
    ];
    for i in 0..(3 + k) {
        let [x, z] = spot(s, [w * 0.8, w * 0.6], false);
        let yaw = s.next(0., 180.);
        let long = s.next(0.8, 1.4);
        p.extend(bone(long, 0.12, [x, 0.18, z], yaw));
        if i % 2 == 0 {
            let [ex, ez] = crate::furniture::yawed([long / 2., 0.], yaw);
            p.push(sphere([0.24, 0.2, 0.24], [x + ex, 0.2, z + ez], BLACK));
        }
    }
    if k == 2 {
        p.extend(skull(0.6, [-0.6, 0.25, 0.3], 200.));
        let ribs: Vec<Tube> = [-0.3, 0., 0.3]
            .into_iter()
            .map(|z| {
                tube(
                    (0..=6)
                        .map(|i| {
                            let a = (20. + i as f64 * 23.).to_radians();
                            [0.5 + a.cos() * 0.45, a.sin() * 0.5, z + a.cos() * 0.1, 0.06]
                        })
                        .collect(),
                )
            })
            .collect();
        p.push(tubes(&ribs, Paint::Bone, Section::POLE));
    }
    p.push(sphere([0.3, 0.12, 0.25], [0.2, 0.2, -0.2], Paint::Glow));
    p.push(embers([w * 0.6, 1.2, w * 0.5], [0., 0.8, 0.], 4));
    p
}

/// Scorched shards: broken pottery, curved pieces of clay lying about, some sooted black, a few
/// on edge, bunched to one side. The second has the urn's broken neck and its foot among them.
fn scorched_shards(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [9, 13][k - 1];
    let w = [1.8, 2.8][k - 1];
    let mut p = vec![];
    for i in 0..n {
        let [x, z] = spot(s, [w, w * 0.7], true);
        let size = s.next(0.2, 0.5);
        let paint = match i % 4 {
            1 => BLACK,
            3 => Paint::Brick,
            _ => Paint::Clay,
        };
        let edge = i % 5 == 2;
        p.push(
            cuboid(
                [size, 0.1, size * s.next(0.5, 0.8)],
                [x, if edge { size * 0.3 } else { 0.06 }, z],
                paint,
            )
            .turned([
                s.next(0., 360.),
                if edge { 70. } else { s.next(-10., 10.) },
                s.next(-15., 15.),
            ]),
        );
    }
    if k == 2 {
        p.push(
            post(0.55, 0.45, [0.8, 0.22, 0.3], Paint::Clay)
                .tapered(0.7)
                .turned([0., 0., 80.]),
        );
        p.push(post(0.75, 0.12, [1.05, 0.38, 0.3], Paint::Brick).turned([0., 0., 80.]));
        p.push(post(0.9, 0.3, [-0.8, 0.15, -0.4], Paint::Clay).tapered(1.3));
    }
    p
}

/// Prayer strips hanging from a ceiling, everything below their origin there: burnt cloth strips
/// in the cult's colours tied along a cord sagging between two iron pins, their ends charred. The
/// first is one cord; the second two crossing.
fn prayer_strips(s: &mut Steady, k: usize) -> Vec<Piece> {
    let cords: &[([f64; 3], [f64; 3])] = if k == 1 {
        &[([-3., -0.08, 0.], [3., -0.08, 0.])]
    } else {
        &[
            ([-4.5, -0.08, -0.6], [4.5, -0.08, 0.6]),
            ([-0.6, -0.08, -4.], [0.6, -0.08, 4.]),
        ]
    };
    let mut lines = vec![];
    let mut p = vec![];
    for (j, &(a, b)) in cords.iter().enumerate() {
        let path = sagging(a, b, 0.9, 10);
        lines.push(tube(path.iter().map(|&[x, y, z]| [x, y, z, 0.05]).collect()));
        p.push(cuboid([0.2, 0.15, 0.2], [a[0], -0.075, a[2]], Paint::Iron));
        p.push(cuboid([0.2, 0.15, 0.2], [b[0], -0.075, b[2]], Paint::Iron));
        let n = if k == 1 { 6 } else { 5 };
        for i in 0..n {
            let f = (i as f64 + 0.7) / (n as f64 + 0.4);
            let at = path[(f * 10.).round() as usize];
            let l = s.next(0.9, 1.9);
            let cloth = [RED, ORANGE, Paint::Cloth][(i + j) % 3];
            let yaw = if j == 0 { 0. } else { 90. };
            p.push(
                cuboid([0.32, l, 0.1], [at[0], at[1] - l / 2. - 0.04, at[2]], cloth).turned([
                    yaw + s.next(-15., 15.),
                    0.,
                    s.next(-4., 4.),
                ]),
            );
            if i % 2 == 0 {
                p.push(
                    cuboid([0.3, 0.2, 0.12], [at[0], at[1] - l - 0.05, at[2]], BLACK).turned([yaw, 0., 0.]),
                );
            }
        }
    }
    p.push(tubes(&lines, Paint::Rope, Section::POLE));
    p
}

/// An incense burner with a thread of smoke rising. The first is a small bronze bowl of ash on
/// three feet with sticks of incense smouldering in it; the second a brass censer on a bronze
/// stand, its lid pierced and glowing, smoke rising from it in two threads.
fn incense_burner(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut p = vec![];
    if k == 1 {
        for i in 0..3 {
            let [x, z] = round(0.32, i as f64 * 120.);
            p.push(cuboid([0.12, 0.2, 0.12], [x, 0.1, z], Paint::Bronze));
        }
        p.extend([
            post(0.8, 0.35, [0., 0.37, 0.], Paint::Bronze).tapered(1.4),
            dome([0.9, 0.12, 0.9], [0., 0.5, 0.], Paint::Ash),
            tubes(
                &(0..3)
                    .map(|i| {
                        let [x, z] = round(0.15, i as f64 * 120. + s.next(-20., 20.));
                        tube(vec![
                            [x, 0.5, z, 0.03],
                            [x * 1.6, 1.0 + i as f64 * 0.1, z * 1.6, 0.03],
                        ])
                    })
                    .collect::<Vec<_>>(),
                Paint::RedWood,
                Section::POLE,
            ),
            thread([0.25, 1.1, 0.], 2.4),
        ]);
    } else {
        p.extend([
            post(1.2, 0.2, [0., 0.1, 0.], Paint::Bronze),
            post(0.25, 2.0, [0., 1.2, 0.], Paint::Bronze),
            post(0.7, 0.15, [0., 2.2, 0.], Paint::Bronze),
            sphere([1.0, 0.7, 1.0], [0., 2.55, 0.], BRASS),
            cone([0.95, 0.6, 0.95], [0., 3.15, 0.], BRASS),
            sphere([0.22, 0.22, 0.22], [0., 3.5, 0.], Paint::Bronze),
            cuboid([0.92, 0.1, 0.12], [0., 3.0, 0.], EYE),
            cuboid([0.12, 0.1, 0.92], [0., 3.0, 0.], EYE),
            thread([0.2, 3.3, 0.], 2.6),
            thread([-0.2, 3.3, 0.1], 2.2),
        ]);
    }
    p
}

/// Knapped blades laid out on a red cloth: obsidian blades in a row by size, the core they were
/// struck from, the hammerstone, and a few flakes.
fn knapped_blades() -> Made {
    let mut s = Steady::named("fire-cult/knapped blades");
    let mut p = vec![cuboid([2.4, 0.1, 1.6], [0., 0.05, 0.], RED).turned([8., 0., 0.])];
    for i in 0..6 {
        let long = 0.9 - i as f64 * 0.1;
        let x = -0.9 + i as f64 * 0.32;
        p.push(
            wedge([0.18, 0.1, long], [x, 0.14, -0.1], Paint::Obsidian).turned([
                8. + s.next(-5., 5.),
                0.,
                90.,
            ]),
        );
    }
    p.push(lump(&mut s, 0.45, 0.35, [0.9, 0.45], Paint::Obsidian));
    p.push(lump(&mut s, 0.4, 0.3, [-0.8, 0.5], Paint::Stone));
    for _ in 0..4 {
        let [x, z] = [s.next(0.3, 1.4), s.next(0.1, 0.8)];
        p.push(wedge([0.15, 0.1, 0.12], [x, 0.12, z], Paint::Obsidian).turned([s.next(0., 360.), 0., 0.]));
    }
    made("knapped blades", p)
}

/// The labourers' water: a waterskin tied at its neck and a clay bowl of water. The second is two
/// skins, one slumped empty, a banded wooden bucket with a dipper in it, and two bowls, one tipped.
fn labourers_water(s: &mut Steady, k: usize) -> Vec<Piece> {
    let skin = |at: [f64; 3], full: f64, yaw: f64| {
        let [nx, nz] = crate::furniture::yawed([0.7, 0.], yaw);
        vec![
            sphere(
                [1.3, 0.65 * full, 0.85],
                [at[0], 0.32 * full, at[2]],
                Paint::Leather,
            )
            .turned([yaw, 0., 0.]),
            post(
                0.25,
                0.4,
                [at[0] + nx, 0.3 * full + 0.1, at[2] + nz],
                Paint::Leather,
            )
            .turned([yaw, 0., -60.]),
            post(
                0.28,
                0.1,
                [at[0] + nx * 1.1, 0.35 * full + 0.1, at[2] + nz * 1.1],
                Paint::Rope,
            )
            .turned([yaw, 0., -60.]),
        ]
    };
    let bowl = |at: [f64; 3], tip: f64| {
        vec![
            post(0.75, 0.28, [at[0], 0.14 + tip * 0.004, at[2]], Paint::Clay)
                .tapered(1.4)
                .turned([0., 0., tip]),
            post(0.68, 0.1, [at[0], 0.24, at[2]], Paint::ClearWater),
        ]
    };
    let mut p = skin([0., 0., 0.], 1., s.next(0., 60.));
    if k == 1 {
        p.extend(bowl([1.2, 0., 0.5], 0.));
    } else {
        p.extend(skin([0.4, 0., 1.4], 0.5, s.next(100., 160.)));
        p.extend([
            post(1.3, 1.4, [-1.6, 0.7, 0.3], Paint::Wood)
                .tapered(1.15)
                .wearing(Material::Boards, 1.),
            post(1.45, 0.16, [-1.6, 0.25, 0.3], Paint::Worn),
            post(1.55, 0.16, [-1.6, 1.15, 0.3], Paint::Worn),
            post(1.35, 0.1, [-1.6, 1.3, 0.3], Paint::ClearWater),
            tubes(
                &[tube(vec![[-1.5, 1.2, 0.4, 0.06], [-1.1, 2.1, 0.6, 0.06]])],
                Paint::Wood,
                Section::POLE,
            ),
        ]);
        p.extend(bowl([1.3, 0., -0.4], 0.));
        p.push(
            post(0.75, 0.28, [1.8, 0.3, 0.6], Paint::Clay)
                .tapered(1.4)
                .turned([30., 0., 80.]),
        );
        p.push(patch(s, 1.0, 0.7, [2.1, 0.01, 0.7], Paint::Water).mark());
    }
    p
}

/// A broken shackle on the floor: an open cuff, a few links of chain run out from it, the last
/// link snapped, rust stained on the floor under them.
fn broken_shackle() -> Made {
    let mut s = Steady::named("fire-cult/broken shackle");
    let path = [
        [0.3, 0.06, 0.],
        [0.9, 0.06, 0.3],
        [1.5, 0.06, 0.1],
        [2.1, 0.06, -0.25],
        [2.6, 0.06, 0.],
    ];
    made(
        "broken shackle",
        vec![
            patch(&mut s, 2.6, 1.2, [1.2, 0.01, 0.], RUST).mark(),
            tubes(
                &[arc([0., 0.08, 0.], 0.3, 0.07, [30., 320.])],
                Paint::Rusty,
                Section::POLE,
            ),
            cuboid([0.18, 0.14, 0.2], [0.26, 0.08, 0.15], Paint::Iron),
            tubes(&links_along(&path, 0.4, 0.05), Paint::Iron, Section::POLE),
            tubes(
                &[arc([2.85, 0.06, 0.], 0.18, 0.05, [200., 340.])],
                Paint::Iron,
                Section::POLE,
            ),
        ],
    )
}

/// An ash drift swept against a wall at x = 0, reaching out along +x: grey ash heaped along the
/// wall's foot, its toe paler and lying on the floor as a stain, charred bits, a scrap of red robe
/// and bone in it. The second is longer, with soot up the wall above it and a twig broom leaning
/// there.
fn ash_drift(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [5., 9.][k - 1];
    let heaps = [3, 5][k - 1];
    let mut p = vec![];
    for i in 0..heaps {
        let z = -long / 2. + (i as f64 + 0.5) / heaps as f64 * long + s.next(-0.3, 0.3);
        let reach = s.next(1.2, 1.9);
        let h = s.next(0.5, 0.9);
        let along = long / heaps as f64 * s.next(1.0, 1.4);
        p.push(
            wedge([along * 0.8, h, reach], [reach / 2., h / 2. - 0.1, z], Paint::Ash)
                .turned([90., 0., 0.])
                .blend(0.3),
        );
        p.push(
            dome(
                [reach * 1.5, h * 0.7 + 0.15, along],
                [reach * 0.75, -0.15, z],
                Paint::Ash,
            )
            .blend(0.3),
        );
        p.push(dome([reach * 1.3, 0.1, along * 0.9], [reach * 1.5, 0., z], FINE_ASH).mark());
    }
    for i in 0..(heaps + 2) {
        let x = s.next(0.9, 2.3);
        let z = s.next(-long / 2., long / 2.);
        let c = s.next(0.15, 0.32);
        p.push(lump(
            s,
            c,
            c * 0.7,
            [x, z],
            if i % 3 == 0 { Paint::Bone } else { BLACK },
        ));
    }
    let z = s.next(-1., 1.);
    p.push(patch(s, 0.6, 0.4, [1.9, 0.04, z], RED));
    if k == 2 {
        for (z, h) in [(-2.6, 3.0), (0.4, 4.2), (2.8, 2.6)] {
            p.push(cuboid([0.1, h, s.next(0.8, 1.4)], [0.05, h / 2. + 0.4, z], SOOT));
        }
        p.push(tubes(
            &[tube(vec![[0.2, 4.6, 3.6, 0.07], [1.1, 0.9, 3.9, 0.07]])],
            Paint::Wood,
            Section::POLE,
        ));
        p.push(cone([0.55, 1.2, 0.4], [1.25, 0.55, 3.95], Paint::OldStraw).turned([0., 0., 14.]));
    }
    p
}

/// A coal spill: black lumps of coal scattered across the floor, bunched to one side over a stain
/// of coal dust. The second spills out of a wicker basket tipped on its side.
fn coal_spill(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [12, 16][k - 1];
    let w = [2.2, 3.2][k - 1];
    let mut p = vec![patch(s, w * 1.1, w * 0.7, [-w * 0.1, 0.01, 0.], SOOT).mark()];
    for i in 0..n {
        let at = spot(s, [w, w * 0.7], true);
        let c = s.next(0.15, 0.35) * if i < 2 { 1.4 } else { 1. };
        p.push(lump(
            s,
            c,
            c * 0.7,
            at,
            if i % 4 == 0 { Paint::Basalt } else { COAL },
        ));
    }
    if k == 2 {
        p.push(
            post(1.4, 1.3, [-w * 0.5 - 0.6, 0.65, 0.], Paint::OldStraw)
                .tapered(1.2)
                .turned([0., 0., 80.])
                .wearing(Material::Thatch, 0.8),
        );
        p.push(dome([0.9, 0.4, 1.0], [-w * 0.5, 0., 0.], COAL));
    }
    p
}

/// Wax run off a ledge: an edge strip lying along a ledge's lip at x = 0, its top at the origin and
/// its face dropping away below +x. Candle stubs stand in a pool of wax on the ledge, two still
/// lit, and the wax runs over the lip and down the face in long drips that end in drops.
fn wax_drip() -> Made {
    let mut s = Steady::named("fire-cult/wax drip");
    let mut p = vec![
        patch(&mut s, 1.4, 4.0, [-0.6, 0.02, 0.], Paint::Cloth),
        patch(&mut s, 0.9, 1.6, [-0.5, 0.03, 1.0], ASH_WAX),
    ];
    let mut drips = vec![];
    for i in 0..7 {
        let z = -1.7 + i as f64 * 0.55 + s.next(-0.1, 0.1);
        let l = s.next(0.4, 1.8);
        drips.push(tube(vec![
            [-0.15, 0.04, z, 0.07],
            [0.04, 0.0, z, 0.07],
            [0.07, -l * 0.5, z + s.next(-0.04, 0.04), 0.06],
            [0.07, -l, z, 0.05],
        ]));
        if i % 2 == 0 {
            p.push(sphere([0.14, 0.18, 0.14], [0.08, -l - 0.06, z], Paint::Cloth));
        }
    }
    p.push(tubes(&drips, Paint::Cloth, Section::POLE));
    let mut wicks = vec![];
    for (i, z) in [-1.0f64, 0.2, 1.1].into_iter().enumerate() {
        let h = [0.3, 0.5, 0.2][i];
        p.push(post(
            0.22,
            h,
            [-0.55, h / 2., z],
            if i == 1 { ASH_WAX } else { Paint::Cloth },
        ));
        if i < 2 {
            wicks.push([-0.55, h + 0.02, z]);
        } else {
            p.push(post(0.2, 0.1, [-0.55, h + 0.01, z], Paint::Char));
        }
    }
    p.push(wick_flames(&wicks, 0.3));
    made("wax drip", p)
}

/// Clay idols, small figurines of the fire lord: a seated clay figure crowned with red-painted
/// flames; a figure of black-fired clay standing with its arms raised; and three of different
/// sizes together, one fallen over with its head broken off beside it.
fn clay_idols(s: &mut Steady, k: usize) -> Vec<Piece> {
    let seated = |[x, z]: [f64; 2], sc: f64, body: Paint| {
        vec![
            post(0.5 * sc, 0.12 * sc, [x, 0.06 * sc, z], body),
            sphere([0.55 * sc, 0.45 * sc, 0.45 * sc], [x, 0.3 * sc, z], body),
            post(0.38 * sc, 0.45 * sc, [x, 0.6 * sc, z], body).tapered(0.8),
            sphere([0.28 * sc, 0.3 * sc, 0.28 * sc], [x, 0.95 * sc, z], body),
            pyramid([0.26 * sc, 0.3 * sc, 0.24 * sc], [x, 1.18 * sc, z], RED),
        ]
    };
    let standing = |[x, z]: [f64; 2], sc: f64, body: Paint| {
        vec![
            post(0.45 * sc, 0.12 * sc, [x, 0.06 * sc, z], Paint::Clay),
            post(0.32 * sc, 0.8 * sc, [x, 0.52 * sc, z], body).tapered(0.7),
            sphere([0.26 * sc, 0.3 * sc, 0.26 * sc], [x, 1.05 * sc, z], body),
            tubes(
                &[-1., 1.].map(|side| {
                    tube(vec![
                        [x + side * 0.1 * sc, 0.8 * sc, z, 0.06 * sc],
                        [x + side * 0.25 * sc, 1.0 * sc, z, 0.05 * sc],
                        [x + side * 0.3 * sc, 1.3 * sc, z, 0.05 * sc],
                    ])
                }),
                body,
                Section::POLE,
            ),
            cuboid([0.2 * sc, 0.1, 0.1], [x, 1.08 * sc, z + 0.12 * sc], RED),
        ]
    };
    match k {
        1 => seated([0., 0.], 1.2, Paint::Clay),
        2 => standing([0., 0.], 1.2, BLACK),
        _ => {
            let mut p = seated([-0.4, 0.], 1.0, Paint::Clay);
            p.extend(standing([0.4, -0.2], 0.8, BLACK));
            p.extend([
                post(0.3, 0.5, [0.3, 0.15, 0.6], Paint::Clay)
                    .tapered(0.8)
                    .turned([s.next(0., 60.), 0., 88.]),
                sphere([0.22, 0.24, 0.22], [0.85, 0.11, 0.75], Paint::Clay),
                pyramid([0.2, 0.22, 0.18], [0.95, 0.1, 0.9], RED).turned([0., 0., -70.]),
            ]);
            p
        }
    }
}

/// A ritual knife laid on a red cloth with brass-thread hems: an obsidian blade in a bronze guard
/// and leather-wrapped grip with a brass pommel, beside a bronze bowl of ash.
fn ritual_knife() -> Made {
    made(
        "ritual knife",
        vec![
            cuboid([2.2, 0.1, 1.5], [0., 0.05, 0.], RED).turned([-6., 0., 0.]),
            cuboid([2.2, 0.11, 0.16], [0.08, 0.055, -0.66], BRASS).turned([-6., 0., 0.]),
            cuboid([2.2, 0.11, 0.16], [-0.08, 0.055, 0.66], BRASS).turned([-6., 0., 0.]),
            wedge([0.24, 0.1, 0.9], [-0.15, 0.14, 0.1], Paint::Obsidian).turned([-96., 0., 90.]),
            cuboid([0.12, 0.12, 0.42], [-0.65, 0.14, 0.05], Paint::Bronze).turned([-6., 0., 0.]),
            rod(0.12, 0.5, [-0.95, 0.14, 0.02], Paint::Leather, -6., 0.),
            sphere([0.18, 0.16, 0.18], [-1.22, 0.14, 0.0], BRASS),
            post(0.75, 0.25, [0.6, 0.22, 0.25], Paint::Bronze).tapered(1.4),
            dome([0.75, 0.12, 0.75], [0.6, 0.3, 0.25], Paint::Ash),
        ],
    )
}

/// Chains hanging from a ceiling, everything below their origin there. The first is three from a
/// plate, of different lengths, a hook on the longest; the second five, a loop of chain swagged
/// between two of them and an open cuff on another.
fn hanging_chains(_s: &mut Steady, k: usize) -> Vec<Piece> {
    let drops: &[(f64, f64, usize)] = if k == 1 {
        &[(-0.4, 0., 6), (0.1, 0.3, 10), (0.5, -0.2, 4)]
    } else {
        &[
            (-1.6, 0., 5),
            (-0.6, 0.4, 9),
            (0.3, -0.3, 13),
            (1.2, 0.2, 7),
            (2.0, -0.1, 4),
        ]
    };
    let mut links = vec![];
    let mut p = vec![cuboid(
        [if k == 1 { 1.4 } else { 4.2 }, 0.16, 0.8],
        [if k == 1 { 0. } else { 0.2 }, -0.08, 0.],
        Paint::Iron,
    )];
    let mut ends = vec![];
    for &(x, z, n) in drops {
        links.extend(chain([x, -0.16, z], n, 0.5, 0.05));
        ends.push([x, -0.16 - n as f64 * 0.4 - 0.1, z]);
    }
    p.push(tubes(&links, Paint::Iron, Section::POLE));
    let longest = ends
        .iter()
        .copied()
        .fold([0., 0., 0.], |a, b| if b[1] < a[1] { b } else { a });
    p.push(tubes(
        &[tube(vec![
            [longest[0], longest[1], longest[2], 0.08],
            [longest[0], longest[1] - 0.5, longest[2], 0.09],
            [longest[0] + 0.25, longest[1] - 0.8, longest[2], 0.09],
            [longest[0] + 0.45, longest[1] - 0.55, longest[2], 0.07],
        ])],
        Paint::Worn,
        Section::POLE,
    ));
    if k == 2 {
        p.push(tubes(
            &links_along(&sagging([-1.6, -0.3, 0.], [1.2, -0.3, 0.2], 1.6, 8), 0.45, 0.045),
            Paint::Rusty,
            Section::POLE,
        ));
        let [x, y, z] = ends[0];
        p.push(tubes(
            &[arc([x, y - 0.1, z], 0.22, 0.06, [0., 300.])],
            Paint::Rusty,
            Section::POLE,
        ));
    }
    p
}

/// Coal baskets: a labourer's wicker basket heaped with coal, a leather strap for carrying it on
/// the back. The second is two, one tipped over, its coal spilled out across the floor.
fn coal_baskets(s: &mut Steady, k: usize) -> Vec<Piece> {
    let basket = |at: [f64; 3], tipped: bool| {
        let turn = if tipped { [20., 0., 82.] } else { [0., 0., 0.] };
        let y = if tipped { 0.75 } else { 0.7 };
        let mut v = vec![
            post(1.3, 1.4, [at[0], y, at[2]], Paint::Straw)
                .tapered(1.25)
                .turned(turn)
                .wearing(Material::Thatch, 0.6),
        ];
        if !tipped {
            v.push(dome([1.5, 0.5, 1.5], [at[0], 1.35, at[2]], COAL));
            v.push(tubes(
                &[tube(vec![
                    [at[0] - 0.4, 1.2, at[2] - 0.75, 0.07],
                    [at[0] - 0.4, 0.4, at[2] - 0.82, 0.07],
                    [at[0], 0.3, at[2] - 0.84, 0.07],
                    [at[0] + 0.4, 0.4, at[2] - 0.82, 0.07],
                    [at[0] + 0.4, 1.2, at[2] - 0.75, 0.07],
                ])],
                Paint::Leather,
                Section::POLE,
            ));
        }
        v
    };
    let mut p = basket([0., 0., 0.], false);
    for _ in 0..4 {
        let [x, z] = round(s.next(0.2, 0.5), s.next(0., 360.));
        p.push(dodecahedron([0.3, 0.2, 0.3], [x, 1.75, z], COAL).turned([s.next(0., 360.), 0., 0.]));
    }
    if k == 2 {
        p.extend(basket([2.2, 0., 0.6], true));
        for _ in 0..9 {
            let [x, z] = spot(s, [2.4, 1.4], true);
            let c = s.next(0.15, 0.35);
            p.push(lump(s, c, c * 0.7, [x + 4.0, z + 0.9], COAL));
        }
        p.push(patch(s, 2.4, 1.4, [3.6, 0.01, 0.9], SOOT).mark());
    }
    p
}

/// Spent torches: burned-out torches dropped on the floor, their heads charred to black stubs
/// with ash fallen round them on sooty marks. The second is more, one still smouldering.
fn spent_torches(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 6][k - 1];
    let mut p = vec![];
    for i in 0..n {
        let [x, z] = spot(s, [3., 2.], false);
        let yaw = s.next(0., 360.);
        let [dx, dz] = crate::furniture::yawed([0.8, 0.], yaw);
        p.push(rod(0.16, 1.6, [x, 0.09, z], Paint::Wood, yaw, s.next(-3., 3.)));
        p.push(post(0.28, 0.4, [x + dx * 1.15, 0.14, z + dz * 1.15], BLACK).turned([yaw, 0., 90.]));
        if i % 2 == 0 {
            p.push(patch(s, 0.8, 0.6, [x + dx * 1.4, 0.01, z + dz * 1.4], SOOT).mark());
            p.push(lump(s, 0.18, 0.1, [x + dx * 1.6, z + dz * 1.6], Paint::Ash));
        }
        if k == 2 && i == 0 {
            p.push(sphere(
                [0.2, 0.12, 0.2],
                [x + dx * 1.35, 0.2, z + dz * 1.35],
                Paint::Coals,
            ));
            p.push(thread([x + dx * 1.35, 0.25, z + dz * 1.35], 1.6));
        }
    }
    p
}

/// Labourers' tools leaning on a wall at x = 0, reaching out along +x: a pick and a shovel worn
/// pale at their grips. The second adds a hod for carrying coal, a sledgehammer and a basket at
/// their feet.
fn labourers_tools(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut handles = vec![
        tube(vec![[1.2, 0.05, -0.9, 0.11], [0.2, 3.8, -1.1, 0.11]]),
        tube(vec![[1.0, 0.4, 0.4, 0.1], [0.15, 4.2, 0.3, 0.1]]),
    ];
    let mut p = vec![
        tubes(
            &[tube(vec![
                [0.35, 3.7, -2.0, 0.06],
                [0.22, 3.9, -1.1, 0.12],
                [0.3, 3.75, -0.2, 0.06],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
        cuboid([0.12, 1.0, 0.8], [1.05, 0.5, 0.42], Paint::Worn).turned([0., 0., 13.]),
    ];
    if k == 2 {
        handles.push(tube(vec![[1.7, 0.05, 1.5, 0.1], [0.75, 4.0, 1.7, 0.1]]));
        handles.push(tube(vec![[1.6, 0.05, -2.4, 0.11], [0.3, 3.0, -2.6, 0.11]]));
        p.push(wedge([1.4, 0.9, 0.8], [0.72, 4.35, 1.7], Paint::Wood).turned([90., 0., 15.]));
        p.push(cuboid([0.55, 0.5, 0.9], [0.35, 3.1, -2.6], Paint::Worn).turned([0., 0., 24.]));
        p.push(
            post(1.2, 1.0, [2.3, 0.5, 0.2], Paint::OldStraw)
                .tapered(1.2)
                .wearing(Material::Thatch, 0.6),
        );
        p.push(dome([1.2, 0.3, 1.2], [2.3, 0.95, 0.2], COAL));
    }
    p.insert(0, tubes(&handles, Paint::Wood, Section::POLE));
    p.push(
        cuboid([0.1, 0.4, 0.24], [0.66, 2.15, -1.0], Paint::PaleWood).turned([0., 0., 15. + s.next(-1., 1.)]),
    );
    p
}
