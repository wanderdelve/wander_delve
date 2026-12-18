//! Your action bars, as the old client's `play/bars.js` keeps them: which ability sits in each
//! slot, by id, "" for none. Four bars along the bottom and two down the right, and a phone's
//! own set for its registers.

use std::collections::BTreeSet;

use wanderdelve_rules::combat::{Build, Class};

use crate::keys::{BAR_COUNT, BAR_SLOTS};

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

/// A phone's set: four bars its registers fire; a fifth, PHONE_EXTRA, holding each register's
/// tap (4 to 7) and each one's tap with shift held (8 to 11); and a sixth, PHONE_MORE, holding the
/// fourth register's flicks (0 to 4: left, up-left, up, up-right, right), then those with shift
/// held (5 to 9).
pub const PHONE_BARS: usize = 6;
pub const PHONE_EXTRA: usize = 4;
pub const PHONE_MORE: usize = 5;
const PHONE_EXTRA_DEFAULT: [&str; BAR_SLOTS] = [
    "",
    "",
    "",
    "",
    "sys:target",
    "sys:talk",
    "sys:use",
    "sys:map",
    "",
    "",
    "",
    "",
];
const PHONE_MORE_DEFAULT: [&str; BAR_SLOTS] =
    ["", "", "sys:autorun", "", "sys:bags", "", "", "", "", "", "", ""];

/// A phone's bars to start with: what you know filling the registers' four, and the taps and
/// the fourth register's system actions.
pub fn default_phone_bars(known: &[&str]) -> Vec<Vec<String>> {
    let mut bars = default_bars(known);
    bars.truncate(PHONE_EXTRA);
    for default in [PHONE_EXTRA_DEFAULT, PHONE_MORE_DEFAULT] {
        bars.push(default.iter().map(|id| id.to_string()).collect());
    }
    bars
}

/// A phone's bars to use: those it's set, in full, or else the default. A set too short to
/// reach the taps' bar or the fourth register's gets the default ones.
pub fn phone_bars_for(saved: Option<&Vec<Vec<String>>>, known: &[&str]) -> Vec<Vec<String>> {
    let Some(saved) = saved else {
        return default_phone_bars(known);
    };
    let mut bars = bars_for(Some(saved), known);
    let defaults = default_phone_bars(known);
    for b in [PHONE_EXTRA, PHONE_MORE] {
        if saved.len() <= b {
            bars[b] = defaults[b].clone();
        }
    }
    bars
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
