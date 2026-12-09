//! A flight's or ramp's parts by its shape, as client/src/world/structures/slopes.js has them:
//! straight flights as slopes, a switchback's landing and a spiral's steps as flat slabs, the
//! footprint cut out of the upper floor, and the exits where you step off onto it.

use std::f64::consts::PI;

use super::plan::{StructureConnection, StructureFloor};
use super::{STRUCTURE_THICKNESS_FT, strip};

/// A spiral's footprint's sides, and its steps' arcs for a whole turn, as CIRCLE_SIDES.
const CIRCLE_SIDES: f64 = 48.0;
/// About how tall a stair's steps are, as slabs.js's STEP_FT.
const STAIR_STEP_FT: f64 = 0.6;
/// How high each of a spiral ramp's steps rises, as RAMP_STEP_FT.
const RAMP_STEP_FT: f64 = 0.25;

#[derive(Debug, Clone)]
pub(super) struct SlopeFlight {
    pub(super) foot: [f64; 2],
    pub(super) head: [f64; 2],
    pub(super) width: f64,
    pub(super) low: f64,
    pub(super) rise: f64,
}

#[derive(Debug, Clone)]
pub(super) struct SlopeStep {
    pub(super) outline: Vec<Vec<f64>>,
    pub(super) top: f64,
    pub(super) bottom: f64,
}

#[derive(Debug, Clone, Default)]
pub(super) struct SlopeShape {
    pub(super) flights: Vec<SlopeFlight>,
    pub(super) steps: Vec<SlopeStep>,
    pub(super) footprint: Vec<Vec<f64>>,
    pub(super) exits: Vec<[[f64; 2]; 2]>,
}

pub(super) fn slope_parts(
    c: &StructureConnection,
    lower: &StructureFloor,
    upper: &StructureFloor,
) -> SlopeShape {
    let rise = upper.y - lower.y;
    match c.shape.as_str() {
        "switchback" => {
            let mid = [(c.foot[0] + c.head[0]) / 2.0, (c.foot[1] + c.head[1]) / 2.0];
            let far = (c.landing[0] - mid[0]).hypot(c.landing[1] - mid[1]);
            let u = [(c.landing[0] - mid[0]) / far, (c.landing[1] - mid[1]) / far];
            let side = [-u[1], u[0]];
            let across = |p: [f64; 2]| (p[0] - mid[0]) * side[0] + (p[1] - mid[1]) * side[1];
            let at = |a: f64, t: f64| [mid[0] + side[0] * a + u[0] * t, mid[1] + side[1] * a + u[1] * t];
            let (af, ah) = (across(c.foot), across(c.head));
            let run = far - c.width;
            let (lo, hi) = (af.min(ah) - c.width / 2.0, af.max(ah) + c.width / 2.0);
            let y = lower.y + rise / 2.0;
            let pts = |ps: &[[f64; 2]]| ps.iter().map(|p| vec![p[0], p[1]]).collect::<Vec<_>>();
            SlopeShape {
                flights: vec![
                    SlopeFlight {
                        foot: at(af, 0.0),
                        head: at(af, run),
                        width: c.width,
                        low: lower.y,
                        rise: rise / 2.0,
                    },
                    SlopeFlight {
                        foot: at(ah, run),
                        head: at(ah, 0.0),
                        width: c.width,
                        low: y,
                        rise: rise / 2.0,
                    },
                ],
                steps: vec![SlopeStep {
                    outline: pts(&[at(lo, run), at(hi, run), at(hi, far), at(lo, far)]),
                    top: y,
                    bottom: y - STRUCTURE_THICKNESS_FT,
                }],
                footprint: pts(&[at(lo, 0.0), at(hi, 0.0), at(hi, far), at(lo, far)]),
                exits: vec![[at(ah - c.width / 2.0, 0.0), at(ah + c.width / 2.0, 0.0)]],
            }
        }
        "spiral" => {
            let step = if c.kind == "ramp" {
                RAMP_STEP_FT
            } else {
                STAIR_STEP_FT
            };
            let mut count = c.steps;
            if count == 0 {
                count = 1f64.max((rise / step).round()) as i64;
            }
            let (a0, turn) = (c.start * PI / 4.0, c.sweep * PI / 4.0);
            let point = |a: f64, r: f64| vec![c.centre[0] + r * a.cos(), c.centre[1] + r * a.sin()];
            let angles = |t0: f64, t1: f64| {
                let runs =
                    1f64.max((turn.abs() * (t1 - t0) * CIRCLE_SIDES / (2.0 * PI) - 1e-9).ceil()) as i64;
                (0..=runs)
                    .map(|k| a0 + turn * (t0 + (t1 - t0) * k as f64 / runs as f64))
                    .collect::<Vec<_>>()
            };
            let mut shape = SlopeShape::default();
            let n = count as f64;
            for k in 0..count {
                let around = angles(k as f64 / n, (k + 1) as f64 / n);
                let mut outline: Vec<Vec<f64>> = around.iter().map(|&a| point(a, c.outer)).collect();
                if c.inner > 0.0 {
                    outline.extend(around.iter().rev().map(|&a| point(a, c.inner)));
                } else {
                    outline.push(vec![c.centre[0], c.centre[1]]);
                }
                shape.steps.push(SlopeStep {
                    outline,
                    top: lower.y + rise * (k + 1) as f64 / n,
                    bottom: lower.y + rise * k as f64 / n - STRUCTURE_THICKNESS_FT,
                });
            }
            // The hole is the sector its last turn climbs through, short of a whole turn by a step's
            // wedge, so the floor past its top step is there to step off onto, forward across its
            // edge.
            let end = a0 + turn;
            let span = turn.abs().min(2.0 * PI - turn.abs() / n).copysign(turn);
            let runs = 1f64.max((span.abs() * CIRCLE_SIDES / (2.0 * PI) - 1e-9).ceil()) as i64;
            shape.footprint.push(vec![c.centre[0], c.centre[1]]);
            for k in 0..=runs {
                shape
                    .footprint
                    .push(point(end - span + span * k as f64 / runs as f64, c.outer));
            }
            let (a, b) = (point(end, c.inner), point(end, c.outer));
            shape.exits = vec![[[a[0], a[1]], [b[0], b[1]]]];
            shape
        }
        _ => {
            let s = strip(c.foot, c.head, c.width);
            let exits = vec![[[s[1][0], s[1][1]], [s[2][0], s[2][1]]]];
            SlopeShape {
                flights: vec![SlopeFlight {
                    foot: c.foot,
                    head: c.head,
                    width: c.width,
                    low: lower.y,
                    rise,
                }],
                steps: Vec::new(),
                footprint: s,
                exits,
            }
        }
    }
}
