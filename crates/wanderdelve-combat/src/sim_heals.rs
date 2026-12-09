//! Heal sizes (simheals.go), for the balance doc's healer targets: each heal a character knows, as
//! it casts it in its gear, and the bar that pays for them.

use std::sync::Arc;

use wanderdelve_rules::combat::{Ability, GCD_SECONDS};

use crate::Combat;
use crate::casting::cost_of;
use crate::sim::{ME, SimSetup, SimState, SimStrategy, sim_pack, sim_player, simulate};
use crate::time::Time;

/// One heal: its cast time (hasted, or the global cooldown for an instant), the ability's own
/// before haste, what a cast costs of the healer's resource, and what a cast heals on average,
/// crits and overhealing counted, from a fight of casting nothing else.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SimHeal {
    pub id: String,
    pub name: String,
    pub cast_time: f64,
    pub base_cast: f64,
    pub cost: f64,
    pub average: f64,
    pub casts: i64,
    pub instant: bool,
    /// It heals over time too, which `average` leaves out.
    pub over_time: bool,
}

/// A character's heals and the resource that pays for them: its key and kind, its most, and what
/// comes back each second.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SimHealing {
    pub resource: String,
    pub kind: String,
    pub max: f64,
    pub regen: f64,
    pub heals: Vec<SimHeal>,
}

/// How long each heal's fight is.
const SIM_HEAL_SECONDS: f64 = 60.0;

/// Combat with the setup's character in it and one target, its clock stopped and its dice at the
/// middle, for working out what its abilities come to.
fn still_combat(setup: &SimSetup, level: i64) -> (Combat<SimState>, Time) {
    let clock = Time::unix(1_000_000, 0);
    let mut cm = Combat::new(SimState::default(), Box::new(move || clock), Box::new(|| 0.5));
    cm.set_players_first(true);
    cm.add_player(&sim_player(setup, level));
    let pack = sim_pack(level, 5.0, 1);
    let ids: Vec<i64> = pack.iter().map(|m| m.id).collect();
    for m in pack {
        cm.insert(m);
    }
    cm.state.pack = ids;
    (cm, clock)
}

/// Every heal for an ally a setup's character knows, each cast over a fight of its own with dice
/// from `seed`.
pub fn sim_heals(setup: &SimSetup, seed: u64) -> SimHealing {
    let level = setup.level.max(1);
    let (mut cm, clock) = still_combat(setup, level);
    let Some(f) = cm.get(ME).and_then(|u| u.fighter.clone()) else {
        return SimHealing::default();
    };
    let mut out = SimHealing::default();
    let own = f.own_resources();
    if let Some(r) = own.iter().find(|r| r.kind == "mana").or(own.first()) {
        let pool = cm.pool(ME, r);
        (out.resource, out.kind, out.max, out.regen) = (r.key.clone(), r.kind.clone(), pool.max, pool.regen);
    }
    let Some(class) = f.class.clone() else {
        return out;
    };
    for a in &setup.class.abilities {
        if !heals(a) || (a.by_quest && !f.learned.contains(&a.id)) || !class.knows(a, f.level, &f.build) {
            continue;
        }
        let used: Arc<Ability> = cm.resolved(ME, a, clock);
        let mut h = SimHeal {
            id: a.id.clone(),
            name: a.name.clone(),
            cast_time: used.cast_time,
            base_cast: a.cast_time,
            instant: used.cast_time == 0.0 && used.channel.is_none(),
            ..SimHeal::default()
        };
        if let Some(c) = &used.channel {
            h.cast_time = c.duration;
        }
        if h.cast_time == 0.0 {
            h.cast_time = used.gcd.unwrap_or(GCD_SECONDS);
        }
        h.cost = used
            .cost
            .iter()
            .filter(|c| c.resource == out.resource)
            .map(|c| cost_of(&f, c))
            .sum();
        h.over_time = used.effects.iter().any(|e| {
            e.r#type == "status"
                && class.status(&e.status).is_some_and(|s| {
                    s.effects
                        .iter()
                        .any(|se| se.r#type == "periodic" && se.does == "heal")
                })
        });
        let strategy = SimStrategy {
            name: a.id.clone(),
            r#type: "rotation".into(),
            abilities: vec![a.id.clone()],
            auto_attack: Some(false),
            ..SimStrategy::default()
        };
        let r = simulate(setup, &strategy, SIM_HEAL_SECONDS, seed);
        h.casts = r.uses.get(&a.id).copied().unwrap_or(0);
        if r.unfinished == a.id {
            h.casts -= 1;
        }
        if h.casts > 0 {
            h.average = r.healing.get(&a.id).copied().unwrap_or(0.0) / h.casts as f64;
        }
        out.heals.push(h);
    }
    out
}

/// Whether an ability heals an ally it's aimed at.
fn heals(a: &Ability) -> bool {
    (a.target == "ally" || a.target == "any")
        && a.effects
            .iter()
            .any(|e| e.r#type == "heal" && (e.affects == "target" || e.affects.is_empty()))
}

/// A setup's character's most health, in its gear, as a heal's size is measured against a tank's.
pub fn sim_max_health(setup: &SimSetup) -> f64 {
    let (cm, _) = still_combat(setup, setup.level.max(1));
    cm.get(ME).map_or(0.0, |u| u.max_health)
}
