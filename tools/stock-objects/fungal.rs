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
const GILLS: Paint = Paint::Shining("#b8f4ea", 70);
/// The warm glow of an amber clump and a shelf fungus's underside.
const AMBER: Paint = Paint::Shining("#ffd27a", 70);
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
            m.first(&[CAPS[k], Paint::Bone])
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
            m.first(&[cap, Paint::Bone])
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
            m.first(&[Paint::Bone, Paint::Moss])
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
    all.extend(small_dressing());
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

/// A giant mushroom tree: a thick pale stalk leaning out of a low hump of the floor on spreading
/// roots, the hump sunk so its sides meet the floor shallow with no rim, a broad domed cap with
/// pale spots, glowing gills under it, one or two smaller caps branching off the stalk, spores
/// drifting down.
fn tree(s: &mut Steady, k: usize) -> Vec<Piece> {
    let tall = TREES[k - 1];
    let paint = CAPS[k - 1];
    let d = [8., 13., 20.][k - 1];
    let h = d * CAP_RISE;
    let r0 = [0.7, 1.1, 1.7][k - 1];
    let lean = tall * 0.1;
    let head = [lean, tall - h * 1.1, 0.];
    let mut pieces = vec![sphere([r0 * 7., r0 * 2.4, r0 * 6.4], [0., -r0 * 0.6, 0.], Paint::Soil).ground()];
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

/// A cluster of tall thin mushrooms: three or five pale stalks 6 to 12 ft up out of a low hump of
/// the floor, sunk so it meets the floor with no rim, leaning apart, each with a small cap glowing
/// underneath.
fn tall_stalks(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 5][k - 1];
    let paint = [Paint::Violet, Paint::CapTeal][k - 1];
    let mut pieces = vec![sphere([4.4, 1.4, 4.], [0., -0.35, 0.], Paint::Soil).ground()];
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

/// A clump of small glowing mushrooms on a low hump of the floor capped with moss, the hump sunk so
/// it meets the floor with no rim, 1 to 3 ft high, their caps shining pale teal, or amber for the
/// third.
fn glowing_cluster(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [5, 7, 9][k - 1];
    let w = [1.6, 2.4, 3.2][k - 1];
    let glow = if k == 3 { AMBER } else { GILLS };
    let mut pieces = vec![
        sphere([w * 1.7, w * 0.7, w * 1.5], [0., -w * 0.15, 0.], Paint::Soil).ground(),
        sphere(
            [w * 0.8, w * 0.3, w * 0.7],
            [w * 0.2, w * 0.08, -w * 0.1],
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

/// Big round puffballs on a low swell of the floor, moss staining the floor round them: the first
/// three whole, the second burst open at its top, its torn skin curling back round brown spore
/// mass, a cloud of spores puffing out.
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
        pieces.insert(1, sphere([6.5, 0.1, 5.], [0.3, 0., 0.6], Paint::Moss).mark());
        pieces.insert(1, sphere([3.2, 0.9, 2.6], [0., -0.25, 0.], Paint::Soil).ground());
    } else {
        let w = 4.;
        pieces.push(sphere([w, w * 0.7, w], [0., w * 0.3, 0.], Paint::Shell));
        pieces.push(sphere([w * 1.3, 0.9, w * 1.2], [0., -0.25, 0.], Paint::Soil).ground());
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
        pieces.push(sphere([6.5, 0.1, 5.], [0.5, 0., -0.3], Paint::Moss).mark());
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
/// sprouting round its flanks, a slow cloud of glowing motes rising out of it. The mound is sunk
/// so its foot fades into the floor, over a film of settled spores round it.
fn spore_vent() -> Made {
    let mut s = Steady::named("fungal/spore vent");
    let mut pieces = vec![
        stain(10., 9., [0., 0.], SETTLED),
        sphere([7., 3.8, 6.4], [0., 0.3, 0.], Paint::CapTeal).blend(0.4),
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
    made("spore vent", pieces).first(&[Paint::CapTeal, Paint::Bone, SETTLED])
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

// The small dressing: hand-sized things and scatter that say how long the fungus has been
// growing here, and who last came through.

/// An old cap, gone dull.
const OLD_TEAL: Paint = Paint::Fixed("#2c6a64");
/// An old violet cap.
const OLD_VIOLET: Paint = Paint::Fixed("#634872");
/// A cap rotting brown.
const ROT: Paint = Paint::Fixed("#5c4a34");
/// Old gills, their glow gone.
const DEAD_GILLS: Paint = Paint::Fixed("#86aaa0");
/// A stalk gone yellow with age.
const OLD_STALK: Paint = Paint::Fixed("#c4b890");
/// A cut stalk's face, browned where the air got at it.
const CUT: Paint = Paint::Fixed("#b08a5a");
/// Bone long in the damp.
const OLD_BONE: Paint = Paint::Fixed("#c0b494");
/// Pale mould fuzz.
const MOULD: Paint = Paint::Fixed("#ccd4c4");
/// Greener, older mould.
const MOULD_GREEN: Paint = Paint::Fixed("#8a9e74");
/// A slime mould's yellow veins, and its brighter front.
const NET: Paint = Paint::Fixed("#d8b828");
const NET_FRONT: Paint = Paint::Fixed("#f0dc5a");
/// Brown spore mass, and the dust of it.
const SPORE_DUST: Paint = Paint::Fixed("#7a5e38");
/// Damp, dark ground.
const DAMP: Paint = Paint::Fixed("#4e3c2a");
/// Spores settled on the ground in a faint teal film.
const SETTLED: Paint = Paint::Fixed("#5e8a80");
/// Wet, rotting wood and leather.
const WET_WOOD: Paint = Paint::Fixed("#7a5232");
const WET_LEATHER: Paint = Paint::Fixed("#5a3e28");

fn small_dressing() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "cap litter", 3, cap_litter) {
        all.push(
            m.first(&[Paint::CapTeal, OLD_TEAL, ROT])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["mushroom", "fungal", "cave", "scatter", "litter"]),
        );
    }
    for m in set(NAME, "mouldy stones", 2, mouldy_stones) {
        all.push(
            m.first(&[Paint::Rock, MOULD, MOULD_GREEN])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["fungal", "cave", "scatter", "rock", "mould"]),
        );
    }
    for m in set(NAME, "slime mould net", 2, slime_mould_net) {
        all.push(
            m.first(&[NET, NET_FRONT, Paint::Rock])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["fungal", "cave", "scatter", "slime", "mould"]),
        );
    }
    for m in set(NAME, "spore motes", 2, spore_motes) {
        all.push(
            m.first(&[SPORE, SETTLED])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["fungal", "cave", "spores", "air", "glow"]),
        );
    }
    for m in set(NAME, "mycelium threads", 2, mycelium_threads) {
        all.push(
            m.first(&[Paint::Silk, MOULD, Paint::CapTeal])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["fungal", "cave", "wall", "mycelium"]),
        );
    }
    for m in set(NAME, "harvested stumps", 2, harvested_stumps) {
        all.push(
            m.first(&[OLD_STALK, CUT, Paint::CapTeal])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["mushroom", "fungal", "cave", "scatter", "harvest"]),
        );
    }
    all.push(
        mushrooms_on_skull()
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["mushroom", "fungal", "cave", "skull", "bones"]),
    );
    all.push(
        split_puffball()
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["mushroom", "fungal", "cave", "spores"]),
    );
    all.push(
        rotten_barrel()
            .low_blocking()
            .tagged(&["fungal", "cave", "barrel", "fungus"]),
    );
    all.push(
        rotting_boots()
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["mushroom", "fungal", "cave", "boots"]),
    );
    all.push(
        foragers_basket()
            .low_blocking()
            .see_through()
            .tagged(&["mushroom", "fungal", "cave", "basket", "harvest"]),
    );
    all.push(
        dripping_cap()
            .with("light", light(COOL, 6., 0.4, [0., 0.8, 0.]))
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["mushroom", "fungal", "cave", "glow", "drip", "light"]),
    );
    for m in set(NAME, "ceiling spores", 2, ceiling_spores) {
        all.push(
            m.first(&[MOULD, Paint::CapTeal, SPORE])
                .walk_through()
                .see_through()
                .tagged(&["fungal", "cave", "ceiling", "hanging", "spores"]),
        );
    }
    all.push(
        bone_shelf()
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["fungus", "fungal", "cave", "bones", "scatter"]),
    );
    all
}

/// A spot in a clump `w` by `d`: crowded toward -x when `side`, else toward the middle.
fn spot(s: &mut Steady, w: f64, d: f64, side: bool) -> [f64; 2] {
    let u = s.next(0., 1.);
    if side {
        let x = -w / 2. + w * u * u;
        let z = s.next(-0.5, 0.5) * d * (1. - 0.4 * u);
        [x, z]
    } else {
        let a = s.next(0., 360.);
        let [x, z] = round(u.powf(1.3), a);
        [x * w / 2., z * d / 2.]
    }
}

/// A flat stain on the ground, `w` by `d`, fading out into whatever's beneath.
fn stain(w: f64, d: f64, at: [f64; 2], paint: Paint) -> Piece {
    sphere([w, 0.1, d], [at[0], 0., at[1]], paint).mark()
}

/// Cap litter: fallen caps and broken stalks scattered over damp ground, crowded at one end, a
/// cap or two fresh fallen, most gone dull or rotting brown, some lying gills up.
fn cap_litter(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [8, 12, 16][k - 1];
    let w = [1.6, 2.6, 3.6][k - 1];
    let d = w * 0.7;
    let side = k != 2;
    let mut pieces = vec![stain(
        w * 0.4,
        d * 0.45,
        [if side { -w * 0.3 } else { 0. }, 0.],
        DAMP,
    )];
    for i in 0..n {
        let [x, z] = spot(s, w, d, side);
        let c = s.next(0.22, 0.5);
        let yaw = s.next(0., 360.);
        let old = if i % 3 == 0 { OLD_VIOLET } else { OLD_TEAL };
        match i % 5 {
            0 => {
                // Lying gills up.
                let h = (c * 0.38).max(0.1);
                pieces.push(Piece::new("dome", [c, h, c], [x, h / 2., z], old).turned([yaw, 0., 180.]));
                if pieces.len() < 30 {
                    pieces.push(post(c * 0.8, 0.1, [x, h + 0.02, z], DEAD_GILLS));
                }
            }
            1 => {
                // On its side.
                let h = (c * 0.4).max(0.1);
                let paint = if i == 1 { Paint::CapTeal } else { ROT };
                pieces.push(Piece::new("dome", [c, h, c], [x, c * 0.4, z], paint).turned([
                    yaw,
                    0.,
                    s.next(60., 80.),
                ]));
            }
            2 | 4 => {
                // A broken stalk.
                let r = (c * 0.32).max(0.1);
                pieces.push(rod(
                    r,
                    c * s.next(1.0, 1.6),
                    [x, r / 2., z],
                    OLD_STALK,
                    yaw,
                    s.next(-4., 4.),
                ));
            }
            _ => {
                // A torn piece of cap.
                pieces.push(sphere([c * 0.7, 0.1, c * 0.45], [x, 0.04, z], ROT).turned([yaw, 0., 0.]));
            }
        }
    }
    pieces.truncate(MOST_PIECES);
    pieces
}

/// Loose stones furred with mould: a pale fuzz over their tops, greener on the oldest, specks of
/// it on the ground between them.
fn mouldy_stones(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 5][k - 1];
    let w = [1.4, 2.4][k - 1];
    let mut pieces = vec![];
    for i in 0..n {
        let [x, z] = spot(s, w, w * 0.8, k == 2);
        let r = if i == 0 { 0.6 } else { s.next(0.25, 0.5) };
        let h = r * s.next(0.55, 0.75);
        pieces.push(
            dodecahedron([r, h, r * 0.85], [x, h * 0.4, z], Paint::Rock).turned([
                s.next(0., 360.),
                s.next(-8., 8.),
                0.,
            ]),
        );
        let fuzz = if i % 2 == 0 { MOULD } else { MOULD_GREEN };
        pieces.push(sphere(
            [r * 0.75, (h * 0.35).max(0.1), r * 0.6],
            [x + r * 0.05, h * 0.85, z],
            fuzz,
        ));
        if i == 0 {
            pieces.push(sphere(
                [r * 0.35, 0.12, r * 0.3],
                [x - r * 0.3, h * 0.6, z + r * 0.25],
                MOULD,
            ));
        }
    }
    for _ in 0..(n + 2) {
        let [x, z] = spot(s, w, w * 0.8, k == 2);
        let r = s.next(0.12, 0.25);
        pieces.push(sphere([r, 0.1, r * 0.8], [x, 0.02, z], MOULD));
    }
    pieces
}

/// A slime mould spreading as a net of yellow veins, thickest where it started and fanning out
/// to a brighter front: across the floor, or the second over a stone.
fn slime_mould_net(s: &mut Steady, k: usize) -> Vec<Piece> {
    let reach = [2.6, 2.2][k - 1];
    let mut pieces = vec![];
    let stone = 1.1;
    let rise = |x: f64, z: f64| -> f64 {
        if k == 1 {
            0.06
        } else {
            let d = ((x - reach * 0.45).powi(2) + z * z).sqrt();
            0.06 + (0.55 * (1. - (d / (stone * 0.55)).powi(2))).max(0.)
        }
    };
    if k == 2 {
        pieces.push(
            dodecahedron([stone, 0.75, stone * 0.9], [reach * 0.45, 0.25, 0.], Paint::Rock)
                .turned([20., 0., 0.]),
        );
    }
    let mut veins = vec![];
    let mut fronts = vec![];
    let n = [5, 4][k - 1];
    for i in 0..n {
        let a = (i as f64 / (n - 1) as f64 - 0.5) * 80. + s.next(-10., 10.);
        let long = reach * s.next(0.7, 1.0);
        let steps = 5;
        let line: Vec<[f64; 4]> = (0..=steps)
            .map(|j| {
                let f = j as f64 / steps as f64;
                let [x, z] = round(long * f, a + wob(i as f64 * 5. + j as f64) * 12.);
                [x, rise(x, z), z, 0.08 - 0.03 * f]
            })
            .collect();
        let [ex, _, ez, _] = line[steps];
        let [mx, _, mz, _] = line[3];
        let [bx, bz] = round(long * 0.3, a + if i % 2 == 0 { 35. } else { -35. });
        veins.push(tube(line));
        veins.push(tube(vec![
            [mx, rise(mx, mz), mz, 0.06],
            [
                mx + bx * 0.5,
                rise(mx + bx * 0.5, mz + bz * 0.5),
                mz + bz * 0.5,
                0.05,
            ],
            [mx + bx, rise(mx + bx, mz + bz), mz + bz, 0.05],
        ]));
        fronts.push([ex, ez]);
    }
    pieces.push(tubes(&veins, NET, Section::POLE));
    pieces.push(sphere([0.5, 0.14, 0.45], [0., 0.04, 0.], NET));
    for [x, z] in fronts {
        let w = s.next(0.4, 0.7);
        pieces.push(sphere([w * 0.6, 0.1, w], [x, rise(x, z), z], NET_FRONT).turned([
            s.next(-20., 20.),
            0.,
            0.,
        ]));
    }
    pieces.push(stain(reach * 0.55, reach * 0.45, [reach * 0.25, 0.], DAMP));
    pieces
}

/// Glowing spores hanging in the air: a low drift wandering over a faint teal film of those
/// already settled, or a taller fall of them sifting down.
fn spore_motes(_s: &mut Steady, k: usize) -> Vec<Piece> {
    if k == 1 {
        vec![
            stain(3.2, 2.6, [0., 0.], SETTLED),
            spores([4., 1.6, 3.4], [0., 1.1, 0.], 14, "wander"),
        ]
    } else {
        vec![
            stain(2.4, 2.2, [0., 0.], SETTLED),
            stain(1.2, 1.0, [0.4, 0.3], SETTLED),
            spores([2.6, 6., 2.6], [0., 3.2, 0.], 18, "fall"),
        ]
    }
}

/// Mycelium threads creeping up a wall: white threads climbing from a fuzzy mat at its foot,
/// branching as they go and knotting here and there, a couple of small caps at the foot. Its
/// back is z = 0, against the wall, and it faces +z.
fn mycelium_threads(s: &mut Steady, k: usize) -> Vec<Piece> {
    let high = [3., 5.][k - 1];
    let n = [5, 8][k - 1];
    let w = [1.6, 2.6][k - 1];
    let mut threads = vec![];
    let mut knots = vec![];
    for i in 0..n {
        let x0 = (i as f64 / (n - 1) as f64 - 0.5) * w + s.next(-0.15, 0.15);
        let top = high * s.next(0.5, 1.0) * if i % 3 == 1 { 0.6 } else { 1. };
        let steps = 5;
        let line: Vec<[f64; 4]> = (0..=steps)
            .map(|j| {
                let f = j as f64 / steps as f64;
                let x = x0 * (1. - f * 0.3) + wob(i as f64 * 7. + j as f64) * 0.25 * f;
                [x, 0.1 + f * top, 0.07, 0.06 - 0.01 * f]
            })
            .collect();
        let [mx, my, ..] = line[2];
        let side = if i % 2 == 0 { 1. } else { -1. };
        threads.push(tube(line));
        threads.push(tube(vec![
            [mx, my, 0.07, 0.05],
            [mx + side * 0.3, my + top * 0.15, 0.07, 0.05],
            [mx + side * 0.5, my + top * 0.3, 0.07, 0.05],
        ]));
        if i % 2 == 0 {
            knots.push([mx, my]);
        }
    }
    let mut pieces = vec![
        tubes(&threads, Paint::Silk, Section::POLE),
        sphere([w * 1.2, 0.25, 0.9], [0., 0.02, 0.45], MOULD),
        sphere(
            [w * 0.7, 0.18, 0.55],
            [s.next(-0.3, 0.3), 0.06, 0.55],
            Paint::Silk,
        ),
    ];
    for [x, y] in knots {
        let r = s.next(0.2, 0.35);
        pieces.push(sphere([r, r * 0.8, 0.12], [x, y, 0.07], MOULD));
    }
    for i in 0..2 {
        let x = (i as f64 - 0.5) * w * 0.5 + s.next(-0.2, 0.2);
        pieces.extend(small(
            x,
            0.4,
            s.next(0.25, 0.4),
            s.next(0.2, 0.3),
            Paint::CapTeal,
            Paint::Bone,
        ));
    }
    pieces
}

/// Where someone harvested a clump: stalks cut off flat a few inches up, their faces browned by
/// the air, a trimmed sliver of cap dropped beside, one cap too small to take left standing.
fn harvested_stumps(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 6][k - 1];
    let w = [0.9, 1.5][k - 1];
    let mut pieces = vec![stain(w * 1.8, w * 1.5, [0., 0.], DAMP)];
    for i in 0..n {
        let [x, z] = spot(s, w, w * 0.8, false);
        let d = s.next(0.22, 0.38);
        let h = s.next(0.15, 0.36);
        let cut = s.next(-12., 12.);
        pieces.push(post(d * 1.25, h, [x, h / 2., z], OLD_STALK).tapered(0.8));
        pieces.push(post(d, 0.1, [x, h + 0.02, z], CUT).turned([0., 0., cut]));
        if i == 0 {
            pieces.push(sphere([d * 1.6, 0.1, d * 1.3], [x + 0.1, 0., z + 0.1], CUT));
        }
    }
    let [x, z] = spot(s, w * 1.6, w, true);
    pieces.extend(small(x, z, 0.3, 0.25, Paint::CapTeal, Paint::Bone));
    for _ in 0..k + 1 {
        let [x, z] = spot(s, w * 2., w * 1.4, true);
        pieces.push(sphere([0.32, 0.1, 0.18], [x, 0.04, z], OLD_TEAL).turned([s.next(0., 360.), 0., 0.]));
    }
    pieces
}

/// A skull lying in moss, long enough that small caps have sprouted from its crown and out of
/// an eye socket.
fn mushrooms_on_skull() -> Made {
    let mut s = Steady::named("fungal/mushrooms on a skull");
    let mut pieces = vec![stain(1.8, 1.5, [0.1, 0.05], Paint::Moss)];
    pieces.extend(
        crate::remains::skull(0.7, [0., 0.3, 0.], 25.)
            .into_iter()
            .map(|mut p| {
                if p.paint == Paint::Bone {
                    p.paint = OLD_BONE;
                }
                p
            }),
    );
    for (i, [x, z, tall]) in [[0.02, -0.08, 0.3], [-0.14, 0.02, 0.2], [0.14, -0.04, 0.16]]
        .into_iter()
        .enumerate()
    {
        let d = [0.3, 0.22, 0.18][i] + s.next(-0.02, 0.02);
        let paint = if i == 0 { Paint::CapTeal } else { GILLS };
        pieces.push(post(0.1, tall, [x, 0.58 + tall / 2., z], Paint::Bone).tapered(0.8));
        pieces.push(dome([d, (d * 0.45).max(0.1), d], [x, 0.58 + tall, z], paint));
    }
    // Out of the right socket, leaning forward.
    let [ex, ez] = [0.25 * 0.7 * 0.42 + 0.06, 0.7 * 0.42 * 0.9];
    pieces.push(post(0.1, 0.18, [ex, 0.4, ez], Paint::Bone).turned([0., 20., 0.]));
    pieces.push(dome([0.16, 0.1, 0.16], [ex, 0.48, ez + 0.04], GILLS));
    made("mushrooms on a skull", pieces).first(&[OLD_BONE, Paint::CapTeal, Paint::Moss])
}

/// A small puffball split open where something trod on it: its lower half still rooted, gaping
/// with brown spore mass, the top half kicked over beside it, a smear of spore dust across the
/// ground and a faint puff of it still hanging.
fn split_puffball() -> Made {
    let w = 1.1;
    let pieces = vec![
        stain(2.4, 1.4, [0.5, 0.1], SPORE_DUST),
        Piece::new("dome", [w, w * 0.4, w], [0., w * 0.2, 0.], Paint::Shell).turned([0., 0., 180.]),
        post(w * 0.88, 0.1, [0., w * 0.4 + 0.02, 0.], SPORE_DUST),
        sphere([w * 0.5, 0.16, w * 0.45], [0.05, w * 0.42, 0.02], SPORE_DUST),
        Piece::new(
            "dome",
            [w * 0.95, w * 0.42, w * 0.95],
            [0.95, w * 0.42, 0.35],
            Paint::Shell,
        )
        .turned([30., 0., 110.]),
        sphere([0.3, 0.1, 0.22], [1.6, 0.02, 0.4], SPORE_DUST),
        sphere([0.2, 0.1, 0.16], [-0.6, 0.02, -0.4], Paint::Shell),
        sphere([0.22, 0.1, 0.18], [1.2, 0.02, -0.3], Paint::Shell),
        Piece::new("cloud", [1.8, 1.2, 1.6], [0.4, 0.75, 0.1], SPORE_DUST)
            .with("puff", json!("soft"))
            .with("count", json!(6))
            .with("cycle", json!(5.0))
            .with("motion", json!("rise"))
            .with("sizes", json!([0.3, 0.9]))
            .with("opacity", json!(0.3)),
    ];
    made("split puffball", pieces).first(&[Paint::Shell, SPORE_DUST, Paint::Soil])
}

/// A barrel rotted to its lower half: staves sprung and broken off at different heights, a
/// rusted hoop still round it and another slipped to the ground, brackets of amber fungus up its
/// side and small caps sprouting from the black rot inside.
fn rotten_barrel() -> Made {
    let mut s = Steady::named("fungal/fungus on a barrel");
    let d = 2.2;
    let h = 1.3;
    let mut pieces = vec![
        post(d, h, [0., h / 2., 0.], WET_WOOD)
            .tapered(1.08)
            .wearing(Material::Boards, 1.5),
        post(d * 1.04, 0.24, [0., 0.35, 0.], Paint::Rusty),
        post(d * 0.92, 0.1, [0., h - 0.08, 0.], DAMP),
    ];
    for i in 0..6 {
        let a = i as f64 * 60. + s.next(-10., 10.);
        let [x, z] = round(d * 0.5, a);
        let tall = s.next(0.3, 0.9) * if i % 2 == 0 { 1. } else { 0.4 };
        pieces.push(
            cuboid([0.36, tall + 0.1, 0.14], [x, h + tall / 2., z], WET_WOOD).turned([
                -a + 90.,
                0.,
                s.next(4., 12.),
            ]),
        );
    }
    let ring: Vec<[f64; 4]> = (0..=8)
        .map(|i| {
            let [x, z] = round(d * 0.58, i as f64 * 45.);
            [x + 0.9, 0.06, z + 0.5, 0.06]
        })
        .collect();
    pieces.push(tubes(&[tube(ring)], Paint::Rusty, Section::POLE));
    pieces.push(cuboid([0.36, 0.14, 1.4], [-1.6, 0.07, 0.6], WET_WOOD).turned([25., 0., 0.]));
    for i in 0..3 {
        let a = 200. + i as f64 * 35. + s.next(-8., 8.);
        let [x, z] = round(d * 0.5 + 0.2, a);
        let y = 0.6 + i as f64 * 0.3;
        let reach = s.next(0.5, 0.7);
        let turn = [-a, 0., 0.];
        pieces.push(bracket(
            [reach * 1.3, 0.2, reach * 1.6],
            [x, y, z],
            Paint::Gourd,
            turn,
        ));
        pieces.push(bracket([reach, 0.1, reach * 1.3], [x, y - 0.14, z], AMBER, turn));
    }
    for i in 0..3 {
        let [x, z] = round(s.next(0.1, 0.6), i as f64 * 120. + s.next(-20., 20.));
        let tall = s.next(0.25, 0.5);
        pieces.push(post(0.12, tall, [x, h + tall / 2., z], Paint::Bone).tapered(0.8));
        pieces.push(dome([0.34, 0.14, 0.34], [x, h + tall, z], Paint::CapTeal));
    }
    made("fungus on a barrel", pieces).first(&[WET_WOOD, Paint::Gourd, Paint::CapTeal])
}

/// A boot standing `at`, its toe to +z: shaft, foot and sole.
fn boot([x, y, z]: [f64; 3]) -> Vec<Piece> {
    vec![
        post(0.36, 0.55, [x, y + 0.42, z], WET_LEATHER).tapered(1.1),
        cuboid([0.36, 0.24, 0.75], [x, y + 0.17, z + 0.22], WET_LEATHER),
        cuboid([0.38, 0.1, 0.8], [x, y + 0.05, z + 0.22], Paint::Char),
    ]
}

/// A pair of boots left to rot, one standing and one fallen on its side, caps sprouting out of
/// the standing one's mouth and from the fallen one's split toe.
fn rotting_boots() -> Made {
    let mut pieces = vec![stain(1.3, 1.1, [0.3, 0.25], DAMP)];
    pieces.extend(boot([0., 0., 0.]));
    pieces.extend(boot([0., 0., 0.]).into_iter().map(|p| {
        let mut p = p.tipped(-80., [0., 0.]);
        p.at[0] += 0.75;
        p.at[1] += 0.19;
        p.at[2] += 0.25;
        p
    }));
    for (x, z, tall, d, paint) in [
        (0.02, 0.03, 0.85, 0.3, Paint::CapTeal),
        (-0.08, -0.06, 0.78, 0.22, Paint::Violet),
        (0.1, -0.08, 0.74, 0.18, GILLS),
    ] {
        pieces.push(post(
            0.1,
            tall - 0.6,
            [x, 0.6 + (tall - 0.6) / 2., z],
            Paint::Bone,
        ));
        pieces.push(dome([d, (d * 0.45).max(0.1), d], [x, tall, z], paint));
    }
    pieces.extend(small(0.8, 0.9, 0.42, 0.22, Paint::CapTeal, Paint::Bone));
    made("rotting boots", pieces).first(&[WET_LEATHER, Paint::CapTeal, Paint::Char])
}

/// A forager's basket set down and forgotten: a wicker basket with a bent handle, heaped with
/// picked caps, one glowing, two rolled out across the ground and a little knife beside it.
fn foragers_basket() -> Made {
    let mut s = Steady::named("fungal/forager's basket");
    let d = 1.3;
    let h = 0.7;
    let rim: Vec<[f64; 4]> = (0..=8)
        .map(|i| {
            let [x, z] = round(d * 0.58, i as f64 * 45.);
            [x, h, z, 0.07]
        })
        .collect();
    let handle = vec![
        [-d * 0.55, h, 0., 0.06],
        [-d * 0.4, h + 0.45, 0.02, 0.06],
        [0.05, h + 0.62, 0.05, 0.06],
        [d * 0.45, h + 0.4, -0.02, 0.06],
        [d * 0.55, h, 0., 0.06],
    ];
    let mut pieces = vec![
        post(d, h, [0., h / 2., 0.], Paint::OldStraw)
            .tapered(1.18)
            .wearing(Material::Thatch, 1.),
        post(d * 0.9, 0.12, [0., 0.06, 0.], Paint::Rope),
        tubes(&[tube(rim), tube(handle)], Paint::Rope, Section::POLE),
    ];
    let heap = [
        (0., 0., 0.42, Paint::CapTeal),
        (0.3, 0.2, 0.36, Paint::Violet),
        (-0.3, 0.15, 0.36, Paint::CapTeal),
        (0.15, -0.32, 0.34, OLD_TEAL),
        (-0.22, -0.25, 0.3, GILLS),
        (0.38, -0.12, 0.3, Paint::CapBlue),
    ];
    for (x, z, c, paint) in heap {
        let y = h - 0.02 + s.next(0., 0.08) + if x == 0. { 0.08 } else { 0. };
        pieces.push(dome([c, c * 0.45, c], [x, y, z], paint).turned([
            0.,
            s.next(-15., 15.),
            s.next(-20., 20.),
        ]));
    }
    for (x, z, paint) in [(1.05, 0.45, Paint::CapTeal), (1.45, 0.05, Paint::Violet)] {
        pieces.push(
            Piece::new("dome", [0.34, 0.15, 0.34], [x, 0.17, z], paint).turned([s.next(0., 360.), 0., 70.]),
        );
        pieces.push(rod(
            0.1,
            0.3,
            [x - 0.15, 0.06, z + 0.1],
            Paint::Bone,
            s.next(0., 360.),
            0.,
        ));
    }
    pieces.push(cuboid([0.42, 0.1, 0.12], [-0.85, 0.05, 0.75], Paint::Worn).turned([30., 0., 0.]));
    pieces.push(cuboid([0.3, 0.12, 0.12], [-1.15, 0.06, 0.58], Paint::DarkWood).turned([30., 0., 0.]));
    made("forager's basket", pieces).first(&[Paint::OldStraw, Paint::CapTeal, Paint::Violet])
}

/// A knee-high mushroom dripping: its glowing gills weeping beads of glowing slime from its
/// rim, drops still falling into a small shining puddle at its foot.
fn dripping_cap() -> Made {
    let d = 1.3;
    let top = 1.35;
    let mut pieces = vec![
        Piece::new("flowingSurface", [1.6, 0.1, 1.6], [0.25, 0.06, 0.15], POOL)
            .with("surface", json!("water"))
            .with("patch", json!({"radius": 0.8, "out": 0.03, "swirl": 0.05}))
            .with(
                "over",
                json!({"surface": "shimmer", "color": 3, "cover": 0.3, "edges": 0.5, "slow": 0.3}),
            ),
    ];
    pieces.push(tubes(
        &[tube(stalk(
            [0., 0., 0.],
            [0.08, top - d * CAP_RISE, 0.],
            0.18,
            0.13,
            3.,
        ))],
        Paint::Bone,
        Section::POLE,
    ));
    pieces.extend(cap(d, [0.08, top, 0.], Paint::CapTeal, GILLS));
    let mut drips = vec![];
    for (i, a) in [20., 95., 160., 250., 320.].into_iter().enumerate() {
        let [x, z] = round(d * 0.42, a);
        let y = top - d * CAP_RISE - 0.08;
        let long = [0.35, 0.2, 0.28, 0.15, 0.4][i];
        drips.push(tube(vec![
            [x + 0.08, y, z, 0.07],
            [x + 0.08, y - long * 0.6, z, 0.05],
            [x + 0.08, y - long, z, 0.06],
        ]));
    }
    pieces.push(tubes(&drips, GILLS, Section::POLE));
    pieces.push(
        Piece::new("cloud", [0.9, 0.8, 0.9], [0.25, 0.5, 0.15], GILLS)
            .with("puff", json!("mote"))
            .with("count", json!(4))
            .with("cycle", json!(1.6))
            .with("motion", json!("fall"))
            .with("sizes", json!([0.09, 0.07]))
            .with("opacity", json!(0.9))
            .with("glow", json!(1.0)),
    );
    made("dripping cap", pieces).first(&[Paint::CapTeal, Paint::Bone, POOL, GILLS])
}

/// Spores sifting from the ceiling: a patch of mould fuzz on the roof with small caps growing
/// downward out of it, their gills glowing, spores drifting down below. It hangs down from its
/// origin, which goes at the ceiling.
fn ceiling_spores(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [1.4, 2.4][k - 1];
    let n = [3, 6][k - 1];
    let mut pieces = vec![
        sphere([w, 0.3, w * 0.85], [0., -0.05, 0.], MOULD),
        sphere([w * 0.6, 0.22, w * 0.5], [w * 0.15, -0.14, -w * 0.1], Paint::Silk),
    ];
    for _ in 0..n {
        let [x, z] = spot(s, w * 0.8, w * 0.7, false);
        let long = s.next(0.15, 0.4);
        let c = s.next(0.2, 0.36);
        pieces.push(post(0.1, long, [x, -0.15 - long / 2., z], Paint::Bone));
        pieces.push(
            Piece::new(
                "dome",
                [c, (c * 0.45).max(0.1), c],
                [x, -0.15 - long - c * 0.2, z],
                Paint::CapTeal,
            )
            .turned([0., 0., 180.]),
        );
        pieces.push(post(c * 0.85, 0.1, [x, -0.15 - long + 0.02, z], GILLS));
    }
    if k == 2 {
        let threads: Vec<_> = (0..4)
            .map(|i| {
                let [x, z] = spot(s, w, w * 0.8, false);
                let mut line = wavering(
                    [x, -0.1, z],
                    [x * 1.1, -s.next(0.8, 1.6), z * 1.1],
                    3,
                    0.1,
                    0.05,
                    i as f64 * 4.,
                );
                line[0][3] = 0.06;
                tube(line)
            })
            .collect();
        pieces.push(tubes(&threads, Paint::Silk, Section::POLE));
    }
    let fall = [4., 6.][k - 1];
    pieces.push(spores(
        [w * 1.2, fall, w * 1.2],
        [0., -0.4 - fall / 2., 0.],
        [8, 14][k - 1],
        "fall",
    ));
    pieces
}

/// A long bone lying on the ground with tiny brackets of amber shelf fungus grown along one
/// side of it and a pin-sized cap or two at its knuckle.
fn bone_shelf() -> Made {
    let mut s = Steady::named("fungal/mushroom shelf on a bone");
    let long = 1.5;
    let yaw = 15.;
    let mut pieces = vec![
        stain(1.2, 0.5, [0.1, 0.05], DAMP),
        rod(0.16, long, [0., 0.1, 0.], OLD_BONE, yaw, 0.),
    ];
    for f in [-0.5, 0.5] {
        let [x, z] = round(long * f, -yaw);
        pieces.push(sphere([0.28, 0.22, 0.24], [x, 0.11, z], OLD_BONE).turned([yaw, 0., 0.]));
    }
    for i in 0..4 {
        let f = -0.3 + i as f64 * 0.2 + s.next(-0.04, 0.04);
        let [x, z] = round(long * f, -yaw);
        let [ox, oz] = round(0.12, -yaw + 90.);
        let r = s.next(0.18, 0.26);
        let y = 0.12 + s.next(0., 0.06);
        let turn = [-yaw - 90., 0., 0.];
        pieces.push(bracket(
            [r, 0.1, r * 1.4],
            [x + ox, y, z + oz],
            Paint::Gourd,
            turn,
        ));
        pieces.push(bracket(
            [r * 0.8, 0.1, r * 1.1],
            [x + ox * 1.05, y - 0.08, z + oz * 1.05],
            AMBER,
            turn,
        ));
    }
    let [x, z] = round(long * 0.5, -yaw);
    pieces.extend(small(x, z, 0.36, 0.14, Paint::CapTeal, Paint::Bone));
    made("mushroom shelf on a bone", pieces).first(&[OLD_BONE, Paint::Gourd, AMBER])
}
