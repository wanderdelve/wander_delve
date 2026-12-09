//! What's kept of a character between visits (game/leaving.go): its health, cooldowns and own
//! statuses go in the save file whenever they change; and for keep_for after it leaves, the game
//! keeps its resources and lockouts too, to give back if it comes back as the same class and
//! level. Statuses, cooldowns and lockouts run on while it's gone, but nothing ticks.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use wanderdelve_combat::keeping::Keeping;
use wanderdelve_combat::{Held, SECOND, Time};
use wanderdelve_protocol::rails::{Kept, Status};
use wanderdelve_rules::combat::Class;

use super::Game;
use crate::stamps::{parse_stamp, stamp};

/// How long the game keeps a character's state after it leaves.
pub const KEEP_FOR: i64 = 10 * 60 * SECOND;

/// What the game keeps of characters that have left lately, by character: when each left, as
/// what class and level, and what it had.
#[derive(Default)]
pub struct Left {
    pub kept: HashMap<i64, (Time, String, i64, Keeping)>,
}

/// A held status as the save file keeps it.
fn status_of(id: &str, h: &Held) -> Status {
    let at = |m: &BTreeMap<usize, Time>| m.iter().map(|(k, t)| (k.to_string(), stamp(*t))).collect();
    Status {
        id: id.into(),
        class: h.class.clone(),
        since: stamp(h.since),
        until: (h.until != Time::default()).then(|| stamp(h.until)),
        stacks: h.stacks,
        uses: h.uses,
        spent: h.spent,
        ability: h.ability.clone(),
        absorb: h.absorb,
        stored: h.stored,
        ticks: at(&h.ticks),
        fired: at(&h.fired),
        counts: h.counts.iter().map(|(k, n)| (k.to_string(), *n)).collect(),
    }
}

/// A status the save file kept, held again, if one of these classes still has it.
fn held_of(s: &Status, classes: &[Arc<Class>], now: Time) -> Option<Held> {
    let class = classes.iter().find(|c| c.id == s.class)?;
    let def = Arc::new(class.status(&s.id)?.clone());
    let mut h = Held::new(
        def,
        &s.class,
        Some(class.clone()),
        parse_stamp(&s.since).unwrap_or(now),
    );
    let at = |m: &BTreeMap<String, String>| {
        m.iter()
            .filter_map(|(k, t)| Some((k.parse().ok()?, parse_stamp(t)?)))
            .collect()
    };
    h.until = s.until.as_deref().and_then(parse_stamp).unwrap_or_default();
    h.stacks = s.stacks.max(1);
    h.uses = s.uses;
    h.spent = s.spent;
    h.ability = s.ability.clone();
    h.absorb = s.absorb;
    h.stored = s.stored;
    h.ticks = at(&s.ticks);
    h.fired = at(&s.fired);
    h.counts = s
        .counts
        .iter()
        .filter_map(|(k, n)| Some((k.parse().ok()?, *n)))
        .collect();
    Some(h)
}

/// What the save file keeps of what's kept, without when, to tell whether it's changed.
pub fn kept_now(k: &Keeping, now: Time) -> Kept {
    Kept {
        at: stamp(now),
        health: k.health,
        cooldowns: k
            .cooldowns
            .iter()
            .map(|(id, left)| (id.clone(), left.iter().map(|t| stamp(*t)).collect()))
            .collect(),
        statuses: Some(k.statuses.iter().map(|(id, h)| status_of(id, h)).collect()),
        ..Kept::default()
    }
}

fn encoded(k: &Kept) -> String {
    let k = Kept {
        at: String::new(),
        ..k.clone()
    };
    serde_json::to_string(&k).unwrap_or_default()
}

impl Game {
    /// Saves a player's health, cooldowns and own statuses, if they've changed since they were
    /// last saved.
    pub(super) fn save_kept(&mut self, id: i64) {
        let now = self.time();
        let Some(k) = self.combat.keeping(id, now) else {
            return;
        };
        let kept = kept_now(&k, now);
        let text = encoded(&kept);
        let Some(mut p) = self.player_mut(id) else { return };
        if p.saved_kept == text {
            return;
        }
        p.saved_kept = text;
        drop(p);
        if let Some(saver) = self.saver() {
            saver.save_kept(id, kept);
        }
    }

    /// Keeps what a player leaving had, for keep_for, forgetting what's been kept longer.
    pub(super) fn keep_leaving(&mut self, id: i64) {
        let now = self.time();
        let Some(k) = self.combat.keeping(id, now) else {
            return;
        };
        let (class, level) = self.class_level(id);
        let left = &mut self.left.kept;
        left.retain(|_, (at, ..)| now.sub(*at) <= KEEP_FOR);
        left.insert(id, (now, class, level, k));
    }

    fn class_level(&self, id: i64) -> (String, i64) {
        let f = self.combat.get(id).and_then(|u| u.fighter.as_ref());
        let class = f
            .and_then(|f| f.class.as_ref())
            .map(|c| c.id.clone())
            .unwrap_or_default();
        (class, f.map_or(0, |f| f.level))
    }

    /// Gives a character entering again what was kept of it: all of it, if it left less than
    /// keep_for ago as the same class and level; otherwise what the save file kept.
    pub(super) fn restore_kept(&mut self, id: i64, saved: Option<&Kept>) {
        let now = self.time();
        let (class, level) = self.class_level(id);
        if let Some((at, c, l, k)) = self.left.kept.remove(&id)
            && now.sub(at) <= KEEP_FOR
            && c == class
            && l == level
        {
            self.combat.restore_kept(id, k, at, true, now);
            return;
        }
        let Some(saved) = saved.filter(|k| !k.at.is_empty()) else {
            return;
        };
        let left = parse_stamp(&saved.at).unwrap_or(now);
        // Its own class first, as it plays it, with its origin's statuses.
        let own = self
            .combat
            .get(id)
            .and_then(|u| u.fighter.as_ref())
            .and_then(|f| f.class.clone());
        let classes: Vec<Arc<Class>> = own
            .into_iter()
            .chain(self.world.classes.iter().cloned())
            .collect();
        let k = Keeping {
            health: saved.health,
            cooldowns: saved
                .cooldowns
                .iter()
                .map(|(id, left)| (id.clone(), left.iter().filter_map(|t| parse_stamp(t)).collect()))
                .collect(),
            statuses: saved
                .statuses
                .iter()
                .flatten()
                .filter_map(|s| Some((s.id.clone(), held_of(s, &classes, now)?)))
                .collect(),
            ..Keeping::default()
        };
        self.combat.restore_kept(id, k, left, false, now);
    }
}
