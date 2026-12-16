//! The cavern kit: the shapes a rough-out's caverns take, after the old editor's
//! `cavernShapes.js`. Each is laid out in its own feet, u across its width and v along its depth,
//! its floor's middle at (0, 0), then mirrored, turned and moved to where it's put. Every floor can
//! be walked out to its walls.
use crate::{
    cave_ops::Point,
    cave_shapes::{Piece, Place, Shape, ledge},
    cave_stamps::Kind,
    noise::value_noise,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

type Flat = [f64; 2];
type Size = [f64; 3];

const fn kind(name: &'static str, size: Size, title: &'static str) -> Kind {
    Kind { name, title, size }
}

/// The smallest and largest a cavern's width, height and depth may be, feet.
pub const SIZE_FT: [f64; 2] = [16., 400.];

/// Each shape, what it makes, and a size that suits it.
pub const KINDS: [Kind; 16] = [
    kind(
        "dome",
        [96., 40., 80.],
        "a round-roofed cavern, its outline lumped",
    ),
    kind(
        "hall",
        [72., 40., 200.],
        "a long hall, its roof rising and falling along it",
    ),
    kind(
        "shaft",
        [56., 96., 56.],
        "a pit or shaft, straight up from its floor, as tall as it's made",
    ),
    kind(
        "crescent",
        [180., 36., 80.],
        "a cavern curving round, mirrored to curve the other way",
    ),
    kind(
        "funnel",
        [144., 56., 144.],
        "a bowl stepping down in terraces to its floor, under a high roof",
    ),
    kind(
        "pillared",
        [160., 40., 140.],
        "a broad, low hall whose roof stands on pillars of rock",
    ),
    kind(
        "split",
        [144., 40., 96.],
        "a room on two levels, a ramp up from its lower floor to its upper, mirrored to put the upper on the other side",
    ),
    kind(
        "twin",
        [192., 36., 80.],
        "two chambers side by side, joined by a narrow neck",
    ),
    kind(
        "grotto",
        [108., 32., 80.],
        "a low, lumpy grotto round a basin stepping down where a pool would be",
    ),
    kind(
        "gallery",
        [96., 60., 200.],
        "a high, straight-walled hall with a balcony along one wall, a ledge climbing the wall to it",
    ),
    kind(
        "chasm",
        [64., 96., 200.],
        "a deep rift crossed by a bridge of rock, a ledge climbing from its floor to the bridge's near end",
    ),
    kind(
        "cathedral",
        [120., 120., 260.],
        "a vast, high-roofed hall with a window high in one wall, a ledge climbing the wall to it",
    ),
    kind(
        "square",
        [96., 28., 120.],
        "a square-cut room, flat-roofed, a mine's gallery",
    ),
    kind(
        "hewnShaft",
        [48., 64., 48.],
        "a square shaft, a stair cut round its walls from its floor to its top",
    ),
    kind(
        "timbered",
        [40., 20., 160.],
        "a hewn drift bending in an S-curve, 40 ft wide",
    ),
    kind(
        "track",
        [40., 20., 240.],
        "a long, level hewn drift bending in S-curves, 40 ft wide, as for a track",
    ),
];

/// A cavern to carve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cavern {
    /// Its name in the rough-out, which connections join by.
    pub id: String,
    /// One of `KINDS`, by name.
    #[serde(default = "dome")]
    pub shape: String,
    /// Its floor's middle.
    pub at: Point,
    /// Width, height and depth, feet.
    pub size: Size,
    /// Degrees, 0 facing +z and 90 facing +x.
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub mirror: bool,
    /// What its roughness goes by; the rough-out's and its name when it's left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,
}
fn dome() -> String {
    "dome".into()
}

/// A way into a cavern that isn't on its floor, such as a balcony. It's carved only when a passage
/// takes it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stub {
    pub id: &'static str,
    /// Its inner end, and its outer, where a passage joins it.
    pub at: Point,
    pub end: Point,
}

const STEPS: usize = 32; // the points round a footprint's curve
const LOBES: usize = 5; // how many lumps roughen a dome's outline
const HALL_STEP: f64 = 8.; // how far apart the pieces along a hall or crescent are
const TERRACE: f64 = 4.; // a funnel's step up from one terrace to the next
const PILLAR_GAP: f64 = 36.; // how far apart pillars stand
const SPLIT: f64 = 16.; // how much higher a split room's upper floor is
const SPLIT_GRADE: f64 = 0.4; // how steeply its ramp climbs
const RAMP: f64 = 24.; // and how wide it is
const BALCONY: f64 = 24.; // how high a gallery's balcony is
const WALL_GRADE: f64 = 0.45; // how steeply a ledge up a wall climbs
const SHELF: f64 = 24.; // how tall a balcony or window is
const BRIDGE: f64 = 6.; // how thick a chasm's bridge is
const LEDGE_GRADE: f64 = 0.5; // how steeply a chasm's ledge climbs
const WALL_SHARE: f64 = 0.75; // how much of a chasm's height its walls go straight up
const CLEAR: f64 = 24.; // how far a passage's middle keeps off what it mustn't cut
const DRIFT_WAVE: f64 = 36.; // how far a hewn drift's S-curves swing either side
const DRIFT_WAVE_LENGTH: f64 = 200.; // and over how long
const STAIR: f64 = 16.; // how wide a hewn shaft's stair is
const STAIR_GRADE: f64 = 0.45; // and how steeply it climbs
const ROOF: f64 = 4.; // how much rock has to be left over a cavern
const TOPS_EVERY: f64 = 8.; // how far apart its roof's looked at for that
const LUMPS: f64 = 0.15; // how far past its footprint a cavern can reach, as a share of its size

fn block(at: Point, half: Point, yaw: f64) -> Piece {
    Piece {
        shape: Shape::Box(half),
        at,
        yaw,
    }
}
fn arch(at: Point, radii: Point, yaw: f64) -> Piece {
    Piece {
        shape: Shape::Dome { radii, pitch: 0. },
        at,
        yaw,
    }
}

fn ellipse(rw: f64, rd: f64) -> Vec<Flat> {
    (0..STEPS)
        .map(|k| {
            let (s, c) = (k as f64 / STEPS as f64 * TAU).sin_cos();
            [c * rw, s * rd]
        })
        .collect()
}

/// A rectangle's outline, each side in four.
fn rect(w: f64, d: f64) -> Vec<Flat> {
    let (a, b) = (w / 2., d / 2.);
    let corners = [[a, -b], [a, b], [-a, b], [-a, -b]];
    (0..16)
        .map(|n| {
            let (c, to, t) = (corners[n / 4], corners[(n / 4 + 1) % 4], (n % 4) as f64 / 4.);
            [c[0] + (to[0] - c[0]) * t, c[1] + (to[1] - c[1]) * t]
        })
        .collect()
}

/// A spine's spots about 8 ft apart, `at` from 0 to 1 along its `length`.
fn along(length: f64, at: impl Fn(f64) -> Flat) -> Vec<Flat> {
    let n = ((length / HALL_STEP).ceil() as usize + 1).max(2);
    (0..n).map(|k| at(k as f64 / (n - 1) as f64)).collect()
}

/// Which way a spine runs at its `k`th spot, one long, or nowhere where it has no length.
fn way(spine: &[Flat], k: usize) -> Flat {
    let (a, b) = (spine[k.saturating_sub(1)], spine[(k + 1).min(spine.len() - 1)]);
    let (du, dv) = (b[0] - a[0], b[1] - a[1]);
    let d = du.hypot(dv);
    if d > 0. { [du / d, dv / d] } else { [0., 0.] }
}

/// The outline round a spine, `half` ft out either side, its ends rounded.
fn band(spine: &[Flat], half: f64) -> Vec<Flat> {
    let side = |k: usize, by: f64| {
        let [du, dv] = way(spine, k);
        [spine[k][0] - dv * half * by, spine[k][1] + du * half * by]
    };
    let cap = |a: Flat, b: Flat| {
        let heading = (b[1] - a[1]).atan2(b[0] - a[0]);
        (1..6).map(move |n| {
            let (s, c) = (heading - PI / 2. + f64::from(n) / 6. * PI).sin_cos();
            [b[0] + c * half, b[1] + s * half]
        })
    };
    let n = spine.len();
    (0..n)
        .map(|k| side(k, -1.))
        .chain(cap(spine[n - 2], spine[n - 1]))
        .chain((0..n).rev().map(|k| side(k, 1.)))
        .chain(cap(spine[1], spine[0]))
        .collect()
}

fn hall_spine([w, _, d]: Size) -> Vec<Flat> {
    let length = (d - w).max(0.);
    along(length, |t| [0., (t - 0.5) * length])
}
fn crescent_band([w, _, d]: Size) -> f64 {
    (w.min(d) * 0.45).max(16.)
}
fn crescent_spine(size: Size) -> Vec<Flat> {
    let [w, _, d] = size;
    let wide = crescent_band(size);
    let bulge = (d - wide).max(0.);
    along(w + bulge, |t| {
        [
            (t - 0.5) * (w - wide),
            bulge * (1. - (2. * t - 1.).powi(2)) - bulge / 2.,
        ]
    })
}

/// Domes along a spine, each varied a little by `seed`.
fn spine_domes(spine: &[Flat], width: f64, height: f64, seed: i32) -> Vec<Piece> {
    (0..spine.len())
        .map(|k| {
            let vary = |salt| 0.85 + 0.15 * value_noise(k as f64 / 3., salt, seed);
            let [du, dv] = way(spine, k);
            arch(
                [spine[k][0], 0., spine[k][1]],
                [
                    width / 2. * vary(1.5),
                    height * vary(3.5),
                    (HALL_STEP * 1.5).max(width / 3.),
                ],
                du.atan2(dv),
            )
        })
        .collect()
}

/// A straight-walled hall along a spine: walls up `share` of its height, a dome over each piece.
fn walled(spine: &[Flat], width: f64, height: f64, share: f64, seed: i32) -> Vec<Piece> {
    spine_domes(spine, width, height, seed)
        .into_iter()
        .enumerate()
        .flat_map(|(k, mut dome)| {
            let half = width / 2. * (0.9 + 0.1 * value_noise(k as f64 / 3., 8.5, seed));
            if let Shape::Dome { radii, .. } = &mut dome.shape {
                radii[0] = half;
            }
            let up = height * share / 2.;
            let wall = block(
                [dome.at[0], up, dome.at[2]],
                [half, up, HALL_STEP / 2. + 1.],
                dome.yaw,
            );
            [dome, wall]
        })
        .collect()
}

/// A gallery's balcony or a cathedral's window, in the hall's +u wall.
struct Raised {
    /// How far up it is, as high as the hall is long enough for the ledge to climb.
    high: f64,
    /// The ledge up to it, and the shelf itself, from and to along the wall.
    run: Flat,
    sill: Flat,
}
fn raised([w, h, d]: Size, gallery: bool) -> Raised {
    let half = (d - w).max(0.) / 2.;
    let most = ((2. * half - 16.) * WALL_GRADE).max(8.);
    let want = if gallery { BALCONY } else { h * 0.45 };
    let high = ((want.min(most) / 4.).floor() * 4.).max(8.);
    let run = [-half + 2., -half + 2. + high / WALL_GRADE];
    let sill = [run[1] - 4., if gallery { half + 4. } else { run[1] + 12. }];
    Raised { high, run, sill }
}
fn raised_hall(size: Size, seed: i32, gallery: bool) -> Vec<Piece> {
    let [w, h, _] = size;
    let Raised { high, run, sill } = raised(size, gallery);
    let mut out = walled(&hall_spine(size), w, h, if gallery { 0.8 } else { 0.55 }, seed);
    let u = w / 2. + 2.;
    out.extend(ledge(&[[u, run[0]], [u, run[1]]], 0., high, 9.));
    out.push(block(
        [w / 2. + 6., high + SHELF / 2., (sill[0] + sill[1]) / 2.],
        [8., SHELF / 2., (sill[1] - sill[0]) / 2.],
        0.,
    ));
    out
}

/// How high a chasm's bridge's top is: low enough to walk under its roof, and for its ledge to start
/// on the floor where the rift's walls run straight, short of where its end curves in.
fn bridge_top([w, h, d]: Size) -> f64 {
    let straight = (d - w).max(0.) / 2.;
    let most = (h * 0.6)
        .min(h * WALL_SHARE - 14.)
        .min((straight - 4.) * LEDGE_GRADE);
    ((most / 4.).floor() * 4.).max(12.)
}

/// How many terraces a funnel has.
fn rings([w, _, d]: Size) -> usize {
    ((w.min(d) / 2. / 8.).floor() as usize).clamp(2, 6)
}

/// A split room's lower floor: its middle and its half-width, from its wall to the ramp's foot.
fn split_lower(w: f64) -> Flat {
    let foot = -SPLIT / SPLIT_GRADE / 2. + 2.;
    [(-w / 2. + foot) / 2., (foot + w / 2.) / 2.]
}

/// The middle of a hewn drift every 4 ft: whole S-curves, its ends on the middle line.
fn drift_spine([_, _, d]: Size) -> Vec<Flat> {
    let waves = (d / DRIFT_WAVE_LENGTH + 0.5).floor().max(1.);
    let swing = DRIFT_WAVE * (d / waves / DRIFT_WAVE_LENGTH).min(1.);
    (0..)
        .map(|k| -d / 2. + f64::from(k) * 4.)
        .take_while(|v| *v <= d / 2. + 0.01)
        .map(|v| [swing * (TAU * waves * (v + d / 2.) / d).sin(), v])
        .collect()
}

/// A hewn shaft's stair, round its walls just outside them.
struct Stair {
    points: Vec<Flat>,
    /// How high it ends, and the way out of the wall it ends on.
    top: f64,
    out: Flat,
}
fn stair([w, h, d]: Size) -> Stair {
    let top = (((h - 16.) / 4.).floor() * 4.).max(8.);
    let (a, b) = (w / 2. + STAIR / 2., d / 2. + STAIR / 2.);
    let corners = [[a, -b], [a, b], [-a, b], [-a, -b]];
    let outs = [[0., -1.], [1., 0.], [0., 1.], [-1., 0.]];
    let mut points = vec![corners[3]];
    let mut left = top / STAIR_GRADE;
    for k in 0.. {
        let (from, to) = (points[points.len() - 1], corners[k % 4]);
        let (du, dv) = (to[0] - from[0], to[1] - from[1]);
        let run = du.hypot(dv);
        if run >= left {
            points.push([from[0] + du * left / run, from[1] + dv * left / run]);
            return Stair {
                points,
                top,
                out: outs[k % 4],
            };
        }
        points.push(to);
        left -= run;
    }
    unreachable!("a stair ends")
}
/// How high the stair's floor is nearest (u, v).
fn stair_floor(size: Size, [u, v]: Flat) -> f64 {
    let Stair { points, top, .. } = stair(size);
    let (mut best, mut at, mut along) = (f64::INFINITY, 0., 0.);
    for p in points.windows(2) {
        let (du, dv) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        let run = du.hypot(dv);
        let t = (((u - p[0][0]) * du + (v - p[0][1]) * dv) / (run * run).max(1e-9)).clamp(0., 1.);
        let d = (p[0][0] + du * t - u).hypot(p[0][1] + dv * t - v);
        if d < best {
            (best, at) = (d, along + run * t);
        }
        along += run;
    }
    top * at / along.max(1e-9)
}
/// A square-cut run along `points`, climbing evenly from 0 to `top`, in flat boxes every 4 ft.
fn square_run(points: &[Flat], top: f64, width: f64, height: f64) -> Vec<Piece> {
    let runs: Vec<f64> = points
        .windows(2)
        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
        .collect();
    let length: f64 = runs.iter().sum();
    let mut out = vec![];
    let mut before = 0.;
    for (p, run) in points.windows(2).zip(runs) {
        let (du, dv) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        for s in (0..).map(|k| f64::from(k) * 4.).take_while(|s| *s <= run) {
            let t = s / run.max(1e-9);
            let y = top * (before + s) / length;
            out.push(block(
                [p[0][0] + du * t, y + height / 2., p[0][1] + dv * t],
                [width / 2., height / 2., 3.],
                du.atan2(dv),
            ));
        }
        before += run;
    }
    out
}

/// What a shape carves, in its own feet: the air, and the rock left standing in it.
fn pieces(shape: &str, size: Size, seed: i32) -> (Vec<Piece>, Vec<Piece>) {
    let [w, h, d] = size;
    let mut rock = vec![];
    let air = match shape {
        "hall" => spine_domes(&hall_spine(size), w, h, seed),
        "shaft" => {
            let r = w.min(d) / 2.;
            let well = Shape::Cylinder {
                radius: r,
                half: h / 2.,
            };
            vec![
                Piece::new(well, [0., h / 2., 0.]),
                arch([0., h - 1., 0.], [r, (r / 2.).max(8.), r], 0.),
            ]
        }
        "crescent" => spine_domes(&crescent_spine(size), crescent_band(size), h, seed),
        "funnel" => {
            let n = rings(size);
            (0..n)
                .map(|k| {
                    let share = (n - k) as f64 / n as f64;
                    let floor = (n - 1 - k) as f64 * TERRACE;
                    arch(
                        [0., floor, 0.],
                        [w / 2. * share, (h - floor).max(12.), d / 2. * share],
                        0.,
                    )
                })
                .collect()
        }
        "pillared" => {
            // a grid of pillars, offset so none stands in its middle, jittered
            let half = |span: f64| (span / 2. / PILLAR_GAP + 0.5).floor() as i32;
            for i in -half(w)..half(w) {
                for j in -half(d)..half(d) {
                    let [u, v] = [i, j].map(|n| (f64::from(n) + 0.5) * PILLAR_GAP);
                    let u2 = u + value_noise(u / 9., v / 9., seed) * 3.;
                    let v2 = v + value_noise(v / 9., u / 9. + 7., seed) * 3.;
                    if (u2 / (w / 2.)).hypot(v2 / (d / 2.)) > 0.9 {
                        continue;
                    }
                    let radius = 4. + 1.5 * (value_noise(u2 / 7., v2 / 7. + 3., seed) + 1.);
                    let half = h / 2. + 4.;
                    rock.push(Piece::new(Shape::Cylinder { radius, half }, [u2, h / 2., v2]));
                }
            }
            vec![arch([0.; 3], [w / 2., h, d / 2.], 0.)]
        }
        "split" => {
            let run = SPLIT / SPLIT_GRADE;
            // the lower floor ends at the ramp's foot, so it doesn't swallow the ramp's lower half
            let [lu, lr] = split_lower(w);
            let tall = (h - 8.).max(14.);
            let ramp = Shape::Dome {
                radii: [RAMP / 2., tall, run / 2. + 2.],
                pitch: SPLIT_GRADE,
            };
            vec![
                arch([lu, 0., 0.], [lr, h, d / 2.], 0.),
                arch([w / 4., SPLIT, 0.], [w / 4. + 4., tall, d / 2.], 0.),
                Piece {
                    shape: ramp,
                    at: [0., SPLIT / 2., 0.],
                    yaw: PI / 2.,
                },
            ]
        }
        "twin" => {
            let vary = |salt| 0.9 + 0.1 * value_noise(salt, 1.5, seed);
            let room = |u, a, b, c| arch([u, 0., 0.], [w / 4. * vary(a), h * vary(b), d / 2. * vary(c)], 0.);
            vec![
                room(-w / 4., 1., 2., 3.),
                room(w / 4., 4., 5., 6.),
                arch([0.; 3], [(d / 6.).max(6.), (h * 0.6).max(12.), w / 4.], PI / 2.),
            ]
        }
        "grotto" => {
            let (mut out, _) = pieces("dome", size, seed);
            for lump in &mut out[1..] {
                if let Shape::Dome { radii, .. } = &mut lump.shape {
                    *radii = [radii[0] * 1.1, radii[1] * 0.8, radii[2] * 1.1];
                }
            }
            // the basin, in two 4 ft steps
            out.push(arch([w / 8., -TERRACE, 0.], [w / 4., h * 0.8, d / 4.], 0.));
            out.push(arch([w / 8., -2. * TERRACE, 0.], [w / 8., h * 0.7, d / 8.], 0.));
            out
        }
        "gallery" | "cathedral" => raised_hall(size, seed, shape == "gallery"),
        "chasm" => {
            let top = bridge_top(size);
            let u = -w / 2. - 2.;
            let mut out = walled(&hall_spine(size), w, h, WALL_SHARE, seed);
            out.extend(ledge(
                &[[u, -top / LEDGE_GRADE], [u, 4.]],
                0.,
                top + 4. * LEDGE_GRADE,
                8.,
            ));
            rock.push(block(
                [0., top - BRIDGE / 2., 0.],
                [w / 2. + 8., BRIDGE / 2., 6.],
                0.,
            ));
            out
        }
        "square" => vec![block([0., h / 2., 0.], [w / 2., h / 2., d / 2.], 0.)],
        "hewnShaft" => {
            let Stair { points, top, .. } = stair(size);
            let mut out = vec![block([0., h / 2., 0.], [w / 2., h / 2., d / 2.], 0.)];
            out.extend(square_run(&points, top, STAIR, 12.));
            out
        }
        "timbered" | "track" => {
            let spine = drift_spine(size);
            (0..spine.len())
                .map(|k| {
                    let [du, dv] = way(&spine, k);
                    // long enough to leave no gap on the outside of a bend
                    block(
                        [spine[k][0], h / 2., spine[k][1]],
                        [w / 2., h / 2., 3. + w / 8.],
                        du.atan2(dv),
                    )
                })
                .collect()
        }
        _ => {
            let lobe = |n: usize| {
                let n = n as f64;
                let turn = (n + value_noise(n * 1.7, 0.5, seed) * 0.4) / LOBES as f64 * TAU;
                let scale = 0.4 + 0.15 * (value_noise(n * 2.3, 4.5, seed) + 1.);
                arch(
                    [turn.cos() * w * 0.32, 0., turn.sin() * d * 0.32],
                    [w / 2. * scale, h * (0.5 + 0.3 * scale), d / 2. * scale],
                    turn,
                )
            };
            std::iter::once(arch([0.; 3], [w / 2., h, d / 2.], 0.))
                .chain((0..LOBES).map(lobe))
                .collect()
        }
    };
    (air, rock)
}

impl Cavern {
    fn place(&self) -> Place {
        Place {
            at: self.at,
            yaw: self.yaw,
            mirror: self.mirror,
        }
    }

    /// How far past its footprint its lumps can reach.
    pub(crate) fn lumps(&self) -> f64 {
        LUMPS * self.size[0].max(self.size[2])
    }

    fn outline(&self) -> Vec<Flat> {
        let size = self.size;
        let [w, _, d] = size;
        match self.shape.as_str() {
            "hall" | "gallery" | "chasm" | "cathedral" => band(&hall_spine(size), w / 2.),
            "shaft" => ellipse(w.min(d) / 2., w.min(d) / 2.),
            "crescent" => band(&crescent_spine(size), crescent_band(size) / 2.),
            "twin" => {
                let room = |u: f64| ellipse(w / 4., d / 2.).into_iter().map(move |p| [p[0] + u, p[1]]);
                let mut out: Vec<Flat> = room(-w / 4.)
                    .filter(|p| p[0] < -w / 4. + 1.)
                    .chain(room(w / 4.).filter(|p| p[0] > w / 4. - 1.))
                    .collect();
                out.sort_by(|a, b| a[1].atan2(a[0]).total_cmp(&b[1].atan2(b[0])));
                out
            }
            "square" => rect(w, d),
            // the stair's in it, so no passage is routed under the stair
            "hewnShaft" => rect(w + 2. * STAIR, d + 2. * STAIR),
            "timbered" | "track" => {
                let spine = drift_spine(size);
                let side = |k: usize, s: f64| {
                    let [du, dv] = way(&spine, k);
                    [spine[k][0] + s * dv * w / 2., spine[k][1] - s * du * w / 2.]
                };
                let n = spine.len();
                (0..n)
                    .map(|k| side(k, 1.))
                    .chain((0..n).rev().map(|k| side(k, -1.)))
                    .collect()
            }
            _ => ellipse(w / 2., d / 2.),
        }
    }

    /// Its floor's outline in the Land, [x, z] each.
    pub fn footprint(&self) -> Vec<Flat> {
        let place = self.place();
        self.outline().into_iter().map(|p| place.flat(p)).collect()
    }

    /// The lines it's drawn with before it's carved: its outline on its floor and at its height,
    /// joined at four sides, a line out its front, one toward the side it's mirrored to, and its
    /// ways in over its floor.
    pub fn lines(&self) -> Vec<Vec<Point>> {
        let outline = self.footprint();
        let at = |y: f64| move |p: &Flat| [p[0], y, p[1]];
        let top = self.at[1] + self.size[1];
        let closed = |y: f64| outline.iter().chain(&outline[..1]).map(at(y)).collect();
        let mut out: Vec<Vec<Point>> = vec![closed(self.at[1]), closed(top)];
        let sides = outline.iter().step_by((outline.len() / 4).max(1));
        out.extend(sides.map(|p| vec![at(self.at[1])(p), at(top)(p)]));
        let to = |flat: Flat| vec![self.at, at(self.at[1])(&self.place().flat(flat))];
        out.push(to([0., self.size[2] / 2. + 8.]));
        if self.mirror {
            // Laid out along its width, which mirroring flips.
            out.push(to([self.size[0] / 2., 0.]));
        }
        out.extend(self.stubs().into_iter().map(|s| vec![s.at, s.end]));
        out
    }

    /// Why it can't go where it is under ground whose height is `ground`, or None where it can: its
    /// roof has to stay under the ground everywhere over it.
    pub fn problem(&self, ground: impl Fn(f64, f64) -> Option<f64>) -> Option<String> {
        let (air, _) = self.carve(self.seed.unwrap_or_default(), &[]);
        let outline = self.footprint();
        let range = |k: usize| {
            let low = outline.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
            let high = outline.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
            (0..=((high - low) / TOPS_EVERY) as usize).map(move |n| low + n as f64 * TOPS_EVERY)
        };
        let mut short: f64 = 0.;
        for (x, z) in range(0).flat_map(|x| range(1).map(move |z| (x, z))) {
            let tops = air.iter().filter_map(|p| p.reach(x, z)).map(|(_, top)| top);
            let top = tops.fold(f64::NEG_INFINITY, f64::max);
            if top == f64::NEG_INFINITY {
                continue;
            }
            match ground(x, z) {
                None => return Some("there's no ground over part of it".into()),
                Some(over) => short = short.max(top + ROOF - over),
            }
        }
        (short > 0.).then(|| {
            format!(
                "its roof has to stay {ROOF} ft under the ground, {} ft lower than it is",
                short.ceil()
            )
        })
    }

    /// The spots on its floor passages head from: one leaves from the nearest to where it's going.
    pub(crate) fn anchors(&self) -> Vec<Flat> {
        let [w, _, _] = self.size;
        let own = match self.shape.as_str() {
            "hall" | "gallery" | "chasm" | "cathedral" | "square" => hall_spine(self.size),
            "crescent" => crescent_spine(self.size),
            "split" => vec![[split_lower(w)[0], 0.], [w / 4., 0.]],
            "twin" => vec![[-w / 4., 0.], [w / 4., 0.]],
            "grotto" => vec![[-w / 4., 0.]],
            "timbered" | "track" => {
                let spine = drift_spine(self.size);
                vec![spine[0], spine[spine.len() - 1]]
            }
            _ => vec![[0., 0.]],
        };
        let place = self.place();
        own.into_iter().map(|p| place.flat(p)).collect()
    }

    /// How high its floor is at [x, z]; past its walls, as high as at them.
    pub(crate) fn floor_at(&self, p: Flat) -> f64 {
        let [w, _, d] = self.size;
        let [u, v] = self.place().back(p);
        let over = match self.shape.as_str() {
            "funnel" => {
                let n = rings(self.size) as f64;
                let out = (u / (w / 2.)).hypot(v / (d / 2.));
                // the narrowest terrace reaching out this far
                (n - 1. - (n - out * n + 1e-9).floor().clamp(0., n - 1.)) * TERRACE
            }
            "split" => {
                let run = SPLIT / SPLIT_GRADE;
                if v.abs() <= RAMP / 2. && u.abs() <= run / 2. {
                    ((u + run / 2.) * SPLIT_GRADE).clamp(0., SPLIT)
                } else if u < -run / 2. {
                    0.
                } else {
                    SPLIT
                }
            }
            "grotto" => {
                let out = ((u - w / 8.) / (w / 4.)).hypot(v / (d / 4.));
                match out {
                    o if o < 0.5 => -2. * TERRACE,
                    o if o < 1. => -TERRACE,
                    _ => 0.,
                }
            }
            "hewnShaft" if u.abs() > w / 2. || v.abs() > d / 2. => stair_floor(self.size, [u, v]),
            _ => 0.,
        };
        self.at[1] + over
    }

    /// Whether a passage's floor must keep off [x, y, z]: under its ledges, which one would cut.
    pub(crate) fn keeps_clear(&self, [x, y, z]: Point) -> bool {
        let [w, _, _] = self.size;
        let [u0, v0, u1, v1, top] = match self.shape.as_str() {
            "gallery" | "cathedral" => {
                let Raised { high, run, sill } = raised(self.size, self.shape == "gallery");
                [
                    w / 2. - CLEAR - 12.,
                    run[0] - CLEAR,
                    w / 2. + 16. + CLEAR,
                    sill[1] + CLEAR,
                    high - 4.,
                ]
            }
            "chasm" => {
                let top = bridge_top(self.size);
                [
                    -w / 2. - 10. - CLEAR,
                    -top / LEDGE_GRADE - CLEAR,
                    (-w / 2. + 6. + CLEAR).min(-2.),
                    4. + CLEAR,
                    top - 4.,
                ]
            }
            _ => return false,
        };
        let [u, v] = self.place().back([x, z]);
        (u0..=u1).contains(&u) && (v0..=v1).contains(&v) && y < self.at[1] + top
    }

    /// Its stubs, in the Land's feet.
    pub(crate) fn stubs(&self) -> Vec<Stub> {
        const PAST: f64 = 8.; // how far past its footprint and lumps a stub's outer end is
        let [w, _, _] = self.size;
        // each one's inner end and the way it heads out
        let own: Vec<(&'static str, Point, Flat)> = match self.shape.as_str() {
            "gallery" | "cathedral" => {
                let gallery = self.shape == "gallery";
                let Raised { high, sill, .. } = raised(self.size, gallery);
                let at = [w / 2. + 12., high, (sill[0] + sill[1]) / 2.];
                vec![(if gallery { "balcony" } else { "window" }, at, [1., 0.])]
            }
            "chasm" => {
                let top = bridge_top(self.size);
                vec![
                    ("near", [-w / 2., top, 0.], [-1., 0.]),
                    ("far", [w / 2., top, 0.], [1., 0.]),
                ]
            }
            "hewnShaft" => {
                let Stair { points, top, out } = stair(self.size);
                let end = points[points.len() - 1];
                vec![("top", [end[0], top, end[1]], out)]
            }
            _ => return vec![],
        };
        let place = self.place();
        let outline = self.outline();
        own.into_iter()
            .map(|(id, [u, y, v], out)| {
                let inner = if inside(&outline, [u, v]) {
                    ray_to_edge(&outline, [u, v], out)
                } else {
                    0.
                };
                let length = inner + self.lumps() + PAST;
                let [ax, az] = place.flat([u, v]);
                let [ex, ez] = place.flat([u + out[0] * length, v + out[1] * length]);
                let y = self.at[1] + y;
                Stub {
                    id,
                    at: [ax, y, az],
                    end: [ex, y, ez],
                }
            })
            .collect()
    }

    /// The air it carves, with the stubs `used` names, and the rock left standing in it.
    pub(crate) fn carve(&self, seed: u32, used: &[&str]) -> (Vec<Piece>, Vec<Piece>) {
        const STEP: f64 = 6.; // how far apart a stub's domes are
        let place = self.place();
        let (air, rock) = pieces(&self.shape, self.size, seed as i32);
        let put = |p: Vec<Piece>| p.into_iter().map(|p| place.put(p)).collect::<Vec<_>>();
        let mut air = put(air);
        for stub in self.stubs().iter().filter(|s| used.contains(&s.id)) {
            let [dx, dz] = [stub.end[0] - stub.at[0], stub.end[2] - stub.at[2]];
            let n = ((dx.hypot(dz) / STEP).ceil() as usize + 1).max(2);
            // as wide and tall as a passage
            air.extend((0..n).map(|k| {
                let t = k as f64 / (n - 1) as f64;
                let at = [stub.at[0] + dx * t, stub.at[1], stub.at[2] + dz * t];
                arch(at, [20., 24., STEP], dx.atan2(dz))
            }));
        }
        (air, put(rock))
    }
}

fn edges(polygon: &[Flat]) -> impl Iterator<Item = (Flat, Flat)> + '_ {
    let last = polygon.len() - 1;
    (0..polygon.len()).map(move |i| (polygon[if i == 0 { last } else { i - 1 }], polygon[i]))
}

/// Whether a point is inside `polygon`.
pub(crate) fn inside(polygon: &[Flat], [x, z]: Flat) -> bool {
    edges(polygon)
        .filter(|&(j, i)| (i[1] > z) != (j[1] > z) && x < (j[0] - i[0]) * (z - i[1]) / (j[1] - i[1]) + i[0])
        .count()
        % 2
        == 1
}

/// How far a point is from `polygon`'s edge.
pub(crate) fn edge_distance(polygon: &[Flat], [x, z]: Flat) -> f64 {
    edges(polygon)
        .map(|(a, b)| {
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let t = ((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz).max(1e-9);
            let t = t.clamp(0., 1.);
            (x - a[0] - t * dx).hypot(z - a[1] - t * dz)
        })
        .fold(f64::INFINITY, f64::min)
}

/// How far from a point toward `[dx, dz]`, one long, `polygon`'s edge first is, or 0.
pub(crate) fn ray_to_edge(polygon: &[Flat], [x, z]: Flat, [dx, dz]: Flat) -> f64 {
    let best = edges(polygon)
        .filter_map(|(a, b)| {
            let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
            let den = dx * ez - dz * ex;
            if den.abs() < 1e-9 {
                return None;
            }
            let t = ((a[0] - x) * ez - (a[1] - z) * ex) / den;
            let u = ((a[0] - x) * dz - (a[1] - z) * dx) / den;
            (t > 1e-6 && (0. ..=1.).contains(&u)).then_some(t)
        })
        .fold(f64::INFINITY, f64::min);
    if best.is_finite() { best } else { 0. }
}
