//! Stat weights: what a point of each stat is worth to a character, found as scale factors are.
//! Run the fight, run it again on the same seeds with a little more of one stat, and divide the
//! gain by how much was added. The same seeds give the same dice to start with, so most of the
//! noise falls out of the differences, and the error comes from how those differences spread.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use wanderdelve_rules::combat::rating_per_point;
use wanderdelve_rules::items::SECONDARIES;

use super::extra::main_weapon;
use super::spread::mean;
use super::{Member, Run, Setup, WEAPON_DAMAGE, many};

/// The stats weighed, the secondaries first.
pub const WEIGHTED_STATS: &[&str] = &[
    "critRating",
    "hasteRating",
    "masteryRating",
    "versatilityRating",
    "primary",
    WEAPON_DAMAGE,
];

/// Whether a weighed stat is one of the secondaries the targets judge.
pub fn secondary(stat: &str) -> bool {
    SECONDARIES.contains(&stat)
}

/// What a point of one stat is worth.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Weight {
    pub stat: String,
    /// How much of it the runs added, the gain in the measure for each point, and the 95%
    /// half-width of that. relative is per_point over the primary stat's.
    pub added: f64,
    pub per_point: f64,
    pub error: f64,
    pub relative: f64,
    /// How much more of each resource the character spent a second for each point, which shows
    /// haste speeding its resource too where it does.
    pub spent: BTreeMap<String, f64>,
}

/// The stat weights for a setup's own character.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Weights {
    /// What's weighed: "dps", or "hps" for a healer; base its mean over the plain runs.
    pub measure: String,
    pub base: f64,
    pub runs: usize,
    pub stats: Vec<Weight>,
    /// The secondaries' errors are too wide against how far apart they are to trust their
    /// order: more runs are needed.
    pub unclear: bool,
}

/// How many points of each stat the runs add by default, in points of what the ratings feed
/// (10% crit, for crit rating), and the same budget of the primary stat. Weapon damage gets 10%
/// of the weapon's damage a second.
pub const WEIGHTS_DELTA: f64 = 10.0;

/// The most times the worst secondary the best may be worth (docs/balance.md).
pub const WEIGHTS_SPREAD: f64 = 1.5;

/// Works out the stat weights for s's own character, over runs seeds from first, adding delta
/// points of each stat (WEIGHTS_DELTA when 0).
pub fn weigh(s: &Setup, runs: usize, first: u64, delta: f64) -> Result<Weights, String> {
    let delta = if delta == 0.0 { WEIGHTS_DELTA } else { delta };
    let members = s.members()?;
    let me = &members[0];
    let measure = if me.role == "healer" { "hps" } else { "dps" };
    let mut out = Weights {
        measure: measure.into(),
        runs,
        ..Weights::default()
    };
    let base = many(s, runs, first)?;
    out.base = mean(&measures(&base, measure));
    let rating = delta * rating_per_point(s.level.max(1));
    for stat in WEIGHTED_STATS {
        let mut added = rating;
        if *stat == WEAPON_DAMAGE {
            added = delta / 100.0 * weapon_dps(s, me);
            if added == 0.0 {
                continue; // a caster's weapon gives spell power, which the primary stat weighs
            }
        }
        let mut more = s.clone();
        *more.extra.entry(stat.to_string()).or_default() += added;
        let runs_more = many(&more, runs, first)?;
        let diffs = paired_diffs(&measures(&runs_more, measure), &measures(&base, measure));
        let mut w = Weight {
            stat: stat.to_string(),
            added,
            per_point: mean(&diffs) / added,
            error: 1.96 * std_dev(&diffs) / (diffs.len() as f64).sqrt() / added,
            ..Weight::default()
        };
        for r in resources(&base, &runs_more) {
            let d = paired_diffs(&spent_rate(&runs_more, &r), &spent_rate(&base, &r));
            w.spent.insert(r, mean(&d) / added);
        }
        out.stats.push(w);
    }
    let primary = out
        .stats
        .iter()
        .find(|w| w.stat == "primary")
        .map_or(0.0, |w| w.per_point);
    if primary != 0.0 {
        for w in &mut out.stats {
            w.relative = w.per_point / primary;
        }
    }
    out.unclear = unclear(&out.stats);
    Ok(out)
}

impl Weights {
    /// The secondaries' best and worst, and how many times the worst the best is worth
    /// (infinite when the worst is worth nothing or less), for WEIGHTS_SPREAD.
    pub fn spread(&self) -> (String, String, f64) {
        let sec: Vec<&Weight> = self.stats.iter().filter(|w| secondary(&w.stat)).collect();
        let hi = sec
            .iter()
            .copied()
            .reduce(|a, b| if b.per_point > a.per_point { b } else { a });
        let lo = sec
            .iter()
            .copied()
            .reduce(|a, b| if b.per_point < a.per_point { b } else { a });
        let (Some(hi), Some(lo)) = (hi, lo) else {
            return (String::new(), String::new(), f64::NAN);
        };
        let ratio = if lo.per_point <= 0.0 {
            f64::INFINITY
        } else {
            hi.per_point / lo.per_point
        };
        (hi.stat.clone(), lo.stat.clone(), ratio)
    }
}

/// Whether the secondaries' order can't be trusted: two next to each other in it are closer
/// than their errors together (each a 95% half-width, so about two standard errors apart).
fn unclear(ws: &[Weight]) -> bool {
    let mut sec: Vec<&Weight> = ws.iter().filter(|w| secondary(&w.stat)).collect();
    sec.sort_by(|a, b| b.per_point.total_cmp(&a.per_point));
    sec.windows(2)
        .any(|p| p[0].per_point - p[1].per_point < p[0].error.hypot(p[1].error))
}

/// The damage a second of the character's main weapon, or 0 for none or a caster's.
fn weapon_dps(s: &Setup, m: &Member) -> f64 {
    let mut gear = s.gear_of(m);
    main_weapon(&mut gear).map_or(0.0, |w| {
        let hit = w.weapon_hit();
        (hit.min + hit.max) / 2.0 / hit.speed
    })
}

/// Each run's measure for its own character, by the seconds from engaging.
fn measures(runs: &[Run], measure: &str) -> Vec<f64> {
    runs.iter()
        .map(|r| match r.members.first() {
            Some(me) if r.time_to_kill > 0.0 => {
                let n = if measure == "hps" {
                    me.healing
                } else {
                    me.damage_dealt
                };
                n / r.time_to_kill
            }
            _ => 0.0,
        })
        .collect()
}

fn spent_rate(runs: &[Run], resource: &str) -> Vec<f64> {
    runs.iter()
        .map(|r| {
            if r.time_to_kill > 0.0 {
                r.spent.get(resource).copied().unwrap_or(0.0) / r.time_to_kill
            } else {
                0.0
            }
        })
        .collect()
}

fn resources(a: &[Run], b: &[Run]) -> BTreeSet<String> {
    a.iter().chain(b).flat_map(|r| r.spent.keys().cloned()).collect()
}

fn paired_diffs(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}

fn std_dev(xs: &[f64]) -> f64 {
    if xs.len() < 2 {
        return 0.0;
    }
    let m = mean(xs);
    (xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (xs.len() - 1) as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(stat: &str, per_point: f64, error: f64) -> Weight {
        Weight {
            stat: stat.into(),
            per_point,
            error,
            ..Weight::default()
        }
    }

    #[test]
    fn weights_are_unclear_when_their_errors_swamp_them() {
        let sure = [
            w("critRating", 1.0, 0.05),
            w("hasteRating", 0.6, 0.05),
            w("primary", 2.0, 5.0),
        ];
        assert!(
            !unclear(&sure),
            "errors well under the gap are clear, whatever the primary's"
        );
        assert!(unclear(&[w("critRating", 1.0, 0.3), w("hasteRating", 0.8, 0.05)]));
        assert!(
            unclear(&[
                w("critRating", 1.0, 0.01),
                w("hasteRating", 0.5, 0.01),
                w("versatilityRating", 0.49, 0.01)
            ]),
            "any close pair is unclear, not just the ends"
        );
        assert!(unclear(&[w("critRating", 1.0, 0.2), w("hasteRating", 1.0, 0.2)]));
        assert!(!unclear(&[]), "no secondaries is nothing to be unsure of");
    }

    #[test]
    fn paired_statistics() {
        assert_eq!(paired_diffs(&[3.0, 5.0, 7.0], &[1.0, 1.0]), [2.0, 4.0]);
        assert_eq!(mean(&[]), 0.0);
        assert_eq!(std_dev(&[1.0]), 0.0);
        assert!((std_dev(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]) - 2.138).abs() < 0.001);
    }

    #[test]
    fn the_secondaries_spread() {
        let mut ws = Weights {
            stats: vec![
                w("critRating", 3.0, 0.0),
                w("hasteRating", 2.0, 0.0),
                w("primary", 9.0, 0.0),
            ],
            ..Weights::default()
        };
        assert_eq!(ws.spread(), ("critRating".into(), "hasteRating".into(), 1.5));
        ws.stats[1].per_point = 0.0;
        assert!(
            ws.spread().2.is_infinite(),
            "a worthless worst is infinitely spread"
        );
        assert!(Weights::default().spread().2.is_nan());
    }
}
