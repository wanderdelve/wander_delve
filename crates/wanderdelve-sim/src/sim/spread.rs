//! Many runs of a setup, and what they come to.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{Run, Setup, Spikes, Threat, once};

/// Runs the setup on seeds first, first+1 and on, n times, side by side, in seed order.
pub fn many(s: &Setup, n: usize, first: u64) -> Result<Vec<Run>, String> {
    let results: Vec<Mutex<Option<Result<Run, String>>>> = (0..n).map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |p| p.get()).min(n);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let run = once(s, first + i as u64);
                    if let Ok(mut slot) = results[i].lock() {
                        *slot = Some(run);
                    }
                }
            });
        }
    });
    results
        .into_iter()
        .map(|r| {
            r.into_inner()
                .ok()
                .flatten()
                .unwrap_or_else(|| Err("a run never finished".into()))
        })
        .collect()
}

/// How a number came out over runs: its median, 10th and 90th percentiles, and worst.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Spread {
    pub median: f64,
    pub p10: f64,
    pub p90: f64,
    pub worst: f64,
}

impl Spread {
    /// The spread with each value times f, as 100 for shares in percent.
    pub fn scale(self, f: f64) -> Spread {
        Spread {
            median: self.median * f,
            p10: self.p10 * f,
            p90: self.p90 * f,
            worst: self.worst * f,
        }
    }
}

/// The spread of the values, the worst being the highest, or the lowest when low is worse.
pub fn spread_of(values: &[f64], low_is_worse: bool) -> Spread {
    if values.is_empty() {
        return Spread::default();
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    // Linear between the nearest ranks.
    let at = |q: f64| {
        let pos = q * (v.len() - 1) as f64;
        let lo = pos as usize;
        if lo + 1 >= v.len() {
            return v[v.len() - 1];
        }
        v[lo] + (pos - lo as f64) * (v[lo + 1] - v[lo])
    };
    let worst = if low_is_worse { v[0] } else { v[v.len() - 1] };
    Spread {
        median: at(0.5),
        p10: at(0.1),
        p90: at(0.9),
        worst,
    }
}

pub(super) fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

/// What a setup's runs come to.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub runs: usize,
    pub wins: usize,
    pub deaths: usize,
    pub fled: usize,
    pub timed_out: usize,
    pub engage: Spread,
    pub time_to_kill: Spread,
    pub health_lost: Spread,
    pub damage_taken: Spread,
    pub damage_dealt: Spread,
    pub dps: Spread,
    /// Each ability's median share of the damage dealt, by ability.
    pub share: BTreeMap<String, f64>,
    /// For setups of several units, every kill in every run; fighting, walking, recovering and
    /// rested are the median shares of each run's time.
    pub kills: Spread,
    pub kills_per_minute: Spread,
    pub kill_time: Spread,
    pub pulls: Spread,
    pub pulls_per_hour: Spread,
    pub fighting: f64,
    pub walking: f64,
    pub recovering: f64,
    pub rested: f64,
    /// Each character's medians, the setup's own first; the share of characters that died, of
    /// all in all runs; and a run's threat lost.
    pub members: Vec<MemberSummary>,
    pub member_deaths: f64,
    pub threat_losses: Spread,
    /// Each resource's spread of what was spent, by resource.
    pub spent: BTreeMap<String, Spread>,
    /// The spreads of the setup's own character's Spikes, and of its worst over its average,
    /// run by run.
    pub worst_5s: Spread,
    pub p95_in_5s: Spread,
    pub mean_in_5s: Spread,
    pub spikiness: Spread,
    /// The tank's threat over the runs that had any: its lead on the main target, the narrowest,
    /// the narrowest in the opening, its share on the other mobs, and healer pulls. The leads
    /// count low as worse.
    pub threat_runs: usize,
    pub main_lead: Spread,
    pub main_narrowest: Spread,
    pub opening_lead: Spread,
    pub others_share: Spread,
    pub healer_pulls: Spread,
}

/// One character's medians over runs, and how often it died.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberSummary {
    pub name: String,
    pub role: String,
    /// The share of runs it died in.
    pub died: f64,
    pub health_lost: f64,
    pub damage_dealt: f64,
    pub damage_taken: f64,
    pub healing: f64,
    /// The least share of its mana it had, or -1 without mana.
    pub lowest_mana: f64,
    /// Its Spikes' medians, and the median of its worst over its average.
    pub worst_5s: f64,
    pub mean_in_5s: f64,
    pub spikiness: f64,
}

/// Sums up each character over runs.
fn summarize_members(runs: &[Run]) -> Vec<MemberSummary> {
    let Some(first_run) = runs.first() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, first) in first_run.members.iter().enumerate() {
        let mine: Vec<_> = runs.iter().filter_map(|r| r.members.get(i)).collect();
        let of = |f: fn(&super::MemberRun) -> f64| mine.iter().map(|m| f(m)).collect::<Vec<_>>();
        let died = mine.iter().filter(|m| m.died).count();
        let spiky: Vec<f64> = mine
            .iter()
            .filter(|m| m.spikes.mean > 0.0)
            .map(|m| m.spikes.worst / m.spikes.mean)
            .collect();
        let mana: Vec<f64> = mine
            .iter()
            .filter_map(|m| {
                m.lowest_share
                    .get("mana")
                    .or(m.lowest_share.get("energy"))
                    .copied()
            })
            .collect();
        out.push(MemberSummary {
            name: first.name.clone(),
            role: first.role.clone(),
            died: died as f64 / runs.len() as f64,
            health_lost: spread_of(&of(|m| m.health_lost), false).median,
            damage_dealt: spread_of(&of(|m| m.damage_dealt), true).median,
            damage_taken: spread_of(&of(|m| m.damage_taken), false).median,
            healing: spread_of(&of(|m| m.healing), true).median,
            lowest_mana: if mana.is_empty() {
                -1.0
            } else {
                spread_of(&mana, true).median
            },
            worst_5s: spread_of(&of(|m| m.spikes.worst), false).median,
            mean_in_5s: spread_of(&of(|m| m.spikes.mean), false).median,
            spikiness: spread_of(&spiky, false).median,
        });
    }
    out
}

/// Sums up runs. Time to kill counts the runs that won.
pub fn summarize(runs: &[Run]) -> Summary {
    let mut sum = Summary {
        runs: runs.len(),
        ..Summary::default()
    };
    for r in runs {
        if r.won {
            sum.wins += 1;
        } else if r.died {
            sum.deaths += 1;
        } else if r.fled {
            sum.fled += 1;
        } else if r.timed_out {
            sum.timed_out += 1;
        }
    }
    let each = |of: &dyn Fn(&Run) -> Option<f64>| runs.iter().filter_map(of).collect::<Vec<_>>();
    // A value's spread over the runs, worst high; low has worst low.
    let spread = |of: fn(&Run) -> f64| spread_of(&each(&|r| Some(of(r))), false);
    let low = |of: fn(&Run) -> f64| spread_of(&each(&|r| Some(of(r))), true);
    sum.engage = spread(|r| r.engage);
    sum.time_to_kill = spread_of(&each(&|r| r.won.then_some(r.time_to_kill)), false);
    sum.dps = spread_of(&each(&|r| r.won.then_some(r.dps)), true);
    sum.health_lost = spread(|r| r.health_lost);
    sum.damage_taken = spread(|r| r.damage_taken);
    sum.damage_dealt = low(|r| r.damage_dealt);
    sum.kills = low(|r| r.kills as f64);
    sum.kills_per_minute = low(|r| r.kills_per_minute);
    sum.pulls = low(|r| r.pulls as f64);
    sum.pulls_per_hour = low(|r| r.pulls_per_hour);
    sum.threat_losses = spread(|r| r.threat_losses as f64);
    let kill_times: Vec<f64> = runs.iter().flat_map(|r| r.kill_times.iter().copied()).collect();
    sum.kill_time = spread_of(&kill_times, false);
    // The shares of each run's time.
    let time_share = |of: fn(&Run) -> f64| {
        spread_of(
            &each(&|r| {
                let all = r.fighting + r.walking + r.recovering;
                (all > 0.0).then(|| of(r) / all)
            }),
            false,
        )
        .median
    };
    sum.fighting = time_share(|r| r.fighting);
    sum.walking = time_share(|r| r.walking);
    sum.recovering = time_share(|r| r.recovering);
    sum.rested = time_share(|r| r.rested);
    let mut spent: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut shares: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let (mut deaths, mut members) = (0, 0);
    for r in runs {
        for (k, v) in &r.spent {
            spent.entry(k.clone()).or_default().push(*v);
        }
        if r.damage_dealt > 0.0 {
            for (k, v) in &r.by_ability {
                shares.entry(k.clone()).or_default().push(v / r.damage_dealt);
            }
        }
        deaths += r.deaths;
        members += r.members.len();
    }
    for (k, mut v) in shares {
        // Runs it did nothing with.
        v.resize(v.len().max(runs.len()), 0.0);
        sum.share.insert(k, spread_of(&v, false).median);
    }
    for (k, v) in spent {
        sum.spent.insert(k, spread_of(&v, false));
    }
    if members > 0 {
        sum.member_deaths = deaths as f64 / members as f64;
    }
    sum.members = summarize_members(runs);
    // The setup's own character's spikes.
    let own = |of: fn(&Spikes) -> Option<f64>| {
        spread_of(&each(&|r| r.members.first().and_then(|m| of(&m.spikes))), false)
    };
    sum.worst_5s = own(|s| Some(s.worst));
    sum.p95_in_5s = own(|s| Some(s.p95));
    sum.mean_in_5s = own(|s| Some(s.mean));
    sum.spikiness = own(|s| (s.mean > 0.0).then(|| s.worst / s.mean));
    // The tank's threat, over the runs that sampled it.
    let threat = |low_is_worse: bool, of: fn(&Threat) -> Option<f64>| {
        spread_of(
            &each(&|r| if r.threat.sampled { of(&r.threat) } else { None }),
            low_is_worse,
        )
    };
    sum.threat_runs = runs.iter().filter(|r| r.threat.sampled).count();
    sum.main_lead = threat(true, |t| Some(t.main_lead));
    sum.main_narrowest = threat(true, |t| Some(t.main_narrowest));
    sum.opening_lead = threat(true, |t| Some(t.opening));
    sum.others_share = threat(false, |t| t.has_others.then_some(t.others));
    sum.healer_pulls = threat(false, |t| Some(t.healer_pulls as f64));
    sum
}
