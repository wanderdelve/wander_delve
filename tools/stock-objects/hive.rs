//! What dresses an insect hive or a spider city deep underground: lumpy resin mounds with dark
//! openings, columns of dripping resin, great chitin ribs arched over a way through, clutches of
//! waxy egg pods, pods stuck up a wall, empty husks split down their backs, pools of glowing
//! ichor, burrow holes, a web bridge, a web curtain, a wall of comb cells and the cocooned dead.
//!
//! Resin is honey-gold, chitin a dark ochre-brown with lighter rims, egg pods the colour of a sac,
//! ichor a glowing yellow-green. Each object puts its own main colours first, so a placement can
//! turn a hive's resin darker or its ichor bluer.

use crate::kit::*;
use serde_json::{Value, json};
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "hive";

/// The dark inside an opening, a hole or a split shell.
const DARK: Paint = Paint::Fixed("#2e1e10");
/// Ichor's glow.
const GLOW: &str = "#c8e060";

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "hive mound", 2, hive_mound) {
        all.push(
            m.first(&[Paint::Resin, Paint::ChitinRim])
                .tagged(&["mound", "hive", "insect", "resin"]),
        );
    }
    for m in set(NAME, "resin pillar", 3, resin_pillar) {
        all.push(
            m.first(&[Paint::Resin, Paint::Gold])
                .tagged(&["pillar", "column", "hive", "insect", "resin"]),
        );
    }
    all.push(
        rib_arch()
            .first(&[Paint::Chitin, Paint::ChitinRim, Paint::Resin])
            .tagged(&["arch", "chitin", "bone", "hive", "insect"]),
    );
    for m in set(NAME, "egg pods", 3, egg_pods) {
        all.push(
            m.first(&[Paint::Resin, Paint::Sac, Paint::Shell])
                .tagged(&["egg", "pod", "hive", "insect", "resin"]),
        );
    }
    all.push(
        wall_pods()
            .first(&[Paint::Resin, Paint::Sac, Paint::Shell])
            .tagged(&["egg", "pod", "wall", "hive", "insect", "resin"]),
    );
    for m in set(NAME, "husk", 2, husk) {
        all.push(
            m.first(&[DARK, Paint::Chitin, Paint::ChitinRim])
                .tagged(&["husk", "shell", "chitin", "remains", "hive", "insect"]),
        );
    }
    for (m, d) in set(NAME, "ichor pool", 2, |s, k| ichor_pool(s, POOLS[k - 1]))
        .into_iter()
        .zip(POOLS)
    {
        all.push(
            m.first(&[Paint::Ichor, Paint::Resin, Paint::Chitin])
                .with("light", glow(d * 2.5 + 10., 1.0, [0., 1., 0.]))
                .walk_through()
                .see_through()
                .tagged(&["ichor", "pool", "slime", "hive", "insect", "light"]),
        );
    }
    all.push(
        burrow_hole()
            .first(&[DARK, Paint::Soil, Paint::Resin])
            .low_blocking()
            .tagged(&["burrow", "hole", "hive", "insect", "built-in"]),
    );
    all.push(
        web_bridge()
            .first(&[Paint::Silk, Paint::Cloth])
            .repeating([BRIDGE_FT, 0., 0.])
            .see_through()
            .tagged(&["bridge", "web", "silk", "spider", "hive"]),
    );
    all.push(
        web_curtain()
            .first(&[Paint::Silk, Paint::Cloth])
            .see_through()
            .walk_through()
            .tagged(&["web", "curtain", "silk", "spider", "hive"]),
    );
    all.push(
        comb_wall()
            .first(&[Paint::Resin, Paint::Shell, Paint::Ichor])
            .with("light", glow(18., 0.8, [0., 4., 1.5]))
            .tagged(&[
                "comb", "wall", "resin", "grub", "hive", "insect", "built-in", "light",
            ]),
    );
    for m in set(NAME, "cocooned victim", 2, cocooned_victim) {
        all.push(
            m.first(&[Paint::Silk, Paint::Cloth, Paint::Leather])
                .tagged(&["cocoon", "body", "silk", "remains", "spider", "hive"]),
        );
    }
    all
}

/// A steady yellow-green glow of ichor.
fn glow(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": GLOW, "motion": "steady", "radius": radius.min(150.), "strength": strength, "at": at})
}

/// The top half of a sphere, its flat floor at the bottom of its box.
fn dome(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, at, paint)
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

fn norm([x, y, z]: [f64; 3]) -> [f64; 3] {
    let l = (x * x + y * y + z * z).sqrt().max(1e-9);
    [x / l, y / l, z / l]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A closed ring of tube, `r` round `middle`, square to `facing`, `thick` its radius.
fn ring(middle: [f64; 3], facing: [f64; 3], r: f64, thick: f64) -> Tube {
    let n = norm(facing);
    let side = if n[1].abs() > 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let t1 = norm(cross(n, side));
    let t2 = cross(n, t1);
    tube(
        (0..=10)
            .map(|i| {
                let a = i as f64 / 10. * TAU;
                let (c, s) = (a.cos() * r, a.sin() * r);
                [
                    middle[0] + t1[0] * c + t2[0] * s,
                    middle[1] + t1[1] * c + t2[1] * s,
                    middle[2] + t1[2] * c + t2[2] * s,
                    thick,
                ]
            })
            .collect(),
    )
}

/// Resin drips down a column `r` across at height `y`, angle `a`: a run hugging its side and a
/// drop at its foot.
fn drip(s: &mut Steady, [x, z]: [f64; 2], r: f64, y: f64, a: f64) -> (Tube, Piece) {
    let long = s.next(1.0, 2.2);
    let [dx, dz] = round(r + 0.08, a);
    let run = tube(vec![
        [x + dx, y, z + dz, 0.24],
        [x + dx * 1.04, y - long * 0.5, z + dz * 1.04, 0.18],
        [x + dx * 1.08, y - long, z + dz * 1.08, 0.14],
    ]);
    let drop = sphere(
        [0.36, 0.5, 0.36],
        [x + dx * 1.1, y - long - 0.15, z + dz * 1.1],
        Paint::Gold,
    );
    (run, drop)
}

/// A lumpy resin mound `h` tall, built up in rounded tiers, lumps at its foot and dark openings
/// in its flanks, each with a lighter rim.
fn hive_mound(s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = [6., 12.][k - 1];
    let w = h * 1.5;
    let (a, c, low) = (w / 2., w * 0.45, h * 0.6);
    let mut pieces = vec![
        dome([w, low, w * 0.9], [0., low / 2., 0.], Paint::Resin),
        dome(
            [w * 0.6, h * 0.5, w * 0.55],
            [h * 0.04, h * 0.45 + h * 0.25, -h * 0.03],
            Paint::Resin,
        ),
        dome(
            [w * 0.26, h * 0.2, w * 0.24],
            [h * 0.05, h * 0.82, 0.],
            Paint::Resin,
        ),
    ];
    for i in 0..(4 + k * 2) {
        let ang = i as f64 / (4 + k * 2) as f64 * 360. + s.next(-15., 15.);
        let [x, z] = round(a * s.next(0.75, 0.95), ang);
        let lw = w * s.next(0.22, 0.36);
        let lh = h * s.next(0.25, 0.42);
        pieces.push(dome(
            [lw, lh, lw * s.next(0.8, 1.0)],
            [x, lh / 2., z],
            Paint::Resin,
        ));
    }
    let mut rims = vec![];
    let openings = 1 + k * 2;
    for i in 0..openings {
        let th = (i as f64 / openings as f64 * 360. + s.next(-20., 20.) + 30.).to_radians();
        let ph = s.next(18., 38.).to_radians();
        let p = [a * ph.cos() * th.cos(), low * ph.sin(), c * ph.cos() * th.sin()];
        let n = norm([p[0] / (a * a), p[1] / (low * low), p[2] / (c * c)]);
        let d = h * s.next(0.18, 0.24);
        pieces.push(sphere(
            [d, d, d],
            [
                p[0] - n[0] * d * 0.3,
                p[1] - n[1] * d * 0.3,
                p[2] - n[2] * d * 0.3,
            ],
            DARK,
        ));
        rims.push(ring(
            [p[0] + n[0] * 0.05, p[1] + n[1] * 0.05, p[2] + n[2] * 0.05],
            n,
            d * 0.48,
            d * 0.1,
        ));
    }
    pieces.push(tubes(&rims, Paint::ChitinRim, Section::POLE));
    pieces
}

/// How tall a resin pillar stands, floor to ceiling.
const PILLAR_FT: f64 = 14.;

/// A column of resin from floor to ceiling, flared at both ends, drips down its sides: one thick,
/// one of strands twisted round each other, and one broken, its stump and its hanging top apart
/// and the fallen pieces between.
fn resin_pillar(s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = PILLAR_FT;
    let mut pieces = vec![dome([5.2, 1.2, 4.8], [0., 0.6, 0.], Paint::Resin)];
    let mut runs = vec![];
    let mut drops = vec![];
    let mut add_drip = |s: &mut Steady, r: f64, y: f64, a: f64| {
        let (run, drop) = drip(s, [0., 0.], r, y, a);
        runs.push(run);
        drops.push(drop);
    };
    match k {
        1 => {
            let profile = [1.7, 1.15, 0.95, 1.0, 1.25, 1.8];
            let points = profile
                .iter()
                .enumerate()
                .map(|(i, &r)| {
                    let f = i as f64 / 5.;
                    let off = if i == 0 || i == 5 { 0. } else { 0.25 };
                    [wob(i as f64) * off, f * h, wob(i as f64 + 9.) * off, r]
                })
                .collect();
            pieces.push(tubes(&[tube(points)], Paint::Resin, Section::POLE));
            pieces.push(dome([4.6, 1.2, 4.4], [0., h - 0.6, 0.], Paint::Resin).turned([0., 0., 180.]));
            for i in 0..6 {
                let y = s.next(3., 12.);
                let a = i as f64 * 60. + s.next(-20., 20.);
                add_drip(s, 1.0, y, a);
            }
        }
        2 => {
            let strands: Vec<Tube> = (0..3)
                .map(|j| {
                    let start = j as f64 / 3. * TAU;
                    tube(
                        (0..=12)
                            .map(|i| {
                                let f = i as f64 / 12.;
                                let a = start + f * 1.4 * TAU;
                                let out = 0.55 + 0.35 * (1. - (f * PI).sin());
                                [
                                    a.cos() * out,
                                    f * h,
                                    a.sin() * out,
                                    0.6 + 0.2 * (1. - (f * PI).sin()),
                                ]
                            })
                            .collect(),
                    )
                })
                .collect();
            pieces.push(tubes(&strands, Paint::Resin, Section::POLE));
            pieces.push(dome([4.0, 1.0, 3.8], [0., h - 0.5, 0.], Paint::Resin).turned([0., 0., 180.]));
            for i in 0..5 {
                let y = s.next(3., 12.);
                let a = i as f64 * 72. + s.next(-20., 20.);
                add_drip(s, 1.1, y, a);
            }
        }
        _ => {
            let stump = s.next(5., 6.5);
            pieces.push(tubes(
                &[tube(vec![
                    [0., 0., 0., 1.6],
                    [0.1, stump * 0.5, 0.05, 1.15],
                    [0.15, stump, 0.1, 1.05],
                ])],
                Paint::Resin,
                Section::POLE,
            ));
            let hang = s.next(3., 4.);
            pieces.push(tubes(
                &[tube(vec![
                    [0., h, 0., 1.8],
                    [-0.1, h - hang * 0.5, 0., 1.2],
                    [-0.15, h - hang, 0.05, 1.0],
                ])],
                Paint::Resin,
                Section::POLE,
            ));
            pieces.push(dome([4.6, 1.2, 4.4], [0., h - 0.6, 0.], Paint::Resin).turned([0., 0., 180.]));
            // Jagged breaks, up from the stump and down from the hanging top.
            for i in 0..4 {
                let a = i as f64 * 90. + s.next(-20., 20.);
                let [x, z] = round(0.55, a);
                let up = s.next(0.8, 1.6);
                pieces.push(
                    pyramid(
                        [0.8, up, 0.7],
                        [x + 0.15, stump + up * 0.35, z + 0.1],
                        Paint::Resin,
                    )
                    .turned([-a, 0., -12.]),
                );
                let down = s.next(0.7, 1.3);
                pieces.push(
                    pyramid(
                        [0.8, down, 0.7],
                        [x - 0.15, h - hang - down * 0.35, z],
                        Paint::Resin,
                    )
                    .turned([-a, 0., 168.]),
                );
            }
            // The fallen middle, broken in two on the floor.
            for (x, z, yaw, long) in [(3.4, 1.2, 20., 3.4), (-2.6, 2.6, -50., 2.4)] {
                pieces.push(rod(1.9, long, [x, 0.95, z], Paint::Resin, yaw, 0.));
            }
            for _ in 0..4 {
                let [x, z] = round(s.next(2., 4.5), s.next(0., 360.));
                let w = s.next(0.5, 1.0);
                pieces.push(
                    dodecahedron([w, w * 0.7, w], [x, w * 0.3, z], Paint::Resin).turned([
                        s.next(0., 360.),
                        0.,
                        0.,
                    ]),
                );
            }
            add_drip(s, 1.0, stump * 0.8, 40.);
            add_drip(s, 1.0, h - 0.8, 200.);
            add_drip(s, 1.1, h - 1.2, 320.);
        }
    }
    pieces.push(tubes(&runs, Paint::Gold, Section::POLE));
    pieces.extend(drops);
    pieces
}

/// A point along a tube's points `f` of the way, with its way on and its radius.
fn along(points: &[[f64; 4]], f: f64) -> ([f64; 3], [f64; 3], f64) {
    let seg = (points.len() - 1) as f64 * f;
    let i = (seg.floor() as usize).min(points.len() - 2);
    let t = seg - i as f64;
    let (p, q) = (points[i], points[i + 1]);
    let lerp = |a: usize| p[a] + (q[a] - p[a]) * t;
    (
        [lerp(0), lerp(1), lerp(2)],
        norm([q[0] - p[0], q[1] - p[1], q[2] - p[2]]),
        lerp(3),
    )
}

/// Two great chitin ribs curving up from resin sockets either side of a way through and crossing
/// over it about 14 ft up, banded in lighter ridges, bound where they cross with resin.
fn rib_arch() -> Made {
    let rib = |side: f64, z: f64| -> Vec<[f64; 4]> {
        [
            [5.0, 0., 1.0],
            [5.9, 3., 0.95],
            [6.0, 6., 0.85],
            [5.2, 9.5, 0.7],
            [3.4, 12.3, 0.56],
            [1.2, 13.8, 0.44],
            [-0.9, 14.2, 0.3],
        ]
        .iter()
        .map(|&[x, y, r]| [side * x, y, z, r])
        .collect()
    };
    let ribs = [rib(-1., 0.3), rib(1., -0.3)];
    let mut bands = vec![];
    for points in &ribs {
        for i in 1..8 {
            let (p, d, r) = along(points, i as f64 / 9.);
            let half = 0.2;
            bands.push(tube(vec![
                [
                    p[0] - d[0] * half,
                    p[1] - d[1] * half,
                    p[2] - d[2] * half,
                    r * 1.14,
                ],
                [
                    p[0] + d[0] * half,
                    p[1] + d[1] * half,
                    p[2] + d[2] * half,
                    r * 1.14,
                ],
            ]));
        }
    }
    let mut pieces = vec![
        tubes(
            &[tube(ribs[0].clone()), tube(ribs[1].clone())],
            Paint::Chitin,
            Section::POLE,
        ),
        tubes(&bands, Paint::ChitinRim, Section::POLE),
        dome([3.4, 1.6, 3.0], [-5.1, 0.8, 0.2], Paint::Resin),
        dome([3.4, 1.6, 3.0], [5.1, 0.8, -0.2], Paint::Resin),
        sphere([2.0, 1.3, 1.8], [0., 14.0, 0.], Paint::Resin),
    ];
    let mut s = Steady::named("hive/chitin rib arch");
    let mut runs = vec![];
    for x in [-0.6, 0.2, 0.7] {
        let long = s.next(0.8, 1.6);
        runs.push(tube(vec![[x, 13.6, 0.2, 0.2], [x, 13.6 - long, 0.25, 0.12]]));
        pieces.push(sphere([0.34, 0.46, 0.34], [x, 13.5 - long, 0.25], Paint::Gold));
    }
    pieces.push(tubes(&runs, Paint::Gold, Section::POLE));
    made("chitin rib arch", pieces)
}

/// A waxy upright egg pod at `[x, z]` standing on `y0`: its body and a pale nub at its tip.
fn pod(s: &mut Steady, [x, z]: [f64; 2], y0: f64, scale: f64) -> Vec<Piece> {
    let d = s.next(1.2, 1.6) * scale;
    let h = s.next(2.2, 3.0) * scale;
    let lean = [s.next(0., 360.), 0., s.next(-8., 8.)];
    vec![
        sphere([d, h, d], [x, y0 + h * 0.45, z], Paint::Sac).turned(lean),
        sphere([d * 0.4, h * 0.2, d * 0.4], [x, y0 + h * 0.92, z], Paint::Shell).turned(lean),
    ]
}

/// A pod that's hatched: the bottom of its shell left as a bowl, dark inside, the torn skin
/// curling out round its rim, a spill of ichor beside it.
fn hatched_pod([x, z]: [f64; 2], y0: f64) -> Vec<Piece> {
    let (d, bowl) = (1.5, 1.1);
    let mut pieces = vec![
        dome([d, bowl, d], [x, y0 + bowl / 2., z], Paint::Sac).turned([0., 0., 180.]),
        post(d * 0.78, 0.12, [x, y0 + bowl + 0.04, z], DARK),
    ];
    for i in 0..4 {
        let a = i as f64 * 90. + 25.;
        let [dx, dz] = round(d * 0.42, a);
        pieces.push(
            pyramid([0.6, 0.9, 0.14], [x + dx, y0 + bowl + 0.3, z + dz], Paint::Sac).turned([-a, 0., -28.]),
        );
    }
    pieces.push(
        Piece::new(
            "flowingSurface",
            [1.6, 0.1, 1.6],
            [x + 1.1, y0 + 0.06, z + 0.4],
            Paint::Ichor,
        )
        .with("surface", json!("slime"))
        .with("patch", json!({"radius": 0.8, "out": 0.03, "swirl": 0.02})),
    );
    pieces
}

/// A clutch of waxy egg pods standing close on a bed of resin, one hatched in the bigger clutches.
fn egg_pods(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 6, 10][k - 1];
    let spread = 1.05 * (n as f64).sqrt();
    let bed = 0.5;
    let mut pieces = vec![dome(
        [spread * 2. + 2.6, bed, spread * 1.8 + 2.4],
        [0., bed / 2., 0.],
        Paint::Resin,
    )];
    let y0 = bed * 0.7;
    for i in 0..n {
        let a = i as f64 * 137.5 + s.next(-10., 10.);
        let r = 1.05 * (i as f64 + 0.4).sqrt();
        let at = round(r, a);
        if k > 1 && i == n - 1 {
            pieces.extend(hatched_pod(at, y0));
        } else {
            pieces.extend(pod(s, at, y0, 1.));
        }
    }
    pieces
}

/// Egg pods stuck up a wall in a smear of resin: the wall is at x = 0, and they stand out along +x,
/// a puddle of resin at its foot.
fn wall_pods() -> Made {
    let mut s = Steady::named("hive/wall egg pods");
    let mut pieces = vec![
        sphere([0.6, 8.4, 6.4], [0.3, 4.4, 0.], Paint::Resin),
        sphere([0.6, 4.6, 3.6], [0.32, 7.0, 1.2], Paint::Resin),
        dome([2.4, 0.5, 5.0], [1.2, 0.25, 0.], Paint::Resin),
    ];
    let spots = [
        [1.4, -1.6],
        [1.6, 0.9],
        [3.1, -0.3],
        [3.6, 1.9],
        [4.7, -1.4],
        [5.4, 0.6],
        [6.6, -0.4],
        [7.4, 1.5],
    ];
    for [y, z] in spots {
        let d = s.next(1.4, 1.8);
        let h = s.next(2.2, 2.8);
        let tilt = s.next(-25., -10.);
        pieces.push(sphere([h, d, d], [0.4 + h * 0.4, y, z], Paint::Sac).turned([0., 0., tilt]));
        pieces.push(sphere(
            [0.4, d * 0.4, d * 0.4],
            [0.4 + h * 0.85, y + h * 0.1, z],
            Paint::Shell,
        ));
    }
    let mut runs = vec![];
    for z in [-2.4, 0.2, 2.2] {
        let y = s.next(2.5, 5.);
        let long = s.next(1.2, 2.2);
        runs.push(tube(vec![[0.55, y, z, 0.22], [0.62, y - long, z, 0.14]]));
        pieces.push(sphere(
            [0.34, 0.46, 0.34],
            [0.64, y - long - 0.15, z],
            Paint::Gold,
        ));
    }
    pieces.push(tubes(&runs, Paint::Gold, Section::POLE));
    made("wall egg pods", pieces)
}

/// An empty insect shell lying where it was shed, split open down its back: a great banded
/// abdomen, a thorax and a head with its mandibles, its legs splayed limp, the split dark inside.
fn husk(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [5., 12.][k - 1];
    let sc = long / 4.8;
    let v = |x: f64, y: f64, z: f64| [x * sc, y * sc, z * sc];
    let (ab_r, ab_at) = ([1.1, 0.9, 1.4], [0., 0.9, -0.9]);
    let mut pieces = vec![
        sphere(v(2.2, 1.8, 2.8), v(ab_at[0], ab_at[1], ab_at[2]), Paint::Chitin),
        sphere(v(1.6, 1.3, 1.5), v(0., 0.9, 0.9), Paint::Chitin),
        sphere(v(1.1, 1.0, 1.0), v(0., 0.95, 1.95), Paint::Chitin),
        // The split down its back.
        cuboid(v(0.5, 1.2, 3.4), v(0., 1.9, -0.3), DARK).hole(),
    ];
    for side in [-1., 1.] {
        pieces.push(
            cone(v(0.3, 0.9, 0.3), v(side * 0.25, 0.75, 2.6), Paint::ChitinRim).turned([0., 75., side * 20.]),
        );
        pieces.push(sphere(v(0.35, 0.35, 0.35), v(side * 0.42, 1.15, 2.2), DARK));
    }
    // Bands round the abdomen, broken where the split runs.
    let mut bands = vec![];
    for zf in [-0.55, -0.1, 0.35] {
        let z = ab_at[2] + zf * ab_r[2];
        let shrink = (1. - zf * zf).sqrt();
        let (rx, ry) = (ab_r[0] * shrink + 0.04, ab_r[1] * shrink + 0.04);
        bands.push(tube(
            (0..=12)
                .map(|i| {
                    let a = (115. + i as f64 / 12. * 130.).to_radians();
                    [
                        rx * a.cos() * sc,
                        (ab_at[1] + ry * a.sin()) * sc,
                        z * sc,
                        0.09 * sc,
                    ]
                })
                .collect(),
        ));
        bands.push(tube(
            (0..=12)
                .map(|i| {
                    let a = (-65. + i as f64 / 12. * 130.).to_radians();
                    [
                        rx * a.cos() * sc,
                        (ab_at[1] + ry * a.sin()) * sc,
                        z * sc,
                        0.09 * sc,
                    ]
                })
                .collect(),
        ));
    }
    // The split's torn lips, lighter, along each side.
    for side in [-1., 1.] {
        bands.push(tube(
            (0..=8)
                .map(|i| {
                    let z = -2.0 + i as f64 / 8. * 3.4;
                    let (cz, rz, cy, ry, rx) = if z < 0.2 {
                        (ab_at[2], ab_r[2], ab_at[1], ab_r[1], ab_r[0])
                    } else {
                        (0.9, 0.75, 0.9, 0.65, 0.8)
                    };
                    let x = 0.27;
                    let inside = (1. - (x / rx).powi(2) - ((z - cz) / rz).powi(2)).max(0.04);
                    [side * x * sc, (cy + ry * inside.sqrt()) * sc, z * sc, 0.08 * sc]
                })
                .collect(),
        ));
    }
    pieces.push(tubes(&bands, Paint::ChitinRim, Section::POLE));
    // Legs: three a side out of the thorax, bent at the knee and lying limp.
    let legs: Vec<Tube> = (0..6)
        .map(|i| {
            let side = if i % 2 == 0 { -1. } else { 1. };
            let z = 0.5 + (i / 2) as f64 * 0.4;
            let fan = ((i / 2) as f64 - 1.) * 0.9 + s.next(-0.2, 0.2);
            tube(vec![
                [side * 0.6 * sc, 0.7 * sc, z * sc, 0.16 * sc],
                [
                    side * 1.6 * sc,
                    (1.1 + s.next(-0.2, 0.2)) * sc,
                    (z + fan * 0.6) * sc,
                    0.13 * sc,
                ],
                [side * 2.6 * sc, 0.12 * sc, (z + fan * 1.3) * sc, 0.08 * sc],
            ])
        })
        .collect();
    pieces.push(tubes(&legs, Paint::Chitin, Section::POLE));
    pieces
}

/// The ichor pools' widths across their rims, in feet.
const POOLS: [f64; 2] = [4., 8.];

/// A pool of glowing yellow-green ichor `d` across, shading to amber at its edge, in a rim of
/// resin lumps, bubbles rising off it.
fn ichor_pool(s: &mut Steady, d: f64) -> Vec<Piece> {
    let r = d / 2.;
    let mut pieces = vec![
        post(d + 0.4, 0.3, [0., 0.15, 0.], Paint::Resin).tapered(0.92),
        Piece::new("flowingSurface", [d, 0.1, d], [0., 0.34, 0.], Paint::Ichor)
            .with("surface", json!("slime"))
            .with("ramp", json!(1))
            .with("patch", json!({"radius": r - 0.4, "out": 0.05, "swirl": 0.04})),
    ];
    let n = (d * 1.6).round() as usize + 4;
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-10., 10.);
        let [x, z] = round(r - 0.1 + s.next(-0.1, 0.2), a);
        let w = s.next(0.9, 1.5) * (0.7 + d / 16.);
        let h = s.next(0.5, 0.9);
        pieces.push(dome([w, h, w * s.next(0.7, 1.0)], [x, h / 2., z], Paint::Resin));
    }
    pieces.push(
        Piece::new("cloud", [d * 0.7, 2., d * 0.7], [0., 1.2, 0.], Paint::Ichor)
            .with("puff", json!("bubble"))
            .with("count", json!(4 + d as u32))
            .with("cycle", json!(3.0))
            .with("motion", json!("rise"))
            .with("sizes", json!([0.25, 0.4]))
            .with("opacity", json!(0.8))
            .with("glow", json!(0.6)),
    );
    pieces
}

/// A burrow: a ringed mound of dug earth with a dark hole going down into its middle, its lip
/// rimmed in resin, earth scraped out round it in fans and a few stones.
fn burrow_hole() -> Made {
    let mut s = Steady::named("hive/burrow hole");
    let mut pieces = vec![
        dome([11., 2.4, 10.4], [0., 1.2, 0.], Paint::Soil),
        post(4.0, 3., [0., 1.7, 0.], DARK).hole(),
        tubes(
            &[ring([0., 2.25, 0.], [0., 1., 0.], 2.15, 0.36)],
            Paint::Resin,
            Section::POLE,
        ),
    ];
    for i in 0..7 {
        let a = i as f64 / 7. * 360. + s.next(-18., 18.);
        let [x, z] = round(s.next(5.6, 7.), a);
        let long = s.next(2.4, 3.4);
        pieces.push(sphere([long, 0.45, long * 0.45], [x, 0.08, z], Paint::Soil).turned([-a, 0., 0.]));
    }
    for _ in 0..4 {
        let [x, z] = round(s.next(4.5, 7.5), s.next(0., 360.));
        let w = s.next(0.5, 0.9);
        pieces.push(
            dodecahedron([w, w * 0.7, w], [x, w * 0.3, z], Paint::Rock).turned([s.next(0., 360.), 0., 0.]),
        );
    }
    made("burrow hole", pieces)
}

/// How long each length of a web bridge is.
const BRIDGE_FT: f64 = 8.;

/// A length of web bridge running east: a woven silk walkway between two thick floor cables,
/// sagging hand cables either side, ties between them, cross strands woven over its deck.
fn web_bridge() -> Made {
    let l = BRIDGE_FT;
    let sag = |y: f64, z: f64, dip: f64, r: f64| -> Tube {
        tube(
            (0..=6)
                .map(|i| {
                    let f = i as f64 / 6.;
                    [f * l, y - dip * (f * PI).sin(), z + wob(z + i as f64) * 0.05, r]
                })
                .collect(),
        )
    };
    let floor = vec![sag(0.38, -1.7, 0.05, 0.24), sag(0.38, 1.7, 0.05, 0.24)];
    let hand = vec![sag(3.8, -2.0, 0.35, 0.18), sag(3.8, 2.0, 0.35, 0.18)];
    let mut ties = vec![];
    for z in [-1., 1.] {
        ties.push(tube(vec![[0.1, 0.4, z * 1.7, 0.09], [0.1, 3.8, z * 2.0, 0.09]]));
        ties.push(tube(vec![
            [0.2, 0.4, z * 1.7, 0.07],
            [l / 2., 3.5, z * 2.0, 0.07],
        ]));
        ties.push(tube(vec![
            [l / 2., 3.45, z * 2.0, 0.07],
            [l - 0.2, 0.4, z * 1.7, 0.07],
        ]));
    }
    let mut weave = vec![];
    for i in 0..8 {
        let x = 0.5 + i as f64;
        weave.push(tube(vec![
            [x, 0.44, -1.7, 0.09],
            [x + 0.15, 0.47, 0., 0.09],
            [x, 0.44, 1.7, 0.09],
        ]));
    }
    for z in [-0.6, 0.6] {
        weave.push(tube(vec![[0., 0.46, z, 0.08], [l, 0.46, z, 0.08]]));
    }
    made(
        "web bridge",
        vec![
            cuboid([l, 0.2, 3.2], [l / 2., 0.3, 0.], Paint::Silk).each(),
            tubes(&floor, Paint::Silk, Section::POLE).each(),
            tubes(&hand, Paint::Silk, Section::POLE).each(),
            tubes(&ties, Paint::Cloth, Section::POLE).each(),
            tubes(&weave, Paint::Cloth, Section::POLE).each(),
        ],
    )
}

/// A sheet of webbing strung across an opening about 10 ft wide and 10 tall: thick strands round
/// its edge and corners, a sagging mesh between them, torn open low in its middle.
fn web_curtain() -> Made {
    let (w, h) = (10., 10.);
    let x0 = -w / 2.;
    let mut frame = vec![
        tube(wavering([x0, h, 0.], [-x0, h, 0.], 6, 0.12, 0.14, 3.)),
        tube(wavering([x0, h, 0.], [x0 + 0.2, 0.1, 0.], 6, 0.15, 0.14, 7.)),
        tube(wavering([-x0, h, 0.], [-x0 - 0.2, 0.1, 0.], 6, 0.15, 0.14, 11.)),
    ];
    for (from, to) in [
        ([x0, h - 0.1, 0.], [-1.0, 4.4, 0.]),
        ([-x0, h - 0.1, 0.], [1.0, 4.4, 0.]),
    ] {
        frame.push(tube(wavering(from, to, 4, 0.1, 0.09, from[0])));
    }
    let mut mesh = vec![];
    // Hanging strands, down from the top, those in the middle torn short.
    for i in 1..10 {
        let x = x0 + i as f64;
        let torn = (3..=6).contains(&i);
        let foot = if torn { 4.6 + wob(i as f64) * 0.6 } else { 0.15 };
        mesh.push(tube(wavering(
            [x, h, 0.],
            [x + wob(i as f64 + 2.) * 0.3, foot, 0.],
            5,
            0.1,
            0.06,
            i as f64,
        )));
    }
    // Strands across, sagging between the sides, broken where it's torn.
    for j in 0..8 {
        let y = 1.0 + j as f64 * 1.15;
        let dip = 0.5;
        let row = |a: f64, b: f64| -> Tube {
            tube(
                (0..=6)
                    .map(|i| {
                        let f = i as f64 / 6.;
                        let x = a + (b - a) * f;
                        let whole = ((x - x0) / w * PI).sin();
                        [x, y - dip * whole, wob(j as f64 + i as f64) * 0.05, 0.06]
                    })
                    .collect(),
            )
        };
        if y < 5. {
            mesh.push(row(x0, -1.6 + wob(j as f64) * 0.3));
            mesh.push(row(1.6 + wob(j as f64 + 4.) * 0.3, -x0));
        } else {
            mesh.push(row(x0, -x0));
        }
    }
    let mut pieces = vec![
        tubes(&frame, Paint::Silk, Section::POLE),
        tubes(&mesh, Paint::Silk, Section::POLE),
    ];
    for [x, y] in [[x0, h], [-x0, h], [x0, 0.3], [-x0, 0.3]] {
        pieces.push(sphere([0.8, 0.7, 0.6], [x, y, 0.], Paint::Cloth));
    }
    made("web curtain", pieces)
}

/// A slab of resin comb built into a wall, facing +z: rows of six-sided cells standing out of it,
/// most of them open and dark, some capped in pale wax, a few with a glowing grub curled inside.
fn comb_wall() -> Made {
    let mut s = Steady::named("hive/resin comb wall");
    let (w, h) = (10., 8.);
    let mut pieces = vec![
        cuboid([w, h, 1.0], [0., h / 2., 0.], Paint::Resin),
        dome([w + 1.2, 0.8, 1.8], [0., 0.4, 0.2], Paint::Resin),
    ];
    for x in [-3.6, -0.8, 2.4] {
        let lw = s.next(2.2, 3.2);
        pieces.push(sphere([lw, 1.4, 1.2], [x, h + 0.1, 0.], Paint::Resin));
    }
    let hex = Section {
        sides: Some(6),
        aspect: None,
    };
    let (mut cells, mut open, mut caps) = (vec![], vec![], vec![]);
    let mut grubs = vec![];
    let r = 0.6;
    for row in 0..7 {
        let y = 0.95 + row as f64 * 1.02;
        let shift = if row % 2 == 0 { 0. } else { 0.55 };
        for col in 0..8 {
            let x = -4.1 + col as f64 * 1.12 + shift;
            if x > w / 2. - 0.6 || s.next(0., 1.) < 0.08 {
                continue;
            }
            cells.push(tube(vec![[x, y, 0.45, r], [x, y, 0.9, r]]));
            let roll = s.next(0., 1.);
            if roll < 0.3 {
                caps.push(tube(vec![[x, y, 0.88, r * 0.82], [x, y, 0.98, r * 0.82]]));
            } else {
                open.push(tube(vec![[x, y, 0.88, r * 0.74], [x, y, 0.94, r * 0.74]]));
                if roll > 0.9 && grubs.len() < 6 {
                    grubs.push(sphere([0.62, 0.5, 0.45], [x, y - 0.05, 0.98], Paint::Ichor));
                }
            }
        }
    }
    pieces.push(tubes(&cells, Paint::Resin, hex));
    pieces.push(tubes(&caps, Paint::Shell, hex));
    pieces.push(tubes(&open, DARK, hex));
    pieces.extend(grubs);
    made("resin comb wall", pieces)
}

/// A body's breadth along it, foot (0) to crown (1), for a bundle about a man's size.
const BODY: [(f64, f64); 8] = [
    (0., 0.32),
    (0.12, 0.42),
    (0.35, 0.5),
    (0.5, 0.7),
    (0.7, 0.78),
    (0.8, 0.5),
    (0.88, 0.56),
    (1., 0.2),
];

/// A body wound in silk: a bundle shaped like the one inside it, a strand wound round it, a boot
/// poking out at its foot. Hung by a thread with its top about 9 ft up, or stuck down on the floor.
fn cocooned_victim(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = 5.8;
    // Where a point `f` along the body sits, and which way the body runs.
    let hung = k == 1;
    let place = |f: f64, r: f64| -> [f64; 3] {
        if hung {
            [0., 2.0 + f * long, 0.]
        } else {
            [-long / 2. + f * long, r + 0.05, 0.]
        }
    };
    let body = tube(
        BODY.iter()
            .map(|&(f, r)| {
                let [x, y, z] = place(f, r);
                [x, y, z, r]
            })
            .collect(),
    );
    let breadth = |f: f64| {
        let i = BODY
            .iter()
            .position(|&(g, _)| g >= f)
            .unwrap_or(BODY.len() - 1)
            .max(1);
        let ((f0, r0), (f1, r1)) = (BODY[i - 1], BODY[i]);
        r0 + (r1 - r0) * ((f - f0) / (f1 - f0)).clamp(0., 1.)
    };
    let n = 40;
    let wrap = tube(
        (0..=n)
            .map(|i| {
                let f = 0.04 + i as f64 / n as f64 * 0.9;
                let a = f * 5.5 * TAU;
                let out = breadth(f) + 0.05;
                let c = place(f, breadth(f));
                if hung {
                    [c[0] + a.cos() * out, c[1], c[2] + a.sin() * out, 0.06]
                } else {
                    [c[0], c[1] + a.cos() * out, c[2] + a.sin() * out, 0.06]
                }
            })
            .collect(),
    );
    let foot = place(0., 0.32);
    let mut pieces = vec![
        tubes(&[body], Paint::Silk, Section::POLE),
        tubes(&[wrap], Paint::Cloth, Section::POLE),
    ];
    let mut strands = vec![];
    if hung {
        pieces.push(
            cuboid(
                [0.5, 0.6, 0.8],
                [foot[0] + 0.25, foot[1] - 0.15, 0.1],
                Paint::Leather,
            )
            .turned([0., 0., s.next(-10., 10.)]),
        );
        let top = place(1., 0.2);
        strands.push(tube(vec![[0., top[1] - 0.1, 0., 0.07], [0.1, 9.0, 0., 0.07]]));
        pieces.push(sphere([0.5, 0.4, 0.5], [0.1, 8.9, 0.], Paint::Silk));
    } else {
        pieces.push(cuboid(
            [0.8, 0.6, 0.5],
            [foot[0] - 0.1, 0.3, 0.12],
            Paint::Leather,
        ));
        pieces.push(dome([7.4, 0.25, 3.2], [0., 0.12, 0.], Paint::Silk));
        for i in 0..4 {
            let x = -2. + i as f64 * 1.3 + s.next(-0.3, 0.3);
            let r = breadth((x + long / 2.) / long);
            strands.push(tube(vec![
                [x, 0.05, -r - 0.9, 0.06],
                [x + 0.1, r * 2. + 0.1, 0., 0.06],
                [x, 0.05, r + 0.9, 0.06],
            ]));
        }
    }
    pieces.push(tubes(&strands, Paint::Silk, Section::POLE));
    pieces
}
