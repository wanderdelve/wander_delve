//! How hirelings play inside a dungeon, by general rules and no scripting for particular
//! dungeons or bosses. Each plays its specialization's lean rotation, by its role. None starts a
//! fight: out of one, each follows its leader. Once anyone in the party is fighting, every
//! hireling is. Its target is the leader's attack order, or else the lowest of the numbered
//! marks; with neither, tanks and damage dealers fight nothing, and healers still heal. The
//! party's tanks, players or hirelings, take the target first: damage dealers and healers wait
//! till it's on one for a moment, but a healer heals a tank in danger at once. Each hireling has a
//! symbol of its own, and keeps the mob under it crowd-controlled while the party fights. A mob
//! has one mark at most, so none under a symbol is ever a hireling's target. A hireling never
//! steps into a cave's lava or a harmful area, and gets out of one it's in, using its moves.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_bots::{Fight, Hireling, Strategy};
use wanderdelve_world::hirelings::Entry;

use super::Game;
use super::hireling_bodies::follow;
use super::marks::ATTACK;
use super::parties::Party;

/// The rotation a hireling plays.
pub const HIRELING_ROTATION: &str = "lean";
/// How far off a hireling notices what it's to fight, in feet.
const NOTICE_FT: f64 = 120.0;

impl Game {
    /// The bot that plays hireling `e`, following the character called `leader`.
    pub(super) fn hireling_strategy(&self, e: &Entry, leader: String) -> Box<dyn Strategy> {
        let spec = self.world.class(&e.class).and_then(|c| {
            c.specializations
                .iter()
                .find(|s| s.id == e.specialization)
                .cloned()
        });
        let role = spec.as_ref().map(|s| s.role.clone()).unwrap_or_default();
        let config = json!({"role": role, "notice_feet": NOTICE_FT, "heal_waits": true, "cc": true, "keep_off_harm": true});
        let mut fight = Fight::new(config.as_object().expect("an object")).expect("a fight's config");
        fight.rotation = spec
            .as_ref()
            .and_then(|s| s.rotation(HIRELING_ROTATION))
            .map(|r| Arc::new(r.clone()));
        Box::new(Hireling::new(fight, follow(leader, 0)))
    }

    /// Tells each hireling's bot whom it follows, whether its party's fighting, what it's to
    /// fight, and who its party's tanks are.
    pub(super) fn direct_hirelings(&mut self) {
        let now = self.time();
        let parties: Vec<_> = self
            .combat
            .state
            .parties
            .list
            .iter()
            .filter(|(_, pt)| pt.hirelings.iter().any(|h| self.bodies.contains_key(&h.id)))
            .map(|(n, pt)| (*n, pt.clone()))
            .collect();
        for (n, pt) in parties {
            let everyone = pt
                .members
                .iter()
                .map(|m| m.0)
                .chain(pt.hirelings.iter().map(|h| h.id));
            let engaged = everyone
                .into_iter()
                .any(|id| self.combat.get(id).is_some() && self.combat.in_combat(id, now));
            let target = self.party_target(n);
            let tanks: Vec<i64> = pt
                .members
                .iter()
                .map(|m| m.0)
                .chain(pt.hirelings.iter().map(|h| h.id))
                .filter(|id| self.role_of(&pt, *id) == "tank")
                .collect();
            let leader = self.player(pt.leader).map(|p| p.name.clone()).unwrap_or_default();
            let marks = self.party_marks(n);
            for (k, h) in pt.hirelings.iter().enumerate() {
                let slot = follow(leader.clone(), k);
                let held: Vec<i64> = marks
                    .get(&h.holds)
                    .copied()
                    .filter(|t| *t < 0)
                    .into_iter()
                    .collect();
                let Some(hireling) = self
                    .bodies
                    .get_mut(&h.id)
                    .and_then(|b| b.runner.strategy.hireling())
                else {
                    continue;
                };
                hireling.engaged = engaged;
                hireling.target = target;
                hireling.order = h.order.clone();
                hireling.attack = (h.attack != 0).then_some(h.attack);
                hireling.follow.target = leader.clone();
                (hireling.follow.behind, hireling.follow.side) = (slot.behind, slot.side);
                hireling.fight.tanks = tanks.clone();
                hireling.fight.marked = held;
            }
        }
    }

    /// What party `n`'s hirelings are to fight: its leader's attack order, or else the lowest of
    /// its numbered marks, on a mob.
    fn party_target(&self, n: i64) -> Option<i64> {
        let marks = self.party_marks(n);
        let on_mob = |t: &i64| *t < 0;
        marks.get(ATTACK).copied().filter(on_mob).or_else(|| {
            (1..=9)
                .filter_map(|k| marks.get(&k.to_string()).copied())
                .find(on_mob)
        })
    }

    /// The role party member or hireling `id` plays by its specialization: tank, healer or
    /// damage, or "" for none. A hireling's is the one it was hired for, which it plays at any
    /// level; a player's is its build's.
    fn role_of(&self, pt: &Party, id: i64) -> String {
        if let Some(h) = pt.hirelings.iter().find(|h| h.id == id) {
            return self
                .world
                .class(&h.entry.class)
                .and_then(|c| c.specializations.iter().find(|s| s.id == h.entry.specialization))
                .map(|s| s.role.clone())
                .unwrap_or_default();
        }
        let Some(f) = self.combat.get(id).and_then(|u| u.fighter.as_ref()) else {
            return String::new();
        };
        let spec = f.build.specialization.as_str();
        f.class
            .as_ref()
            .and_then(|c| c.specializations.iter().find(|s| s.id == spec))
            .map(|s| s.role.clone())
            .unwrap_or_default()
    }
}
