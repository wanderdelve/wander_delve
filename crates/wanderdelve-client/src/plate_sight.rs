//! Which nameplates rock hides: a unit down in a cave from someone on the ground over it, or the
//! other way, or in another cave. Only the ground's and caves' rock counts, so plates don't flash
//! as units pass trees, posts or buildings, and a line is looked along only when one end is under
//! the ground, so plates out in the open cost nothing. It looks again a few times a second.

use std::collections::{BTreeMap, BTreeSet};

use wanderdelve_ground::Ground;

use crate::scene::Scene;

/// How often it looks again, in seconds.
const EVERY_SECS: f64 = 0.25;
/// How far under the ground's top a point has to be to be under it, in feet.
const UNDER_FT: f64 = 1.0;
/// Where a line ends on a unit, over its feet.
const CHEST_FT: f64 = wanderdelve_ground::SIGHT_CHEST_FT;

/// The plates rock hides, as last looked.
#[derive(Debug, Default)]
pub struct PlateSight {
    hidden: BTreeSet<i64>,
    looked: Option<f64>,
}

impl PlateSight {
    /// The units whose plates rock hides.
    pub fn hidden(&self) -> &BTreeSet<i64> {
        &self.hidden
    }

    /// Looks again from the camera at `eye`, if it's time, at each unit near enough for a plate
    /// but the one you've targeted, which keeps its plate.
    pub fn look(&mut self, ground: &Ground, scene: &Scene, eye: [f64; 3], now: f64) {
        if self.looked.is_some_and(|at| now - at < EVERY_SECS) {
            return;
        }
        self.looked = Some(now);
        let target = scene.you.as_ref().map(|you| you.target).filter(|t| *t != 0);
        let eye_under = under(ground, eye);
        let units: BTreeMap<i64, [f64; 3]> = scene
            .near
            .values()
            .filter(|c| Some(c.id) != target)
            .map(|c| (c.id, scene.shown_at(c)))
            .filter(|(_, at)| distance(*at, eye) <= f64::from(crate::hud::PLATE_FT))
            .collect();
        self.hidden = units
            .into_iter()
            .filter(|(_, at)| {
                (eye_under || under(ground, *at))
                    && ground
                        .rock_between(eye, [at[0], at[1] + CHEST_FT, at[2]])
                        .unwrap_or(false)
            })
            .map(|(id, _)| id)
            .collect();
    }
}

/// Whether `at` is under the ground's top, in a cave or the rock round it.
fn under(ground: &Ground, at: [f64; 3]) -> bool {
    ground
        .height_at(at[0], at[2])
        .ok()
        .flatten()
        .is_some_and(|top| at[1] < top - UNDER_FT)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
#[path = "plate_sight_tests.rs"]
mod tests;
