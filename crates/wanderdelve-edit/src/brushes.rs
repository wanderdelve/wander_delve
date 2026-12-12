//! The simple ground brushes, as operations on a Land's ground: raise, lower, smooth, flatten and
//! ramp. `delvedit` runs them from the command line, and the app's brushes run the same ones.
//!
//! Each fades out toward its edge on a smoothstep curve, as terrain sculpting tools commonly do.
//! Raise and lower fade across their whole radius, so they make a dome. Flatten and ramp hold full
//! strength over a core and fade beyond it, so what they leave is truly flat or straight.

use serde::{Deserialize, Serialize};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::Corner;
use wanderdelve_source::land::Ground;

/// The farthest a brush reaches: a mile.
pub const MOST_FT: f64 = 5280.0;

/// One brush operation, as a list of them in a JSON file has it, `op` naming which.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    /// Raises the ground in a soft dome, `height` feet at its middle.
    Raise { at: [f64; 2], radius: f64, height: f64 },
    /// Lowers the ground in a soft bowl, `height` feet at its middle.
    Lower { at: [f64; 2], radius: f64, height: f64 },
    /// Evens out bumps: each corner moves `share` of the way to the average of those round it,
    /// less toward the edge.
    Smooth {
        at: [f64; 2],
        radius: f64,
        #[serde(default = "half")]
        share: f64,
    },
    /// Brings the ground to `to` feet: all the way over the inner half, less beyond it.
    Flatten { at: [f64; 2], radius: f64, to: f64 },
    /// A straight slope `width` feet wide from `from` to `to`, at the ground's heights there or at
    /// the heights given, fading back into the ground over half its width more on each side.
    Ramp {
        from: [f64; 2],
        to: [f64; 2],
        width: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_height: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to_height: Option<f64>,
    },
}

fn half() -> f64 {
    0.5
}

impl Op {
    /// Why it can't be run, if it can't.
    pub fn check(&self) -> Result<(), String> {
        let reach = |r: f64, what: &str| {
            if r.is_nan() || r <= 0.0 || r > MOST_FT {
                Err(format!("give a {what} over 0 and at most {MOST_FT} ft, a mile"))
            } else {
                Ok(())
            }
        };
        match self {
            Op::Raise { radius, height, .. } | Op::Lower { radius, height, .. } => {
                reach(*radius, "radius")?;
                if !height.is_finite() || *height < 0.0 {
                    return Err("give a height of 0 or more: lower lowers it".into());
                }
                Ok(())
            }
            Op::Smooth { radius, share, .. } => {
                reach(*radius, "radius")?;
                if !(0.0..=1.0).contains(share) {
                    return Err("give a share from 0 to 1".into());
                }
                Ok(())
            }
            Op::Flatten { radius, to, .. } => {
                reach(*radius, "radius")?;
                if !to.is_finite() {
                    return Err("give a height to flatten to".into());
                }
                Ok(())
            }
            Op::Ramp { from, to, width, .. } => {
                reach(*width, "width")?;
                let length = (to[0] - from[0]).hypot(to[1] - from[1]);
                if length < CELL_FT || length > MOST_FT {
                    return Err(format!("a ramp runs from {CELL_FT} ft to a mile"));
                }
                Ok(())
            }
        }
    }

    /// The heights it gives the corners it changes, quarter feet, on `ground` as it is.
    pub fn heights(&self, ground: &Ground) -> Result<Vec<(Corner, i32)>, String> {
        self.check()?;
        let feet = |gx: i64, gz: i64| ground.height(gx, gz).map(|h| f64::from(h) / 4.0);
        let mut out = Vec::new();
        let mut put = |at: Corner, before: f64, after: f64| {
            let after = (after * 4.0).round() as i32;
            if after != (before * 4.0).round() as i32 {
                out.push((at, after));
            }
        };
        match *self {
            Op::Raise { at, radius, height } | Op::Lower { at, radius, height } => {
                let sign = if matches!(self, Op::Raise { .. }) {
                    1.0
                } else {
                    -1.0
                };
                for (c, d) in corners_round(at, radius) {
                    if let Some(h) = feet(c.0, c.1) {
                        put(c, h, h + sign * height * fade(d / radius, 0.0));
                    }
                }
            }
            Op::Smooth { at, radius, share } => {
                for (c, d) in corners_round(at, radius) {
                    let Some(h) = feet(c.0, c.1) else { continue };
                    let round: Vec<f64> = [
                        (-1, 0),
                        (1, 0),
                        (0, -1),
                        (0, 1),
                        (-1, -1),
                        (1, -1),
                        (-1, 1),
                        (1, 1),
                    ]
                    .iter()
                    .filter_map(|(di, dj)| feet(c.0 + di, c.1 + dj))
                    .collect();
                    if round.is_empty() {
                        continue;
                    }
                    let mean = round.iter().sum::<f64>() / round.len() as f64;
                    put(c, h, h + (mean - h) * share * fade(d / radius, 0.0));
                }
            }
            Op::Flatten { at, radius, to } => {
                for (c, d) in corners_round(at, radius) {
                    if let Some(h) = feet(c.0, c.1) {
                        put(c, h, h + (to - h) * fade(d / radius, 0.5));
                    }
                }
            }
            Op::Ramp {
                from,
                to,
                width,
                from_height,
                to_height,
            } => {
                let height_near = |p: [f64; 2]| {
                    let (gx, gz) = ((p[0] / CELL_FT).round() as i64, (p[1] / CELL_FT).round() as i64);
                    feet(gx, gz)
                };
                let start = from_height
                    .or_else(|| height_near(from))
                    .ok_or("the ramp's start is off the ground: give its height")?;
                let end = to_height
                    .or_else(|| height_near(to))
                    .ok_or("the ramp's end is off the ground: give its height")?;
                let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
                let length2 = dx * dx + dz * dz;
                // Full strength over half the width each side, fading over half the width more.
                let reach = width;
                let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
                for (c, _) in corners_round(middle, length2.sqrt() / 2.0 + reach) {
                    let Some(h) = feet(c.0, c.1) else { continue };
                    let (x, z) = (c.0 as f64 * CELL_FT, c.1 as f64 * CELL_FT);
                    let t = ((x - from[0]) * dx + (z - from[1]) * dz) / length2;
                    if !(0.0..=1.0).contains(&t) {
                        continue;
                    }
                    let side = (x - from[0] - t * dx).hypot(z - from[1] - t * dz);
                    if side > reach {
                        continue;
                    }
                    let target = start + (end - start) * t;
                    put(c, h, h + (target - h) * fade(side / reach, 0.5));
                }
            }
        }
        Ok(out)
    }
}

/// How strong a brush is at `share` of the way out to its edge: full over its core, the share
/// `core` of the way out, then easing to nothing at the edge on a smoothstep curve.
pub fn fade(share: f64, core: f64) -> f64 {
    if share >= 1.0 {
        return 0.0;
    }
    if share <= core {
        return 1.0;
    }
    let t = 1.0 - (share - core) / (1.0 - core);
    t * t * (3.0 - 2.0 * t)
}

/// The corners within `radius` feet of `at`, each with how far it is.
fn corners_round(at: [f64; 2], radius: f64) -> impl Iterator<Item = (Corner, f64)> {
    let span = |v: f64| ((v - radius) / CELL_FT).ceil() as i64..=((v + radius) / CELL_FT).floor() as i64;
    let (xs, zs) = (span(at[0]), span(at[1]));
    zs.flat_map(move |gz| xs.clone().map(move |gx| (gx, gz)))
        .map(move |(gx, gz)| {
            (
                (gx, gz),
                (gx as f64 * CELL_FT - at[0]).hypot(gz as f64 * CELL_FT - at[1]),
            )
        })
        .filter(move |&(_, d)| d <= radius)
}
