//! Your action bars, as the old client's `play/bars.js` keeps them: which ability sits in each
//! slot, by id, "" for none. Four bars along the bottom and two down the right, and a phone's
//! own set for its registers.

use std::collections::BTreeSet;

use wanderdelve_rules::combat::{Build, Class};

use crate::keys::{BAR_COUNT, BAR_SLOTS};
use crate::registers::{self, MORE, Way};

/// The bars along the bottom; the rest go down the right.
pub const BOTTOM_BARS: usize = 4;

/// The abilities a character of class `class`, at `level` with `build`, knows, by level: those
/// taught by quests only once `learned` has them, when the server's said what it has.
pub fn known<'a>(
    class: &'a Class,
    level: i64,
    build: &Build,
    learned: Option<&BTreeSet<String>>,
) -> Vec<&'a str> {
    let mut out: Vec<_> = class
        .abilities
        .iter()
        .filter(|a| class.knows(a, level, build))
        .filter(|a| !a.by_quest || learned.is_none_or(|l| l.contains(&a.id)))
        .collect();
    out.sort_by_key(|a| a.level);
    out.into_iter().map(|a| a.id.as_str()).collect()
}

/// What you start with: what you know, in order, filling the bottom bars.
pub fn default_bars(known: &[&str]) -> Vec<Vec<String>> {
    let mut bars = vec![vec![String::new(); BAR_SLOTS]; BAR_COUNT];
    for (k, id) in known.iter().take(BOTTOM_BARS * BAR_SLOTS).enumerate() {
        bars[k / BAR_SLOTS][k % BAR_SLOTS] = id.to_string();
    }
    bars
}

/// A phone's set, as `registers` lays it out: a bar for each register and its shifted one, the
/// first three 9 long and the utility register's 6, then two kept for a second utility register.
pub const PHONE_BARS: usize = registers::BARS;

/// The system actions a phone starts with, by register, shifted or not, tap and way: the
/// registers' taps target, talk to and use what's ahead, and the utility register's opens the
/// quick map, with autorun up and bags right. The third register's shifted tap opens the marker
/// menu, and its shifted flick up gives the attack order.
const PHONE_DEFAULTS: [(usize, bool, Option<Way>, &str); 8] = [
    (0, false, None, "sys:target"),
    (1, false, None, "sys:talk"),
    (2, false, None, "sys:use"),
    (MORE, false, None, "sys:map"),
    (MORE, false, Some(Way::Up), "sys:autorun"),
    (MORE, false, Some(Way::Right), "sys:bags"),
    (2, true, None, "sys:markmenu"),
    (2, true, Some(Way::Up), "sys:markattack"),
];

/// A phone's bars to start with: the system actions, and what you know, in order, round the
/// three registers' ways and then their shifted ways, past those the system actions hold.
pub fn default_phone_bars(known: &[&str]) -> Vec<Vec<String>> {
    let mut bars: Vec<Vec<String>> = (0..PHONE_BARS)
        .map(|b| vec![String::new(); registers::bar_len(b)])
        .collect();
    for (register, shifted, way, id) in PHONE_DEFAULTS {
        let (b, s) = match way {
            Some(way) => registers::slot_at(register, way, shifted),
            None => registers::tap_at(register, shifted),
        };
        bars[b][s] = id.to_string();
    }
    let flicks = (0..2 * MORE).flat_map(|b| (1..registers::bar_len(b)).map(move |s| (b, s)));
    let free: Vec<(usize, usize)> = flicks.filter(|(b, s)| bars[*b][*s].is_empty()).collect();
    for ((b, s), id) in free.into_iter().zip(known) {
        bars[b][s] = id.to_string();
    }
    bars
}

/// A phone's bars to use: those it's set, each cut or filled to its length, or else the default.
/// A set too short to reach a bar gets the default one.
pub fn phone_bars_for(saved: Option<&Vec<Vec<String>>>, known: &[&str]) -> Vec<Vec<String>> {
    let mut bars = default_phone_bars(known);
    for (bar, saved) in bars.iter_mut().zip(saved.into_iter().flatten()) {
        for (s, slot) in bar.iter_mut().enumerate() {
            *slot = saved.get(s).cloned().unwrap_or_default();
        }
    }
    bars
}

/// Puts in place of each of `class`'s abilities on `bars` that you no longer know the one you
/// know that replaces it, as a specialization's Fireball does Bolt. A slot with nothing known in
/// its place, or holding something else, stays as it is.
pub fn swap_replaced(bars: &mut [Vec<String>], class: &Class, known: &[&str]) {
    let known_in_place = |id: &str| {
        let mut id = id.to_string();
        // A replacement can itself be replaced; each step goes to one known or further on.
        for _ in 0..class.abilities.len() {
            if known.contains(&id.as_str()) {
                return Some(id);
            }
            id = class.abilities.iter().find(|o| o.replaces == id)?.id.clone();
        }
        None
    };
    for slot in bars.iter_mut().flatten() {
        if slot.is_empty() || known.contains(&slot.as_str()) || class.ability(slot).is_none() {
            continue;
        }
        if let Some(id) = known_in_place(slot) {
            *slot = id;
        }
    }
}

/// The Attack slot's id: auto-attack your target, or stop. Everyone has it, first.
pub const ATTACK: &str = "attack";

/// Who pressing Attack starts you auto-attacking, 0 to stop, while you're attacking
/// `attacking` and have `target` targeted; or why it can't.
pub fn attack_toggle(attacking: i64, target: i64) -> Result<i64, &'static str> {
    match (attacking, target) {
        (0, 0) => Err("you need an enemy targeted"),
        (0, t) => Ok(t),
        _ => Ok(0),
    }
}

/// The bars to show: those you've set, in full, or else the default.
pub fn bars_for(saved: Option<&Vec<Vec<String>>>, known: &[&str]) -> Vec<Vec<String>> {
    let Some(saved) = saved else {
        return default_bars(known);
    };
    let mut bars = vec![vec![String::new(); BAR_SLOTS]; BAR_COUNT];
    for (b, bar) in saved.iter().take(BAR_COUNT).enumerate() {
        for (s, id) in bar.iter().take(BAR_SLOTS).enumerate() {
            bars[b][s] = id.clone();
        }
    }
    bars
}

/// The seconds left on a cooldown as a slot shows them: minutes past a minute, whole seconds past
/// 10, and tenths under that.
pub fn cooldown_text(seconds: f64) -> String {
    if seconds <= 0.0 {
        String::new()
    } else if seconds >= 60.0 {
        format!("{}m", (seconds / 60.0).ceil())
    } else if seconds >= 10.0 {
        format!("{}", seconds.ceil())
    } else {
        format!("{seconds:.1}")
    }
}

/// A wait, from when it began to when it ends, in the scene's seconds.
pub type Wait = (f64, f64);

/// The latest-ending of `waits`.
pub fn later(waits: impl IntoIterator<Item = Wait>) -> Wait {
    waits
        .into_iter()
        .fold((0.0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
}

/// How much of a wait is still to go, 0 to 1, at `now`; 0 once it's over.
pub fn to_go((from, until): Wait, now: f64) -> f32 {
    if until <= now || until <= from {
        0.0
    } else {
        (1.0 - (now - from) / (until - from)).clamp(0.0, 1.0) as f32
    }
}
