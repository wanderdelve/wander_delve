//! A run's characters, their bots, and what the run comes to across them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use wanderdelve_combat::typical::Typical;
use wanderdelve_protocol::messages::ServerMessage;
use wanderdelve_rules::combat::Class;
use wanderdelve_rules::items::Item;
use wanderdelve_server::game::sim::{SimConn, SimUnit};

use super::spread::mean;
use super::threat::ThreatTally;
use super::{Run, Setup};
use wanderdelve_bots::{Config as BotConfig, Runner};

/// Another character in a group sim, beside the setup's own. A field left blank is the setup's
/// character's.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Member {
    pub name: String,
    pub class: String,
    pub level: i64,
    pub specialization: String,
    pub talents: BTreeMap<String, String>,
    pub gear: Option<Vec<Item>>,
    pub typical: Option<Typical>,
    /// How its bot plays: "tank", "healer", "damage", or "" for on its own (bot::Fight).
    pub role: String,
    pub bot: BotConfig,
    pub sloppiness: String,
    pub bags: BTreeMap<String, i64>,
    /// Stats added to what it wears, as the setup's.
    pub extra: BTreeMap<String, f64>,
    #[serde(skip)]
    pub(crate) class_def: Option<Arc<Class>>,
}

impl Setup {
    /// The characters a setup plays: its own, then its group's.
    pub(super) fn members(&self) -> Result<Vec<Member>, String> {
        let own = Member {
            name: or(&self.name, "Simbot"),
            class: self.class.clone(),
            level: self.level.max(1),
            specialization: self.specialization.clone(),
            talents: self.talents.clone(),
            gear: self.gear.clone(),
            typical: Some(self.typical.clone()),
            role: self.role.clone(),
            bot: self.bot.clone(),
            sloppiness: self.sloppiness.clone(),
            bags: self.bags.clone(),
            extra: self.extra.clone(),
            class_def: None,
        };
        let mut all = vec![own];
        for (i, m) in self.group.iter().enumerate() {
            let mut m = m.clone();
            m.name = or(&m.name, &format!("Simbot{}", i + 2));
            m.class = or(&m.class, &self.class);
            if m.level == 0 {
                m.level = all[0].level;
            }
            if m.typical.is_none() {
                m.typical = Some(self.typical.clone());
            }
            m.sloppiness = or(&m.sloppiness, &self.sloppiness);
            all.push(m);
        }
        for m in &mut all {
            m.class_def = self.world.classes.iter().find(|c| c.id == m.class).cloned();
            if m.class_def.is_none() {
                return Err(format!("the world has no class {:?}", m.class));
            }
        }
        Ok(all)
    }

    /// The setup with its damage dealers (role "damage", or none) in typical gear this many item
    /// levels over what they'd wear, for the threat rule that an equal-gear damage dealer never
    /// pulls from the tank and one a tier ahead can. Those in their own gear keep it.
    pub fn with_damage_gear(&self, levels: i64) -> Setup {
        let dealer = |role: &str| role == "damage" || role.is_empty();
        let mut out = self.clone();
        if dealer(&self.role) && self.gear.is_none() {
            out.typical.levels += levels;
        }
        for m in &mut out.group {
            if !dealer(&m.role) || m.gear.is_some() {
                continue;
            }
            let mut t = m.typical.clone().unwrap_or_else(|| self.typical.clone());
            t.levels += levels;
            m.typical = Some(t);
        }
        out
    }
}

impl Member {
    /// The character's class's main primary stat, or "" for none.
    pub(super) fn primary(&self) -> String {
        self.class_def
            .as_ref()
            .and_then(|c| c.primary_stats.first().cloned())
            .unwrap_or_default()
    }
}

fn or(s: &str, fallback: &str) -> String {
    if s.is_empty() { fallback } else { s }.to_string()
}

/// How one character in a run did.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberRun {
    pub name: String,
    pub class: String,
    pub role: String,
    pub died: bool,
    /// The most of its health it was down, as a share of its most.
    pub health_lost: f64,
    pub damage_taken: f64,
    pub damage_dealt: f64,
    pub healing: f64,
    pub by_ability: BTreeMap<String, f64>,
    /// What it had of each resource at the start and end, and spent in all, and the least share
    /// of its most of each it had.
    pub start: BTreeMap<String, f64>,
    pub end: BTreeMap<String, f64>,
    pub spent: BTreeMap<String, f64>,
    pub lowest_share: BTreeMap<String, f64>,
    /// How its damage taken came in 5 s windows, as shares of its most health.
    pub spikes: Spikes,
}

/// How spiky damage taken is: the damage in each 5 s window, sliding along every quarter second
/// something was fighting the group, as a share of most health. worst is the worst window, p95
/// the 95th percentile, and mean the average, so worst over mean is how spiky it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Spikes {
    pub worst: f64,
    pub p95: f64,
    pub mean: f64,
}

/// The seconds each window of damage taken spans.
pub const SPIKE_WINDOW: f64 = 5.0;
/// How often a window starts while something's fighting.
const SPIKE_STEP: f64 = 0.25;

/// A character in a run, with its bot.
pub(super) struct Bot {
    pub runner: Runner,
    pub conn: Option<SimConn>,
    pub tally: Tally,
}

impl Bot {
    pub fn fled(&mut self) -> usize {
        self.runner.strategy.fight().map_or(0, |f| f.fled)
    }
}

/// What a run comes to across its characters.
pub(super) struct Group {
    pub bots: Vec<Bot>,
    pub engaged: bool,
    pub engaged_at: f64,
    /// When the last creature died.
    died_at: f64,
    pub mobs_dead: bool,
    /// Something's fighting one of the characters.
    pub fought: bool,
    /// When each creature began fighting.
    fights_from: BTreeMap<i64, f64>,
    /// When each window of damage taken starts (Spikes).
    windows: Vec<f64>,
    threat: ThreatTally,
    dead: BTreeSet<i64>,
    /// Whom each creature fighting was last after.
    targets: BTreeMap<i64, i64>,
    /// The creatures of each pull, by its pack, or alone by id.
    pulls: Option<BTreeMap<String, Vec<i64>>>,
    /// Each creature's pack, in the order they're placed.
    packs: Vec<String>,
    looked_at: f64,
    pub now: f64,
}

impl Group {
    pub fn new(packs: Vec<String>) -> Group {
        Group {
            bots: Vec::new(),
            engaged: false,
            engaged_at: 0.0,
            died_at: 0.0,
            mobs_dead: false,
            fought: false,
            fights_from: BTreeMap::new(),
            windows: Vec::new(),
            threat: ThreatTally::default(),
            dead: BTreeSet::new(),
            targets: BTreeMap::new(),
            pulls: None,
            packs,
            looked_at: 0.0,
            now: 0.0,
        }
    }

    /// Whether each bot is resting between fights, alive.
    pub fn resting(&mut self) -> Vec<bool> {
        self.bots
            .iter_mut()
            .map(|b| {
                let died = b.tally.member.died;
                b.runner.strategy.fight().is_some_and(|f| f.is_resting()) && !died
            })
            .collect()
    }

    /// The ids of the characters playing a role; "damage" takes in those with none.
    pub fn of_role(&self, role: &str) -> Vec<i64> {
        self.bots
            .iter()
            .filter(|b| {
                let r = &b.tally.member.role;
                r == role || (role == "damage" && r.is_empty())
            })
            .map(|b| b.tally.me)
            .collect()
    }

    /// The first tank's tally, or the setup's own character's with no tank.
    fn tank(&self) -> Option<&Tally> {
        self.bots
            .iter()
            .find(|b| b.tally.member.role == "tank")
            .or(self.bots.first())
            .map(|b| &b.tally)
    }

    /// How long the tank would last from full at the damage it took in each stretch between
    /// kills, from the first hit to the run's end, 0 for a stretch it took nothing in.
    fn unhealed(&self, run: &Run, end: f64) -> Vec<f64> {
        let Some(t) = self.tank() else {
            return Vec::new();
        };
        if !self.engaged || t.most <= 0.0 {
            return Vec::new();
        }
        let mut marks = vec![self.engaged_at];
        marks.extend(run.killed_at.iter().map(|at| self.engaged_at + at));
        if end > *marks.last().unwrap_or(&0.0) {
            marks.push(end);
        }
        marks
            .windows(2)
            .map(|w| {
                let (from, to) = (w[0], w[1]);
                let taken: f64 = t
                    .hits
                    .iter()
                    .filter(|h| h.0 >= from && h.0 < to)
                    .map(|h| h.1)
                    .sum();
                if to <= from || taken <= 0.0 {
                    0.0
                } else {
                    t.most / (taken / (to - from))
                }
            })
            .collect()
    }

    pub fn all_dead(&self) -> bool {
        self.bots.iter().all(|b| b.tally.member.died)
    }

    pub fn stopped(&mut self) -> bool {
        self.bots.iter_mut().any(|b| {
            let Some(conn) = b.conn.take() else {
                return false;
            };
            let done = b.runner.done(&Closed(&conn));
            b.conn = Some(conn);
            done
        })
    }

    pub fn look(&mut self, run: &mut Run, players: &[SimUnit], mobs: &[SimUnit], now: f64) {
        self.now = now;
        for b in &mut self.bots {
            if let Some(u) = players.iter().find(|u| u.id == b.tally.me) {
                b.tally.look(u);
            }
        }
        if !self.engaged
            && let Some(at) = self
                .bots
                .iter()
                .filter_map(|b| b.tally.first_hit)
                .reduce(f64::min)
        {
            (self.engaged, self.engaged_at) = (true, at);
        }
        let dt = now - self.looked_at;
        self.looked_at = now;
        let tanks = self.of_role("tank");
        let healers = self.of_role("healer");
        let (mut fought, mut alive) = (false, 0);
        for (i, m) in mobs.iter().enumerate() {
            if m.fighting {
                fought = true;
                self.fights_from.entry(m.id).or_insert(now);
                // A creature that turns from a tank to someone else is threat lost.
                let was = self.targets.get(&m.id).copied().unwrap_or(0);
                if !tanks.is_empty()
                    && m.target != was
                    && !tanks.contains(&m.target)
                    && (was == 0 || tanks.contains(&was))
                {
                    run.threat_losses += 1;
                    if healers.contains(&m.target) {
                        run.threat.healer_pulls += 1;
                    }
                }
                self.targets.insert(m.id, m.target);
            }
            if !m.dead {
                alive += 1;
            } else if self.dead.insert(m.id) {
                run.kills += 1;
                if self.engaged {
                    run.killed_at.push(now - self.engaged_at);
                    run.kill_order.push(i);
                }
                if let Some(at) = self.fights_from.get(&m.id) {
                    run.kill_times.push(now - at);
                }
            }
        }
        self.fought = fought;
        if self.engaged
            && let Some(t) = self.tank()
            && let Some(u) = players.iter().find(|u| u.id == t.me)
            && u.max_health > 0.0
            && now - self.engaged_at >= run.tank_health.len() as f64
        {
            run.tank_health.push(u.health / u.max_health);
        }
        if fought && self.windows.last().is_none_or(|w| now - w >= SPIKE_STEP) {
            self.windows.push(now);
            let dealers = self.of_role("damage");
            self.threat.sample(
                &tanks,
                &dealers,
                self.engaged.then_some(self.engaged_at),
                mobs,
                now,
            );
        }
        let first = self.bots.first().map_or(0, |b| b.tally.me);
        let moving = players
            .iter()
            .find(|u| u.id == first)
            .is_some_and(|u| u.mv.forward != 0 || u.mv.strafe != 0);
        if fought {
            run.fighting += dt;
        } else if moving {
            run.walking += dt;
        } else {
            run.recovering += dt;
        }
        let packs = &self.packs;
        let pulls = self.pulls.get_or_insert_with(|| {
            let mut pulls: BTreeMap<String, Vec<i64>> = BTreeMap::new();
            for (i, m) in mobs.iter().enumerate() {
                let key = match packs.get(i) {
                    Some(p) if !p.is_empty() => p.clone(),
                    _ => format!("alone {}", m.id),
                };
                pulls.entry(key).or_default().push(m.id);
            }
            pulls
        });
        run.pulls = pulls
            .values()
            .filter(|ids| ids.iter().all(|id| self.dead.contains(id)))
            .count();
        if alive == 0 && !self.mobs_dead {
            (self.mobs_dead, self.died_at) = (true, now);
        }
    }

    /// Works out the run's numbers from its characters', the first's standing for the run's own
    /// where only one can.
    pub fn finish(&mut self, r: &mut Run, now: f64) {
        let end = if self.died_at > 0.0 { self.died_at } else { now };
        if self.engaged {
            r.engage = self.engaged_at;
            r.time_to_kill = end - self.engaged_at;
        }
        let minutes = now / 60.0;
        if minutes > 0.0 {
            r.kills_per_minute = r.kills as f64 / minutes;
            r.pulls_per_hour = r.pulls as f64 / minutes * 60.0;
        }
        let windows = self.windows.clone();
        for (i, b) in self.bots.iter_mut().enumerate() {
            b.tally.member.spikes = spikes(&b.tally.hits, &windows, b.tally.most);
            let m = b.tally.member.clone();
            r.damage_dealt += m.damage_dealt;
            r.damage_taken += m.damage_taken;
            r.health_lost = r.health_lost.max(m.health_lost);
            if m.died {
                r.deaths += 1;
            }
            for (k, v) in &m.by_ability {
                *r.by_ability.entry(k.clone()).or_default() += v;
            }
            if i == 0 {
                (r.start, r.end, r.spent) = (m.start.clone(), m.end.clone(), m.spent.clone());
                r.rested = b.runner.strategy.fight().map_or(0.0, |f| f.rested);
            }
            r.members.push(m);
        }
        if r.time_to_kill > 0.0 {
            r.dps = r.damage_dealt / r.time_to_kill;
        }
        self.threat.finish(&mut r.threat);
        r.tank_unhealed = self.unhealed(r, end);
    }
}

/// A sim's connection as the runner asks whether it's closed.
struct Closed<'a>(&'a SimConn);

impl wanderdelve_bots::Conn for Closed<'_> {
    fn read(&mut self) -> Vec<ServerMessage> {
        Vec::new()
    }
    fn send(&mut self, _: wanderdelve_protocol::messages::ClientMessage) {}
    fn closed(&self) -> Option<String> {
        self.0.closed.clone()
    }
    fn close(&mut self) {}
}

/// How one character's doing, from what its bot hears.
pub(super) struct Tally {
    pub member: MemberRun,
    pub me: i64,
    looked: bool,
    /// When it first hit or was hit, as of the group's last look.
    pub first_hit: Option<f64>,
    /// When it took damage and how much, and its most health, for its Spikes.
    hits: Vec<(f64, f64)>,
    most: f64,
    /// The most of each resource it can have, for costs given as a share of it.
    pools: BTreeMap<String, f64>,
}

impl Tally {
    pub fn new(m: &Member, me: i64) -> Tally {
        Tally {
            member: MemberRun {
                name: m.name.clone(),
                class: m.class.clone(),
                role: m.role.clone(),
                ..MemberRun::default()
            },
            me,
            looked: false,
            first_hit: None,
            hits: Vec::new(),
            most: 0.0,
            pools: BTreeMap::new(),
        }
    }

    /// Counts what the bot heard, at the time of the group's last look.
    pub fn heard(&mut self, m: &ServerMessage, now: f64) {
        match m {
            ServerMessage::Used(u) if u.id == self.me => {
                for c in &u.cost {
                    let amount = if c.percent > 0.0 {
                        self.pools.get(&c.resource).copied().unwrap_or(0.0) * c.percent / 100.0
                    } else {
                        c.amount
                    };
                    *self.member.spent.entry(c.resource.clone()).or_default() += amount;
                }
            }
            ServerMessage::Hit(h) if !h.missed && h.avoided.is_empty() => {
                if self.first_hit.is_none() && (h.from == self.me || h.on == self.me) {
                    self.first_hit = Some(now);
                }
                match h.effect.as_str() {
                    "damage" if h.on == self.me => {
                        self.member.damage_taken += h.amount;
                        self.hits.push((now, h.amount));
                    }
                    "damage" if h.from == self.me => {
                        self.member.damage_dealt += h.amount;
                        let with = [&h.ticked, &h.ability]
                            .into_iter()
                            .find(|s| !s.is_empty())
                            .map_or("swing", |s| s.as_str());
                        *self.member.by_ability.entry(with.to_string()).or_default() += h.amount;
                    }
                    "heal" if h.from == self.me => self.member.healing += h.amount,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn look(&mut self, u: &SimUnit) {
        let m = &mut self.member;
        self.most = self.most.max(u.max_health);
        if u.max_health > 0.0 {
            m.health_lost = m.health_lost.max(1.0 - u.health / u.max_health);
        }
        if u.dead || u.health <= 0.0 {
            m.died = true;
        }
        self.pools = u.most.clone();
        for (k, v) in &u.resources {
            if !self.looked {
                m.start.insert(k.clone(), *v);
            }
            m.end.insert(k.clone(), *v);
            if let Some(most) = u.most.get(k).filter(|m| **m > 0.0) {
                let low = m.lowest_share.entry(k.clone()).or_insert(v / most);
                *low = low.min(v / most);
            }
        }
        self.looked = true;
    }
}

/// The damage taken in each window from the starts given, as shares of most health.
fn spikes(hits: &[(f64, f64)], starts: &[f64], most: f64) -> Spikes {
    if starts.is_empty() || most <= 0.0 {
        return Spikes::default();
    }
    let mut sums = Vec::with_capacity(starts.len());
    let (mut j, mut k, mut inside) = (0, 0, 0.0); // hits from j up to k are in the window
    for from in starts {
        while k < hits.len() && hits[k].0 < from + SPIKE_WINDOW {
            inside += hits[k].1;
            k += 1;
        }
        while j < k && hits[j].0 < *from {
            inside -= hits[j].1;
            j += 1;
        }
        sums.push(inside / most);
    }
    let mut sorted = sums.clone();
    sorted.sort_by(f64::total_cmp);
    let p95 = ((0.95 * sorted.len() as f64).ceil() as usize).max(1) - 1;
    Spikes {
        worst: sorted[sorted.len() - 1],
        p95: sorted[p95],
        mean: mean(&sums),
    }
}

#[cfg(test)]
#[path = "group_tests.rs"]
mod tests;
