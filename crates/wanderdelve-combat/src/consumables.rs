//! Using items (game/consumables.go): an item's `use` is an ability every class has a copy of
//! (the rules' combat/items.rs), cast on a target or yourself, using up one of the item if it's
//! `consumed` once the ability goes off. Its cooldown group is the ability's, as any ability's is.
//! Scrolls enchant the gear they go on. Reading items, those that start quests, make or teach
//! things, gathering tools and boosts come with readables, quests and professions.

use wanderdelve_rules::combat::{Ability, item_ability_id};
use wanderdelve_rules::items::Item;

use crate::bags::bag_slot;
use crate::combat::Combat;
use crate::fighter::resource_key;
use crate::state::CombatState;
use crate::unit::{Fighter, Use};

/// What letting go of an item's use spends: one of an item, from the place it was used from or
/// wherever it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct UseUp {
    pub place: String,
    pub item: String,
}

/// A resource an ability gives that a fighter hasn't got, by what the ability calls it, itself
/// or through a status it puts on, or None when it has them all.
pub fn lacks_resource(f: &Fighter, a: &Ability) -> Option<String> {
    let own = f.own_resources();
    let has = |key: &str| {
        let key = resource_key(f, key);
        own.iter().any(|r| r.key == key)
    };
    for e in &a.effects {
        if e.r#type == "resource" && !e.resource.is_empty() && !has(&e.resource) {
            return Some(e.resource.clone());
        }
        if e.r#type != "status" {
            continue;
        }
        let Some(s) = f.class.as_ref().and_then(|c| c.status(&e.status)) else {
            continue;
        };
        for se in &s.effects {
            if se.does == "resource" && !se.resource.is_empty() && !has(&se.resource) {
                return Some(se.resource.clone());
            }
        }
    }
    None
}

impl<S: CombatState> Combat<S> {
    /// Uses what's in a carried slot (useItem): it casts the ability the item's `use` names, on
    /// `target` unless it's used on yourself, and spends one of it if it's `consumed` and the
    /// ability went off.
    pub fn use_item(&mut self, id: i64, place: &str, target: i64) {
        if !self.units.contains_key(&id) {
            return;
        }
        if self.fallen(id) {
            let why = self.dead_message(id);
            self.answer(id, "error", why);
            return;
        }
        self.use_item_at(id, place, target);
    }

    /// Uses one of what an item's ability comes from, from an action bar: the first carried slot
    /// holding that item (useCarried).
    pub fn use_carried(&mut self, id: i64, ability: &str, target: i64) {
        let b = self.bags(id);
        let found = b.carried().position(|e| {
            e.as_ref()
                .is_some_and(|e| e.rolled.is_none() && item_ability_id(&e.item) == ability)
        });
        match found {
            Some(n) => self.use_item_at(id, &format!("bag:{n}"), target),
            None => self.refuse(id, ability, "you have none"),
        }
    }

    /// Uses what's in a carried slot, on a target unless it's used on yourself.
    pub(crate) fn use_item_at(&mut self, id: i64, place: &str, target: i64) {
        let e = self.bags(id).at(place);
        let Some(e) = e.filter(|_| bag_slot(place).is_some()) else {
            self.answer(id, "error", "There's nothing there.");
            return;
        };
        let (it, known) = self.loot.items.resolve(&e);
        if known && !it.text.is_empty() {
            self.read_item_text(id, &e.item, &it);
            return;
        }
        if self.lore.world.quests.items_start.contains_key(&e.item) {
            self.read_item(id, &e.item);
            return;
        }
        if known && let Some(why) = self.lacks_profession(id, &it, "use") {
            self.answer(id, "error", &why);
            return;
        }
        if known && it.makes.is_some() {
            self.make_from(id, &e.item, &it);
            return;
        }
        if known && !it.teaches.is_empty() {
            self.use_recipe_item(id, place, &it.teaches);
            return;
        }
        if known && it.enchant.is_some() {
            self.enchant_with(id, place, &e.item, &it);
            return;
        }
        if known && it.gather_tool.is_some() {
            self.cast_line(id, &it);
            return;
        }
        if known && it.boost.is_some() {
            self.use_boost(id, place, &e.item, &it);
            return;
        }
        let Some(f) = self.units.get(&id).and_then(|u| u.fighter.as_ref()) else {
            return;
        };
        let a = (known && it.r#use.is_some())
            .then(|| f.class.as_ref()?.ability(&item_ability_id(&it.id)).cloned())
            .flatten();
        let Some(a) = a else {
            self.answer(id, "error", "You can't use that.");
            return;
        };
        if f.level < it.required() {
            let why = format!("You need to be level {} to use {}.", it.required(), it.name);
            self.answer(id, "error", &why);
            return;
        }
        if let Some(r) = lacks_resource(f, &a) {
            self.answer(id, "error", &format!("You have no {r}."));
            return;
        }
        let mut on = id;
        if a.target != "self" && a.target != "none" && target != 0 {
            if self.state.hides_from(id, target) {
                self.answer(id, "error", "You can't see that.");
                return;
            }
            on = target;
        }
        let paid = it.consumed.then(|| UseUp {
            place: place.to_string(),
            item: e.item.clone(),
        });
        let m = Use {
            ability: a.id.clone(),
            target: on,
            spot: None,
        };
        self.use_then(id, &m, paid);
    }

    /// Takes one of an item whose use is letting go: from the slot it was used from, or if it's
    /// been moved, from wherever it is in its bags. It says false if there's none left.
    pub(crate) fn use_up(&mut self, id: i64, u: &UseUp) -> bool {
        let b = self.loot.bags.entry(id).or_default();
        match b.at(&u.place) {
            Some(mut e) if e.item == u.item && e.rolled.is_none() => {
                let n = e.counted();
                if n > 1 {
                    e.count = n - 1;
                    b.put(&u.place, Some(e));
                } else {
                    b.put(&u.place, None);
                }
            }
            _ => {
                if b.take_item(&u.item, 1) == 0 {
                    return false;
                }
            }
        }
        self.bags_changed(id);
        true
    }

    /// Uses a scroll on the gear its enchant goes on, replacing an enchant already there.
    fn enchant_with(&mut self, id: i64, place: &str, scroll: &str, it: &Item) {
        let en = it.enchant.as_ref().expect("a scroll");
        let worn = en.worn_for().to_string();
        let on = self.bags(id).worn.get(&worn).cloned();
        let gear = on.as_ref().map(|e| self.loot.items.resolve(e));
        let Some((mut e, (gear, true))) = on.zip(gear) else {
            let why = format!("You aren't wearing anything {} works on.", it.name);
            self.answer(id, "error", &why);
            return;
        };
        if !en.fits(&worn, &gear) {
            let why = format!("You aren't wearing anything {} works on.", it.name);
            self.answer(id, "error", &why);
            return;
        }
        let level = self.units.get(&id).and_then(|u| u.fighter.as_ref());
        if let Some(f) = level
            && f.class.is_some()
            && f.level < it.required()
        {
            let why = format!("You need to be level {} to use {}.", it.required(), it.name);
            self.answer(id, "error", &why);
            return;
        }
        let was = std::mem::replace(&mut e.enchant, scroll.to_string());
        self.loot
            .bags
            .entry(id)
            .or_default()
            .worn
            .insert(worn.clone(), e.clone());
        let spent = UseUp {
            place: place.to_string(),
            item: scroll.to_string(),
        };
        if !self.use_up(id, &spent) {
            e.enchant = was;
            self.loot.bags.entry(id).or_default().worn.insert(worn, e);
            return;
        }
        self.answer(id, "status", &format!("You enchant {}.", gear.name));
        self.redress(id);
    }
}
