//! What players do with their bags in play (game/bags.go, bagsort.go and gear.go): giving them
//! things, moving and destroying what they have, wearing gear, sorting, and what each is shown
//! of an item. What's worn counts toward a player's stats as it's dressed.

use wanderdelve_protocol::messages::{
    GearFromServer, InventoryFromServer, ServerMessage, ShownEnchant, ShownItem, ShownProfessionNeed,
    ShownStandingNeed,
};
use wanderdelve_rules::combat::{Build, Class, item_ability_id};
use wanderdelve_rules::items::EQUIPMENT_SLOTS;
use wanderdelve_rules::items::{self, Entry, Item, is_weapon, stats_for};

use crate::bags::{Bag, Bags, HELD_SLOTS, bag_slot, bag_slot_of, can_wear, worn_place};
use crate::combat::Combat;
use crate::gear::{equip, wear_gear};
use crate::state::CombatState;
use crate::stealth::effect_of;

/// The kinds of item, in the order sorting puts them.
pub const KINDS: &[&str] = &[
    "gear",
    "tool",
    "consumable",
    "quest",
    "material",
    "recipe",
    "bag",
    "other",
    "junk",
];

/// A vendor pays this share of an item's worth for it.
pub const SELL_SHARE: i64 = 4;

/// Qualities, best first, for sorting.
fn quality_rank(q: &str) -> usize {
    ["legendary", "epic", "rare", "uncommon", "common", "poor"]
        .iter()
        .position(|r| *r == q)
        .unwrap_or(6)
}

/// What a vendor pays for an item.
pub fn sell_price(it: &Item) -> i64 {
    (it.worth() / SELL_SHARE).max(1)
}

impl<S: CombatState> Combat<S> {
    /// What a player has.
    pub fn bags(&self, id: i64) -> Bags {
        self.loot.bags.get(&id).cloned().unwrap_or_default()
    }

    /// Puts what a player had as it enters, settled into the world's items, before it comes into
    /// combat, which counts what it wears.
    pub fn set_bags(&mut self, id: i64, kept: Bags) {
        let settled = Bags::settled(kept, &self.loot.items);
        self.loot.bags.insert(id, settled);
    }

    /// Gives a player its starting gear, once, before it comes into combat, which counts what it
    /// wears. Says whether it gave it anything, for the server to keep.
    pub fn give_starting(&mut self, id: i64, class: Option<&Class>, build: &Build, level: i64) -> bool {
        let lib = self.loot.items.clone();
        self.loot
            .bags
            .entry(id)
            .or_default()
            .give_starting(&lib, class, build, level)
    }

    /// What kind of thing an item is, for sorting and filtering bags: the kind it declares, or one
    /// worked out from its fields and the world's quests and recipes, never a player's, so it
    /// doesn't change under them.
    pub fn kind_of(&self, it: &Item, e: &Entry) -> String {
        let kind = if KINDS.contains(&it.kind.as_str()) {
            it.kind.as_str()
        } else if self.loot.quest_items.contains(&e.item) {
            "quest"
        } else if it.quality == "poor" {
            "junk"
        } else if it.slots > 0 {
            "bag"
        } else if it.gather_tool.is_some() {
            "tool"
        } else if !it.slot.is_empty() {
            "gear"
        } else if !it.teaches.is_empty() {
            "recipe"
        } else if it.r#use.is_some() || it.makes.is_some() || it.enchant.is_some() || it.boost.is_some() {
            "consumable"
        } else if self.loot.materials.contains(&e.item) {
            "material"
        } else {
            "other"
        };
        kind.to_string()
    }

    /// Tells a player what it wears and carries, and its gold (sendBags).
    pub fn send_bags(&mut self, id: i64) {
        let b = self.bags(id);
        let mut shown = Vec::new();
        for slot in EQUIPMENT_SLOTS {
            if let Some(e) = b.worn.get(*slot) {
                shown.push(self.shown_item(id, slot, e));
            }
        }
        for (k, bag) in b.bags.iter().enumerate() {
            if let Some(bag) = bag {
                shown.push(self.shown_item(id, &format!("bags:{k}"), &bag.item));
            }
        }
        for (i, e) in b.carried().enumerate() {
            if let Some(e) = e {
                shown.push(self.shown_item(id, &format!("bag:{i}"), e));
            }
        }
        let wanted = self.wanted_key(id);
        if self.lore.players.contains_key(&id) {
            self.lore_mut(id).wanted_sent = wanted;
        }
        let m = ServerMessage::Inventory(InventoryFromServer {
            items: shown,
            gold: b.gold,
        });
        self.send(id, &m);
    }

    /// An entry as its owner's client shows it (shownItem). What quests and professions add to it
    /// comes with them.
    pub fn shown_item(&self, id: i64, at: &str, e: &Entry) -> ShownItem {
        let (it, known) = self.loot.items.resolve(e);
        let following = it.stats.get(items::WEARER_PRIMARY).copied().unwrap_or(0.0);
        let it = it.for_wearer(&self.first_primary(id));
        let mut s = ShownItem {
            at: at.to_string(),
            name: it.name.clone(),
            quality: it.quality.clone(),
            item_level: it.item_level,
            slot: it.slot.clone(),
            armor_type: it.armor_type.clone(),
            weapon_type: it.weapon_type.clone(),
            icon: it.icon.clone(),
            icon_colors: it.icon_colors.clone(),
            description: it.description.clone(),
            stats: it.stats.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            colors: it.colors.clone(),
            price: it.price,
            stack: it.stack_of(),
            count: e.counted(),
            lost: !known,
            slots: it.slots,
            ..ShownItem::default()
        };
        if following > 0.0 {
            s.following = following;
            s.follows_as = self.first_primary(id);
            s.other_primaries = self.other_primaries(id);
        }
        if it.worth() > 0 {
            s.sell_price = sell_price(&it);
        }
        if known {
            s.kind = self.kind_of(&it, e);
        }
        let most = items::durability(&it);
        if most > 0 {
            s.durability = [(most - e.worn).max(0), most];
            s.repair_cost = items::repair_cost(&it, e);
        }
        if !it.slot.is_empty() {
            s.required_level = it.required();
            s.armor = it.armor() + it.stats.get("armor").copied().unwrap_or(0.0);
        }
        if it.r#use.is_some() {
            s.r#use = item_ability_id(&it.id);
            s.consumed = it.consumed;
            s.required_level = it.required();
            if let Some(a) = self
                .units
                .get(&id)
                .and_then(|u| u.class())
                .and_then(|c| c.ability(&s.r#use))
            {
                s.use_text = a.description.clone();
            }
        }
        if let Some(need) = &it.requires_standing {
            s.requires_standing = Some(ShownStandingNeed {
                text: self.standing_words(&need.faction, &need.standing),
                ready: self.has_standing(id, &need.faction, &need.standing),
            });
        }
        if let Some(need) = &it.requires_profession {
            s.requires_profession = Some(ShownProfessionNeed {
                name: self.profession_name(&need.profession),
                skill: need.skill,
                ready: self.skill_in(id, &need.profession) >= need.skill,
            });
        }
        if let Some(en) = &it.enchanted {
            s.enchanted = Some(ShownEnchant {
                name: en.scroll.clone(),
                stats: en.stats.iter().map(|(k, v)| (k.clone(), *v)).collect(),
                ..ShownEnchant::default()
            });
        }
        if let Some(en) = &it.enchant {
            s.enchant = Some(ShownEnchant {
                slot: en.slot.clone(),
                stats: stats_for(&en.stats, &self.first_primary(id))
                    .into_iter()
                    .collect(),
                ..ShownEnchant::default()
            });
        }
        s.starts_quest = self.loot.quest_starters.contains(&e.item);
        s.readable = !it.text.is_empty();
        s.wanted = self.wanted_items(id).contains(&e.item);
        if !it.teaches.is_empty() {
            s.teaches = self.shown_teaches_for(id, &it.teaches);
        }
        if let Some(m) = &it.makes {
            s.makes = true;
            s.use_text = self.makes_text(m);
            s.required_level = it.required();
        }
        let caster = self
            .units
            .get(&id)
            .and_then(|u| u.class())
            .is_some_and(|c| crate::gear::casts_through_weapons(c));
        let sp = crate::gear::as_held(&it, caster).spell_power();
        if sp > 0.0 {
            *s.stats.entry("spellPower".to_string()).or_default() += sp;
        } else if is_weapon(&it.weapon_type) {
            let hit = it.weapon_hit();
            s.damage = [hit.min, hit.max];
            s.speed = hit.speed;
        }
        s
    }

    /// Puts `count` of an item in a player's bags, or gives none if they don't all fit (give).
    pub fn give(&mut self, id: i64, e: &Entry, count: i64) -> Result<(), String> {
        let (it, _) = self.loot.items.resolve(e);
        if !self.loot.bags.entry(id).or_default().carry(&it, e, count) {
            return Err("Your bags are full.".to_string());
        }
        self.bags_changed(id);
        Ok(())
    }

    /// Gives a player copper, or takes it with a negative amount, never below none (addGold).
    pub fn add_gold(&mut self, id: i64, copper: i64) {
        let b = self.loot.bags.entry(id).or_default();
        b.gold = (b.gold + copper).max(0);
        self.state.counted_coin(id, copper);
        self.bags_changed(id);
    }

    /// Changes what a player has, which the server then tells it and keeps.
    pub fn change_bags<R>(&mut self, id: i64, change: impl FnOnce(&mut Bags) -> R) -> R {
        let r = change(self.loot.bags.entry(id).or_default());
        self.bags_changed(id);
        r
    }

    /// The world's items.
    pub fn items(&self) -> &items::Library {
        &self.loot.items
    }

    /// Whether an item is one a quest asks for.
    pub fn quest_item(&self, item: &str) -> bool {
        self.loot.quest_items.contains(item)
    }

    /// What a player has changed: the server tells it and keeps it (bagsChanged).
    pub(crate) fn bags_changed(&mut self, id: i64) {
        self.state.carried_changed(id);
        self.quest_bags_changed(id);
        self.send_crafting(id);
    }

    /// Whether a place is worn gear that has to stay on while its wearer fights.
    fn locked_in_combat(&self, id: i64, place: &str) -> bool {
        bag_slot(place).is_none()
            && bag_slot_of(place).is_none()
            && !HELD_SLOTS.contains(&place)
            && self.in_combat(id, self.now())
    }

    /// Moves what's at `from` to `to` (moveItem): what's there goes back to `from`, and the same
    /// items stack. count moves that many of a stack into an empty slot.
    pub fn move_item(&mut self, id: i64, from: &str, to: &str, count: i64) {
        if !self.units.contains_key(&id) {
            return;
        }
        if let Err(why) = self.move_item_now(id, from, to, count) {
            self.answer(id, "error", &why);
            return;
        }
        self.bags_changed(id);
        if bag_slot(from).is_none() || bag_slot(to).is_none() {
            self.redress(id);
        }
    }

    fn move_item_now(&mut self, id: i64, from: &str, to: &str, count: i64) -> Result<(), String> {
        let b = self.bags(id);
        if !b.valid_place(from) || !b.valid_place(to) || from == to {
            return Err("That can't go there.".to_string());
        }
        let Some(moving) = b.at(from) else {
            return Err("There's nothing there.".to_string());
        };
        if bag_slot_of(from).is_some() || bag_slot_of(to).is_some() {
            return self.move_bag(id, from, to);
        }
        if self.locked_in_combat(id, from) || self.locked_in_combat(id, to) {
            return Err("You can't change that in combat.".to_string());
        }
        if self.fallen(id) && (worn_place(from) || worn_place(to)) {
            return Err("You can't change what you wear while you're dead.".to_string());
        }
        let there = b.at(to);
        let (it, _) = self.loot.items.resolve(&moving);
        let (to_bag, from_bag) = (bag_slot(to).is_some(), bag_slot(from).is_some());
        let mut b = b;
        if count > 0 && count < moving.counted() {
            if !from_bag || !to_bag || there.as_ref().is_some_and(|t| !t.same(&moving)) {
                return Err("Split a stack into an empty backpack slot.".to_string());
            }
            b.split_stack(from, to, moving, count, it.stack_of())?;
            self.loot.bags.insert(id, b);
            return Ok(());
        }
        if let Some(there) = &there
            && to_bag
            && from_bag
            && there.same(&moving)
        {
            b.merge_stacks(from, to, moving, there.clone(), it.stack_of());
            self.loot.bags.insert(id, b);
            return Ok(());
        }
        if !to_bag {
            self.wearable(id, &it, to)?;
        }
        if let Some(there) = &there
            && !from_bag
        {
            let (other, _) = self.loot.items.resolve(there);
            if self.wearable(id, &other, from).is_err() {
                return Err(format!("{} can't go where {} was.", other.name, it.name));
            }
        }
        let bump = self.pushed_out(&b, from, to, &it);
        b.swap(from, to, moving, bump)?;
        self.loot.bags.insert(id, b);
        Ok(())
    }

    /// Says why a player can't wear an item at an equipment slot now.
    fn wearable(&self, id: i64, it: &Item, slot: &str) -> Result<(), String> {
        let f = self.units.get(&id).and_then(|u| u.fighter.as_ref());
        let (class, build, level) = match f {
            Some(f) => (f.class.as_deref(), f.build.clone(), f.level),
            None => (None, Default::default(), 0),
        };
        can_wear(class, &build, level, it, slot, &self.gear_allowed(id))?;
        match self.lacks_profession(id, it, "wear") {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// Moves a bag into or out of a bag slot, or between two. A bag going in swaps with the one
    /// there, whose things move into it if they fit. A bag coming out has to be empty, and can't
    /// go into its own slots. Only a bag goes in a bag slot.
    fn move_bag(&mut self, id: i64, from: &str, to: &str) -> Result<(), String> {
        let mut b = self.bags(id);
        if let Some(k) = bag_slot_of(from) {
            if let Some(j) = bag_slot_of(to) {
                b.bags.swap(k, j);
                self.loot.bags.insert(id, b);
                return Ok(());
            }
            // Taking it out is putting what's at `to` in, if anything's there.
            if b.at(to).is_some() {
                return self.move_bag(id, to, from);
            }
            let Some(n) = bag_slot(to) else {
                return Err("A bag can't be worn.".to_string());
            };
            if b.within(n) == Some(k) {
                return Err("A bag can't go inside itself.".to_string());
            }
            if b.bag_holds_any(k) {
                return Err("Empty the bag first.".to_string());
            }
            // The slot it goes in is found before the bag goes, which moves the places after it.
            let place = b.locate(n).expect("a carried slot");
            let out = b.bags[k].take().expect("a bag there");
            *b.located_mut(place) = Some(out.item);
            self.loot.bags.insert(id, b);
            return Ok(());
        }
        // From a carried slot into bag slot k.
        let k = bag_slot_of(to).expect("a bag slot");
        let Some(n) = bag_slot(from) else {
            return Err("Only a bag can go there.".to_string());
        };
        let moving = b.at(from).expect("something there");
        let (it, _) = self.loot.items.resolve(&moving);
        if it.slots <= 0 {
            return Err("Only a bag can go there.".to_string());
        }
        if b.within(n) == Some(k) {
            return Err("Take it out of that bag first.".to_string());
        }
        let mut new_bag = Bag {
            item: moving,
            slots: vec![None; it.slots as usize],
        };
        let Some(old) = b.bags[k].clone() else {
            *b.slot_mut(n).expect("a slot") = None;
            b.bags[k] = Some(new_bag);
            self.loot.bags.insert(id, b);
            return Ok(());
        };
        let things = old.slots.iter().flatten().count();
        if things > new_bag.slots.len() {
            return Err(format!("{} is too small for what's in your bag.", it.name));
        }
        // What's in the old bag keeps its place where the new one has it, and fills in after.
        let mut left = Vec::new();
        for (i, e) in old.slots.into_iter().enumerate() {
            let Some(e) = e else { continue };
            if i < new_bag.slots.len() {
                new_bag.slots[i] = Some(e);
            } else {
                left.push(e);
            }
        }
        let mut left = left.into_iter();
        for slot in new_bag.slots.iter_mut().filter(|s| s.is_none()) {
            match left.next() {
                Some(e) => *slot = Some(e),
                None => break,
            }
        }
        *b.slot_mut(n).expect("a slot") = Some(old.item);
        b.bags[k] = Some(new_bag);
        self.loot.bags.insert(id, b);
        Ok(())
    }

    /// The hand that wearing `it` at `to` empties: a two-handed weapon pushes out the off hand,
    /// and an off hand pushes out a two-handed main hand.
    fn pushed_out(&self, b: &Bags, from: &str, to: &str, it: &Item) -> Option<&'static str> {
        if to == "mainHand" && it.slot == "twoHand" {
            return Some("offHand");
        }
        if to == "offHand"
            && from != "mainHand"
            && let Some(main) = b.worn.get("mainHand")
            && self.loot.items.resolve(main).0.slot == "twoHand"
        {
            return Some("mainHand");
        }
        None
    }

    /// Destroys what's at a place (destroyItem).
    pub fn destroy_item(&mut self, id: i64, place: &str) {
        if !self.units.contains_key(&id) {
            return;
        }
        let mut b = self.bags(id);
        if b.at(place).is_none() || !b.valid_place(place) {
            self.answer(id, "error", "There's nothing there.");
            return;
        }
        if self.locked_in_combat(id, place) {
            self.answer(id, "error", "You can't change that in combat.");
            return;
        }
        if let Some(k) = bag_slot_of(place) {
            if b.bag_holds_any(k) {
                self.answer(id, "error", "Empty the bag first.");
                return;
            }
            b.bags[k] = None;
            self.loot.bags.insert(id, b);
            self.bags_changed(id);
            return;
        }
        b.put(place, None);
        self.loot.bags.insert(id, b);
        self.bags_changed(id);
        if bag_slot(place).is_none() {
            self.redress(id);
        }
    }

    /// Sorts what a player carries: by kind, then quality and item level, highest first, then
    /// name, with stacks of the same item joined (sortBags).
    pub fn sort_bags(&mut self, id: i64) {
        if !self.units.contains_key(&id) {
            return;
        }
        let mut b = self.bags(id);
        let mut all: Vec<(Entry, Item, usize)> = Vec::new();
        for e in b.carried().flatten() {
            let (it, _) = self.loot.items.resolve(e);
            // The same item joins one stack before it's split again.
            if it.stack_of() > 1
                && let Some(h) = all.iter_mut().find(|h| h.0.same(e) && h.0.worn == e.worn)
            {
                h.0.count = h.0.counted() + e.counted();
                continue;
            }
            let kind = self.kind_of(&it, e);
            let rank = KINDS.iter().position(|k| *k == kind).unwrap_or(KINDS.len());
            all.push((e.clone(), it, rank));
        }
        all.sort_by(|a, b| {
            a.2.cmp(&b.2)
                .then(quality_rank(&a.1.quality).cmp(&quality_rank(&b.1.quality)))
                .then(b.1.item_level.cmp(&a.1.item_level))
                .then(a.1.name.cmp(&b.1.name))
                .then(a.0.item.cmp(&b.0.item))
        });
        let mut sorted = Vec::new();
        for (e, it, _) in all {
            let stack = it.stack_of().max(1);
            let mut left = e.counted();
            while left > 0 {
                let mut put = e.clone();
                put.count = left.min(stack);
                if put.count == 1 {
                    put.count = 0;
                }
                sorted.push(put);
                left -= stack;
            }
        }
        let mut sorted = sorted.into_iter();
        for slot in b.carried_mut() {
            *slot = sorted.next();
        }
        self.loot.bags.insert(id, b);
        self.bags_changed(id);
    }

    /// The armor and weapon types a player's `gear` statuses let it use, past its class's.
    pub(crate) fn gear_allowed(&self, id: i64) -> Vec<String> {
        let Some(u) = self.units.get(&id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for key in self.status_keys(id) {
            if let Some(e) = u.statuses.get(&key).and_then(|h| effect_of(&h.def, "gear")) {
                out.extend(e.allows.iter().cloned());
            }
        }
        out
    }

    /// The items a player's worn gear counts as, in equipment slot order (wornGear). An item the
    /// world no longer has, or that it can't wear now, counts for nothing. Each item's slot is
    /// where it's worn, so a one-handed weapon in the off hand swings as one.
    pub(crate) fn worn_gear(&self, id: i64) -> Vec<Item> {
        let Some(b) = self.loot.bags.get(&id) else {
            return Vec::new();
        };
        let primary = self.first_primary(id);
        let mut out = Vec::new();
        for slot in EQUIPMENT_SLOTS {
            let Some(e) = b.worn.get(*slot) else { continue };
            let (mut it, known) = self.loot.items.resolve(e);
            if !known || self.wearable(id, &it, slot).is_err() {
                continue;
            }
            if it.slot == "oneHand" {
                it.slot = slot.to_string();
            }
            let mut it = it.for_wearer(&primary);
            it.broken = items::broken(&it, e);
            out.push(it);
        }
        out
    }

    /// Puts on a player what it's wearing, unless it was given gear to wear (dress).
    pub(crate) fn dress(&mut self, id: i64) {
        let fixed = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .is_none_or(|f| f.class.is_none() || f.fixed_gear);
        if fixed {
            if let Some(u) = self.units.get_mut(&id) {
                let gear = u.fighter.as_ref().map(|f| f.gear.clone()).unwrap_or_default();
                if u.fighter.as_ref().is_some_and(|f| f.class.is_some()) {
                    equip(u, &gear);
                }
            }
            return;
        }
        let gear = self.worn_gear(id);
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        equip(u, &gear);
        if let Some(f) = u.fighter.as_mut() {
            f.gear = gear;
        }
    }

    /// Has a player hold these weapons till it leaves, whatever its gear holds (/weapon), and
    /// tells those near if that changed its look.
    pub fn hold_weapons(&mut self, id: i64, main: &str, off: &str) {
        let Some(f) = self.units.get_mut(&id).and_then(|u| u.fighter.as_mut()) else {
            return;
        };
        f.own_weapons = true;
        if let Some(look) = crate::gear::wear(&f.look, main, off) {
            f.look = look.clone();
            self.tell_of(id, &ServerMessage::Gear(GearFromServer { id, look }));
        }
    }

    /// Whether a player trains with dummies that swing back (/spar), set to `on`.
    pub fn set_sparring(&mut self, id: i64, on: bool) {
        if let Some(f) = self.units.get_mut(&id).and_then(|u| u.fighter.as_mut()) {
            f.sparring = on;
        }
    }

    /// Shows a player's armor and what its gear holds, unless it picked its own weapons, and
    /// tells those near if that changed its look (wearGear).
    pub(crate) fn show_gear(&mut self, id: i64) {
        let Some(f) = self.units.get_mut(&id).and_then(|u| u.fighter.as_mut()) else {
            return;
        };
        if f.class.is_none() {
            return;
        }
        if let Some(look) = wear_gear(&f.look, &f.gear, f.own_weapons) {
            f.look = look.clone();
            self.tell_of(id, &ServerMessage::Gear(GearFromServer { id, look }));
        }
    }

    /// Counts a change to what a player wears: its stats, its health's share of its new most,
    /// and what it's seen holding (redress).
    pub fn redress(&mut self, id: i64) {
        if self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .is_none_or(|f| f.class.is_none())
        {
            return;
        }
        self.dress(id);
        self.show_gear(id);
        let now = self.now();
        let most = self.stats_of(id, None, now).max_health.max(1.0);
        if let Some(u) = self.units.get(&id)
            && most != u.max_health
        {
            let n = u.health * most / u.max_health;
            self.resize_health(id, n, most);
        }
        self.refit(id, now);
    }

    /// Counts what a player wears again when a status that widens it came or went. Whoever
    /// changed the status refits its health (gearAllowanceChanged).
    pub(crate) fn gear_allowance_changed(&mut self, id: i64, status: &wanderdelve_rules::combat::Status) {
        let player = self.units.get(&id).is_some_and(|u| u.player);
        if !player || effect_of(status, "gear").is_none() {
            return;
        }
        self.dress(id);
        self.show_gear(id);
    }

    /// Says why a player can't use or wear an item for the standing or profession skill it
    /// needs. `doing` is "use" or "wear".
    pub(crate) fn lacks_profession(&self, id: i64, it: &Item, doing: &str) -> Option<String> {
        if let Some(need) = &it.requires_standing
            && !self.has_standing(id, &need.faction, &need.standing)
        {
            return Some(format!(
                "You need to be {} to {doing} {}.",
                self.standing_words(&need.faction, &need.standing),
                it.name
            ));
        }
        let need = it.requires_profession.as_ref()?;
        if self.skill_in(id, &need.profession) >= need.skill {
            return None;
        }
        Some(format!(
            "You need {} {} to {doing} {}.",
            need.skill,
            self.profession_name(&need.profession),
            it.name
        ))
    }
}
