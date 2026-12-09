//! Experience (game/xp.go, and sharing.go's kill groups and shareXP): kills give it to everyone
//! who fought the mob, by their level against the mob's (kill_experience), or to a party sharing
//! the kill, doubled while their rested experience lasts. Enough of it takes a character up a
//! level, to the world's cap. Rested experience builds while a character rests in a rest area,
//! and while it's away (rest).
//!
//! Combat keeps each player's experience on its unit. The server says what the level cap is,
//! whether a player's resting, and keeps what changes.

use wanderdelve_protocol::messages::{ServerMessage, XpFromServer};
use wanderdelve_rules::combat::{kill_experience, rest, to_next_level, with_rest};

use crate::combat::{Combat, distance};
use crate::state::CombatState;
use crate::time::Time;

/// How near a kill a party member has to be to share it.
pub const SHARE_FT: f64 = 220.0;

/// How much more experience a party shares than one player gets, by its size.
pub const PARTY_BONUS: [f64; 6] = [1.0, 1.0, 1.08, 1.166, 1.3, 1.4];

/// A player's experience into its level, its rested experience and when that was last built.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub xp: i64,
    pub rested: f64,
    pub rested_at: Time,
    /// What was last kept, to keep it again only when it's changed.
    pub saved: Option<SavedProgress>,
}

/// A player's level and experience, to keep (rails.Progress).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedProgress {
    pub level: i64,
    pub xp: i64,
    /// Whole points of rested experience.
    pub rested: f64,
    pub resting: bool,
}

/// Who shares a kill: one player alone, or a party's members who fought it or were near, in the
/// party's order (sharing.go's killGroup). How a party shares loot comes with parties.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KillGroup {
    pub players: Vec<i64>,
    pub party: bool,
    /// A party's loot rule, and the quality it rolls at and over.
    pub rule: String,
    pub threshold: String,
}

/// A span of time as the rules take it: none for one that runs backwards.
fn std_duration(d: crate::Duration) -> std::time::Duration {
    std::time::Duration::from_nanos(d.max(0) as u64)
}

impl<S: CombatState> Combat<S> {
    /// A player's level, or 0 for a unit without a fighter.
    fn level_of(&self, id: i64) -> i64 {
        self.units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .map_or(0, |f| f.level)
    }

    /// Sets a player's experience as it enters: what it had, with the rested experience it built
    /// while it was away, `resting` or not, since `rested_at`.
    pub fn start_progress(
        &mut self,
        id: i64,
        xp: i64,
        rested: f64,
        rested_at: Option<Time>,
        resting: bool,
        now: Time,
    ) {
        let (level, cap) = (self.level_of(id), self.state.level_cap());
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        let p = &mut u.progress;
        p.xp = xp.max(0);
        p.rested = rested.max(0.0);
        p.rested_at = now;
        if let Some(at) = rested_at
            && level < cap
        {
            p.rested = rest(p.rested, level, resting, std_duration(now.sub(at)));
        }
        if level >= cap {
            p.xp = 0;
        }
        let saved = self.progress_of(id);
        if let Some(u) = self.units.get_mut(&id) {
            u.progress.saved = Some(saved);
        }
    }

    /// A player's level and experience, to keep.
    pub fn progress_of(&self, id: i64) -> SavedProgress {
        let p = self
            .units
            .get(&id)
            .map(|u| u.progress.clone())
            .unwrap_or_default();
        SavedProgress {
            level: self.level_of(id),
            xp: p.xp,
            rested: p.rested.floor(),
            resting: self.state.resting(id),
        }
    }

    /// Keeps a player's level and experience, if they've changed since they were last kept.
    fn save_progress(&mut self, id: i64) {
        let now = self.progress_of(id);
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        if u.progress.saved.as_ref() != Some(&now) {
            u.progress.saved = Some(now.clone());
            self.state.save_progress(id, &now);
        }
    }

    /// Tells a player its experience, and what it just gained.
    pub fn send_xp(&mut self, id: i64, gained: i64, bonus: i64) {
        let level = self.level_of(id);
        let next = if level < self.state.level_cap() {
            to_next_level(level)
        } else {
            0
        };
        let Some(u) = self.units.get(&id) else {
            return;
        };
        let m = ServerMessage::Xp(XpFromServer {
            xp: u.progress.xp,
            next,
            rested: u.progress.rested as i64,
            gained,
            bonus,
        });
        self.send(id, &m);
    }

    /// Builds a player's rested experience while it rests, and tells it as each point comes.
    pub fn rest(&mut self, id: i64, now: Time) {
        let (level, cap, resting) = (self.level_of(id), self.state.level_cap(), self.state.resting(id));
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        let p = &mut u.progress;
        let was = p.rested.floor();
        if resting && level < cap {
            p.rested = rest(p.rested, level, true, std_duration(now.sub(p.rested_at)));
        }
        p.rested_at = now;
        if p.rested.floor() != was {
            self.send_xp(id, 0, 0);
        }
    }

    /// Builds a player's rested experience while it rests, and puts the Resting status on it in a
    /// rest area, taking it off once it's left (Layer.showResting).
    pub fn show_resting(&mut self, id: i64, now: Time) {
        self.rest(id, now);
        let Some(class) = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .and_then(|f| f.class.clone())
        else {
            return;
        };
        let Some(s) = class.status(wanderdelve_rules::combat::RESTING_ID) else {
            return;
        };
        let key = crate::StatusKey::new(wanderdelve_rules::combat::RESTING_ID, id);
        let held = self.units.get(&id).is_some_and(|u| u.statuses.contains_key(&key));
        let resting = self.state.resting(id);
        if resting && !held {
            let h = crate::Held::new(
                std::sync::Arc::new(s.clone()),
                &class.id,
                Some(class.clone()),
                now,
            );
            self.add_status(id, key, h, now);
        } else if !resting && held {
            self.take_off(id, &key);
        }
    }

    /// Takes away a player's experience toward its next level (/level).
    pub fn reset_xp(&mut self, id: i64) {
        if let Some(u) = self.units.get_mut(&id) {
            u.progress.xp = 0;
        }
    }

    /// Moves a character to a level, healed up, and keeps it (Layer.setLevel).
    pub fn level_to(&mut self, id: i64, level: i64) {
        let now = self.now();
        self.set_level(id, level, now);
        self.send_xp(id, 0, 0);
        self.save_progress(id);
        self.state.levelled(id, level);
    }

    /// Splits those who fought a mob into those who share its kill: each alone, or a party's
    /// members who fought it or were within SHARE_FT of it.
    pub(crate) fn kill_groups(&self, m: i64, by: &[i64]) -> Vec<KillGroup> {
        let mut out = Vec::new();
        let Some(mob) = self.units.get(&m) else {
            return out;
        };
        let here = |id: i64| self.units.get(&id).filter(|u| u.player);
        let mut placed: Vec<i64> = Vec::new();
        for &id in by {
            if here(id).is_none() || placed.contains(&id) {
                continue;
            }
            let members = self.state.party_of(id);
            if members.len() <= 1 {
                placed.push(id);
                out.push(KillGroup {
                    players: vec![id],
                    ..KillGroup::default()
                });
                continue;
            }
            let (rule, threshold) = self.state.loot_rule(id);
            let mut g = KillGroup {
                party: true,
                rule,
                threshold,
                ..KillGroup::default()
            };
            for mid in members {
                let Some(q) = here(mid) else {
                    continue;
                };
                if placed.contains(&mid) {
                    continue;
                }
                if by.contains(&mid)
                    || q.body.continent == mob.body.continent && distance(q.body.at, mob.body.at) <= SHARE_FT
                {
                    placed.push(mid);
                    g.players.push(mid);
                }
            }
            if g.players.len() == 1 {
                g.party = false;
            }
            out.push(g);
        }
        out
    }

    /// Whether a player can gain experience: it has a class, it's alive, and it's under the cap.
    fn gains(&self, id: i64, cap: i64) -> bool {
        self.units.get(&id).is_some_and(|u| {
            u.health > 0.0
                && u.fighter
                    .as_ref()
                    .is_some_and(|f| f.class.is_some() && f.level < cap)
        })
    }

    /// Gives a kill's experience to those sharing it. Alone, a player gets what the kill is worth
    /// at its level. In a party, the kill is worth what it would be to the highest level among
    /// them, times the party bonus for how many share it, split by level among those alive.
    pub(crate) fn share_xp(&mut self, m: i64, g: &KillGroup) {
        let Some(mob) = self.units.get(&m) else {
            return;
        };
        let mob_level = mob.base.level;
        let classification = mob
            .mob
            .as_ref()
            .and_then(|d| d.creature.as_ref())
            .map(|c| c.classification.clone())
            .unwrap_or_default();
        let cap = self.state.level_cap();
        if !g.party {
            for &p in &g.players {
                if !self.gains(p, cap) {
                    continue;
                }
                let n = kill_experience(self.level_of(p), mob_level, &classification);
                self.give_xp(p, n);
            }
            return;
        }
        let (mut top, mut sum) = (0, 0);
        for &p in &g.players {
            if self.units.get(&p).and_then(|u| u.class()).is_some() {
                let level = self.level_of(p);
                top = top.max(level);
                sum += level;
            }
        }
        if sum == 0 {
            return;
        }
        let base = kill_experience(top, mob_level, &classification);
        if base <= 0 {
            return;
        }
        let total = base as f64 * PARTY_BONUS[g.players.len().min(PARTY_BONUS.len() - 1)];
        for &p in &g.players {
            if !self.gains(p, cap) {
                continue;
            }
            let n = (total * self.level_of(p) as f64 / sum as f64).round() as i64;
            self.give_xp(p, n);
        }
    }

    /// Gives a player experience from a kill, doubled while its rested experience lasts.
    pub fn give_xp(&mut self, id: i64, n: i64) {
        if n <= 0 {
            return;
        }
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        let (given, bonus, left) = with_rest(n, u.progress.rested);
        u.progress.rested = left;
        self.gain_xp(id, given, bonus);
    }

    /// Adds experience to a player, taking it up as many levels as it fills, to the cap.
    pub fn gain_xp(&mut self, id: i64, n: i64, bonus: i64) {
        let cap = self.state.level_cap();
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        u.progress.xp += n;
        loop {
            let level = self.level_of(id);
            let xp = self.units[&id].progress.xp;
            if level >= cap || xp < to_next_level(level) {
                break;
            }
            if let Some(u) = self.units.get_mut(&id) {
                u.progress.xp -= to_next_level(level);
            }
            self.level_to(id, level + 1);
            if self.level_of(id) == level {
                break; // one without a class has no level to go up
            }
        }
        if self.level_of(id) >= cap
            && let Some(u) = self.units.get_mut(&id)
        {
            u.progress.xp = 0;
        }
        self.send_xp(id, n, bonus);
        self.save_progress(id);
    }

    /// Gives those who share a mob's kill its loot and experience, and has the state give the
    /// rest of what a kill gives (Layer.killed).
    pub(crate) fn killed(&mut self, m: i64, by: &[i64], now: Time) {
        let groups = self.kill_groups(m, by);
        self.drop_loot(m, &groups);
        if self.can_be_skinned(m) {
            let msg = ServerMessage::Skinnable(wanderdelve_protocol::messages::SkinnableFromServer {
                id: m,
                has: true,
            });
            self.tell_of(m, &msg);
        }
        self.state.killed(m, by, now);
        let Some(d) = self.units.get(&m).and_then(|u| u.mob.as_ref()) else {
            return;
        };
        if d.creature.is_none() || d.training {
            return;
        }
        let reputation = d.placing.reputation_of(d.creature.as_deref());
        let creature = d.creature.clone();
        let (continent, at) = self
            .units
            .get(&m)
            .map(|u| (u.body.continent.clone(), u.body.at))
            .unwrap_or_default();
        for g in &groups {
            self.credit_quest_kill(m, &g.players);
            self.state.kill_shared(m, &g.players, now);
            if let Some(c) = &creature {
                self.state.counted_kill(&g.players, c, &continent, at);
            }
            self.share_xp(m, g);
            for &p in &g.players {
                self.change_standings(p, &reputation);
            }
        }
    }
}
