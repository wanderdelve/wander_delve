//! Turns the way a cave passage goes into the air carved for it, after the old editor's
//! `passageShape.js` and `offshoots.js`: the grid's steps smoothed into a line, bending side to side
//! as its style has it, and side pockets and dead ends off it.
use crate::{
    cave_ops::Point,
    cave_route::Style,
    cave_shapes::{Piece, Shape},
    noise::{hash2, value_noise},
};
use std::f64::consts::{PI, TAU};

const STEP: f64 = 4.; // how far apart the line's spots are
const SMOOTH: usize = 3; // how many spots either way a spot's smoothed over
const EASE: f64 = 32.; // how far from each end its wander eases in
const WAVE_VARY: f64 = 0.35; // how much its swings vary, as a share
const REACH: f64 = 8.; // how far along a passage each of its domes reaches, either way
const BEND: usize = 6; // how many spots either way a wave looks to see how tightly its way bends

// The least a passage, pocket or dead end is: any less leaves a column with no room to walk, as the
// voxels take up to 4 ft off it.
const LEAST_WIDTH: f64 = 8.;
const LEAST_HEIGHT: f64 = 12.;

/// A style's size, feet.
pub(crate) struct Size {
    pub width: [f64; 2],
    pub height: [f64; 2],
    /// How far its S-curves swing either side, and how long one side to side and back is, so you
    /// see little more than 120-170 ft down it.
    wave: [f64; 2],
    /// How far it wanders besides, and over how long a swing.
    wander: f64,
    swing: f64,
}
pub(crate) fn size(style: Style) -> Size {
    let (width, height, wave, wander, swing) = match style {
        Style::Winding => ([40., 48.], [28., 32.], [40., 200.], 10., 80.),
        Style::Wide => ([56., 72.], [32., 40.], [80., 220.], 8., 120.),
        Style::Squeeze => ([8., 10.], [12., 14.], [0., 200.], 4., 40.),
        Style::Ramped => ([40., 44.], [28., 30.], [38., 200.], 3., 100.),
        Style::Hewn => ([40., 40.], [20., 20.], [36., 200.], 0., 100.),
    };
    Size {
        width,
        height,
        wave,
        wander,
        swing,
    }
}

/// A spot along a passage: the middle of its floor and its size there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    pub at: Point,
    pub width: f64,
    pub height: f64,
    /// Radians, 0 toward +z.
    pub yaw: f64,
    pub pitch: f64,
    pub square: bool,
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// `points` again every `STEP` ft along them, the ends kept.
fn resample(points: &[Point]) -> Vec<Point> {
    let mut out = vec![points[0]];
    let mut left = STEP;
    for p in points.windows(2) {
        let d = [0, 1, 2].map(|k| p[1][k] - p[0][k]);
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let mut at = 0.;
        while length - at >= left {
            at += left;
            out.push([0, 1, 2].map(|k| lerp(p[0][k], p[1][k], at / length)));
            left = STEP;
        }
        left -= length - at;
    }
    let end = points[points.len() - 1];
    if left >= STEP {
        out.pop();
    }
    out.push(end);
    out
}

/// `points` with each but the ends averaged with those near it.
fn smooth(points: &[Point]) -> Vec<Point> {
    (0..points.len())
        .map(|n| {
            let r = SMOOTH.min(n).min(points.len() - 1 - n);
            let near = &points[n - r..=n + r];
            [0, 1, 2].map(|k| near.iter().map(|p| p[k]).sum::<f64>() / near.len() as f64)
        })
        .collect()
}

/// How far along a line each of its spots is, across the ground.
fn along(points: &[Point]) -> Vec<f64> {
    let mut out = vec![0.];
    for p in points.windows(2) {
        out.push(out[out.len() - 1] + (p[1][0] - p[0][0]).hypot(p[1][2] - p[0][2]));
    }
    out
}

/// The spots either side of the `n`th.
fn beside<T: Copy>(of: &[T], n: usize, by: usize) -> (T, T) {
    (of[n.saturating_sub(by)], of[(n + by).min(of.len() - 1)])
}

/// The line of a passage of `style` along the way it was routed, a spot every 4 ft.
pub(crate) fn line(points: &[Point], style: Style, seed: u32) -> Vec<Spot> {
    let sizes = size(style);
    let noise = |x: f64, salt: f64| value_noise(x, salt, seed as i32);
    let spots = smooth(&smooth(&resample(points)));
    let along = along(&spots);
    let total = along[along.len() - 1];
    // a wave's phase at each spot: its swings vary in length, so its curves don't repeat evenly
    let mut phase = vec![f64::from(seed) * 2.39996];
    for n in 1..spots.len() {
        let swing = sizes.wave[1] * (1. + WAVE_VARY * noise(along[n] / 300., 11.5));
        phase.push(phase[n - 1] + TAU * (along[n] - along[n - 1]) / swing);
    }
    let way = |n: usize| {
        let (a, b) = beside(&spots, n, 1);
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let d = dx.hypot(dz);
        if d > 0. { [dx / d, dz / d] } else { [0., 0.] }
    };
    let moved: Vec<Point> = (0..spots.len())
        .map(|n| {
            let ease = |over: f64| {
                let t = (along[n] / over).min((total - along[n]) / over).min(1.);
                t * t * (3. - 2. * t)
            };
            // its S-curves ease in further from the ends, so one doesn't swing back into the wall
            // of the cavern it's come from
            let wave = phase[n].sin()
                * (1. - WAVE_VARY / 2. + WAVE_VARY / 2. * noise(along[n] / 260., 13.5))
                * sizes.wave[0];
            let mut aside = wave * ease(EASE + sizes.wave[0])
                + noise(along[n] / sizes.swing, 0.5) * sizes.wander * ease(EASE);
            // no more than 0.15 of the radius the way bends at, so it never folds back on itself
            let last = spots.len() - 1;
            let (from, to) = (n.saturating_sub(BEND), (n + BEND).min(last));
            let (a, b) = (way(from), way(to));
            let turn = (a[0] * b[0] + a[1] * b[1]).clamp(-1., 1.).acos();
            if turn > 1e-3 {
                let most = 0.15 * (along[to] - along[from]) / turn;
                aside = aside.clamp(-most, most);
            }
            let ([x, y, z], [dx, dz]) = (spots[n], way(n));
            [x + dz * aside, y, z - dx * aside]
        })
        .collect();
    (0..moved.len())
        .map(|n| {
            let (a, b) = beside(&moved, n, 1);
            let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
            let run = dx.hypot(dz);
            let vary = |salt: f64| (noise(along[n] / 40., salt) + 1.) / 2.;
            Spot {
                at: moved[n],
                width: lerp(sizes.width[0], sizes.width[1], vary(3.5)),
                height: lerp(sizes.height[0], sizes.height[1], vary(7.5)),
                yaw: dx.atan2(dz),
                pitch: if run > 0. { (b[1] - a[1]) / run } else { 0. },
                square: style == Style::Hewn,
            }
        })
        .collect()
}

/// What a line carves: a dome a spot, its size varied by `seed` to roughen the walls, or a box where
/// it's hewn, so that climbs in steps.
pub(crate) fn pieces(line: &[Spot], seed: u32) -> Vec<Piece> {
    const ROUGH: f64 = 0.15;
    line.iter()
        .enumerate()
        .map(|(n, s)| {
            let [x, y, z] = s.at;
            if s.square {
                return Piece {
                    shape: Shape::Box([s.width / 2., s.height / 2., STEP / 2. + 1. + s.width / 8.]),
                    at: [x, y + s.height / 2., z],
                    yaw: s.yaw,
                };
            }
            let by = |salt| 1. + ROUGH * value_noise(n as f64 * 4. / 10., salt, seed as i32);
            // each reaches only a little way along it, as a sloping dome's floor dips past its middle
            let radii = [
                (s.width / 2. * by(1.5)).max(LEAST_WIDTH / 2.),
                (s.height * by(5.5)).max(LEAST_HEIGHT),
                REACH,
            ];
            Piece {
                shape: Shape::Dome {
                    radii,
                    pitch: s.pitch,
                },
                at: s.at,
                yaw: s.yaw,
            }
        })
        .collect()
}

const SPACING: f64 = 80.; // the least run between two offshoots, and what density 1 gives
const END: f64 = 48.; // how far from either end of the passage none starts

/// The side pockets and dead ends off passage `from`, a line each, as many as `density` asks for: 0
/// for none, 1 for one every 80 ft.
pub(crate) fn offshoots(from: &[Spot], density: f64, seed: u32, style: Style) -> Vec<Vec<Spot>> {
    if density <= 0. || from.len() < 3 {
        return vec![];
    }
    let along = along(&from.iter().map(|s| s.at).collect::<Vec<_>>());
    let room = along[along.len() - 1] - 2. * END;
    let count = (room / SPACING * density.min(1.)).floor().max(0.) as usize;
    let mut out = vec![];
    let mut taken: Vec<f64> = vec![];
    for tries in 0..count * 8 {
        if out.len() == count {
            break;
        }
        let chance = |salt: i32| hash2(tries as i32, salt, seed as i32);
        let t = END + chance(1) * room;
        if taken.iter().any(|u| (u - t).abs() < SPACING) {
            continue;
        }
        let n = along.partition_point(|a| *a < t);
        let side = if chance(2) < 0.5 { 1. } else { -1. };
        let made = if chance(3) < 0.5 {
            pocket(&from[n], side, chance(4))
        } else {
            dead_end(from, n, &along, side, style, |salt| chance(10 + salt))
        };
        if let Some(made) = made {
            taken.push(t);
            out.push(made);
        }
    }
    out
}

/// A pocket into the wall on `side`, 6 to 14 ft past it by `share`.
fn pocket(from: &Spot, side: f64, share: f64) -> Option<Vec<Spot>> {
    let (s, c) = from.yaw.sin_cos();
    let out = [side * c, -side * s];
    let depth = from.width / 2. + 6. + 8. * share;
    let width = (from.width * 0.6).max(LEAST_WIDTH);
    let spots: Vec<Spot> = (0..)
        .map(|k| f64::from(k) * STEP)
        .take_while(|d| *d <= depth - width / 2.)
        .map(|d| Spot {
            at: [from.at[0] + out[0] * d, from.at[1], from.at[2] + out[1] * d],
            width,
            height: (from.height * 0.7).max(LEAST_HEIGHT),
            yaw: out[0].atan2(out[1]),
            pitch: 0.,
            square: from.square,
        })
        .collect();
    (spots.len() > 1).then_some(spots)
}

/// A dead end off `line` at its `n`th spot, 64 to 144 ft long, wandering by the chances `roll`
/// gives, and stopped short where it'd come near the passage again.
fn dead_end(
    line: &[Spot],
    n: usize,
    along: &[f64],
    side: f64,
    style: Style,
    roll: impl Fn(i32) -> f64,
) -> Option<Vec<Spot>> {
    const ROCK: f64 = 6.; // the least rock it keeps from its passage
    const TURN: f64 = 0.35; // the most one 20 ft wide turns in a step, a wider one less
    let from = line[n];
    let Spot {
        width,
        height,
        square,
        ..
    } = from;
    let length = 64. + 80. * roll(2);
    // a hewn one runs level
    let pitch = if square {
        0.
    } else {
        (roll(3) * 2. - 1.) * style.grade() * 0.5
    };
    let mut heading = from.yaw + side * PI / 2. + (roll(4) - 0.5) * PI / 3.;
    let mut at = from.at;
    let crowds = |p: Point, w: f64| {
        line.iter().zip(along).any(|(s, a)| {
            (a - along[n]).abs() > width + from.width
                && (s.at[0] - p[0]).hypot(s.at[2] - p[2]) < s.width / 2. + w / 2. + ROCK
                && (s.at[1] - p[1]).abs() < s.height + height
        })
    };
    let mut spots = vec![];
    for (step, d) in (0..)
        .map(|k| (k, f64::from(k) * STEP))
        .take_while(|s| s.1 <= length)
    {
        let taper = if d > length - 12. {
            0.6 + 0.4 * (length - d) / 12.
        } else {
            1.
        };
        let w = (width * taper).max(LEAST_WIDTH);
        let out = d > width / 2.;
        if out && crowds(at, w) {
            break;
        }
        spots.push(Spot {
            at,
            width: if square { width } else { w },
            height: if square {
                height
            } else {
                (height * taper).max(LEAST_HEIGHT)
            },
            yaw: heading,
            pitch: if out { pitch } else { 0. },
            square,
        });
        let turn = TURN * (20. / width).min(1.) * if square { 0.5 } else { 1. };
        heading += (roll(20 + step) - 0.5) * 2. * turn;
        at[0] += heading.sin() * STEP;
        at[2] += heading.cos() * STEP;
        if out {
            at[1] += pitch * STEP;
        }
    }
    // one that can't get past the passage's own wall is no dead end
    (spots.len() as f64 * STEP > width / 2. + 12.).then_some(spots)
}
