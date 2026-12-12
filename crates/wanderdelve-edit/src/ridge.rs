//! A ridge: a mountain crest along a line of points, each with its height above sea level and the
//! angle each side falls at. Its two ends sit on the ground, and every point between is above it.
//! The sides run down until they meet the ground, so on a hillside the uphill foot comes in closer
//! than the downhill one. Where the
//! ridge meets higher ground, such as another ridge, the higher wins, so crossing ridges merge
//! into one knot, and the foot is rounded into the ground over a few feet.
//!
//! Roughness notches the crest between points, every 25 to 100 ft, pulling it down, and so its
//! feet in, by up to that share of its height above the ground under it: never at a point, most
//! toward a segment's middle, the notches' pattern fixed by a seed. A spur is a ridge of its own that starts at a point of another.

use serde::{Deserialize, Serialize};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::Corner;
use wanderdelve_source::land::{Cells, Ground};
use wanderdelve_source::placements::CHUNK_FT;

use crate::ops::MOST_FT;

/// The angle a ridge's sides fall at unless given, degrees.
pub const SIDE_DEG: f64 = 60.0;

/// The most roughness, a percent.
pub const MOST_ROUGH: f64 = 10.0;

/// How far over the foot is rounded into the ground, feet.
const FOOT_FT: f64 = 4.0;

/// One point of a ridge's crest.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peak {
    /// Where, X,Z in feet.
    pub at: [f64; 2],
    /// The crest's height, feet above sea level; none at the ends, which sit on the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// The angle its left side falls at, looking along the ridge, degrees.
    #[serde(default = "side")]
    pub left: f64,
    /// The angle its right side falls at, degrees.
    #[serde(default = "side")]
    pub right: f64,
}

fn side() -> f64 {
    SIDE_DEG
}

impl Peak {
    /// A point at `height` with sides at the usual angle.
    pub fn new(at: [f64; 2], height: f64) -> Peak {
        Peak {
            at,
            height: Some(height),
            left: SIDE_DEG,
            right: SIDE_DEG,
        }
    }

    /// An end, on the ground, with sides at the usual angle.
    pub fn end(at: [f64; 2]) -> Peak {
        Peak {
            height: None,
            ..Peak::new(at, 0.0)
        }
    }
}

/// A point of the crest with its height worked out.
#[derive(Clone, Copy, Debug)]
struct Point {
    at: [f64; 2],
    height: f64,
    left: f64,
    right: f64,
}

/// Why a ridge along `points` can't be raised, if it can't.
pub fn check(points: &[Peak], roughness: f64) -> Result<(), String> {
    if points.len() < 3 {
        return Err("give a ridge three points or more: an end on the ground, a peak, an end".into());
    }
    let last = points.len() - 1;
    for (i, p) in points.iter().enumerate() {
        let end = i == 0 || i == last;
        match p.height {
            Some(_) if end => return Err("the ends sit on the ground: leave out their heights".into()),
            None if !end => return Err("give each point but the ends a height".into()),
            _ => {}
        }
        if !p.at.iter().chain(p.height.as_ref()).all(|v| v.is_finite()) {
            return Err("give each point a place and its height in feet".into());
        }
        for angle in [p.left, p.right] {
            if !(5.0..=85.0).contains(&angle) {
                return Err("give each side an angle from 5° to 85°".into());
            }
        }
    }
    for pair in points.windows(2) {
        let length = distance(pair[0].at, pair[1].at);
        if !(CELL_FT..=MOST_FT).contains(&length) {
            return Err(format!("points are {CELL_FT} ft to a mile apart"));
        }
    }
    if !(0.0..=MOST_ROUGH).contains(&roughness) {
        return Err(format!("give a roughness from 0 to {MOST_ROUGH}%"));
    }
    Ok(())
}

/// The heights the ridge gives the corners it raises, quarter feet, on `ground` as it is.
pub fn heights(
    ground: &Ground,
    points: &[Peak],
    roughness: f64,
    seed: u64,
) -> Result<Vec<(Corner, i32)>, String> {
    check(points, roughness)?;
    let feet = |gx: i64, gz: i64| ground.height(gx, gz).map(|h| f64::from(h) / 4.0);
    let under = |at: [f64; 2]| feet((at[0] / CELL_FT).round() as i64, (at[1] / CELL_FT).round() as i64);
    let mut resolved = Vec::with_capacity(points.len());
    for (i, p) in points.iter().enumerate() {
        let Some(ground) = under(p.at) else {
            return Err(format!("point {} is off the ground", i + 1));
        };
        let height = match p.height {
            None => ground,
            Some(h) if h > ground => h,
            Some(_) => {
                return Err(format!(
                    "point {} is below the ground there, {ground} ft: raise it",
                    i + 1
                ));
            }
        };
        resolved.push(Point {
            at: p.at,
            height,
            left: p.left,
            right: p.right,
        });
    }
    let points = &resolved[..];
    let crest = Crest::new(points, roughness / 100.0, seed, under);

    // How far out the sides can reach: from the highest point down to the lowest ground near it,
    // at the gentlest side.
    let (lo, hi) = bounds(points);
    let lowest = lowest_near(ground, lo, hi);
    let top = points.iter().map(|p| p.height).fold(f64::NEG_INFINITY, f64::max);
    let gentlest = points
        .iter()
        .flat_map(|p| [p.left, p.right])
        .fold(90.0, f64::min)
        .to_radians()
        .tan();
    let reach = if lowest.is_finite() {
        ((top - lowest).max(0.0) / gentlest + FOOT_FT).min(MOST_FT)
    } else {
        0.0
    };

    let mut out = Vec::new();
    for (gx, gz) in span(lo, hi, reach) {
        let Some(h) = feet(gx, gz) else { continue };
        let Some(surface) = crest.surface([gx as f64 * CELL_FT, gz as f64 * CELL_FT]) else {
            continue;
        };
        let after = (smooth_max(h, surface) * 4.0).round() as i32;
        if after != (h * 4.0).round() as i32 {
            out.push(((gx, gz), after));
        }
    }
    Ok(out)
}

/// The ridge's crest, ready to give its surface's height anywhere.
struct Crest<'a> {
    points: &'a [Point],
    /// Where along the crest each point is, feet.
    along: Vec<f64>,
    roughness: f64,
    seed: u64,
    /// The ground's height at the crest, by where along it, for roughness.
    ground_at: Box<dyn Fn([f64; 2]) -> Option<f64> + 'a>,
}

impl<'a> Crest<'a> {
    fn new(
        points: &'a [Point],
        roughness: f64,
        seed: u64,
        ground_at: impl Fn([f64; 2]) -> Option<f64> + 'a,
    ) -> Self {
        let mut along = vec![0.0];
        for pair in points.windows(2) {
            along.push(along.last().unwrap() + distance(pair[0].at, pair[1].at));
        }
        Crest {
            points,
            along,
            roughness,
            seed,
            ground_at: Box::new(ground_at),
        }
    }

    /// The ridge's height over `at`, the highest of its segments' there, or none when it's too
    /// low to matter anywhere near.
    fn surface(&self, at: [f64; 2]) -> Option<f64> {
        let mut best: Option<f64> = None;
        for (i, pair) in self.points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dz) = (b.at[0] - a.at[0], b.at[1] - a.at[1]);
            let length2 = dx * dx + dz * dz;
            let t = (((at[0] - a.at[0]) * dx + (at[1] - a.at[1]) * dz) / length2).clamp(0.0, 1.0);
            let on = [a.at[0] + t * dx, a.at[1] + t * dz];
            let off = distance(on, at);
            // How far to the left of the line it is, looking from a to b with x east and z south,
            // from 1 straight out left to -1 straight out right, so the angle turns smoothly round
            // the ends.
            let leftness = if off > 0.0 {
                (dz * (at[0] - on[0]) - dx * (at[1] - on[1])) / (length2.sqrt() * off)
            } else {
                0.0
            };
            let (left, right) = (a.left + (b.left - a.left) * t, a.right + (b.right - a.right) * t);
            let angle = right + (left - right) * (leftness + 1.0) / 2.0;
            let mut top = a.height + (b.height - a.height) * t;
            if self.roughness > 0.0 {
                let s = self.along[i] + t * (self.along[i + 1] - self.along[i]);
                let rise = (self.ground_at)(on).map_or(0.0, |g| (top - g).max(0.0));
                top -= rise * self.roughness * (std::f64::consts::PI * t).sin() * noise(self.seed, s);
            }
            let h = top - off * angle.to_radians().tan();
            best = Some(best.map_or(h, |b: f64| b.max(h)));
        }
        best
    }
}

/// The lowest ground within a mile of the box from `lo` to `hi`, feet, by whole chunks.
fn lowest_near(ground: &Ground, lo: [f64; 2], hi: [f64; 2]) -> f64 {
    let chunk = |v: f64| (v / CHUNK_FT).floor() as i32;
    let (xs, zs) = (
        chunk(lo[0] - MOST_FT)..=chunk(hi[0] + MOST_FT),
        chunk(lo[1] - MOST_FT)..=chunk(hi[1] + MOST_FT),
    );
    ground
        .chunks()
        .filter(|(cx, cz)| xs.contains(cx) && zs.contains(cz))
        .filter_map(|(cx, cz)| ground.chunk(cx, cz))
        .filter_map(|c| match &c.heights {
            Cells::One(h, _) => Some(*h),
            Cells::Many(hs) => hs.iter().min().copied(),
        })
        .map(|h| f64::from(h) / 4.0)
        .fold(f64::INFINITY, f64::min)
}

/// The higher of the ground and the ridge, rounded where they meet: by up to a foot more, where
/// they're level.
fn smooth_max(ground: f64, ridge: f64) -> f64 {
    let k = FOOT_FT;
    let h = (0.5 + 0.5 * (ridge - ground) / k).clamp(0.0, 1.0);
    ground * (1.0 - h) + ridge * h + k * h * (1.0 - h) / 2.0
}

/// Smooth noise along a crest from 0 to 1, by feet along it: a few octaves of value noise.
pub fn noise(seed: u64, s: f64) -> f64 {
    [(100.0, 0.5), (50.0, 0.3), (25.0, 0.2)]
        .iter()
        .enumerate()
        .map(|(octave, &(wave, weight))| {
            let x = s / wave;
            let i = x.floor();
            let f = x - i;
            let f = f * f * (3.0 - 2.0 * f);
            let at = |n: f64| {
                unit(
                    seed ^ (octave as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15),
                    n as i64,
                )
            };
            weight * (at(i) + (at(i + 1.0) - at(i)) * f)
        })
        .sum()
}

/// A number from 0 to 1 for `n`, fixed by `seed`.
fn unit(seed: u64, n: i64) -> f64 {
    let mut z = seed.wrapping_add((n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The box round the points.
fn bounds(points: &[Point]) -> ([f64; 2], [f64; 2]) {
    points
        .iter()
        .fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), p| {
            (
                [lo[0].min(p.at[0]), lo[1].min(p.at[1])],
                [hi[0].max(p.at[0]), hi[1].max(p.at[1])],
            )
        })
}

/// The corners in the box from `lo` to `hi`, `margin` feet bigger each way.
fn span(lo: [f64; 2], hi: [f64; 2], margin: f64) -> impl Iterator<Item = Corner> + Clone {
    let range =
        |a: f64, b: f64| ((a - margin) / CELL_FT).floor() as i64..=((b + margin) / CELL_FT).ceil() as i64;
    let (xs, zs) = (range(lo[0], hi[0]), range(lo[1], hi[1]));
    zs.flat_map(move |gz| xs.clone().map(move |gx| (gx, gz)))
}
