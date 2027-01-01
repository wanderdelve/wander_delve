//! Whether you can use an ability now, as far as the client can tell, for greying its slot: by
//! the same rules the server refuses a use with, for what the client knows.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::Character;
use wanderdelve_rules::combat::{Ability, Condition, Facts, ResourceAmount, Unit, all, blocked, helpless};
use wanderdelve_rules::combat::{MELEE_FT, MELEE_GAP_FT, PLAYER_REACH};

use crate::hud::Book;
use crate::scene::Scene;

/// Why a slot's ability can't be used now, if it can't.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Off {
    #[default]
    No,
    /// Something you're under, or one of its needs, stops it.
    Blocked,
    /// Your target's out of its range.
    Far,
    /// You're short of what it costs.
    Short,
}

/// The controls the statuses on `c` put on it.
pub fn controls_on(c: &Character, book: &Book) -> Vec<String> {
    c.statuses
        .iter()
        .filter_map(|s| book.class(&s.class)?.status(&s.status))
        .flat_map(|s| s.controls())
        .collect()
}

/// What conditions ask about `c`, as you see it: the statuses you put on it and those anyone
/// did, and how long they have left.
fn unit_of(scene: &Scene, c: &Character, you: i64, state: Vec<String>) -> Unit {
    let mine = c.statuses.iter().filter(|s| s.from == you);
    let (mut anyones, mut anyones_ends) = (BTreeMap::new(), BTreeMap::new());
    for s in &c.statuses {
        let had = anyones.entry(s.status.clone()).or_insert(s.stacks);
        *had = (*had).max(s.stacks);
        if let Some(left) = scene.left(c.id, s) {
            let had = anyones_ends.entry(s.status.clone()).or_insert(left);
            *had = had.max(left);
        }
    }
    Unit {
        health: c.health,
        max_health: c.max_health,
        statuses: mine.clone().map(|s| (s.status.clone(), s.stacks)).collect(),
        anyones,
        state,
        ends: Some(
            mine.filter_map(|s| Some((s.status.clone(), scene.left(c.id, s)?)))
                .collect(),
        ),
        anyones_ends: Some(anyones_ends),
        classification: String::new(),
        attacking: None,
    }
}

/// What conditions are read against, for you and your target, from what the client knows.
pub fn facts(scene: &Scene, book: &Book) -> Facts {
    let Some(you) = scene.you.as_ref() else {
        return Facts::default();
    };
    let controls = controls_on(you, book);
    let mut state = vec!["outdoors".to_string()];
    if helpless(&controls) {
        state.push("controlled".into());
    }
    if controls.iter().any(|c| c == "stun") {
        state.push("stunned".into());
    }
    if scene.casting.is_some() {
        state.push("casting".into());
    }
    let now = scene.now();
    let resources: BTreeMap<String, ResourceAmount> = scene
        .resources
        .iter()
        .map(|(k, have)| {
            let max = scene.max_resources.get(k).copied().unwrap_or(0.0);
            (k.clone(), ResourceAmount { have: *have, max })
        })
        .collect();
    Facts {
        self_: unit_of(scene, you, you.id, state),
        target: scene
            .unit(you.target)
            .filter(|_| you.target != 0)
            .map(|t| unit_of(scene, t, you.id, Vec::new())),
        resources,
        cooling: scene
            .cooldowns
            .iter()
            .filter(|(_, (_, until))| *until > now)
            .map(|(id, _)| id.clone())
            .collect(),
        ..Facts::default()
    }
}

/// How far a unit's body reaches from its center, at the size its statuses make it.
fn reach_of(c: &Character) -> f64 {
    own_reach(c) * if c.size != 0.0 { c.size } else { 1.0 }
}

fn own_reach(c: &Character) -> f64 {
    if c.reach != 0.0 { c.reach } else { PLAYER_REACH }
}

/// How far a unit reaches out at others: its body's reach, and twice what growing added again.
fn reach_from(c: &Character) -> f64 {
    let own = reach_of(c);
    own + 2.0 * (own - own_reach(c)).max(0.0)
}

/// How far `a`'s swing reaches `b`, center to center.
pub fn melee_reach(a: &Character, b: &Character) -> f64 {
    MELEE_FT.max(reach_from(a) + reach_of(b) + MELEE_GAP_FT)
}

/// How far `a` can use `ability` on `b`, center to center; 0 for no limit.
pub fn reach(ability: &Ability, a: &Character, b: &Character) -> f64 {
    if ability.range.melee {
        melee_reach(a, b)
    } else if ability.range.feet > 0.0 {
        ability.range.feet + reach_from(a) + reach_of(b)
    } else {
        0.0
    }
}

/// Why you can't use `ability` now, if you can't: held by a control or an unmet need first, then
/// out of range of your target, then short of its cost.
pub fn off(scene: &Scene, ability: &Ability, facts: &Facts, controls: &[String]) -> Off {
    let Some(you) = scene.you.as_ref() else {
        return Off::No;
    };
    if !blocked(controls, ability).is_empty() || all(&ability.requires, facts).is_some() {
        return Off::Blocked;
    }
    let aimed = matches!(ability.target.as_str(), "enemy" | "ally");
    if aimed
        && you.target != you.id
        && let Some(t) = scene.unit(you.target).filter(|_| you.target != 0)
    {
        let reach = reach(ability, you, t);
        let gap = distance(scene.shown_at(you), scene.shown_at(t));
        if reach > 0.0 && gap > reach {
            return Off::Far;
        }
    }
    let short = ability.cost.iter().any(|c| {
        c.percent == 0.0
            && c.amount > 0.0
            && scene.resources.get(&c.resource).copied().unwrap_or(0.0) < c.amount
    });
    if short { Off::Short } else { Off::No }
}

/// Whether a condition opens a window: a status held, a health line, the time since something,
/// a resource built up or full, or another ability ready. The rest, like being in combat, hold
/// most of the time, so they open none.
fn opens_window(c: &Condition) -> bool {
    if !c.any_of.is_empty() {
        return c.any_of.iter().any(opens_window);
    }
    !c.status.is_empty()
        || !c.health.is_empty()
        || !c.since.is_empty()
        || !c.ready.is_empty()
        || (!c.resource.is_empty() && (c.full || c.above.is_some()))
}

/// Whether an ability glows on its slot: a window its needs ask for is open, as for a proc, an
/// execute or a reset, and all of them hold.
pub fn glows(ability: &Ability, facts: &Facts) -> bool {
    ability.requires.iter().any(opens_window) && all(&ability.requires, facts).is_none()
}

/// How far apart two spots are, in feet.
pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
