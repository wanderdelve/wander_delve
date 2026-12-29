//! Hirelings' bodies: a hireling has one only inside a dungeon, in the copy its party's leader is
//! in, where the copy has room. It comes in beside the leader, and goes when the leader leaves
//! the copy, the hireling leaves the party, or the party ends. A body is a character as a
//! player's is, at its leader's level and wearing on-level uncommon gear, with no connection or
//! save of its own: the game reads what it's sent.

use serde_json::Value;
use tokio::sync::mpsc as tmpsc;
use wanderdelve_combat::typical::{Typical, typical_gear};
use wanderdelve_protocol::messages::{ServerMessage, VanishFromServer};
use wanderdelve_protocol::rails::{Character, Position};
use wanderdelve_rules::combat::Build;

use super::hiring::Hired;
use super::{Game, Out, SEND_QUEUE};

/// How far from its leader a hireling's body comes in, at most, in feet.
pub const COMES_IN_WITHIN_FT: f64 = 8.0;
/// The quality of the gear hirelings wear.
pub const HIRELING_GEAR: &str = "uncommon";

/// A hireling's body: what the game sends it.
pub(crate) struct Body {
    pub rx: tmpsc::Receiver<Out>,
}

impl Game {
    /// Gives hirelings bodies in the copies their leaders are in, and takes away those whose
    /// leader has left, as the game ticks. Reads what's been sent each body.
    pub(super) fn place_hirelings(&mut self) {
        let mut wanted = Vec::new();
        for pt in self.combat.state.parties.list.values() {
            let Some((continent, at)) = self.player(pt.leader).map(|p| (p.continent.clone(), p.at)) else {
                continue;
            };
            if !self.copies.list.contains_key(&continent) {
                continue;
            }
            for h in &pt.hirelings {
                wanted.push((h.clone(), pt.leader, continent.clone(), at));
            }
        }
        let gone: Vec<i64> = self
            .bodies
            .keys()
            .copied()
            .filter(|id| {
                let here = self.player(*id).map(|p| p.continent.clone());
                !wanted
                    .iter()
                    .any(|(h, _, c, _)| h.id == *id && here.as_ref() == Some(c))
            })
            .collect();
        for id in gone {
            self.remove_body(id);
        }
        for (h, leader, continent, at) in wanted {
            if !self.bodies.contains_key(&h.id) && self.no_room(&continent, h.id).is_none() {
                self.make_body(&h, leader, &continent, at);
            }
        }
        for body in self.bodies.values_mut() {
            while body.rx.try_recv().is_ok() {}
        }
    }

    /// Brings hireling `h` in, beside its leader `leader` at `at` in copy `continent`.
    fn make_body(&mut self, h: &Hired, leader: i64, continent: &str, at: [f64; 3]) {
        let level = self.player(leader).map_or(1, |p| p.level.max(1));
        let e = &h.entry;
        let spot = self.arriving(continent, at[0], at[2], COMES_IN_WITHIN_FT);
        let c = Character {
            id: h.id,
            name: e.name.clone(),
            origin: Some(e.origin.clone()),
            class: Some(e.class.clone()),
            specialization: Some(e.specialization.clone()),
            level,
            look: Value::Object(e.look.clone()),
            position: Some(Position {
                continent: continent.into(),
                at: spot,
                yaw: self.player(leader).map_or(0.0, |p| p.yaw),
            }),
            ..Character::default()
        };
        if let Some(class) = self.world.class_as(&e.class, &e.origin) {
            let build = Build {
                specialization: e.specialization.clone(),
                ..Build::default()
            };
            let typical = Typical {
                quality: HIRELING_GEAR.into(),
                ..Typical::default()
            };
            let gear = typical_gear(&class, &class.allowed(&build, level), level, &typical);
            self.sim_gear.insert(h.id, gear);
        }
        let (out, rx) = tmpsc::channel(SEND_QUEUE * 64);
        match self.enter(c, out) {
            Ok(_) => {
                self.bodies.insert(h.id, Body { rx });
            }
            Err(why) => {
                self.sim_gear.remove(&h.id);
                tracing::warn!(hireling = h.id, %why, "a hireling couldn't come into its dungeon");
            }
        }
    }

    /// Takes hireling `id`'s body out of the game, telling those near.
    pub(super) fn remove_body(&mut self, id: i64) {
        self.bodies.remove(&id);
        self.sim_gear.remove(&id);
        let near = self.near(id);
        if let Some(e) = self.combat.state.by_id.remove(&id) {
            let _ = self.combat.state.ecs.despawn(e);
        }
        let vanish = ServerMessage::Vanish(VanishFromServer { id });
        for o in near {
            self.send(o, &vanish);
        }
        self.combat.remove(id);
    }
}
