//! A party's leader orders its hirelings, each from a bar of its own: follow again, stop, go
//! there, use that, attack that, keep that crowd-controlled, and revive. Only the leader orders
//! them, and a new leader takes them over as they stand. Stop and Go there hold till the leader
//! has it follow again. Attack that holds till its target dies or goes, or the leader calls it off.
//! A dead hireling is revived where it lies, from anywhere in the copy it died in, for what a
//! death costs a player of its level in repairs.

use wanderdelve_bots::Order;
use wanderdelve_combat::loot::coin_words;
use wanderdelve_protocol::messages::HirelingFromClient;
use wanderdelve_rules::items::revive_cost;

use super::Game;

impl Game {
    /// Does what leader `id` orders their hireling in `m` (hireling), or says why not.
    pub(super) fn order_hireling(&mut self, id: i64, m: &HirelingFromClient) -> Result<(), String> {
        let (Some(n), Some(pt)) = (self.party_number(id), self.party(id)) else {
            return Err("You have no hirelings.".into());
        };
        if pt.leader != id {
            return Err("Only your party's leader can order its hirelings.".into());
        }
        let Some(h) = pt.hirelings.iter().find(|h| h.id == m.id).cloned() else {
            return Err("That's not one of your hirelings.".into());
        };
        let order = match m.order.as_str() {
            "follow" => Some(Order::Follow),
            "stop" => Some(Order::Stop),
            "goThere" => Some(Order::Spot(m.spot)),
            "use" if m.key.is_empty() => return Err("Use what?".into()),
            "use" => Some(Order::Use {
                key: m.key.clone(),
                at: m.spot,
            }),
            "attack" | "cc" | "revive" => None,
            _ => return Err("They don't know that order.".into()),
        };
        match m.order.as_str() {
            "attack" if m.target != 0 && !self.living_mob(m.target) => {
                return Err("They can't attack that.".into());
            }
            "cc" if !self.living_mob(m.target) => return Err("They can't hold that.".into()),
            "cc" => {
                self.mark(id, m.target, &h.holds);
                return Ok(());
            }
            "revive" => return self.revive_hireling(id, &h),
            _ => {}
        }
        let pt = self.combat.state.parties.list.get_mut(&n).expect("the party");
        let h = pt
            .hirelings
            .iter_mut()
            .find(|h| h.id == m.id)
            .expect("the hireling");
        match order {
            Some(order) => {
                // Stopped, it fights nothing, so it forgets whom it was told to attack.
                if order == Order::Stop {
                    h.attack = 0;
                }
                h.order = order;
            }
            None => {
                h.attack = m.target;
                // Told whom to attack, a stopped one gets going.
                if h.order == Order::Stop {
                    h.order = Order::Follow;
                }
            }
        }
        self.tell_party(n);
        Ok(())
    }

    /// Whether `target` is a mob, there and alive.
    fn living_mob(&self, target: i64) -> bool {
        target < 0 && self.combat.get(target).is_some_and(|u| !u.body.dead)
    }

    /// Whether hireling `id`'s body lies dead.
    pub(super) fn hireling_dead(&self, id: i64) -> bool {
        self.bodies.contains_key(&id) && self.combat.fallen(id)
    }

    /// What reviving hireling `id` costs, by its level, in copper.
    pub(super) fn hireling_revive_cost(&self, id: i64) -> i64 {
        let level = self
            .combat
            .get(id)
            .and_then(|u| u.fighter.as_ref())
            .map_or(1, |f| f.level);
        revive_cost(level)
    }

    /// Revives hireling `h`, dead in the copy leader `id` is in, for its cost from the leader's
    /// coin, or says why not.
    fn revive_hireling(&mut self, id: i64, h: &super::hiring::Hired) -> Result<(), String> {
        if !self.hireling_dead(h.id) {
            return Err(format!("{} isn't dead.", h.entry.name));
        }
        let here = self.player(id).map(|p| p.continent.clone()).unwrap_or_default();
        let lies = self.player(h.id).map(|p| p.continent.clone()).unwrap_or_default();
        if here != lies {
            return Err(format!(
                "You can only revive {} in the dungeon they died in.",
                h.entry.name
            ));
        }
        let cost = self.hireling_revive_cost(h.id);
        if !self.combat.pay(id, cost) {
            return Err(format!("Reviving {} costs {}.", h.entry.name, coin_words(cost)));
        }
        self.combat.revive_where_lying(h.id);
        self.answer(
            id,
            "status",
            &format!("You pay {} to revive {}.", coin_words(cost), h.entry.name),
        );
        Ok(())
    }

    /// Calls off attack orders whose targets have died or gone, notes which hirelings have died or
    /// come back, and tells the parties where any of that changed, as the game ticks.
    pub(super) fn keep_hireling_orders(&mut self) {
        let mut changed = Vec::new();
        let numbers: Vec<i64> = self.combat.state.parties.list.keys().copied().collect();
        for n in numbers {
            let pt = &self.combat.state.parties.list[&n];
            let now: Vec<(bool, bool)> = pt
                .hirelings
                .iter()
                .map(|h| {
                    (
                        h.attack != 0 && !self.living_mob(h.attack),
                        self.hireling_dead(h.id),
                    )
                })
                .collect();
            let pt = self.combat.state.parties.list.get_mut(&n).expect("the party");
            let mut moved = false;
            for (h, (gone, dead)) in pt.hirelings.iter_mut().zip(now) {
                if gone {
                    h.attack = 0;
                    moved = true;
                }
                if h.dead != dead {
                    h.dead = dead;
                    moved = true;
                }
            }
            if moved {
                changed.push(n);
            }
        }
        for n in changed {
            self.tell_party(n);
        }
    }
}
