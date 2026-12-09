//! Durability (game/durability.go): gear wears down a point now and then in a fight, a tenth of
//! its most when its wearer dies, and a quarter more of what it wears at a spirit healer. Nobody
//! changes what they wear while dead (inventory.rs), so nothing can be kept from that. Broken gear
//! gives nothing till it's mended (the rules' items/durability.rs has the numbers).

use std::collections::BTreeMap;

use wanderdelve_rules::items::{self, EQUIPMENT_SLOTS, Entry, Item};

use crate::bags::bag_slot;
use crate::combat::Combat;
use crate::state::CombatState;

impl<S: CombatState> Combat<S> {
    /// Wears a player's gear a point for what happened in a fight: `hurt` a piece of its armor,
    /// `hit` and `parried` its main hand, `blocked` its off hand.
    pub(crate) fn wear(&mut self, id: i64, kind: &str) {
        let slots: Vec<&str> = match kind {
            "hurt" => {
                let armor: Vec<&str> = EQUIPMENT_SLOTS
                    .iter()
                    .copied()
                    .filter(|s| *s != "mainHand" && *s != "offHand" && self.wears(id, s))
                    .collect();
                if armor.is_empty() {
                    return;
                }
                let n = ((self.wear_rolls)() * armor.len() as f64) as usize % armor.len();
                vec![armor[n]]
            }
            "hit" | "parried" => vec!["mainHand"],
            "blocked" => vec!["offHand"],
            _ => return,
        };
        self.wear_down(id, &slots, |it, e| items::wear(it, e, 1));
    }

    /// Whether what a player wears in a slot wears down.
    fn wears(&self, id: i64, slot: &str) -> bool {
        let Some(e) = self.loot.bags.get(&id).and_then(|b| b.worn.get(slot)) else {
            return false;
        };
        let (it, known) = self.loot.items.resolve(e);
        known && items::durability(&it) > 0
    }

    /// Wears a share of each worn piece's most off it (wearShare).
    pub(crate) fn wear_share(&mut self, id: i64, share: f64) {
        self.wear_down(id, EQUIPMENT_SLOTS, |it, e| {
            if items::durability(it) == 0 {
                return 0;
            }
            items::wear_share(it, e, share)
        });
    }

    /// Wears what a player wears in those slots as `by` says, and tells it, redressing it when
    /// something's broken now.
    pub(crate) fn wear_down(&mut self, id: i64, slots: &[&str], by: impl Fn(&Item, &mut Entry) -> i64) {
        let lib = self.loot.items.clone();
        let Some(b) = self.loot.bags.get_mut(&id) else {
            return;
        };
        let (mut worn, mut broke) = (0, false);
        for slot in slots {
            let Some(e) = b.worn.get_mut(*slot) else { continue };
            let (it, known) = lib.resolve(e);
            if !known {
                continue;
            }
            let was = items::broken(&it, e);
            let took = by(&it, e);
            if took > 0 {
                worn += took;
                broke = broke || (!was && items::broken(&it, e));
            }
        }
        if worn == 0 {
            return;
        }
        if broke {
            self.redress(id);
        }
        self.bags_changed(id);
    }

    /// Each entry a player wears and carries that's lost durability, with its item, by place: an
    /// equipment slot or bag:N.
    pub fn worn_out(&self, id: i64) -> BTreeMap<String, (Item, Entry)> {
        let mut out = BTreeMap::new();
        let Some(b) = self.loot.bags.get(&id) else {
            return out;
        };
        let mut keep = |place: String, e: &Entry| {
            if e.worn > 0 {
                let (it, known) = self.loot.items.resolve(e);
                if known {
                    out.insert(place, (it, e.clone()));
                }
            }
        };
        for slot in EQUIPMENT_SLOTS {
            if let Some(e) = b.worn.get(*slot) {
                keep(slot.to_string(), e);
            }
        }
        for (n, e) in b.carried().enumerate() {
            if let Some(e) = e {
                keep(format!("bag:{n}"), e);
            }
        }
        out
    }

    /// Repairs what's at a place, or with "" everything, at `rate` of the cost, and says what it
    /// cost. It's an error, carrying the cost, when the player can't pay, and then nothing's
    /// mended.
    pub fn mend(&mut self, id: i64, place: &str, rate: f64) -> Result<i64, i64> {
        let mut worn = self.worn_out(id);
        if !place.is_empty() {
            worn.retain(|at, _| at == place);
        }
        let mut cost: i64 = worn.values().map(|(it, e)| items::repair_cost(it, e)).sum();
        if cost > 0 && rate < 1.0 {
            cost = ((cost as f64 * rate).round() as i64).max(1);
        }
        if cost == 0 {
            return Ok(0);
        }
        let b = self.loot.bags.entry(id).or_default();
        if cost > b.gold {
            return Err(cost);
        }
        b.gold -= cost;
        let mut broken = false;
        for (at, (it, e)) in &worn {
            broken = broken || items::broken(it, e);
            if let Some(n) = bag_slot(at) {
                if let Some(Some(e)) = b.slot_mut(n) {
                    e.worn = 0;
                }
            } else if let Some(e) = b.worn.get_mut(at) {
                e.worn = 0;
            }
        }
        if broken {
            self.redress(id);
        }
        self.bags_changed(id);
        Ok(cost)
    }
}
