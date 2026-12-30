//! Vendors (game/vendor.go): a placed NPC with a `vendor` sells the items it lists, at their
//! prices less what its faction knocks off for those it likes, buys what you bring for a quarter
//! of their worth, and mends gear if it repairs. Its shop is part of a talk with it, and closes as
//! the talk ends.

use wanderdelve_protocol::messages::{ServerMessage, VendorFromServer, Ware};
use wanderdelve_rules::items::{Entry, durability};

use crate::bags::bag_slot;
use crate::combat::Combat;
use crate::inventory::sell_price;
use crate::loot::coin_words;
use crate::state::CombatState;

/// No one: a shop's items as they show before play shows them to its own player.
const NOBODY: i64 = 0;

fn entry(item: &str) -> Entry {
    Entry {
        item: item.to_string(),
        ..Entry::default()
    }
}

impl<S: CombatState> Combat<S> {
    /// Opens a vendor's shop in a player's talk with it, and sends what it sells.
    pub(crate) fn open_shop(&mut self, id: i64, npc: i64) {
        if let Some(t) = self.lore_mut(id).talk.as_mut() {
            t.shopping = true;
        }
        let m = VendorFromServer {
            npc,
            items: self.wares(id, npc),
            repairs: self.repairs(npc),
        };
        self.send(id, &ServerMessage::Vendor(m));
    }

    /// What a vendor sells and asks, or nothing for one that isn't a vendor.
    fn vendor_of(&self, npc: i64) -> wanderdelve_world::creatures::Vendor {
        self.mob_of(npc)
            .and_then(|d| d.placing.vendor.clone())
            .unwrap_or_default()
    }

    /// Whether a vendor mends gear: as it's marked, or else when it sells weapons or armor.
    pub(crate) fn repairs(&self, npc: i64) -> bool {
        let Some(v) = self.mob_of(npc).and_then(|d| d.placing.vendor.as_ref()) else {
            return false;
        };
        v.repairs.unwrap_or_else(|| {
            v.sells.iter().any(|id| {
                let (it, known) = self.loot.items.resolve(&entry(id));
                known && durability(&it) > 0
            })
        })
    }

    /// What a vendor sells as a player sees it, at vendor:0 and up. Items the world hasn't got,
    /// or without a price, are left out, keeping the others' slots.
    fn wares(&self, id: i64, npc: i64) -> Vec<wanderdelve_protocol::messages::ShownItem> {
        let vendor = self.vendor_of(npc);
        let mut out = Vec::new();
        for (i, item) in vendor.sells.iter().enumerate() {
            let e = entry(item);
            let (it, known) = self.loot.items.resolve(&e);
            if known && it.price > 0 {
                let mut s = self.shown_item(id, &format!("vendor:{i}"), &e);
                s.price = self.price_at(id, npc, vendor.price_of(item, it.price));
                out.push(s);
            }
        }
        out
    }

    /// A vendor's shop as it shows to no one in particular: each item with a price at its own
    /// vendor slot, with its stats as the item has them and the price before any discount.
    pub(crate) fn wares_of(&self, npc: i64) -> Vec<Ware> {
        let vendor = self.vendor_of(npc);
        let mut out = Vec::new();
        for (i, item) in vendor.sells.iter().enumerate() {
            let e = entry(item);
            let (it, known) = self.loot.items.resolve(&e);
            if !known || it.price <= 0 {
                continue;
            }
            let mut s = self.shown_item(NOBODY, &format!("vendor:{i}"), &e);
            s.price = vendor.price_of(item, it.price);
            s.stats = it.stats.clone();
            let sp = it.spell_power();
            if sp > 0.0 {
                *s.stats.entry("spellPower".into()).or_default() += sp;
            }
            out.push(Ware {
                item: s,
                standing: self.need_of(it.requires_standing.as_ref()),
                profession: it
                    .requires_profession
                    .as_ref()
                    .map(|n| n.profession.clone())
                    .unwrap_or_default(),
                teaches: None,
            });
        }
        out
    }

    /// The vendor a player has a shop open with, if it's `npc` and the talk can go on.
    fn shop(&mut self, id: i64, npc: i64) -> bool {
        let open = self
            .lore
            .players
            .get(&id)
            .and_then(|l| l.talk.as_ref())
            .is_some_and(|t| t.npc == npc && t.shopping);
        if !open {
            return false;
        }
        let vendor = self.mob_of(npc).is_some_and(|d| d.placing.vendor.is_some());
        if !vendor || self.talk_over(id, npc) {
            self.end_talk(id);
            return false;
        }
        true
    }

    /// Has a vendor mend what's at a place, or with "" everything a player wears and carries
    /// (repair).
    pub fn repair(&mut self, id: i64, npc: i64, place: &str) {
        if !self.present(id) || !self.shop(id, npc) {
            return;
        }
        if !self.repairs(npc) {
            self.answer(id, "error", "They don't repair.");
            return;
        }
        match self.mend(id, place, 1.0 - self.discount_of(id, npc)) {
            Err(_) => self.answer(id, "error", "You can't afford to repair that."),
            Ok(0) => self.answer(id, "error", "That doesn't need repairing."),
            Ok(cost) => {
                let said = format!("You pay {} for repairs.", coin_words(cost));
                self.answer(id, "status", &said);
            }
        }
    }

    /// Buys `count` of what's at a vendor slot, 1 at least, into the bags (buy).
    pub fn buy(&mut self, id: i64, npc: i64, slot: &str, count: i64) {
        if !self.present(id) || !self.shop(id, npc) {
            return;
        }
        let vendor = self.vendor_of(npc);
        let n = slot.strip_prefix("vendor:").and_then(|n| n.parse::<usize>().ok());
        let Some(item) = n.and_then(|n| vendor.sells.get(n)) else {
            self.answer(id, "error", "They don't sell that.");
            return;
        };
        let e = entry(item);
        let (it, known) = self.loot.items.resolve(&e);
        if !known || it.price <= 0 {
            self.answer(id, "error", "They don't sell that.");
            return;
        }
        if it.requires_standing.is_some()
            && let Some(why) = self.lacks_profession(id, &it, "buy")
        {
            self.answer(id, "error", &why);
            return;
        }
        let count = count.max(1).min(it.stack_of());
        let cost = self.price_at(id, npc, vendor.price_of(item, it.price)) * count;
        if self.bags(id).gold < cost {
            self.answer(id, "error", "You can't afford that.");
            return;
        }
        let b = self.loot.bags.entry(id).or_default();
        if !b.carry(&it, &e, count) {
            self.answer(id, "error", "Your bags are full.");
            return;
        }
        b.gold -= cost;
        self.bags_changed(id);
    }

    /// Takes `copper` from player `id`'s coin, if they have that much, and says whether it did.
    pub fn pay(&mut self, id: i64, copper: i64) -> bool {
        if self.bags(id).gold < copper {
            return false;
        }
        self.loot.bags.entry(id).or_default().gold -= copper;
        self.bags_changed(id);
        true
    }

    /// Sells the whole stack at a carried slot, or with "junk" every poor item carried (sell).
    pub fn sell(&mut self, id: i64, npc: i64, slot: &str) {
        if !self.present(id) || !self.shop(id, npc) {
            return;
        }
        if slot == "junk" {
            self.sell_junk(id);
            return;
        }
        let at = bag_slot(slot).and_then(|n| self.bags(id).slot(n).cloned().flatten());
        let Some(e) = at else {
            self.answer(id, "error", "There's nothing there.");
            return;
        };
        let (it, known) = self.loot.items.resolve(&e);
        if !known || it.worth() <= 0 {
            self.answer(id, "error", "They won't buy that.");
            return;
        }
        let paid = sell_price(&it) * e.counted();
        let b = self.loot.bags.entry(id).or_default();
        if let Some(s) = bag_slot(slot).and_then(|n| b.slot_mut(n)) {
            *s = None;
        }
        b.gold += paid;
        self.state.counted_coin(id, paid);
        self.bags_changed(id);
    }

    /// Sells every poor item carried that has a price.
    fn sell_junk(&mut self, id: i64) {
        let items = self.loot.items.clone();
        let b = self.loot.bags.entry(id).or_default();
        let mut paid = 0;
        for slot in b.carried_mut() {
            let Some(e) = slot else { continue };
            let (it, known) = items.resolve(e);
            if known && it.quality == "poor" && it.worth() > 0 {
                paid += sell_price(&it) * e.counted();
                *slot = None;
            }
        }
        if paid == 0 {
            self.answer(id, "error", "You have no junk to sell.");
            return;
        }
        self.loot.bags.entry(id).or_default().gold += paid;
        self.state.counted_coin(id, paid);
        self.bags_changed(id);
    }
}
