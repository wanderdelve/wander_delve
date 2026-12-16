//! Channels dug along a line for water to follow, planned over the whole line first and then dug at
//! once; a port of the old browser editor's `channelDig.js`. The ground's never raised, and the banks
//! rise a foot for each foot out from the floor's edge, 45°, so they can be walked.

use std::collections::HashMap;

use serde::Serialize;
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::Corner;

use crate::draft::{Draft, cell_at};
use crate::wetting::Point;

/// How far apart a channel's floor is planned along its line, feet.
const SPACING_FT: f64 = CELL_FT / 2.0;
/// How far under the water a channel's floor starts where it starts in some, feet.
const IN_WATER_FT: f64 = 2.0;

/// A place along a channel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Stop {
    pub at: Point,
    /// Its floor's height, feet.
    pub floor: f64,
    /// How far its floor's under the ground, feet.
    pub cut: f64,
}

/// A channel before it's dug, from upstream down; where it's off the ground is left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Channel {
    pub stops: Vec<Stop>,
}

impl Channel {
    /// One whose floor follows the ground down `depth` ft under it, runs level through rises, and
    /// never climbs, so water along it never pools in it.
    pub fn following(draft: &Draft, points: &[Point], depth: f64) -> Channel {
        let mut floor: Option<f64> = None;
        Channel::along(draft, points, |at, ground| {
            let level = draft.wet(cell_at(at)).map(|w| f64::from(w.level) / 4.0);
            let water = level.filter(|l| *l > ground);
            let now = match (floor, water) {
                (None, Some(level)) => level - IN_WATER_FT,
                (None, None) => ground - depth,
                (Some(f), Some(_)) => f,
                (Some(f), None) => f.min(ground - depth),
            };
            floor = Some(now);
            now
        })
    }

    /// One whose floor is level, at `floor` ft.
    pub fn level(draft: &Draft, points: &[Point], floor: f64) -> Channel {
        Channel::along(draft, points, |_, _| floor)
    }

    fn along(draft: &Draft, points: &[Point], mut floor: impl FnMut(Point, f64) -> f64) -> Channel {
        let mut spots: Vec<Point> = points.first().copied().into_iter().collect();
        for w in points.windows(2) {
            let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let steps = (dx.hypot(dz) / SPACING_FT).ceil() as usize;
            spots.extend((1..=steps).map(|n| {
                let t = n as f64 / steps as f64;
                [w[0][0] + dx * t, w[0][1] + dz * t]
            }));
        }
        let stops = spots
            .into_iter()
            .filter_map(|at| {
                let ground = draft.height_at(at)?;
                let floor = floor(at, ground);
                Some(Stop {
                    at,
                    floor,
                    cut: ground - floor,
                })
            })
            .collect();
        Channel { stops }
    }

    /// Where it cuts deepest, if it has any stops.
    pub fn deepest(&self) -> Option<Stop> {
        self.stops.iter().copied().max_by(|a, b| a.cut.total_cmp(&b.cut))
    }

    /// Refuses one that cuts deeper than `most` ft.
    pub fn check(&self, most: f64) -> Result<(), String> {
        match self.deepest() {
            None => Err("there's no ground along the line".into()),
            Some(s) if s.cut > most => Err(format!(
                "it would cut {} ft under the ground at {},{}, past {most} ft: lead it round the rise there",
                s.cut.round(),
                s.at[0].round(),
                s.at[1].round()
            )),
            Some(_) => Ok(()),
        }
    }

    /// Digs it `width` ft wide: each corner near it down to the lowest its floor and banks reach
    /// there.
    pub fn dig(&self, draft: &mut Draft, width: f64) {
        let half = width / 2.0;
        let mut lowest: HashMap<Corner, f64> = HashMap::new();
        for s in &self.stops {
            // To where a bank meets ground rising 1 in 2 across it.
            let reach = half + s.cut.max(0.0) * 2.0 + CELL_FT;
            let span =
                |v: f64| ((v - reach) / CELL_FT).ceil() as i64..=((v + reach) / CELL_FT).floor() as i64;
            for gz in span(s.at[1]) {
                for gx in span(s.at[0]) {
                    let away = (gx as f64 * CELL_FT - s.at[0]).hypot(gz as f64 * CELL_FT - s.at[1]);
                    let to = s.floor + (away - half).max(0.0);
                    let low = lowest.entry((gx, gz)).or_insert(f64::INFINITY);
                    *low = low.min(to);
                }
            }
        }
        for (at, to) in lowest {
            let to = (to * 4.0).round() as i32;
            if draft.height(at).is_some_and(|now| to < now) {
                draft.set_height(at, to);
            }
        }
    }
}
