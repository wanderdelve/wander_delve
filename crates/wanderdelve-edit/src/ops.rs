//! The operations on a Land's ground: the simple brushes, raise, lower, smooth, flatten and ramp,
//! ridges (`ridge.rs`), erosion (`erosion`), still water filled and drained (`water.rs`), rivers
//! (`river.rs`), channels for water to follow (`channel.rs`), pools (`pools.rs`), shallows
//! (`shallows.rs`) and water touched up by hand (`touching.rs`). `delvedit` runs them from the
//! command line, and the app's tools run the same ones.
//!
//! Each fades out toward its edge on a smoothstep curve, as terrain sculpting tools commonly do.
//! Raise and lower fade across their whole radius, so they make a dome. Flatten and ramp hold full
//! strength over a core and fade beyond it, so what they leave is truly flat or straight.

use serde::{Deserialize, Serialize};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::{Corner, SQUARE_CELLS, Square, Stroke};
use wanderdelve_source::grid::{Flows, Water};
use wanderdelve_source::land::Ground;

use crate::channel::Channel;
use crate::draft::Draft;
use crate::erosion::{self, Shape};
use crate::pools::{self, Scatter};
use crate::ridge::{self, Peak};
use crate::river::River;
use crate::shallows::{self, Shelf};
use crate::touching;
use crate::water::{self, Kind, Lake};
use crate::wetting::{Area, given};

/// The farthest a brush reaches: a mile.
pub const MOST_FT: f64 = 5280.0;

/// What an operation changes: corners' heights in quarter feet, squares' water, and how it runs,
/// None for still.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub heights: Vec<(Corner, i32)>,
    pub water: Vec<(Square, Water)>,
    pub flows: Vec<(Square, Option<Flows>)>,
}

impl Changes {
    /// Makes them on `ground` as part of `stroke`: the corners they touch, a square by its
    /// northwest one.
    pub fn make(&self, ground: &mut Ground, stroke: &mut Stroke) -> Vec<Corner> {
        let mut changed: Vec<Corner> = self
            .heights
            .iter()
            .filter(|&&(at, h)| stroke.set(ground, at, h))
            .map(|&(at, _)| at)
            .collect();
        let corner = |(sx, sz): Square| (sx * SQUARE_CELLS, sz * SQUARE_CELLS);
        for &(at, w) in &self.water {
            if stroke.set_water(ground, at, w) {
                changed.push(corner(at));
            }
        }
        for &(at, flows) in &self.flows {
            if stroke.set_flows(ground, at, flows) {
                changed.push(corner(at));
            }
        }
        changed
    }
}

/// One operation, as a list of them in a JSON file has it, `op` naming which.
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
    /// Floods still water at `level` feet out from `at` over the ground below it.
    Fill {
        at: [f64; 2],
        level: f64,
        #[serde(default)]
        kind: Kind,
    },
    /// Takes away the water joined to `at`.
    Drain { at: [f64; 2] },
    /// Erodes the ring `area`, or all the Land's dry ground without one, as running water and creep
    /// would, for `amount` steps (`erosion`).
    Erode {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        area: Option<Vec<[f64; 2]>>,
        #[serde(default)]
        style: Shape,
        #[serde(default = "erode_steps")]
        amount: u32,
    },
    /// Carves the main valleys of the ring `area`, or all the Land's dry ground without one, for
    /// `amount` steps, on coarse cells, softened (`erosion`).
    Valleys {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        area: Option<Vec<[f64; 2]>>,
        #[serde(default = "valley_steps")]
        amount: u32,
    },
    /// Raises a ridge along `points` (`ridge.rs`), `roughness` percent rough from `seed`.
    Ridge {
        points: Vec<Peak>,
        #[serde(default)]
        roughness: f64,
        #[serde(default)]
        seed: u64,
    },
    /// Sets still water inside an outline, or dries it (`water.rs`).
    Lake(Lake),
    /// Wets the dry cells inside `points` or the circle at their 64 ft square's level, where it has
    /// water, or dries the wet ones; never the sea (`touching.rs`).
    Wet {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        points: Option<Vec<[f64; 2]>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        radius: Option<f64>,
        wet: bool,
    },
    /// Runs the water inside `points` or the circle `direction` degrees from east toward south at
    /// `speed` feet a second, 0 for still; never the sea (`touching.rs`).
    WaterFlow {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        points: Option<Vec<[f64; 2]>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        radius: Option<f64>,
        #[serde(default)]
        direction: f64,
        speed: f64,
    },
    /// Digs up to `count` pools about `size` feet across in the circle, rolled from `seed`, and
    /// fills them (`pools.rs`). Without a `kind`, they're swamp on wet ground's biomes, otherwise
    /// ponds.
    Pools {
        at: [f64; 2],
        radius: f64,
        #[serde(default = "pool_count")]
        count: u32,
        #[serde(default = "pool_size")]
        size: f64,
        #[serde(default = "one")]
        seed: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<Kind>,
    },
    /// Shelves the sea floor up toward the shore inside `points` or the circle (`shallows.rs`).
    Shallows {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        points: Option<Vec<[f64; 2]>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        radius: Option<f64>,
        #[serde(default = "shallows_width")]
        width: f64,
        #[serde(default = "shallows_depth")]
        depth: f64,
        #[serde(default = "shallows_fade")]
        fade: f64,
    },
    /// Sets a stretch of river along a line, or dries it (`river.rs`).
    River(River),
    /// Digs a channel `width` feet wide along `points`, from upstream, its floor `depth` feet under
    /// the ground and never climbing, refused where it would cut past `max_depth` (`channel.rs`).
    Dig {
        points: Vec<[f64; 2]>,
        #[serde(default = "dig_width")]
        width: f64,
        #[serde(default = "dig_depth")]
        depth: f64,
        #[serde(default = "dig_most")]
        max_depth: f64,
    },
}

/// How wide and how deep a channel's dug, and the most it cuts, without being told, feet.
pub const DIG_WIDTH_FT: f64 = 12.0;
pub const DIG_DEPTH_FT: f64 = 3.0;
pub const DIG_MOST_FT: f64 = 20.0;

fn pool_count() -> u32 {
    pools::COUNT
}

fn pool_size() -> f64 {
    pools::SIZE_FT
}

fn one() -> u32 {
    1
}

fn shallows_width() -> f64 {
    shallows::WIDTH_FT
}

fn shallows_depth() -> f64 {
    shallows::DEPTH_FT
}

fn shallows_fade() -> f64 {
    shallows::FADE_FT
}

fn dig_width() -> f64 {
    DIG_WIDTH_FT
}

fn dig_depth() -> f64 {
    DIG_DEPTH_FT
}

fn dig_most() -> f64 {
    DIG_MOST_FT
}

fn half() -> f64 {
    0.5
}

fn erode_steps() -> u32 {
    erosion::eroder::STEPS
}

fn valley_steps() -> u32 {
    erosion::VALLEY_STEPS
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
            Op::Fill { level, .. } => {
                if !level.is_finite() {
                    return Err("give the water's level in feet".into());
                }
                Ok(())
            }
            Op::Drain { .. } => Ok(()),
            Op::River(river) => river.check(),
            Op::Lake(lake) => lake.check(),
            Op::Wet {
                points, at, radius, ..
            } => given(points.as_deref(), *at, *radius).map(|_| ()),
            Op::WaterFlow {
                points,
                at,
                radius,
                direction,
                speed,
            } => {
                given(points.as_deref(), *at, *radius)?;
                touching::check_run(*direction, *speed)
            }
            Op::Pools {
                radius, count, size, ..
            } => {
                if !(*radius > 0.0 && *radius <= pools::MOST_RADIUS_FT) {
                    return Err(format!(
                        "give a radius over 0 and at most {} ft",
                        pools::MOST_RADIUS_FT
                    ));
                }
                if !(1..=pools::MOST).contains(count) {
                    return Err(format!("give a count from 1 to {}", pools::MOST));
                }
                if !pools::SIZES_FT.contains(size) {
                    return Err(format!(
                        "give a size from {} to {} ft",
                        pools::SIZES_FT.start(),
                        pools::SIZES_FT.end()
                    ));
                }
                Ok(())
            }
            Op::Shallows {
                points,
                at,
                radius,
                width,
                depth,
                fade,
            } => {
                let shelf = Shelf {
                    width: *width,
                    depth: *depth,
                    fade: *fade,
                };
                shelf.check()?;
                given(points.as_deref(), *at, radius.map(|r| r + fade)).map(|_| ())
            }
            Op::Dig {
                points,
                width,
                depth,
                max_depth,
            } => {
                for (v, what) in [(width, "width"), (depth, "depth"), (max_depth, "most depth")] {
                    if !(*v > 0.0 && *v <= 400.0) {
                        return Err(format!("give a {what} over 0 and at most 400 ft"));
                    }
                }
                Area::Line(points, width / 2.0).check()
            }
            Op::Ridge {
                points, roughness, ..
            } => ridge::check(points, *roughness),
            Op::Erode { area, amount, .. } | Op::Valleys { area, amount } => {
                erosion::check(area.as_deref(), *amount)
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

    /// What it changes on `ground` as it is, the sea following the ground it moves.
    pub fn changes(&self, ground: &Ground) -> Result<Changes, String> {
        self.check()?;
        if let Some(done) = self.erosion(ground) {
            return done;
        }
        let mut draft = Draft::new(ground);
        match self {
            Op::Fill { at, level, kind } => {
                return Ok(Changes {
                    water: water::fill(ground, *at, *level, *kind)?,
                    ..Changes::default()
                });
            }
            Op::Drain { at } => {
                return Ok(Changes {
                    water: water::drain(ground, *at)?,
                    ..Changes::default()
                });
            }
            Op::River(river) => river.set(&mut draft)?,
            Op::Lake(lake) => lake.set(&mut draft)?,
            Op::Wet {
                points,
                at,
                radius,
                wet,
            } => touching::wet(&mut draft, &given(points.as_deref(), *at, *radius)?, *wet),
            Op::WaterFlow {
                points,
                at,
                radius,
                direction,
                speed,
            } => {
                let area = given(points.as_deref(), *at, *radius)?;
                touching::run(&mut draft, &area, *direction, *speed)?;
            }
            Op::Pools {
                at,
                radius,
                count,
                size,
                seed,
                kind,
            } => {
                let scatter = Scatter {
                    at: *at,
                    radius: *radius,
                    count: *count,
                    size: *size,
                    seed: *seed,
                    kind: kind.unwrap_or(Kind::Pond).code(),
                };
                pools::set(&mut draft, &scatter);
                draft.settle_sea();
            }
            Op::Shallows {
                points,
                at,
                radius,
                width,
                depth,
                fade,
            } => {
                let shelf = Shelf {
                    width: *width,
                    depth: *depth,
                    fade: *fade,
                };
                shelf.raise(&mut draft, &given(points.as_deref(), *at, *radius)?);
            }
            Op::Dig {
                points,
                width,
                depth,
                max_depth,
            } => {
                let channel = Channel::following(&draft, points, *depth);
                channel.check(*max_depth)?;
                channel.dig(&mut draft, *width);
                draft.settle_sea();
            }
            _ => {
                for (at, h) in self.heights(ground)? {
                    draft.set_height(at, h);
                }
                draft.settle_sea();
            }
        }
        Ok(draft.changes())
    }

    /// What an erosion changes on `ground`, or None for any other operation.
    fn erosion(&self, ground: &Ground) -> Option<Result<Changes, String>> {
        let (area, pass, amount) = match self {
            Op::Erode { area, style, amount } => (area, erosion::Pass::Erode((*style).into()), *amount),
            Op::Valleys { area, amount } => (area, erosion::Pass::Valleys, *amount),
            _ => return None,
        };
        Some(
            erosion::changes(ground, area.as_deref(), pass, amount, &mut |_| true)
                .map(Option::unwrap_or_default),
        )
    }

    /// The heights it gives the corners it changes, quarter feet, on `ground` as it is; none for
    /// the water operations, which `changes` works out whole.
    pub fn heights(&self, ground: &Ground) -> Result<Vec<(Corner, i32)>, String> {
        self.check()?;
        if let Op::Ridge {
            points,
            roughness,
            seed,
        } = self
        {
            return ridge::heights(ground, points, *roughness, *seed);
        }
        if let Some(done) = self.erosion(ground) {
            return Ok(done?.heights);
        }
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
            Op::Fill { .. }
            | Op::Drain { .. }
            | Op::River(_)
            | Op::Lake(_)
            | Op::Wet { .. }
            | Op::WaterFlow { .. }
            | Op::Pools { .. }
            | Op::Shallows { .. }
            | Op::Dig { .. }
            | Op::Ridge { .. }
            | Op::Erode { .. }
            | Op::Valleys { .. } => {}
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
