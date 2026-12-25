//! What dresses a fungal cavern or an underground marsh: giant mushroom trees with glowing gills,
//! clusters of tall thin mushrooms, glowing clumps, shelf fungus up a wall, puffballs whole and
//! burst, a spore vent, mats of mycelium, a pillar grown over with fungus, tendrils hanging from a
//! roof, a glowing pool, caps broad enough to step across, and a rotting log crusted with fungus.
//!
//! Stalks are pale bone and caps a saturated teal, violet or blue, the cap first in the palette
//! so a placement can change it. What glows under a cap is a pale colour of its own, under a
//! soft, steady, cool light.

use crate::kit::*;
use serde_json::{Value, json};
use std::f64::consts::TAU;

const NAME: &str = "fungal";

/// The pale glow under a cap and on a glowing cap's top.
const GILLS: Paint = Paint::Fixed("#b8f4ea");
/// The warm glow of an amber clump and a shelf fungus's underside.
const AMBER: Paint = Paint::Fixed("#ffd27a");
/// Drifting spores.
const SPORE: Paint = Paint::Fixed("#a8f0dc");
/// Still glowing water.
const POOL: Paint = Paint::Fixed("#3fb8aa");

const COOL: &str = "#7fe0d4";
const WARM: &str = "#ffbe6a";

/// The caps of the three giant mushroom trees, in turn.
const CAPS: [Paint; 3] = [Paint::CapTeal, Paint::Violet, Paint::CapBlue];

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for (k, m) in set(NAME, "giant mushroom tree", 3, tree).into_iter().enumerate() {
        let tall = TREES[k];
        all.push(
            m.first(&[CAPS[k], Paint::Bone, Paint::Soil])
                .with(
                    "light",
                    light(
                        COOL,
                        16. + tall * 0.5,
                        0.8 + tall * 0.015,
                        [tall * 0.1, tall * 0.7, 0.],
                    ),
                )
                .tagged(&["mushroom", "fungal", "cave", "tree", "light"]),
        );
    }
    for (k, m) in set(NAME, "tall stalk mushrooms", 2, tall_stalks)
        .into_iter()
        .enumerate()
    {
        let cap = [Paint::Violet, Paint::CapTeal][k];
        all.push(
            m.first(&[cap, Paint::Bone, Paint::Soil])
                .see_through()
                .tagged(&["mushroom", "fungal", "cave"]),
        );
    }
    for (k, m) in set(NAME, "glowing cluster", 3, glowing_cluster)
        .into_iter()
        .enumerate()
    {
        let shine = if k == 2 { WARM } else { COOL };
        all.push(
            m.first(&[Paint::Bone, Paint::Soil, Paint::Moss])
                .with("light", light(shine, 15., 0.7, [0., 1., 0.]))
                .walk_through()
                .see_through()
                .tagged(&["mushroom", "fungal", "cave", "glow", "light"]),
        );
    }
    for m in set(NAME, "shelf fungus", 3, shelf_fungus) {
        all.push(
            m.first(&[Paint::Gourd, Paint::Bone, Paint::Moss])
                .see_through()
                .tagged(&["fungus", "fungal", "cave", "wall"]),
        );
    }
    for (k, m) in set(NAME, "puffball", 2, puffball).into_iter().enumerate() {
        let m = m.first(&[Paint::Shell, Paint::Soil, Paint::Moss]);
        all.push(if k == 0 {
            m.low_blocking().tagged(&["mushroom", "fungal", "cave"])
        } else {
            m.low_blocking().tagged(&["mushroom", "fungal", "cave", "spores"])
        });
    }
    all.push(
        spore_vent()
            .with("light", light(COOL, 22., 0.9, [0., 3., 0.]))
            .tagged(&["fungal", "vent", "spores", "cave", "light"]),
    );
    for m in set(NAME, "mycelium mat", 2, mycelium_mat) {
        all.push(
            m.first(&[Paint::Silk, Paint::Cloth])
                .walk_through()
                .see_through()
                .tagged(&["fungal", "floor", "cave"]),
        );
    }
    all.push(
        fungal_pillar()
            .with("light", light(COOL, 20., 0.8, [1.5, 7., 0.]))
            .tagged(&["fungal", "pillar", "cave", "rock", "light"]),
    );
    for m in set(NAME, "hanging tendrils", 2, hanging_tendrils) {
        all.push(
            m.first(&[Paint::Bone, Paint::Soil])
                .with("light", light(COOL, 15., 0.6, [0., 3., 0.]))
                .see_through()
                .tagged(&["fungal", "ceiling", "cave", "hanging", "light"]),
        );
    }
    all.push(
        fungal_pool()
            .with("light", light(COOL, 26., 1.0, [0., 1.5, 0.]))
            .walk_through()
            .low_blocking()
            .tagged(&["fungal", "water", "pool", "cave", "light"]),
    );
    all.push(cap_steps().tagged(&["mushroom", "fungal", "cave", "steps"]));
    all.push(
        rotting_log()
            .low_blocking()
            .tagged(&["fungal", "log", "cave", "marsh"]),
    );
    all
}

/// A soft, steady light.
fn light(color: &str, radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": color, "motion": "steady", "radius": radius.min(150.), "strength": strength, "at": at})
}

/// Glowing spores drifting through a box `size` at `at`.
fn spores(size: [f64; 3], at: [f64; 3], count: u32, motion: &str) -> Piece {
    Piece::new("cloud", size, at, SPORE)
        .with("puff", json!("mote"))
        .with("count", json!(count))
        .with("cycle", json!(7.0))
        .with("motion", json!(motion))
        .with("sizes", json!([0.18, 0.08]))
        .with("opacity", json!(0.85))
        .with("glow", json!(1.0))
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// A stalk from `foot` on the floor to `head`, bending as it rises, `r0` thick at its foot
/// (flared a little) and `r1` at its head.
fn stalk(foot: [f64; 3], head: [f64; 3], r0: f64, r1: f64, seed: f64) -> Vec<[f64; 4]> {
    let n = 5;
    (0..=n)
        .map(|i| {
            let f = i as f64 / n as f64;
            let bend = f * f;
            let off = if i == 0 || i == n {
                0.
            } else {
                wob(seed + i as f64) * r0 * 0.25
            };
            let r = if i == 0 { r0 * 1.35 } else { r0 + (r1 - r0) * f };
            [
                foot[0] + (head[0] - foot[0]) * bend + off,
                foot[1] + (head[1] - foot[1]) * f,
                foot[2] + (head[2] - foot[2]) * bend + off * 0.6,
                r,
            ]
        })
        .collect()
}

/// How tall a cap's dome is for how wide.
const CAP_RISE: f64 = 0.28;

/// A dome `size`, its flat floor at `foot`.
fn dome(size: [f64; 3], [x, y, z]: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, [x, y + size[1] / 2., z], paint)
}

/// A domed cap `d` across, its top at `top`, a thin disc of glowing gills just under its rim.
fn cap(d: f64, top: [f64; 3], paint: Paint, gills: Paint) -> [Piece; 2] {
    let h = d * CAP_RISE;
    let [x, y, z] = top;
    [
        dome([d, h, d], [x, y - h, z], paint),
        post(d * 0.92, 0.12, [x, y - h - 0.07, z], gills),
    ]
}

/// A small mushroom at (x, z): its stem and its cap, all its cap glowing when `gills` is its
/// paint too.
fn small(x: f64, z: f64, tall: f64, d: f64, cap_paint: Paint, stem: Paint) -> [Piece; 2] {
    [
        post((d * 0.28).max(0.12), tall, [x, tall / 2., z], stem).tapered(0.8),
        dome([d, (d * 0.45).max(0.12), d], [x, tall, z], cap_paint),
    ]
}

/// A bracket of shelf fungus: a flat round slab `size`, turned `turn`.
fn bracket(size: [f64; 3], at: [f64; 3], paint: Paint, turn: [f64; 3]) -> Piece {
    Piece::new("cylinder", size, at, paint).turned(turn)
}

/// The trees' heights, in feet.
const TREES: [f64; 3] = [10., 18., 30.];

/// A giant mushroom tree: a thick pale stalk leaning out of a mound of dark soil on spreading
/// roots, a broad domed cap with pale spots, glowing gills under it, one or two smaller caps
/// branching off the stalk, spores drifting down.
fn tree(s: &mut Steady, k: usize) -> Vec<Piece> {
    let tall = TREES[k - 1];
    let paint = CAPS[k - 1];
    let d = [8., 13., 20.][k - 1];
    let h = d * CAP_RISE;
    let r0 = [0.7, 1.1, 1.7][k - 1];
    let lean = tall * 0.1;
    let head = [lean, tall - h * 1.1, 0.];
    let mut pieces = vec![sphere([r0 * 6., r0 * 1.4, r0 * 5.4], [0., 0., 0.], Paint::Soil)];
    pieces.push(tubes(
        &[tube(stalk([0., 0., 0.], head, r0, r0 * 0.7, k as f64 * 11.))],
        Paint::Bone,
        Section::POLE,
    ));
    let roots: Vec<_> = (0..5)
        .map(|i| {
            let a = i as f64 * 72. + s.next(-20., 20.);
            let [x, z] = round(r0 * s.next(2.4, 3.2), a);
            let [mx, mz] = round(r0 * 1.3, a + s.next(-15., 15.));
            tube(vec![
                [0., r0 * 0.8, 0., r0 * 0.5],
                [mx, r0 * 0.35, mz, r0 * 0.32],
                [x, 0.05, z, (r0 * 0.14).max(0.06)],
            ])
        })
        .collect();
    pieces.push(tubes(&roots, Paint::Bone, Section::POLE));
    pieces.extend(cap(d, [lean, tall, 0.], paint, GILLS));
    for i in 0..(3 + k) {
        let a = i as f64 / (3 + k) as f64 * 360. + s.next(-20., 20.);
        let up = s.next(25., 55.).to_radians();
        let [x, z] = round(d / 2. * up.sin() * 0.98, a);
        let w = d * s.next(0.07, 0.11);
        pieces.push(sphere(
            [w, w * 0.4, w],
            [lean + x, tall - h + h * up.cos() * 0.98, z],
            Paint::Bone,
        ));
    }
    let branches = if k == 1 { 1 } else { 2 };
    let mut arms = vec![];
    for b in 0..branches {
        let f = [0.45, 0.65][b];
        let side = if b == 0 { -1. } else { 1. };
        let [sx, sz] = [lean * f * f, 0.];
        let y = head[1] * f;
        let reach = d * 0.28;
        let [ox, oz] = round(
            reach,
            if side < 0. {
                160. + s.next(-20., 20.)
            } else {
                70. + s.next(-20., 20.)
            },
        );
        let tip = [sx + ox, y + reach * 0.7, sz + oz];
        arms.push(tube(vec![
            [sx, y, sz, r0 * 0.4],
            [sx + ox * 0.6, y + reach * 0.25, sz + oz * 0.6, r0 * 0.3],
            [tip[0], tip[1], tip[2], r0 * 0.25],
        ]));
        let small_d = d * [0.32, 0.26][b];
        pieces.extend(cap(
            small_d,
            [tip[0], tip[1] + small_d * 0.3, tip[2]],
            paint,
            GILLS,
        ));
    }
    pieces.push(tubes(&arms, Paint::Bone, Section::POLE));
    pieces.push(spores(
        [d * 0.8, head[1] * 0.85, d * 0.8],
        [lean * 0.6, head[1] * 0.45, 0.],
        [10, 16, 24][k - 1],
        "fall",
    ));
    pieces
}

/// A cluster of tall thin mushrooms: three or five pale stalks 6 to 12 ft up out of a mound,
/// leaning apart, each with a small cap glowing underneath.
fn tall_stalks(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 5][k - 1];
    let paint = [Paint::Violet, Paint::CapTeal][k - 1];
    let mut pieces = vec![sphere([3.6, 1.0, 3.2], [0., 0., 0.], Paint::Soil)];
    let mut stems = vec![];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-20., 20.);
        let [fx, fz] = round(if i == 0 { 0.2 } else { s.next(0.6, 1.2) }, a);
        let tall = if i == 0 { 12. } else { s.next(6., 11.) };
        let [lx, lz] = round(tall * s.next(0.08, 0.16), a);
        let head = [fx + lx, tall - 0.5, fz + lz];
        stems.push(tube(stalk(
            [fx, 0., fz],
            head,
            0.24,
            0.15,
            i as f64 * 5. + k as f64,
        )));
        let d = s.next(1.2, 1.9);
        pieces.extend(cap(d, [head[0], tall, head[2]], paint, GILLS));
    }
    pieces.insert(1, tubes(&stems, Paint::Bone, Section::POLE));
    pieces
}

/// A clump of small glowing mushrooms on a mound of soil and moss, 1 to 3 ft high, their caps
/// shining pale teal, or amber for the third.
fn glowing_cluster(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [5, 7, 9][k - 1];
    let w = [1.6, 2.4, 3.2][k - 1];
    let glow = if k == 3 { AMBER } else { GILLS };
    let mut pieces = vec![
        sphere([w * 1.4, w * 0.4, w * 1.2], [0., 0., 0.], Paint::Soil),
        sphere(
            [w * 0.8, w * 0.3, w * 0.7],
            [w * 0.2, 0.04, -w * 0.1],
            Paint::Moss,
        ),
    ];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-25., 25.);
        let [x, z] = round(if i == 0 { 0. } else { s.next(0.2, w * 0.55) }, a);
        let tall = if i == 0 { w * 0.9 } else { s.next(0.3, w * 0.65) };
        let d = (tall * s.next(0.5, 0.8)).max(0.25);
        pieces.extend(small(x, z, tall + w * 0.1, d, glow, Paint::Bone));
    }
    pieces.push(spores(
        [w * 1.4, 2.5, w * 1.4],
        [0., 1.6, 0.],
        4 + k as u32 * 2,
        "wander",
    ));
    pieces
}

/// Shelf fungus stacked up a wall: half-round brackets jutting out from x = 0, amber on top, pale
/// at the rim, glowing faintly underneath, over a stain of moss.
fn shelf_fungus(s: &mut Steady, k: usize) -> Vec<Piece> {
    let high = [2., 4., 6.][k - 1];
    let n = [3, 5, 7][k - 1];
    let spread = 1.5 + high * 0.4;
    let mut pieces = vec![cuboid(
        [0.12, high + 1., spread + 0.8],
        [0.06, high / 2. + 0.8, 0.],
        Paint::Moss,
    )];
    for i in 0..n {
        let f = if n == 1 { 0.5 } else { i as f64 / (n - 1) as f64 };
        let y = 1. + f * high;
        let z = s.next(-spread / 2., spread / 2.) * if i == 0 { 0.3 } else { 1. };
        let reach = s.next(1.0, 1.8) * (1.3 - f * 0.4);
        let wide = reach * s.next(1.3, 1.7);
        let t = (reach * 0.25).max(0.2);
        let tilt = s.next(-6., 6.);
        let turn = [0., 0., tilt];
        pieces.push(bracket(
            [reach * 1.3, t, wide],
            [reach * 0.3, y, z],
            Paint::Gourd,
            turn,
        ));
        pieces.push(bracket(
            [reach * 1.36, 0.12, wide * 1.04],
            [reach * 0.32, y - t / 2. - 0.02, z],
            Paint::Bone,
            turn,
        ));
        pieces.push(bracket(
            [reach * 1.1, 0.1, wide * 0.85],
            [reach * 0.3, y - t / 2. - 0.1, z],
            AMBER,
            turn,
        ));
    }
    pieces
}

/// Big round puffballs on a bed of moss: the first three whole, the second burst open at its top,
/// its torn skin curling back round brown spore mass, a cloud of spores puffing out.
fn puffball(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        for (i, (w, x, z)) in [(3.4, 0., 0.), (2.0, 2.3, 0.8), (1.3, -1.6, 1.4)]
            .into_iter()
            .enumerate()
        {
            pieces.push(sphere([w, w * 0.85, w], [x, w * 0.38, z], Paint::Shell));
            for j in 0..3 {
                let [dx, dz] = round(w * 0.3, j as f64 * 120. + i as f64 * 40. + s.next(-20., 20.));
                pieces.push(sphere(
                    [w * 0.12, w * 0.08, w * 0.12],
                    [x + dx, w * 0.75, z + dz],
                    Paint::Cloth,
                ));
            }
        }
        pieces.insert(1, sphere([6., 0.4, 4.5], [0.3, 0., 0.6], Paint::Moss));
        pieces.insert(1, sphere([2.0, 0.5, 1.6], [0., 0.05, 0.], Paint::Soil));
    } else {
        let w = 4.;
        pieces.push(sphere([w, w * 0.7, w], [0., w * 0.3, 0.], Paint::Shell));
        pieces.push(sphere([w * 0.95, 0.5, w * 0.9], [0., 0.05, 0.], Paint::Soil));
        pieces.push(sphere(
            [w * 0.55, w * 0.25, w * 0.55],
            [0., w * 0.62, 0.],
            Paint::Soil,
        ));
        for i in 0..6 {
            let a = i as f64 * 60. + s.next(-15., 15.);
            let [x, z] = round(w * 0.3, a);
            pieces.push(wedge([0.8, w * 0.3, 0.2], [x, w * 0.7, z], Paint::Shell).turned([
                -a,
                0.,
                s.next(25., 40.),
            ]));
        }
        pieces.push(sphere([6., 0.4, 4.5], [0.5, 0., -0.3], Paint::Moss));
        pieces.push(sphere([1.4, 1.1, 1.4], [2.6, 0.5, 1.2], Paint::Shell));
        pieces.push(
            Piece::new("cloud", [5., 7., 5.], [0., 5.5, 0.], SPORE)
                .with("puff", json!("soft"))
                .with("count", json!(12))
                .with("cycle", json!(4.0))
                .with("motion", json!("rise"))
                .with("sizes", json!([0.8, 3.5]))
                .with("opacity", json!(0.45))
                .with("glow", json!(0.4)),
        );
    }
    pieces
}

/// A spore vent: a mound of fungal flesh with a lipped throat glowing at its top, small caps
/// sprouting round its flanks, a slow cloud of glowing motes rising out of it.
fn spore_vent() -> Made {
    let mut s = Steady::named("fungal/spore vent");
    let mut pieces = vec![
        sphere([7., 3.2, 6.4], [0., 0.6, 0.], Paint::CapTeal),
        sphere([5., 2., 4.6], [0., 0., 0.], Paint::Soil),
        post(2.8, 0.7, [0., 2.2, 0.], Paint::CapTeal).tapered(0.75),
        post(1.6, 0.15, [0., 2.6, 0.], GILLS),
    ];
    for i in 0..6 {
        let a = i as f64 * 60. + s.next(-15., 15.);
        let [x, z] = round(s.next(2.4, 3.1), a);
        let tall = s.next(0.4, 0.9);
        pieces.extend(small(
            x,
            z,
            tall + s.next(0.6, 1.1),
            s.next(0.5, 0.8),
            GILLS,
            Paint::Bone,
        ));
    }
    pieces.push(spores([3., 14., 3.], [0., 9.5, 0.], 40, "rise").with("cycle", json!(10.0)));
    made("spore vent", pieces).first(&[Paint::CapTeal, Paint::Soil, Paint::Bone])
}

/// A mat of mycelium over the floor: white threads branching out across it, a few denser tufts
/// where they knot.
fn mycelium_mat(s: &mut Steady, k: usize) -> Vec<Piece> {
    let reach = [3., 5.][k - 1];
    let n = [6, 9][k - 1];
    let mut threads = vec![];
    let mut knots = vec![];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-15., 15.);
        let long = reach * s.next(0.6, 1.0);
        let [x, z] = round(long, a);
        let seed = i as f64 * 9. + k as f64;
        threads.push(tube(flat(wavering(
            [0., 0.07, 0.],
            [x, 0.07, z],
            4,
            0.4,
            0.06,
            seed,
        ))));
        let [mx, mz] = round(long * 0.55, a);
        let [bx, bz] = round(long * 0.5, a + s.next(25., 45.));
        threads.push(tube(flat(wavering(
            [mx, 0.07, mz],
            [mx + bx, 0.07, mz + bz],
            3,
            0.3,
            0.05,
            seed + 3.,
        ))));
        if i % 3 == 0 {
            knots.push([mx, mz]);
        }
    }
    let mut pieces = vec![tubes(&threads, Paint::Silk, Section::POLE)];
    pieces.push(sphere(
        [reach * 0.5, 0.18, reach * 0.45],
        [0., 0.02, 0.],
        Paint::Cloth,
    ));
    for [x, z] in knots {
        let w = s.next(0.6, 1.1);
        pieces.push(sphere([w, 0.14, w * 0.8], [x, 0.03, z], Paint::Silk));
        pieces.push(sphere([0.18, 0.14, 0.18], [x + 0.2, 0.1, z], GILLS));
    }
    pieces
}

/// A wavering line laid flat on the floor, wandering only sideways.
fn flat(mut line: Vec<[f64; 4]>) -> Vec<[f64; 4]> {
    for p in &mut line {
        p[1] = 0.07;
    }
    line
}

/// A fungal pillar: a rough cave column about 14 ft, flared where it meets floor and roof,
/// grown over with shelf fungus round its sides and small glowing caps out of its cracks.
fn fungal_pillar() -> Made {
    let mut s = Steady::named("fungal/fungal pillar");
    let column: Vec<[f64; 4]> = (0..=6)
        .map(|i| {
            let f = i as f64 / 6.;
            let flare = (2. * f - 1.).powi(4) * 0.9;
            let off = if i == 0 || i == 6 {
                0.
            } else {
                wob(i as f64 * 3.) * 0.3
            };
            [off, f * 14., off * 0.5, 1.5 + flare]
        })
        .collect();
    let mut pieces = vec![
        tubes(&[tube(column)], Paint::Rock, Section::POLE).with(
            "tile",
            json!({"image": Material::Rock.image(), "every": 3.0, "jitter": 0.12}),
        ),
        sphere([6., 1.2, 5.4], [0., 0., 0.], Paint::Soil),
        sphere([4.4, 0.8, 3.8], [0.4, 0.3, 0.6], Paint::Moss),
    ];
    for i in 0..7 {
        let a = i as f64 * 137. + s.next(-15., 15.);
        let y = 2. + i as f64 * 1.5 + s.next(-0.3, 0.3);
        let reach = s.next(1.0, 1.6);
        let [x, z] = round(1.5 + reach * 0.3, a);
        let t = 0.3;
        let turn = [-a, 0., s.next(-5., 5.)];
        pieces.push(bracket(
            [reach * 1.4, t, reach * 1.9],
            [x, y, z],
            Paint::Gourd,
            turn,
        ));
        pieces.push(bracket(
            [reach * 1.1, 0.1, reach * 1.5],
            [x, y - 0.2, z],
            AMBER,
            turn,
        ));
    }
    for i in 0..4 {
        let a = i as f64 * 90. + 45. + s.next(-20., 20.);
        let [x, z] = round(1.9, a);
        let y = 1.0 + i as f64 * 0.4;
        let d = s.next(0.7, 1.1);
        pieces.push(post(0.24, 0.8, [x, y, z], Paint::Bone).tapered(0.8));
        pieces.push(dome([d, d * 0.45, d], [x, y + 0.4, z], GILLS));
    }
    made("fungal pillar", pieces).first(&[Paint::Rock, Paint::Gourd, Paint::Soil])
}

/// Pale fungal tendrils hanging from a cave's roof: a clump of fungus on the roof about 8 ft up,
/// tendrils hanging from it nearly to the floor, each tip glowing.
fn hanging_tendrils(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [6, 10][k - 1];
    let spread = [1.4, 2.4][k - 1];
    let top = 8.;
    let mut strands = vec![];
    let mut tips = vec![];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-20., 20.);
        let [x, z] = round(s.next(0.2, spread), a);
        let low = s.next(1.2, 4.5);
        let mut line = wavering(
            [x, top - 0.3, z],
            [x * 1.2, low, z * 1.2],
            5,
            0.25,
            0.12,
            i as f64 * 7. + k as f64,
        );
        let m = (line.len() - 1) as f64;
        for (j, p) in line.iter_mut().enumerate() {
            p[3] = 0.13 - 0.07 * j as f64 / m;
        }
        let end = line[line.len() - 1];
        strands.push(tube(line));
        tips.push(tube(vec![
            [end[0], end[1] + 0.15, end[2], 0.12],
            [end[0], end[1] - 0.35, end[2], 0.06],
        ]));
    }
    vec![
        tubes(&strands, Paint::Bone, Section::POLE),
        sphere(
            [spread * 2.6, 0.9, spread * 2.3],
            [0., top - 0.25, 0.],
            Paint::Soil,
        ),
        sphere(
            [spread * 1.6, 0.6, spread * 1.4],
            [0.3, top - 0.5, 0.2],
            Paint::Bone,
        ),
        tubes(&tips, GILLS, Section::POLE),
    ]
}

/// A pool of still, glowing water sunk in damp soil, ringed with stones and small caps, motes
/// drifting over it.
fn fungal_pool() -> Made {
    let mut s = Steady::named("fungal/fungal pool");
    let r = 5.;
    let mut pieces = vec![
        post(r * 2. + 1.6, 0.3, [0., 0.15, 0.], Paint::Soil),
        Piece::new("flowingSurface", [r * 2., 0.1, r * 2.], [0., 0.32, 0.], POOL)
            .with("surface", json!("water"))
            .with("patch", json!({"radius": r, "out": 0.03, "swirl": 0.04}))
            .with(
                "over",
                json!({"surface": "shimmer", "color": 4, "cover": 0.25, "edges": 0.5, "slow": 0.3}),
            ),
    ];
    for i in 0..7 {
        let a = i as f64 / 7. * 360. + s.next(-12., 12.);
        let [x, z] = round(r + s.next(0.2, 0.7), a);
        let w = s.next(1.4, 2.2);
        pieces.push(
            dodecahedron([w, w * 0.55, w * 0.85], [x, 0.3, z], Paint::Rock).turned([
                s.next(0., 360.),
                s.next(-10., 10.),
                0.,
            ]),
        );
    }
    for i in 0..8 {
        let a = i as f64 / 8. * 360. + 22. + s.next(-10., 10.);
        let [x, z] = round(r + s.next(0.8, 1.6), a);
        let tall = s.next(0.5, 1.4);
        let paint = if i % 3 == 0 { GILLS } else { Paint::CapTeal };
        pieces.extend(small(x, z, tall, s.next(0.5, 1.0), paint, Paint::Bone));
    }
    pieces.push(spores([r * 1.8, 4., r * 1.8], [0., 2.5, 0.], 18, "wander"));
    made("fungal pool", pieces).first(&[Paint::CapTeal, Paint::Bone, Paint::Rock, POOL, GILLS])
}

/// Cap stepping stones: four broad, flat-topped mushroom caps on stout stalks, each higher than
/// the last, sturdy enough to stand on.
fn cap_steps() -> Made {
    let mut s = Steady::named("fungal/cap stepping stones");
    let mut pieces = vec![sphere([18., 1.0, 7.], [5., 0., 0.], Paint::Soil)];
    let mut stems = vec![];
    for (i, high) in [1.5, 3.0, 4.5, 6.0].into_iter().enumerate() {
        let x = i as f64 * 4.2 + s.next(-0.3, 0.3);
        let z = s.next(-1.2, 1.2);
        let d = s.next(4.0, 4.8);
        stems.push(tube(stalk(
            [x, 0., z],
            [x, high - 0.5, z],
            d * 0.2,
            d * 0.15,
            i as f64 * 4.,
        )));
        pieces.push(post(d, 0.6, [x, high - 0.3, z], Paint::CapTeal).tapered(0.92));
        pieces.push(post(d * 0.9, 0.3, [x, high - 0.75, z], GILLS));
        pieces.push(post(d * 0.7, 0.15, [x, high + 0.05, z], Paint::CapBlue));
    }
    pieces.insert(1, tubes(&stems, Paint::Bone, Section::POLE));
    made("cap stepping stones", pieces).first(&[Paint::CapTeal, Paint::Bone, Paint::CapBlue])
}

/// A rotting log lying in the damp: bark gone soft, pale wood at its broken ends, crusted along
/// its length with amber brackets and small glowing caps, moss along its top.
fn rotting_log() -> Made {
    let mut s = Steady::named("fungal/rotting log");
    let long = 14.;
    let r = 1.2;
    let line: Vec<[f64; 4]> = (0..=5)
        .map(|i| {
            let f = i as f64 / 5.;
            let sag = (f * TAU / 2.).sin() * -0.2;
            [
                -long / 2. + f * long,
                r + sag,
                wob(i as f64 * 2.) * 0.2,
                r * (1. - f * 0.15),
            ]
        })
        .collect();
    let mut pieces = vec![
        tubes(&[tube(line)], Paint::Bark, Section::POLE),
        rod(r * 1.7, 0.2, [-long / 2. - 0.05, r, 0.], Paint::PaleWood, 0., 0.),
        rod(
            r * 1.5,
            0.2,
            [long / 2. + 0.05, r - 0.05, 0.2],
            Paint::PaleWood,
            0.,
            0.,
        ),
        sphere([long * 0.6, 0.4, r * 1.3], [-1., r * 1.95, 0.], Paint::Moss),
    ];
    for i in 0..6 {
        let x = -long / 2. + 1.5 + i as f64 * 2.1 + s.next(-0.4, 0.4);
        let side = if i % 2 == 0 { 1. } else { -1. };
        let y = r * s.next(0.7, 1.3);
        let reach = s.next(0.8, 1.2);
        let z = side * r * 0.95;
        pieces.push(bracket(
            [reach * 1.6, 0.25, reach * 1.2],
            [x, y, z],
            Paint::Gourd,
            [0.; 3],
        ));
        pieces.push(bracket(
            [reach * 1.3, 0.1, reach],
            [x, y - 0.17, z],
            AMBER,
            [0.; 3],
        ));
    }
    for i in 0..5 {
        let x = -long / 2. + 2. + i as f64 * 2.5 + s.next(-0.5, 0.5);
        let z = s.next(-0.5, 0.5);
        let tall = s.next(0.4, 0.9);
        let d = s.next(0.5, 0.9);
        let paint = if i % 2 == 0 { Paint::CapTeal } else { GILLS };
        pieces.push(post(0.18, tall, [x, r * 1.9 + tall / 2., z], Paint::Bone).tapered(0.8));
        pieces.push(dome([d, d * 0.45, d], [x, r * 1.9 + tall, z], paint));
    }
    made("rotting log", pieces).first(&[Paint::Bark, Paint::Gourd, Paint::CapTeal])
}
