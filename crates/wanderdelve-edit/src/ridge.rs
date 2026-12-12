//! A ridge: a tree of mountain crests joining points, each point with its height above sea level.
//! Each point joins one before it, the one just before unless it says, so a plain ridge is a line
//! of points and a branch is a point joining an earlier one, three crests at most meeting at a
//! point, as a binary tree branches. Each crest's sides fall at angles given at both its ends. Its
//! ends, the points only one other joins, sit on the ground, and every other point is above it.
//! The sides run down until they meet the ground, so on a hillside the uphill foot comes in closer
//! than the downhill one. Where the ridge meets higher ground, such as another ridge, the higher
//! wins, so crossing ridges merge into one knot, and the foot is rounded into the ground over a
//! few feet.
//!
//! Roughness makes each crest a jagged line: split into sections near 200 ft long, each joint
//! between them pulled down, and so its feet in, by a random share of the crest's height above the
//! ground there up to the roughness, never at a point, the pattern fixed by a seed.

use serde::{Deserialize, Serialize};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::Corner;
use wanderdelve_source::land::{Cells, Ground};
use wanderdelve_source::placements::CHUNK_FT;

use crate::ops::MOST_FT;

/// The angle a ridge's sides fall at unless given, degrees.
pub const SIDE_DEG: f64 = 60.0;

/// How long a crest's sections are as near as can be, for roughness, feet.
pub const SECTION_FT: f64 = 200.0;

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
    /// The angles, degrees, the left and right sides of its crest fall at here, looking along it
    /// from the point it joins; 60° each unless given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sides: Option<[f64; 2]>,
    /// The angles its crest's sides fall at the other end, where it joins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_sides: Option<[f64; 2]>,
    /// The point it joins, counting from 1, if not the one before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joins: Option<usize>,
}

impl Peak {
    /// A point at `height`, its crest's sides at the usual angle.
    pub fn new(at: [f64; 2], height: f64) -> Peak {
        Peak {
            at,
            height: Some(height),
            sides: None,
            from_sides: None,
            joins: None,
        }
    }

    /// The angles its crest's sides fall at, at its end and where it joins: (here, there).
    pub fn angles(&self) -> ([f64; 2], [f64; 2]) {
        let usual = [SIDE_DEG; 2];
        (self.sides.unwrap_or(usual), self.from_sides.unwrap_or(usual))
    }

    /// An end, on the ground, its crest's sides at the usual angle.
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
}

/// The pairs of points joined, each a point and the one it joins, by index; or why they can't be.
pub fn links(points: &[Peak]) -> Result<Vec<(usize, usize)>, String> {
    let mut out = Vec::with_capacity(points.len().saturating_sub(1));
    for (i, p) in points.iter().enumerate() {
        match (i, p.joins) {
            (0, Some(_)) => return Err("the first point joins none".into()),
            (0, None) => {}
            (_, None) => out.push((i - 1, i)),
            (_, Some(j)) if (1..=i).contains(&j) => out.push((j - 1, i)),
            (_, Some(_)) => {
                return Err(format!("point {} joins a point before it: 1 to {i}", i + 1));
            }
        }
    }
    Ok(out)
}

/// The most crests that meet at a point: one in and two out, as a binary tree branches.
pub const MOST_CRESTS: usize = 3;

/// Whether each point is an end, which only one other joins; or why they can't be joined so.
pub fn ends(points: &[Peak]) -> Result<Vec<bool>, String> {
    let mut joined = vec![0; points.len()];
    for (a, b) in links(points)? {
        joined[a] += 1;
        joined[b] += 1;
    }
    if let Some(i) = joined.iter().position(|&n| n > MOST_CRESTS) {
        return Err(format!(
            "{} crests meet at point {}: {MOST_CRESTS} at most",
            joined[i],
            i + 1
        ));
    }
    Ok(joined.into_iter().map(|n| n <= 1).collect())
}

/// Why a ridge along `points` can't be raised, if it can't.
pub fn check(points: &[Peak], roughness: f64) -> Result<(), String> {
    if points.len() < 3 {
        return Err("give a ridge three points or more: an end on the ground, a peak, an end".into());
    }
    let ends = ends(points)?;
    for (i, p) in points.iter().enumerate() {
        match p.height {
            Some(_) if ends[i] => {
                return Err(format!(
                    "point {} is an end, on the ground: leave out its height",
                    i + 1
                ));
            }
            None if !ends[i] => return Err(format!("give point {} a height", i + 1)),
            _ => {}
        }
        if !p.at.iter().chain(p.height.as_ref()).all(|v| v.is_finite()) {
            return Err("give each point a place and its height in feet".into());
        }
        if i == 0 && (p.sides.is_some() || p.from_sides.is_some()) {
            return Err("the first point has no crest of its own to give sides".into());
        }
        let (here, there) = p.angles();
        if !here.iter().chain(&there).all(|a| (5.0..=85.0).contains(a)) {
            return Err("give each side an angle from 5° to 85°".into());
        }
    }
    for (a, b) in links(points)? {
        let length = distance(points[a].at, points[b].at);
        if !(CELL_FT..=MOST_FT).contains(&length) {
            return Err(format!("joined points are {CELL_FT} ft to a mile apart"));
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
        resolved.push(Point { at: p.at, height });
    }
    let links = links(points)?;
    // Each crest's angles, (where it joins, its end), by the point at its end.
    let sides: Vec<([f64; 2], [f64; 2])> = links
        .iter()
        .map(|&(_, b)| {
            let (here, there) = points[b].angles();
            (there, here)
        })
        .collect();
    let gentlest = sides
        .iter()
        .flat_map(|(a, b)| a.iter().chain(b))
        .fold(90.0f64, |m, &a| m.min(a))
        .to_radians()
        .tan();
    let points = &resolved[..];
    let crest = Crest {
        points,
        links,
        sides,
        roughness: roughness / 100.0,
        seed,
        ground_at: Box::new(under),
    };

    // How far out the sides can reach: from the highest point down to the lowest ground near it,
    // at the gentlest side.
    let (lo, hi) = bounds(points);
    let lowest = lowest_near(ground, lo, hi);
    let top = points.iter().map(|p| p.height).fold(f64::NEG_INFINITY, f64::max);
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

/// The ridge's crests, ready to give their surface's height anywhere.
struct Crest<'a> {
    points: &'a [Point],
    links: Vec<(usize, usize)>,
    /// Each crest's sides' angles, [left, right], where it joins and at its end.
    sides: Vec<([f64; 2], [f64; 2])>,
    roughness: f64,
    seed: u64,
    /// The ground's height at a place, for roughness.
    ground_at: Box<dyn Fn([f64; 2]) -> Option<f64> + 'a>,
}

impl Crest<'_> {
    /// The ridge's height over `at`, the highest of its segments' there, or none when it's too
    /// low to matter anywhere near.
    fn surface(&self, at: [f64; 2]) -> Option<f64> {
        let mut best: Option<f64> = None;
        for (i, &(a, b)) in self.links.iter().enumerate() {
            let (a, b) = (self.points[a], self.points[b]);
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
            let (from, to) = self.sides[i];
            let (left, right) = (from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t);
            let angle = right + (left - right) * (leftness + 1.0) / 2.0;
            let mut top = a.height + (b.height - a.height) * t;
            if self.roughness > 0.0 {
                let sections = (length2.sqrt() / SECTION_FT).round().max(1.0) as usize;
                let rise = (self.ground_at)(on).map_or(0.0, |g| (top - g).max(0.0));
                top -= rise * self.roughness * jag(self.seed, i, sections, t);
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

/// How far down a crest is pulled `t` of the way along it, from 0 to 1: its `sections` joints
/// each a random share, fixed by `seed` and which crest it is, `link`, none at its ends, and
/// straight between.
pub fn jag(seed: u64, link: usize, sections: usize, t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0) * sections as f64;
    let k = (x.floor() as usize).min(sections - 1);
    let joint = |k: usize| {
        if k == 0 || k == sections {
            0.0
        } else {
            unit(
                seed ^ (link as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15),
                k as i64,
            )
        }
    };
    joint(k) + (joint(k + 1) - joint(k)) * (x - k as f64)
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
