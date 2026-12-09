//! Threat margins: not just whether a tank lost a mob, but how close it came, for the threat
//! rules in docs/class-design.md. Sampled every quarter second something's fighting, with a tank
//! in the group.

use std::collections::BTreeMap;

use serde::Serialize;

use wanderdelve_server::game::sim::SimUnit;

/// How long from engaging counts as the opening.
pub const OPENING_SECONDS: f64 = 5.0;

/// How a run's tank did on threat. A lead is the tank's threat over the top damage dealer's on
/// the same mob, less one: 0.5 is half as much again, and under 0 is behind.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Threat {
    /// Whether there was a tank and a damage dealer to compare.
    pub sampled: bool,
    /// The tank's average lead on the main target (the mob the damage dealers have the most
    /// threat on), its narrowest, and its narrowest in the first OPENING_SECONDS.
    pub main_lead: f64,
    pub main_narrowest: f64,
    pub opening: f64,
    /// The tank's threat on each other mob fighting, as a share of the top damage dealer's on the
    /// main target, averaged over mobs and time: about 0.15 to 0.8 by the rules. has_others says
    /// there were any.
    pub others: f64,
    pub has_others: bool,
    /// How many times a mob on a tank turned on a healer.
    pub healer_pulls: usize,
}

#[derive(Default)]
pub(super) struct ThreatTally {
    lead_sum: f64,
    lead_n: usize,
    narrowest: f64,
    opening: f64,
    others_sum: f64,
    others_n: usize,
    began: bool,
}

impl ThreatTally {
    /// Looks at each fighting mob's threat table once, engaged at when the group first hit.
    pub fn sample(
        &mut self,
        tanks: &[i64],
        dealers: &[i64],
        engaged: Option<f64>,
        mobs: &[SimUnit],
        now: f64,
    ) {
        if tanks.is_empty() || dealers.is_empty() {
            return;
        }
        if !self.began {
            (self.began, self.narrowest, self.opening) = (true, f64::INFINITY, f64::INFINITY);
        }
        // The main target is the mob the damage dealers have the most threat on.
        let mut main: Option<&SimUnit> = None;
        let mut top = 0.0;
        for m in mobs.iter().filter(|m| m.fighting && !m.dead) {
            let d = most(&m.threat, dealers);
            if d > top {
                (main, top) = (Some(m), d);
            }
        }
        let Some(main) = main else {
            return;
        };
        let lead = most(&main.threat, tanks) / top - 1.0;
        self.lead_sum += lead;
        self.lead_n += 1;
        self.narrowest = self.narrowest.min(lead);
        if engaged.is_some_and(|at| now - at <= OPENING_SECONDS) {
            self.opening = self.opening.min(lead);
        }
        for m in mobs.iter().filter(|m| m.id != main.id && m.fighting && !m.dead) {
            self.others_sum += most(&m.threat, tanks) / top;
            self.others_n += 1;
        }
    }

    pub fn finish(&self, out: &mut Threat) {
        if self.lead_n == 0 {
            return;
        }
        out.sampled = true;
        out.main_lead = self.lead_sum / self.lead_n as f64;
        out.main_narrowest = self.narrowest;
        // No sample fell in the opening.
        out.opening = if self.opening.is_infinite() {
            self.narrowest
        } else {
            self.opening
        };
        if self.others_n > 0 {
            (out.others, out.has_others) = (self.others_sum / self.others_n as f64, true);
        }
    }
}

/// The most threat any of ids has on a table.
fn most(table: &BTreeMap<i64, f64>, ids: &[i64]) -> f64 {
    ids.iter()
        .map(|id| table.get(id).copied().unwrap_or(0.0))
        .fold(0.0, f64::max)
}
