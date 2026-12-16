//! Clouds: a piece of type "cloud", a box of soft puffs that keeps moving, such as a waterfall's
//! mist, chimney smoke or a fire's embers, as the old client keeps them (`world/clouds.js`) and
//! builds them (`render/cloudMaterial.js`). Each puff runs the same path round and round, which
//! the shader (`passes/clouds.wgsl`) works out, so nothing's made again as they move.

use std::f64::consts::TAU;

use glam::DVec3;
use serde::Deserialize;

use super::build::{linear, turn_of};
use super::recipe::{Piece, Recipe};
use crate::structures::marks::random_from;

/// The most puffs a cloud keeps going.
const MAX_PUFFS: usize = 256;

/// How a cloud looks and moves, as a piece keeps it.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Cloud {
    /// What each puff looks like, by name (`Puff`), and how many it keeps going.
    pub puff: Option<String>,
    pub count: Option<usize>,
    /// How long each puff lasts, in seconds.
    pub cycle: Option<f64>,
    /// How they move through its box: rise, fall, spread, swirl or wander.
    pub motion: Option<String>,
    /// Each puff's width when it appears and when it's gone, in feet.
    pub sizes: Option<[f64; 2]>,
    /// How solid a puff is at its most, and how much it shines by itself, 0 to 1.
    pub opacity: Option<f64>,
    pub glow: Option<f64>,
}

/// A puff's shape, as the shader numbers them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Puff {
    Soft,
    Spark,
    Ember,
    Mote,
    Flake,
    Leaf,
    Bubble,
}

/// Puff shape `name`, or the soft one for one that isn't one.
pub fn puff(name: &str) -> Puff {
    match name {
        "spark" => Puff::Spark,
        "ember" => Puff::Ember,
        "mote" => Puff::Mote,
        "flake" => Puff::Flake,
        "leaf" => Puff::Leaf,
        "bubble" => Puff::Bubble,
        _ => Puff::Soft,
    }
}

/// One puff's path: from where to where, swinging round an ellipse besides, `sway` its half-axes,
/// `turns` times a cycle, and when in the cycle it starts, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Path {
    pub from: DVec3,
    pub to: DVec3,
    pub sway: [DVec3; 2],
    pub turns: f64,
    pub start: f64,
}

/// What a cloud's puffs share: their shape, colour, linear, widths, cycle, opacity and glow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CloudLook {
    pub puff: Puff,
    pub color: DVec3,
    pub sizes: [f64; 2],
    pub cycle: f64,
    pub opacity: f64,
    pub glow: f64,
}

/// The object's clouds, each its look and its puffs' paths, in place, their colours with `params`
/// in place of its palette's parameters.
pub fn cloud_sets(recipe: &Recipe, params: &[String]) -> Vec<(CloudLook, Vec<Path>)> {
    let palette: Vec<DVec3> = recipe.colors(params).into_iter().map(linear).collect();
    recipe
        .pieces
        .iter()
        .filter(|p| p.kind == "cloud")
        .map(|piece| {
            let cloud = &piece.cloud;
            let look = CloudLook {
                puff: puff(cloud.puff.as_deref().unwrap_or_default()),
                color: palette
                    .get(piece.color)
                    .copied()
                    .unwrap_or(DVec3::new(1.0, 0.0, 1.0)),
                sizes: cloud.sizes.unwrap_or([1.0; 2]),
                cycle: cloud.cycle.filter(|&c| c > 0.0).unwrap_or(1.0),
                opacity: cloud.opacity.unwrap_or(1.0),
                glow: cloud.glow.unwrap_or(0.0),
            };
            let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
            let mut paths = puff_paths(piece);
            for p in &mut paths {
                p.from = q * p.from + at;
                p.to = q * p.to + at;
                p.sway = p.sway.map(|s| q * s);
            }
            (look, paths)
        })
        .filter(|(_, paths)| !paths.is_empty())
        .collect()
}

/// What a cloud's puffs are picked by, so each cloud's differ but never change, as the old client
/// writes it.
fn seed(piece: &Piece, count: usize, motion: &str) -> String {
    let three = |v: [f64; 3]| v.map(|n| (n + 0.0).to_string()).join(",");
    format!(
        "[[{}],[{}],{count},\"{motion}\"]",
        three(piece.size),
        three(piece.at)
    )
}

/// Each of a cloud's puffs' paths, in the piece's own feet from its middle, unturned. They keep to
/// its box, from and to taking the room the sway leaves.
pub fn puff_paths(piece: &Piece) -> Vec<Path> {
    let count = piece.cloud.count.unwrap_or(0).min(MAX_PUFFS);
    let motion = piece.cloud.motion.as_deref().unwrap_or("wander");
    let mut roll = random_from(&seed(piece, count, motion));
    let half = DVec3::from_array(piece.size) / 2.0;
    (0..count)
        .map(|n| {
            let start = (n as f64 + roll() * 0.8) / count as f64;
            let (sin, cos) = (roll() * TAU).sin_cos();
            let mut between = |low: f64, high: f64| low + (high - low) * roll();
            let still = [DVec3::ZERO; 2];
            match motion {
                // Through the box from its floor to its roof, or back, falling things fluttering more.
                "rise" | "fall" => {
                    let rises = motion == "rise";
                    let (sway, turns) = if rises { (0.15, 1.0) } else { (0.3, 2.0) };
                    let x = between(-1.0, 1.0) * half.x * (1.0 - sway);
                    let z = between(-1.0, 1.0) * half.z * (1.0 - sway);
                    let high = between(0.5, 1.0) * half.y;
                    let (a, b) = if rises { (-half.y, high) } else { (half.y, -half.y) };
                    let to_x = x + between(-1.0, 1.0) * half.x * sway;
                    let to_z = z + between(-1.0, 1.0) * half.z * sway;
                    Path {
                        from: DVec3::new(x, a, z),
                        to: DVec3::new(to_x, b, to_z),
                        sway: [
                            DVec3::X * half.x * sway * between(0.0, 1.0),
                            DVec3::Z * half.z * sway * between(0.0, 1.0),
                        ],
                        turns,
                        start,
                    }
                }
                // From near the middle of its floor out to its sides, rising.
                "spread" => {
                    let out = between(0.6, 1.0);
                    let way = DVec3::new(cos * half.x, 0.0, sin * half.z);
                    Path {
                        from: way * 0.1 - DVec3::Y * half.y,
                        to: way * out + DVec3::Y * half.y * between(-0.2, 1.0),
                        sway: still,
                        turns: 0.0,
                        start,
                    }
                }
                // Round its middle, each at its own distance, rising.
                "swirl" => {
                    let radius = between(0.3, 1.0);
                    Path {
                        from: -DVec3::Y * half.y,
                        to: DVec3::Y * half.y * between(0.6, 1.0),
                        sway: [
                            DVec3::new(cos * half.x, 0.0, sin * half.z) * radius,
                            DVec3::new(-sin * half.x, 0.0, cos * half.z) * radius,
                        ],
                        turns: between(0.8, 1.6),
                        start,
                    }
                }
                // About a spot of its own, round a slow loop tilted every way.
                _ => {
                    let mut within = |share: f64| {
                        let (x, y) = (between(-share, share), between(-share, share));
                        DVec3::new(x, y, between(-share, share)) * half
                    };
                    let at = within(0.5);
                    Path {
                        from: at,
                        to: at,
                        sway: [within(0.35), within(0.35)],
                        turns: 1.0,
                        start,
                    }
                }
            }
        })
        .collect()
}
