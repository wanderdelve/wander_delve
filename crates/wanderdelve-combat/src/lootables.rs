//! Lootable placed objects (game/lootables.go): a crate, a satchel or a chest a player opens
//! within reach of its edge, rolled for it as it opens one, and full again for it after its
//! refill. A secret fills once, never rolls and isn't shared: opening it finds it. One a quest
//! points at opens only for those on the quest with that objective unfinished, and opening it uses
//! it for the quest too.
//!
//! Combat keeps the objects and what they hold. The server keeps when each character last opened
//! each, by key, object:<continent>:<id>, and does what opening one means outside loot: quests,
//! secrets and reading. A party sharing an object's bag comes with parties.

use std::collections::BTreeMap;
use std::sync::Arc;

use wanderdelve_protocol::messages::{LootableSpot, LootablesFromServer, ServerMessage};
use wanderdelve_rules::items::{Entry, Wanted};
use wanderdelve_world::Lootable;

use crate::combat::Combat;
use crate::loot::{Holder, LOOT_REACH_FT, LootBag, gold_drop};
use crate::state::CombatState;
use crate::time::seconds;
use crate::xp::{KillGroup, SHARE_FT};

/// Marks a lootable placed object's key in openLoot and takeLoot, "loot:<object id>".
pub const LOOT_PREFIX: &str = "loot:";

/// The key a character's last opening of a lootable placed object is kept by.
pub fn looted_key(continent: &str, id: &str) -> String {
    format!("object:{continent}:{id}")
}

/// What a lootable placed object holds for each player who's opened it and not emptied it.
#[derive(Debug, Clone)]
pub struct ObjectHolder {
    pub lootable: Arc<Lootable>,
    pub continent: String,
    pub bags: BTreeMap<i64, LootBag>,
}

impl ObjectHolder {
    pub fn spot(&self) -> (String, [f64; 3]) {
        (self.continent.clone(), [self.lootable.x, 0.0, self.lootable.z])
    }

    /// How far a player at a place is from its edge, or infinitely far on another continent.
    pub fn reach(&self, continent: &str, at: [f64; 3]) -> f64 {
        if self.continent != continent {
            return f64::INFINITY;
        }
        (at[0] - self.lootable.x).hypot(at[2] - self.lootable.z) - self.lootable.edge
    }
}

impl<S: CombatState> Combat<S> {
    /// Gives combat the world's lootable placed objects, by continent.
    pub fn set_lootables(&mut self, lootables: BTreeMap<String, Vec<Arc<Lootable>>>) {
        self.loot.lootables = lootables;
    }

    /// The lootable object with an id on a continent.
    pub fn lootable_named(&self, continent: &str, id: &str) -> Option<Arc<Lootable>> {
        self.loot
            .lootables
            .get(continent)?
            .iter()
            .find(|o| o.id == id)
            .cloned()
    }

    /// Where the lootable placed objects on a player's continent are, in a world that has any, so
    /// a continent with none clears the last one's (greetLootables).
    pub fn lootables_for(&self, id: i64) -> Option<ServerMessage> {
        if self.loot.lootables.is_empty() {
            return None;
        }
        let continent = &self.units.get(&id)?.body.continent;
        let spots = self
            .loot
            .lootables
            .get(continent)
            .map(|list| {
                list.iter()
                    .map(|o| LootableSpot {
                        key: format!("{LOOT_PREFIX}{}", o.id),
                        at: [o.x, o.z],
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(ServerMessage::Lootables(LootablesFromServer { lootables: spots }))
    }

    /// The holder for a lootable placed object on a player's continent, by its key in the
    /// protocol, when it's lootable and someone's opened it.
    pub(crate) fn object_held(&self, id: i64, key: &str) -> Option<Holder> {
        let object = key.strip_prefix(LOOT_PREFIX)?;
        let continent = &self.units.get(&id)?.body.continent;
        let k = looted_key(continent, object);
        self.loot.objects.contains_key(&k).then_some(Holder::Object(k))
    }

    /// The holder for a lootable placed object a player opens, rolling it a bag when it hasn't one
    /// and the object's full for it, or None once it's said why not. An object with text to read
    /// shows its text when it has nothing for the player, and keeps it as read when it opens.
    pub(crate) fn fill_object(&mut self, id: i64, key: &str) -> Option<Holder> {
        let (continent, at) = self
            .units
            .get(&id)
            .map(|u| (u.body.continent.clone(), u.body.at))?;
        let object = key.strip_prefix(LOOT_PREFIX);
        let there = |l: &Arc<Lootable>| self.object_there(id, &l.id, [l.x, l.z]);
        let Some(lootable) = object
            .and_then(|o| self.lootable_named(&continent, o))
            .filter(there)
        else {
            self.answer(id, "error", "There's nothing to loot.");
            return None;
        };
        if self.fallen(id) {
            let why = self.dead_message(id);
            self.answer(id, "error", why);
            return None;
        }
        let k = looted_key(&continent, &lootable.id);
        let o = self
            .loot
            .objects
            .entry(k.clone())
            .or_insert_with(|| ObjectHolder {
                lootable: lootable.clone(),
                continent: continent.clone(),
                bags: BTreeMap::new(),
            });
        if o.reach(&continent, at) > LOOT_REACH_FT {
            self.answer(id, "error", "You're too far away to loot that.");
            return None;
        }
        let h = Holder::Object(k.clone());
        if self.bag_of(&h, id).is_none() {
            let open =
                self.quest_gate(id, &continent, &lootable) && self.state.may_open(id, &continent, &lootable);
            if !open || !self.full_for(id, &lootable, &continent) {
                return self.nothing_in(id, &continent, &lootable, open);
            }
            if !self.fill(&k, id) {
                return self.nothing_in(id, &continent, &lootable, true);
            }
        }
        if lootable.readable {
            self.state.read_object(id, &continent, &lootable.id, false);
        }
        Some(h)
    }

    /// Rolls a lootable object's bag as a player opens it, full for it: its own; a party sharing
    /// one comes with parties. It's opened for it, and used for its quests, and it says whether it
    /// holds anything for the player.
    fn fill(&mut self, key: &str, id: i64) -> bool {
        let Some(o) = self.loot.objects.get(key) else {
            return false;
        };
        let (lootable, continent) = (o.lootable.clone(), o.continent.clone());
        let g = self.object_group(key, id);
        let bag = if g.party {
            self.share_bag(&g, |c, looter| c.roll_object_loot(&lootable, looter))
        } else {
            self.roll_object_loot(&lootable, id)
        };
        let now = self.now();
        for q in &g.players {
            if lootable.secret {
                self.state.found_secret(*q, &continent, &lootable.id);
            }
            self.state.opened(*q, &continent, &lootable, now);
        }
        if bag.empty() {
            return false;
        }
        let h = Holder::Object(key.to_string());
        self.keep_shared(&h, &bag, &g.players, id);
        self.bag_of(&h, id).is_some()
    }

    /// Who shares a lootable object a player opens: it alone, or in a party, with the members
    /// within SHARE_FT of it for whom it's full and whose quests let them open it. A secret is
    /// never shared: each finds it for itself.
    fn object_group(&mut self, key: &str, id: i64) -> KillGroup {
        let alone = KillGroup {
            players: vec![id],
            ..KillGroup::default()
        };
        let members = self.state.party_of(id);
        let Some(o) = self.loot.objects.get(key) else {
            return alone;
        };
        let (lootable, continent) = (o.lootable.clone(), o.continent.clone());
        if members.len() <= 1 || lootable.secret {
            return alone;
        }
        let (rule, threshold) = self.state.loot_rule(id);
        let mut g = KillGroup {
            party: true,
            rule,
            threshold,
            ..KillGroup::default()
        };
        for q in members {
            let Some(u) = self.units.get(&q).filter(|u| u.player) else {
                continue;
            };
            let (c, at) = (u.body.continent.clone(), u.body.at);
            let near = self
                .loot
                .objects
                .get(key)
                .is_some_and(|o| o.reach(&c, at) <= SHARE_FT);
            if q != id && !near {
                continue;
            }
            let open =
                self.quest_gate(q, &continent, &lootable) && self.state.may_open(q, &continent, &lootable);
            if q == id || open && self.full_for(q, &lootable, &continent) {
                g.players.push(q);
            }
        }
        if g.players.len() == 1 {
            return alone;
        }
        g
    }

    /// Says a lootable object has nothing for a player, or shows its text when it has some.
    /// `open` says whether its quest lets the player open it. It's always None.
    fn nothing_in(&mut self, id: i64, continent: &str, lootable: &Lootable, open: bool) -> Option<Holder> {
        if lootable.readable {
            self.state.read_object(id, continent, &lootable.id, true);
        } else if !open {
            self.answer(id, "error", "You can't open that now.");
        } else {
            self.answer(id, "error", "It's empty.");
        }
        None
    }

    /// Whether a lootable object's full for a player: it's never opened it, or its refill has
    /// passed since, unless it fills only once.
    fn full_for(&self, id: i64, lootable: &Lootable, continent: &str) -> bool {
        let Some(at) = self.state.looted_at(id, &looted_key(continent, &lootable.id)) else {
            return true;
        };
        !lootable.never && !self.now().before(at.add(seconds(lootable.refill)))
    }

    /// Rolls what a lootable object holds for a player: its table's band for its level, gold, gear
    /// and a pick from each pool that comes up, and its fixed items, each at its chance.
    fn roll_object_loot(&mut self, lootable: &Lootable, id: i64) -> LootBag {
        let library = self.loot.items.clone();
        let primary = self.first_primary(id);
        let mut bag = LootBag::default();
        let add = |cm: &mut Self, bag: &mut LootBag, item: &str, least: i64, most: i64| {
            if let Some(it) = library.item(item) {
                let count = least + (((cm.roll)() * (most - least + 1) as f64) as i64).min(most - least);
                bag.items.push(Some(Entry {
                    item: it.id.clone(),
                    count,
                    ..Entry::default()
                }));
            }
        };
        if let Some(band) = lootable.band() {
            bag.gold = gold_drop(lootable.level, band.gold, (self.roll)());
            if band.gear > 0.0 && (self.roll)() < band.gear {
                let w = Wanted {
                    level: lootable.level,
                    primary,
                    ..Wanted::default()
                };
                if let Some(e) = library.roll(&w, &mut || (self.roll)()) {
                    bag.items.push(Some(e));
                }
            }
            for pool in &band.pools {
                if !pool.items.is_empty() && (self.roll)() < pool.chance {
                    let (least, most) = pool.counts();
                    let at = (((self.roll)() * pool.items.len() as f64) as usize).min(pool.items.len() - 1);
                    add(self, &mut bag, &pool.items[at], least, most);
                }
            }
        }
        for f in &lootable.items {
            if (self.roll)() < f.odds() {
                let (least, most) = f.counts();
                add(self, &mut bag, &f.item, least, most);
            }
        }
        bag
    }
}
