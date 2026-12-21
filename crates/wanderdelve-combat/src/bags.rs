//! Bags (game/bags.go): what a character wears and carries in a world, and its gold. The game
//! keeps it in the save file whenever it changes, and what's worn counts toward its stats
//! (inventory.rs dresses it).
//!
//! What it carries is numbered as one run of places, bag:0 on: the backpack's slots, then each
//! bag's in bag-slot order. Worn gear is at its equipment slot's name, and the bags themselves at
//! bags:<k>.

use std::collections::BTreeMap;

use tracing::warn;
use wanderdelve_rules::combat::{Build, Class};
use wanderdelve_rules::items::{ARMOR_TYPES, EQUIPMENT_SLOTS};
use wanderdelve_rules::items::{Entry, Item, Library};

use crate::gear::{armor_for, gear_for};

/// How many slots a backpack has.
pub const BACKPACK_SLOTS: usize = 20;
/// How many bags a character can carry besides.
pub const BAG_SLOTS: usize = 4;
/// The equipment slots that can change in combat.
pub const HELD_SLOTS: &[&str] = &["mainHand", "offHand"];

/// What a character has: gear worn by equipment slot, a backpack's slots, the bags in its bag
/// slots, gold in copper, and whether it has had its starting gear.
#[derive(Debug, Clone, PartialEq)]
pub struct Bags {
    pub worn: BTreeMap<String, Entry>,
    /// BACKPACK_SLOTS slots, None where empty.
    pub backpack: Vec<Option<Entry>>,
    /// BAG_SLOTS slots, None where empty.
    pub bags: Vec<Option<Bag>>,
    pub gold: i64,
    pub starting_given: bool,
}

/// A bag in a bag slot, and its slots.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bag {
    pub item: Entry,
    pub slots: Vec<Option<Entry>>,
}

impl Default for Bags {
    fn default() -> Bags {
        Bags {
            worn: BTreeMap::new(),
            backpack: vec![None; BACKPACK_SLOTS],
            bags: vec![None; BAG_SLOTS],
            gold: 0,
            starting_given: false,
        }
    }
}

/// The number of the carried slot a place is, if it's one: bag:<n>, which needn't exist.
pub fn bag_slot(place: &str) -> Option<usize> {
    place.strip_prefix("bag:")?.parse().ok()
}

/// The bag slot a place is, if it's one: bags:<k>.
pub fn bag_slot_of(place: &str) -> Option<usize> {
    place
        .strip_prefix("bags:")?
        .parse()
        .ok()
        .filter(|k| *k < BAG_SLOTS)
}

/// Whether a place is worn gear: an equipment slot.
pub fn worn_place(place: &str) -> bool {
    EQUIPMENT_SLOTS.contains(&place)
}

/// Where an item of an item's slot can be worn.
pub fn fits(slot: &str) -> &'static [&'static str] {
    match slot {
        "head" => &["head"],
        "neck" => &["neck"],
        "shoulders" => &["shoulders"],
        "back" => &["back"],
        "chest" => &["chest"],
        "wrists" => &["wrists"],
        "hands" => &["hands"],
        "waist" => &["waist"],
        "legs" => &["legs"],
        "feet" => &["feet"],
        "finger" => &["finger1", "finger2"],
        "trinket" => &["trinket1", "trinket2"],
        "oneHand" => &["mainHand", "offHand"],
        "mainHand" | "twoHand" => &["mainHand"],
        "offHand" => &["offHand"],
        _ => &[],
    }
}

/// Says why a character can't wear an item at an equipment slot. `also` is the armor and weapon
/// types its statuses let it use.
pub fn can_wear(
    class: Option<&Class>,
    b: &Build,
    level: i64,
    it: &Item,
    slot: &str,
    also: &[String],
) -> Result<(), String> {
    if !fits(&it.slot).contains(&slot) {
        return Err(format!("{} doesn't go there.", it.name));
    }
    if level < it.required() {
        return Err(format!(
            "You need to be level {} to wear {}.",
            it.required(),
            it.name
        ));
    }
    let Some(class) = class else {
        return Ok(());
    };
    let rank = |t: &str| ARMOR_TYPES.iter().position(|a| *a == t);
    if !it.armor_type.is_empty()
        && it.slot != "back"
        && !also.contains(&it.armor_type)
        && rank(&it.armor_type) > rank(&armor_for(class, level))
    {
        return Err(format!("You can't wear {} armor.", it.armor_type));
    }
    if !it.weapon_type.is_empty() {
        let allowed = if slot == "offHand" {
            class.offhands_for(&b.specialization, level)
        } else {
            &class.weapons[..]
        };
        if !allowed.contains(&it.weapon_type) && !also.contains(&it.weapon_type) {
            return Err(format!("You can't use a {} there.", it.weapon_type));
        }
    }
    Ok(())
}

/// The stock items a character starts with: trainee chest, legs and feet in the heaviest armor
/// its class wears, and the trainee weapons its class and build hold.
pub fn starter_ids(class: &Class, build: &Build, level: i64) -> Vec<String> {
    let armor = armor_for(class, level);
    let mut ids: Vec<String> = ["chest", "legs", "feet"]
        .iter()
        .map(|part| format!("stock-gameplay:trainee-{armor}-{part}"))
        .collect();
    let (main, off) = gear_for(class, build, level);
    for kind in [main, off] {
        if !kind.is_empty() && kind != "none" {
            ids.push(format!("stock-gameplay:trainee-{kind}"));
        }
    }
    ids
}

impl Bags {
    /// What was kept, settled into this world: each item and template named by its full id in
    /// lib, worn entries in slots that aren't any dropped, and each bag sized as its item is. A
    /// bag the world has made smaller puts what's past its new size in free slots elsewhere, if
    /// there are any.
    pub fn settled(kept: Bags, lib: &Library) -> Bags {
        let full = |mut e: Entry| {
            if let Some(r) = e.rolled.as_mut() {
                r.template = lib.template_id(&r.template).to_string();
            } else if !e.item.is_empty() {
                e.item = lib.item_id(&e.item).to_string();
            }
            if !e.enchant.is_empty() {
                e.enchant = lib.item_id(&e.enchant).to_string();
            }
            e
        };
        let mut b = Bags {
            gold: kept.gold.max(0),
            starting_given: kept.starting_given,
            ..Bags::default()
        };
        for (slot, e) in kept.worn {
            if worn_place(&slot) {
                b.worn.insert(slot, full(e));
            }
        }
        for (i, e) in kept.backpack.into_iter().enumerate().take(BACKPACK_SLOTS) {
            b.backpack[i] = e.map(full);
        }
        let mut over = Vec::new();
        for (k, kept) in kept.bags.into_iter().enumerate().take(BAG_SLOTS) {
            let Some(kept) = kept else { continue };
            let item = full(kept.item);
            let (it, known) = lib.resolve(&item);
            let size = if known && it.slots > 0 {
                it.slots as usize
            } else {
                kept.slots.len()
            };
            let mut slots = vec![None; size];
            for (i, e) in kept.slots.into_iter().enumerate() {
                match e {
                    None => {}
                    Some(e) if i < size => slots[i] = Some(full(e)),
                    Some(e) => over.push(full(e)),
                }
            }
            b.bags[k] = Some(Bag { item, slots });
        }
        for e in over {
            match b.free_slot() {
                Some(free) => *b.slot_mut(free).expect("a free slot") = Some(e),
                None => warn!("no room for {e:?} from a bag that's smaller now"),
            }
        }
        b
    }

    /// Each slot it carries things in, in the order places number them.
    pub fn carried(&self) -> impl Iterator<Item = &Option<Entry>> {
        self.backpack
            .iter()
            .chain(self.bags.iter().flatten().flat_map(|b| b.slots.iter()))
    }

    /// Each slot it carries things in, to fill or empty.
    pub fn carried_mut(&mut self) -> impl Iterator<Item = &mut Option<Entry>> {
        self.backpack
            .iter_mut()
            .chain(self.bags.iter_mut().flatten().flat_map(|b| b.slots.iter_mut()))
    }

    /// How many slots it carries things in.
    pub fn carried_len(&self) -> usize {
        self.carried().count()
    }

    /// The carried slot at a place's number, or None past the last.
    pub fn slot(&self, n: usize) -> Option<&Option<Entry>> {
        self.carried().nth(n)
    }

    pub fn slot_mut(&mut self, n: usize) -> Option<&mut Option<Entry>> {
        self.carried_mut().nth(n)
    }

    /// Where carried place n is: in the backpack (None) or a bag slot's bag, and at which of its
    /// slots.
    pub fn locate(&self, n: usize) -> Option<(Option<usize>, usize)> {
        if n < BACKPACK_SLOTS {
            return Some((None, n));
        }
        let mut i = n - BACKPACK_SLOTS;
        for (k, b) in self.bags.iter().enumerate() {
            let Some(b) = b else { continue };
            if i < b.slots.len() {
                return Some((Some(k), i));
            }
            i -= b.slots.len();
        }
        None
    }

    /// The slot at a place locate found.
    pub fn located_mut(&mut self, (k, i): (Option<usize>, usize)) -> &mut Option<Entry> {
        match k {
            None => &mut self.backpack[i],
            Some(k) => &mut self.bags[k].as_mut().expect("a bag there").slots[i],
        }
    }

    /// The bag slot whose bag holds carried place n, or None for the backpack.
    pub fn within(&self, n: usize) -> Option<usize> {
        let mut n = n.checked_sub(BACKPACK_SLOTS)?;
        for (k, b) in self.bags.iter().enumerate() {
            let Some(b) = b else { continue };
            if n < b.slots.len() {
                return Some(k);
            }
            n -= b.slots.len();
        }
        None
    }

    /// What's at a place: an equipment slot, a carried slot bag:<n> or a bag slot bags:<k>.
    pub fn at(&self, place: &str) -> Option<Entry> {
        if let Some(n) = bag_slot(place) {
            return self.slot(n)?.clone();
        }
        if let Some(k) = bag_slot_of(place) {
            return self.bags[k].as_ref().map(|b| b.item.clone());
        }
        self.worn.get(place).cloned()
    }

    /// Puts an entry at an equipment or carried slot, or empties it with None. Bags go in and out
    /// of bag slots by moving them.
    pub fn put(&mut self, place: &str, e: Option<Entry>) {
        if let Some(n) = bag_slot(place) {
            if let Some(slot) = self.slot_mut(n) {
                *slot = e;
            }
            return;
        }
        match e {
            Some(e) => {
                self.worn.insert(place.to_string(), e);
            }
            None => {
                self.worn.remove(place);
            }
        }
    }

    /// Whether a place is an equipment slot, a carried slot it has or a bag slot.
    pub fn valid_place(&self, place: &str) -> bool {
        if let Some(n) = bag_slot(place) {
            return n < self.carried_len();
        }
        bag_slot_of(place).is_some() || worn_place(place)
    }

    /// Whether a bag slot's bag holds anything.
    pub fn bag_holds_any(&self, k: usize) -> bool {
        self.bags[k]
            .as_ref()
            .is_some_and(|b| b.slots.iter().any(Option::is_some))
    }

    /// Whether there's nothing worn or carried, no bags and no gold.
    pub fn empty(&self) -> bool {
        self.worn.is_empty()
            && self.gold == 0
            && self.bags.iter().all(Option::is_none)
            && self.backpack.iter().all(Option::is_none)
    }

    /// The number of the first empty carried slot.
    pub fn free_slot(&self) -> Option<usize> {
        self.carried().position(Option::is_none)
    }

    /// How many slots hold something.
    pub fn used(&self) -> usize {
        self.carried().flatten().count()
    }

    /// Counts a written item in what it carries.
    pub fn holding(&self, item: &str) -> i64 {
        self.carried()
            .flatten()
            .filter(|e| e.rolled.is_none() && e.item == item)
            .map(|e| e.count.max(1))
            .sum()
    }

    /// Takes an entry it was given back out of what it carries, as far as it still has it.
    pub fn untake(&mut self, e: &Entry) {
        if e.rolled.is_none() {
            self.take_item(&e.item, e.counted());
            return;
        }
        if let Some(slot) = self.carried_mut().find(|s| s.as_ref() == Some(e)) {
            *slot = None;
        }
    }

    /// Takes up to `count` of a written item out of what it carries, and says how many it took.
    pub fn take_item(&mut self, item: &str, count: i64) -> i64 {
        let mut taken = 0;
        for slot in self.carried_mut() {
            if taken == count {
                break;
            }
            let Some(e) = slot.as_mut() else { continue };
            if e.rolled.is_some() || e.item != item {
                continue;
            }
            let have = e.count.max(1);
            let take = have.min(count - taken);
            taken += take;
            if have == take {
                *slot = None;
            } else {
                e.count = have - take;
            }
        }
        taken
    }

    /// Puts `count` of an item in what it carries: onto stacks of it first, then into empty
    /// slots. It puts in none, and says false, if they don't all fit.
    pub fn carry(&mut self, it: &Item, e: &Entry, count: i64) -> bool {
        let stack = it.stack_of();
        let room: i64 = self
            .carried()
            .map(|slot| match slot {
                None => stack,
                Some(s) if s.same(e) => (stack - s.counted()).max(0),
                Some(_) => 0,
            })
            .sum();
        if room < count {
            return false;
        }
        let mut left = count;
        for slot in self.carried_mut() {
            if let Some(s) = slot.as_mut()
                && left > 0
                && s.same(e)
            {
                let moved = left.min(stack - s.counted());
                if moved > 0 {
                    s.count = s.counted() + moved;
                    left -= moved;
                }
            }
        }
        for slot in self.carried_mut() {
            if left > 0 && slot.is_none() {
                let mut put = e.clone();
                put.count = left.min(stack);
                if put.count == 1 {
                    put.count = 0;
                }
                left -= put.count.max(1);
                *slot = Some(put);
            }
        }
        true
    }

    /// Moves `count` of the stack at `from` to `to`: an empty slot, or a stack of the same item,
    /// as many as fit.
    pub fn split_stack(
        &mut self,
        from: &str,
        to: &str,
        mut moving: Entry,
        mut count: i64,
        stack: i64,
    ) -> Result<(), String> {
        if let Some(mut there) = self.at(to) {
            count = count.min(stack - there.counted());
            if count <= 0 {
                return Err("That stack's full.".to_string());
            }
            there.count = there.counted() + count;
            self.put(to, Some(there));
        } else {
            let mut split = moving.clone();
            split.count = count;
            self.put(to, Some(split));
        }
        moving.count = moving.counted() - count;
        self.put(from, Some(moving));
        Ok(())
    }

    /// Moves as many of a stack as fit onto one of the same item. Two full stacks trade places.
    pub fn merge_stacks(&mut self, from: &str, to: &str, moving: Entry, mut there: Entry, stack: i64) {
        let room = stack - there.counted();
        if room <= 0 {
            self.put(to, Some(moving));
            self.put(from, Some(there));
            return;
        }
        let moved = room.min(moving.counted());
        there.count = there.counted() + moved;
        self.put(to, Some(there));
        let left = moving.counted() - moved;
        if left > 0 {
            let mut moving = moving;
            moving.count = left;
            self.put(from, Some(moving));
        } else {
            self.put(from, None);
        }
    }

    /// Puts what's at `from` at `to`, and what was there at `from`. What's worn in the `bump` slot
    /// goes to the backpack, and with no room for it, nothing moves.
    pub fn swap(&mut self, from: &str, to: &str, moving: Entry, bump: Option<&str>) -> Result<(), String> {
        let there = self.at(to);
        self.put(to, Some(moving.clone()));
        self.put(from, there.clone());
        let Some(bump) = bump else { return Ok(()) };
        let Some(bumped) = self.worn.get(bump).cloned() else {
            return Ok(());
        };
        let Some(free) = self.free_slot() else {
            self.put(from, Some(moving));
            self.put(to, there);
            return Err("Your bags are full.".to_string());
        };
        *self.slot_mut(free).expect("a free slot") = Some(bumped);
        self.worn.remove(bump);
        Ok(())
    }

    /// Gives a character its starting gear, once: on it where it can wear it and in its backpack
    /// otherwise. It says whether it gave anything, leaving a character with no class yet to be
    /// given it later.
    pub fn give_starting(&mut self, lib: &Library, class: Option<&Class>, build: &Build, level: i64) -> bool {
        let Some(class) = class else {
            return false;
        };
        if self.starting_given {
            return false;
        }
        for id in starter_ids(class, build, level) {
            let e = Entry {
                item: id.clone(),
                ..Entry::default()
            };
            let (it, known) = lib.resolve(&e);
            if !known {
                continue;
            }
            self.starting_given = true;
            if let Some(slot) = self.empty_slot_for(class, build, level, &it) {
                self.worn.insert(slot.to_string(), e);
            } else if !self.carry(&it, &e, 1) {
                warn!("class {}: no room for its starting item {id}", class.id);
            }
        }
        self.starting_given
    }

    /// An empty equipment slot a new character can wear an item in. Hands a two-handed weapon
    /// would share stay as they are.
    pub fn empty_slot_for(
        &self,
        class: &Class,
        build: &Build,
        level: i64,
        it: &Item,
    ) -> Option<&'static str> {
        if self.worn.contains_key("offHand") && it.slot == "twoHand" {
            return None;
        }
        fits(&it.slot).iter().copied().find(|slot| {
            !self.worn.contains_key(*slot) && can_wear(Some(class), build, level, it, slot, &[]).is_ok()
        })
    }
}
