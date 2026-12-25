//! Flowing surfaces: a piece of type "flowingSurface", a surface whose pattern slides across it, such
//! as a waterfall's curtain, foam spreading on a pool or a flame's tongues, as the old client keeps
//! them (`world/flowing.js`) and builds them (`render/flowingMaterial.js`). Its shape is ribbons
//! (`strips`), swept tubes or a flat disc (`patch`). Its corners say where they are on the pattern
//! and how fast that slides, and the shader (`passes/flowing.wgsl`) moves it, so nothing's made
//! again as it flows.

use std::f64::consts::TAU;

use glam::DVec3;
use serde::Deserialize;

use super::build::{linear, turn_of};
use super::recipe::{Piece, Recipe};
use super::tubes::{carried, unpack_tube};

/// Flowing this fast or faster counts as all fast, for an over's mask, ft/s.
const FAST_FT_S: f64 = 30.0;
/// Ribbons are cut into steps this long at most, along and across, so their ripples bend
/// smoothly, and at most this many across.
const STEP_FT: [f64; 2] = [3.0, 6.0];
const MOST_ACROSS: usize = 8;
/// A patch's rings out from its middle, and its steps round.
const RINGS: usize = 10;
const ROUND: usize = 36;
/// A tube's steps round: this many a foot round at its widest, within these.
const TUBE_ROUND_PER_FT: f64 = 2.0;
const TUBE_ROUND: [f64; 2] = [6.0, 16.0];
/// A flowing piece lies flat, as a pool or a crack does, when every corner faces within this of
/// straight up or down: its cosine.
const FLAT: f64 = 0.866;
/// How crisp an over's patches are where it doesn't say.
const SHARP: f64 = 0.5;

/// How a flowing surface looks and moves, as a piece keeps it.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Flow {
    /// The stock surface it shows, by name (`surface`).
    pub surface: Option<String>,
    /// How fast its ribbons or tubes flow at their first points, ft/s, and how many times as fast
    /// at their last.
    pub speed: Option<f64>,
    pub quicken: Option<f64>,
    /// How far it heaves either way, in feet.
    pub ripple: Option<f64>,
    /// A palette colour it shades into toward its end or rim.
    pub ramp: Option<usize>,
    pub dissolve: Option<Dissolve>,
    pub sway: Option<Sway>,
    pub over: Option<Over>,
    pub patch: Option<Patch>,
}

/// How far it's eaten away by its own pattern, 0 to 1: toward its end, and where it turns from the
/// eye.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Dissolve {
    pub end: f64,
    pub edges: f64,
}

/// How far each ribbon or tube bends about on its own at its end, in feet, and about how many times
/// a second.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Sway {
    pub reach: f64,
    pub speed: Option<f64>,
}

/// A second surface over the first, in patches where its mask says: the share it covers
/// everywhere, toward the edges, the start and the end, and where it flows fast and slow; and how
/// crisp the patches are.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Over {
    pub surface: String,
    pub color: usize,
    pub cover: f64,
    pub edges: f64,
    pub start: f64,
    pub end: f64,
    pub fast: f64,
    pub slow: f64,
    pub sharp: Option<f64>,
}

/// A flat disc, its pattern spreading out from its middle at `out` ft/s and turning round it at
/// `swirl` ft/s at its rim.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Patch {
    pub radius: f64,
    pub out: f64,
    pub swirl: f64,
}

/// Which of the ground's noise a surface's pattern is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Noise {
    /// Fine speckle, which stretched along the flow makes streaks.
    Streaks,
    /// Soft blobs.
    Blotches,
}

/// A stock surface: its pattern, how wide one repeat of it is in feet and how many times longer
/// along the flow, how far it lightens and darkens the surface's colour, how solid it is, and how
/// much it shines by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    pub noise: Noise,
    pub grain: f64,
    pub stretch: f64,
    pub contrast: f64,
    pub opacity: f64,
    pub glow: f64,
}

/// Stock surface `name`, or clear water for one that isn't one.
pub fn surface(name: &str) -> Surface {
    use Noise::{Blotches, Streaks};
    let of = |noise, grain, stretch, contrast, opacity, glow| Surface {
        noise,
        grain,
        stretch,
        contrast,
        opacity,
        glow,
    };
    match name {
        "whitewater" => of(Streaks, 3.0, 5.0, 0.5, 0.88, 0.05),
        "foam" => of(Blotches, 4.0, 1.5, 0.45, 0.95, 0.05),
        "lava" => of(Blotches, 10.0, 2.0, 0.6, 1.0, 1.0),
        "crust" => of(Streaks, 5.0, 1.5, 0.6, 1.0, 0.0),
        "slime" => of(Blotches, 5.0, 2.0, 0.4, 0.85, 0.15),
        "sand" => of(Streaks, 2.0, 6.0, 0.45, 1.0, 0.0),
        "shimmer" => of(Streaks, 4.0, 3.0, 0.7, 0.45, 0.8),
        "flame" => of(Blotches, 1.2, 2.0, 0.55, 1.0, 1.0),
        _ => of(Streaks, 6.0, 4.0, 0.35, 0.6, 0.0),
    }
}

/// One corner of a flowing surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowCorner {
    pub at: DVec3,
    pub normal: DVec3,
    /// Where it is on the pattern. Along is in feet at the start's speed, so the pattern stretches
    /// where it quickens, or a patch's feet from its middle; across is in feet on a ribbon, and the
    /// share of the way round on a tube or patch.
    pub uv: [f64; 2],
    /// How fast the pattern slides along, ft/s, and round, in turns a second.
    pub speed: [f64; 2],
    /// How far round it is, in feet, or 0 for a ribbon.
    pub around: f64,
    /// How far along it is, how near an edge and how fast it flows, each 0 to 1.
    pub mask: [f64; 3],
    /// Which ribbon or tube it's on, so each sways on its own.
    pub seed: usize,
}

/// An over as it's drawn: its surface, its colour, its mask's shares and how soft its patches are.
#[derive(Debug, Clone, PartialEq)]
pub struct OverLook {
    pub surface: Surface,
    pub color: DVec3,
    pub mask: Over,
    pub soft: f64,
}

/// What a flowing piece's corners share: its surface, its colours, linear, and how it moves.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowLook {
    pub surface: Surface,
    pub color: DVec3,
    pub ramp: DVec3,
    pub over: Option<OverLook>,
    pub dissolve: Option<Dissolve>,
    pub ripple: f64,
    /// How far it sways, in feet, and how fast.
    pub sway: [f64; 2],
}

impl FlowLook {
    /// Whether nothing shows through it.
    pub fn solid(&self) -> bool {
        self.surface.opacity >= 1.0
            && self.over.as_ref().is_none_or(|o| o.surface.opacity >= 1.0)
            && self.dissolve.is_none()
    }
}

/// The object's flowing pieces, each its look and its triangles, three corners each, in place,
/// their colours with `params` in place of its palette's parameters.
pub fn flowing_sets(recipe: &Recipe, params: &[String]) -> Vec<(FlowLook, Vec<FlowCorner>)> {
    let palette: Vec<DVec3> = recipe.colors(params).into_iter().map(linear).collect();
    recipe
        .pieces
        .iter()
        .filter(|p| p.kind == "flowingSurface")
        .map(|piece| {
            let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
            let mut corners = flowing_geometry(piece);
            for c in &mut corners {
                c.at = q * c.at + at;
                c.normal = q * c.normal;
            }
            (look(piece, &palette), corners)
        })
        .filter(|(_, corners)| !corners.is_empty())
        .collect()
}

/// Whether a flowing piece of these `corners` lies flat on what's beneath, as a pool or a crack
/// does, so it faces along a slope as the ground pieces do. A fall, a curtain or a tube stands
/// upright on it, as the rest of its copy does.
pub fn lies_flat(corners: &[FlowCorner]) -> bool {
    !corners.is_empty() && corners.iter().all(|c| c.normal.y.abs() >= FLAT)
}

/// Piece `piece`'s look, its colours from `palette`.
fn look(piece: &Piece, palette: &[DVec3]) -> FlowLook {
    let flow = &piece.flow;
    let color = palette
        .get(piece.color)
        .copied()
        .unwrap_or(DVec3::new(1.0, 0.0, 1.0));
    let or_own = |k: usize| palette.get(k).copied().unwrap_or(color);
    FlowLook {
        surface: surface(flow.surface.as_deref().unwrap_or_default()),
        color,
        ramp: flow.ramp.map_or(color, or_own),
        over: flow.over.as_ref().map(|over| OverLook {
            surface: surface(&over.surface),
            color: or_own(over.color),
            mask: over.clone(),
            soft: 0.5 * (1.0 - over.sharp.unwrap_or(SHARP)) + 0.02,
        }),
        dissolve: flow.dissolve,
        ripple: flow.ripple.unwrap_or(0.0),
        sway: flow.sway.map_or([0.0; 2], |s| [s.reach, s.speed.unwrap_or(1.0)]),
    }
}

/// A flowing piece's triangles, three corners each, in its own feet.
pub fn flowing_geometry(piece: &Piece) -> Vec<FlowCorner> {
    let flow = &piece.flow;
    if let Some(patch) = flow.patch {
        return patch_corners(patch);
    }
    let pace = Pace {
        speed: flow.speed.unwrap_or(1.0),
        quicken: flow.quicken.unwrap_or(1.0),
    };
    if let Some(tubes) = &piece.tubes {
        return tubes
            .iter()
            .enumerate()
            .flat_map(|(seed, text)| tube_corners(&unpack_tube(text).points, pace, seed))
            .collect();
    }
    piece
        .strips
        .iter()
        .flatten()
        .enumerate()
        .flat_map(|(seed, points)| {
            let points: Vec<[f64; 4]> = points
                .iter()
                .filter_map(|p| p.get(..4)?.try_into().ok())
                .collect();
            strip_corners(&points, pace, seed)
        })
        .collect()
}

/// How fast a ribbon or tube flows at its first point, ft/s, and how many times as fast at its
/// last.
#[derive(Debug, Clone, Copy)]
struct Pace {
    speed: f64,
    quicken: f64,
}

impl Pace {
    /// How fast it flows `share` of the way along its `length`, and how many seconds its flow
    /// takes to get there.
    fn along(self, share: f64, length: f64) -> (f64, f64) {
        let Pace { speed, quicken } = self;
        let more = quicken - 1.0;
        let seconds = if more.abs() < 1e-6 {
            share * length / speed
        } else {
            length / (speed * more) * (1.0 + more * share).ln()
        };
        (speed * (1.0 + more * share), seconds)
    }
}

/// Where point `p` is.
fn at(p: &[f64; 4]) -> DVec3 {
    DVec3::new(p[0], p[1], p[2])
}

/// How far along a run of points each is, in feet.
fn lengths(points: &[[f64; 4]]) -> Vec<f64> {
    let mut length = 0.0;
    (0..points.len())
        .map(|i| {
            if i > 0 {
                length += at(&points[i]).distance(at(&points[i - 1]));
            }
            length
        })
        .collect()
}

/// The way a run of points heads at each: halfway between the ways in and out, or as at the point
/// before where it doesn't move on, or up.
fn headings(points: &[[f64; 4]]) -> Vec<DVec3> {
    let mut way = DVec3::Y;
    (0..points.len())
        .map(|i| {
            let (a, b) = (
                &points[i.saturating_sub(1)],
                &points[(i + 1).min(points.len() - 1)],
            );
            way = (at(b) - at(a)).try_normalize().unwrap_or(way);
            way
        })
        .collect()
}

/// The way a ribbon runs at each of its points, and the level way across it there, as at the point
/// before where it runs straight up or down, or east at its first.
fn frames(points: &[[f64; 4]]) -> Vec<(DVec3, DVec3)> {
    let mut across = DVec3::X;
    headings(points)
        .into_iter()
        .map(|along| {
            let level = along.z.hypot(along.x);
            if level > 0.05 {
                across = DVec3::new(along.z / level, 0.0, -along.x / level);
            }
            (along, across)
        })
        .collect()
}

/// The triangles of a grid of `corners`, `row` to a row, two a square: wound one way, or the other
/// when `flip`.
fn grid(corners: &[FlowCorner], row: usize, flip: bool) -> Vec<FlowCorner> {
    let rows = corners.len() / row;
    let mut out = Vec::with_capacity(rows.saturating_sub(1) * (row - 1) * 6);
    for r in 0..rows.saturating_sub(1) {
        for k in 0..row - 1 {
            let (p, q) = (r * row + k, (r + 1) * row + k);
            let tris = if flip {
                [p, p + 1, q, p + 1, q + 1, q]
            } else {
                [p, q, p + 1, p + 1, q, q + 1]
            };
            out.extend(tris.map(|i| corners[i]));
        }
    }
    out
}

/// A ribbon's triangles, its points cut into steps.
fn strip_corners(points: &[[f64; 4]], pace: Pace, seed: usize) -> Vec<FlowCorner> {
    if points.len() < 2 {
        return Vec::new();
    }
    let frames = frames(points);
    let lengths = lengths(points);
    let length = lengths.last().copied().filter(|&l| l > 0.0).unwrap_or(1.0);
    let widest = points.iter().map(|p| p[3]).fold(0.0, f64::max);
    let across = ((widest / STEP_FT[1]).ceil() as usize).clamp(1, MOST_ACROSS);
    let mut corners = Vec::new();
    for i in 0..points.len() - 1 {
        let (a, b) = (&points[i], &points[i + 1]);
        let steps = (((lengths[i + 1] - lengths[i]) / STEP_FT[0]).ceil() as usize).max(1);
        for step in usize::from(i > 0)..=steps {
            let t = step as f64 / steps as f64;
            let width = a[3] + (b[3] - a[3]) * t;
            let run = frames[i].0.lerp(frames[i + 1].0, t).normalize_or_zero();
            let side = frames[i].1.lerp(frames[i + 1].1, t).normalize_or_zero();
            let share = (lengths[i] + (lengths[i + 1] - lengths[i]) * t) / length;
            let (speed, seconds) = pace.along(share, length);
            for k in 0..=across {
                let u = k as f64 / across as f64;
                corners.push(FlowCorner {
                    at: at(a).lerp(at(b), t) + side * width * (u - 0.5),
                    normal: run.cross(side).normalize_or_zero(),
                    uv: [width * (u - 0.5), pace.speed * seconds],
                    speed: [pace.speed, 0.0],
                    around: 0.0,
                    mask: [share, (2.0 * u - 1.0).abs(), (speed / FAST_FT_S).min(1.0)],
                    seed,
                });
            }
        }
    }
    grid(&corners, across + 1, false)
}

/// A tube's triangles: a ring round each of its points, open at its ends, each turned as little as
/// it can from the ring before so it doesn't twist, the seam's corners twice so its pattern wraps.
fn tube_corners(points: &[[f64; 4]], pace: Pace, seed: usize) -> Vec<FlowCorner> {
    let lengths = lengths(points);
    let length = lengths.last().copied().filter(|&l| l > 0.0).unwrap_or(1.0);
    let around = TAU * points.iter().map(|p| p[3]).fold(0.0, f64::max);
    let [least, most] = TUBE_ROUND;
    let round = (around * TUBE_ROUND_PER_FT).ceil().clamp(least, most) as usize;
    let mut across = None;
    let mut corners = Vec::new();
    for (i, (p, run)) in points.iter().zip(headings(points)).enumerate() {
        let way = carried(across, run);
        across = Some(way);
        let side = run.cross(way);
        let share = lengths[i] / length;
        let (speed, seconds) = pace.along(share, length);
        for k in 0..=round {
            let turn = k as f64 / round as f64;
            let (sin, cos) = (turn * TAU).sin_cos();
            let out = way * cos + side * sin;
            corners.push(FlowCorner {
                at: at(p) + out * p[3],
                normal: out,
                uv: [turn, pace.speed * seconds],
                speed: [pace.speed, 0.0],
                around,
                mask: [share, 0.0, (speed / FAST_FT_S).min(1.0)],
                seed,
            });
        }
    }
    grid(&corners, round + 1, true)
}

/// A patch's triangles: rings out from its middle, the seam's corners twice so its pattern wraps.
fn patch_corners(Patch { radius, out, swirl }: Patch) -> Vec<FlowCorner> {
    if radius <= 0.0 {
        return Vec::new();
    }
    let around = TAU * radius;
    let mut corners = Vec::new();
    for ring in 0..=RINGS {
        let share = ring as f64 / RINGS as f64;
        for k in 0..=ROUND {
            let turn = k as f64 / ROUND as f64;
            let (sin, cos) = (turn * TAU).sin_cos();
            corners.push(FlowCorner {
                at: DVec3::new(cos, 0.0, -sin) * share * radius,
                normal: DVec3::Y,
                uv: [turn, share * radius],
                speed: [out, swirl / around],
                around,
                mask: [share, share, (out.abs() / FAST_FT_S).min(1.0)],
                seed: 0,
            });
        }
    }
    grid(&corners, ROUND + 1, false)
}
