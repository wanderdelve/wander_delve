//! Which of an ability's sounds play as it's used, judged by each client from what it's been
//! sent. `if` asks only about statuses, which every client near the caster is sent alike, so they
//! all hear the same. `ifMine` plays only for the caster, and can ask about their resources too,
//! which only they're sent. `ifNotMine` plays only for the others.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;
use wanderdelve_protocol::messages::ShownStatus;

use crate::looks::SoundLook;

/// What a sound's conditions read: whether this client is the caster's, the statuses the caster
/// has put on themselves and on their target as stacks by id, and the caster's resources and
/// their most, by key, known only to the caster.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    pub mine: bool,
    pub on_self: HashMap<String, i64>,
    pub on_target: HashMap<String, i64>,
    pub resources: BTreeMap<String, f64>,
    pub max: BTreeMap<String, f64>,
}

/// The statuses `from` has put on someone, as stacks by id.
pub fn stacks_from(held: &[ShownStatus], from: i64) -> HashMap<String, i64> {
    held.iter()
        .filter(|h| h.from == from)
        .map(|h| (h.status.clone(), h.stacks.max(1)))
        .collect()
}

fn within(n: f64, c: &Value) -> bool {
    c["below"].as_f64().is_none_or(|b| n < b) && c["above"].as_f64().is_none_or(|a| n > a)
}

/// Whether a condition holds, as the game server would judge it of the same facts.
pub fn holds(c: &Value, facts: &Facts) -> bool {
    if let Some(not) = c.get("not") {
        return !holds(not, facts);
    }
    if let Some(any) = c["anyOf"].as_array() {
        return any.iter().any(|c| holds(c, facts));
    }
    if let Some(status) = c["status"].as_str() {
        let on = if c["on"] == "target" {
            &facts.on_target
        } else {
            &facts.on_self
        };
        let wanted = c["stacks"].as_i64().unwrap_or(1).max(1);
        return on.get(status).copied().unwrap_or(0) >= wanted;
    }
    if let Some(resource) = c["resource"].as_str() {
        let Some(&have) = facts.resources.get(resource) else {
            return false;
        };
        if c["percent"].as_bool() != Some(true) {
            return within(have, c);
        }
        let most = facts.max.get(resource).copied().unwrap_or(0.0);
        return most > 0.0 && within(100.0 * have / most, c);
    }
    true
}

/// Whether sound `s` plays here, with these facts.
pub fn heard(s: &SoundLook, facts: &Facts) -> bool {
    if (s.if_mine.is_some() && !facts.mine) || (s.if_not_mine.is_some() && facts.mine) {
        return false;
    }
    [&s.if_all, &s.if_mine, &s.if_not_mine]
        .into_iter()
        .flatten()
        .flatten()
        .all(|c| holds(c, facts))
}

/// An ability's sounds that play here, with their conditions taken off.
pub fn sounds_heard(sounds: &[SoundLook], facts: &Facts) -> Vec<SoundLook> {
    sounds
        .iter()
        .filter(|s| heard(s, facts))
        .map(|s| SoundLook {
            if_all: None,
            if_mine: None,
            if_not_mine: None,
            ..s.clone()
        })
        .collect()
}
