//! Loot (game/loot.go): each player who helped kill a mob gets a bag of its own on the body, of
//! gold, junk, gear and the items its creature's table names, and what the world's professions
//! add. A player opens a body within reach, which shows what the bodies near it hold for it too,
//! and takes from them. Lootable placed objects hold bags too (lootables.rs).
//!
//! What's taken goes into a player's Carried, a stand-in for its bags: gold and a backpack of
//! slots. Bags come later, in place of Carried, carry and add_gold, which are all that touch it.
//! A party's shared bag, its loot rules and rolls come with parties: share_loot is where.

use std::collections::BTreeMap;
use std::sync::Arc;

use wanderdelve_protocol::messages::{
    InventoryFromServer, LootFromServer, LootableFromServer, ServerMessage, ShownItem,
};
use wanderdelve_rules::items::{Entry, Library, Wanted};
use wanderdelve_world::{Loot, Lootable, ProfessionDrop};

use crate::combat::{Combat, distance};
use crate::lootables::{LOOT_PREFIX, ObjectHolder};
use crate::state::CombatState;
use crate::xp::KillGroup;

/// How close you have to be to a body to loot it.
pub const LOOT_REACH_FT: f64 = 20.0;
/// Opening one shows what the bodies this near it hold for you too.
pub const AREA_LOOT_FT: f64 = 45.0;
pub const JUNK_PREFIX: &str = "stock/junk-";
/// How many slots a backpack has.
pub const BACKPACK_SLOTS: usize = 20;

/// What a creature with no `loot` of its own drops.
pub fn default_loot() -> Loot {
    Loot {
        junk: 0.5,
        gear: 0.05,
        ..Loot::default()
    }
}

/// What one player can take from one body or object. A slot goes None when it's taken, so the
/// others keep their places.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LootBag {
    pub gold: i64,
    pub items: Vec<Option<Entry>>,
}

impl LootBag {
    pub fn empty(&self) -> bool {
        self.gold == 0 && self.items.iter().all(Option::is_none)
    }

    /// Whether a player can take the item in a slot: it's there. A party's bag says whose each
    /// item is, with parties.
    pub fn can_take(&self, n: usize) -> bool {
        self.items.get(n).is_some_and(Option::is_some)
    }

    /// Whether it holds nothing a player can take.
    pub fn empty_for(&self) -> bool {
        self.gold == 0 && !(0..self.items.len()).any(|n| self.can_take(n))
    }
}

/// What loot sits on: a body, by its mob's id, or a lootable placed object, by the key a
/// character's opening of it is kept by (object:<continent>:<id>).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    Body(i64),
    Object(String),
}

/// What a player carries, until bags come: its gold, in copper, and its backpack's slots.
#[derive(Debug, Clone, PartialEq)]
pub struct Carried {
    pub gold: i64,
    pub backpack: Vec<Option<Entry>>,
}

impl Default for Carried {
    fn default() -> Carried {
        Carried {
            gold: 0,
            backpack: vec![None; BACKPACK_SLOTS],
        }
    }
}

impl Carried {
    /// How many of a written item it carries.
    pub fn holding(&self, item: &str) -> i64 {
        self.backpack
            .iter()
            .flatten()
            .filter(|e| e.rolled.is_none() && e.item == item)
            .map(|e| e.count.max(1))
            .sum()
    }

    /// How many slots hold something.
    pub fn used(&self) -> usize {
        self.backpack.iter().flatten().count()
    }
}

/// What combat keeps of loot: the world's items and what its professions add to kills, lootable
/// objects and what they hold, what each player has open and carries.
#[derive(Default)]
pub struct LootState {
    pub items: Arc<Library>,
    /// Each profession's drops, by its id.
    pub professions: BTreeMap<String, Vec<ProfessionDrop>>,
    /// The lootable placed objects, by continent, in id order.
    pub lootables: BTreeMap<String, Vec<Arc<Lootable>>>,
    /// The lootable objects players have opened, by the key their openings are kept by.
    pub objects: BTreeMap<String, ObjectHolder>,
    /// The holders each player has open, the first being what it opened.
    pub looting: BTreeMap<i64, Vec<Holder>>,
    pub carried: BTreeMap<i64, Carried>,
}

/// The copper a mob of a level drops, for a roll from 0 up to 1. The drop runs from 30% under to
/// 30% over what's usual for the level.
pub fn gold_drop(level: i64, share: f64, roll: f64) -> i64 {
    let usual = (level as f64).powf(1.6) + 2.0;
    (usual * share * (0.7 + 0.6 * roll)).round() as i64
}

/// Every junk item a world has, in a steady order.
pub fn junk_ids(library: &Library) -> Vec<String> {
    let mut ids: Vec<String> = library
        .items
        .keys()
        .filter(|id| id.starts_with(JUNK_PREFIX))
        .cloned()
        .collect();
    ids.sort();
    ids
}

/// Reads a place "loot:N".
pub fn loot_slot(at: &str) -> Option<usize> {
    at.strip_prefix("loot:")?.parse().ok()
}

/// Says an amount of copper the way a log line does.
pub fn coin_words(mut copper: i64) -> String {
    let mut parts = Vec::new();
    for (size, name) in [(10000, "gold"), (100, "silver"), (1, "copper")] {
        let n = copper / size;
        if n > 0 {
            parts.push(format!("{n} {name}"));
            copper %= size;
        }
    }
    parts.join(" ")
}

impl<S: CombatState> Combat<S> {
    /// Gives combat the world's items, which loot rolls from and names.
    pub fn set_items(&mut self, items: Arc<Library>) {
        self.loot.items = items;
    }

    /// Gives combat what each of the world's professions adds to kills, by profession id.
    pub fn set_profession_drops(&mut self, drops: BTreeMap<String, Vec<ProfessionDrop>>) {
        self.loot.professions = drops;
    }

    /// What a player carries, until bags come.
    pub fn carried(&self, id: i64) -> Carried {
        self.loot.carried.get(&id).cloned().unwrap_or_default()
    }

    /// Puts what a player carries as it enters.
    pub fn set_carried(&mut self, id: i64, c: Carried) {
        self.loot.carried.insert(id, c);
    }

    /// Tells a player what it carries: its backpack's slots, bag:0 and on, and its gold, as bags'
    /// inventory message does (sendBags).
    pub fn send_carried(&mut self, id: i64) {
        let c = self.carried(id);
        let items = c
            .backpack
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.as_ref().map(|e| self.shown_item(id, &format!("bag:{i}"), e)))
            .collect();
        let m = ServerMessage::Inventory(InventoryFromServer { items, gold: c.gold });
        self.send(id, &m);
    }

    /// Puts `count` of an item in a player's backpack, or says its bags are full (Layer.give).
    pub(crate) fn carry(&mut self, id: i64, e: &Entry, count: i64) -> Result<(), String> {
        let c = self.loot.carried.entry(id).or_default();
        let Some(slot) = c.backpack.iter_mut().find(|s| s.is_none()) else {
            return Err("Your bags are full.".to_string());
        };
        let mut e = e.clone();
        e.count = if count > 1 { count } else { 0 };
        *slot = Some(e);
        self.state.carried_changed(id);
        Ok(())
    }

    /// Gives a player copper (Layer.addGold).
    pub(crate) fn add_gold(&mut self, id: i64, copper: i64) {
        let c = self.loot.carried.entry(id).or_default();
        c.gold = (c.gold + copper).max(0);
        self.state.counted_coin(id, copper);
        self.state.carried_changed(id);
    }

    /// The bag a holder has for a player.
    pub(crate) fn bag_of(&self, h: &Holder, id: i64) -> Option<&LootBag> {
        match h {
            Holder::Body(m) => self.units.get(m)?.mob.as_ref()?.loot.get(&id),
            Holder::Object(key) => self.loot.objects.get(key)?.bags.get(&id),
        }
    }

    fn bag_mut(&mut self, h: &Holder, id: i64) -> Option<&mut LootBag> {
        match h {
            Holder::Body(m) => self.units.get_mut(m)?.mob.as_mut()?.loot.get_mut(&id),
            Holder::Object(key) => self.loot.objects.get_mut(key)?.bags.get_mut(&id),
        }
    }

    /// Who has a bag on a holder.
    fn bag_holders(&self, h: &Holder) -> Vec<i64> {
        match h {
            Holder::Body(m) => self
                .units
                .get(m)
                .and_then(|u| u.mob.as_ref())
                .map(|d| d.loot.keys().copied().collect())
                .unwrap_or_default(),
            Holder::Object(key) => self
                .loot
                .objects
                .get(key)
                .map(|o| o.bags.keys().copied().collect())
                .unwrap_or_default(),
        }
    }

    /// Puts a player's bag on a holder.
    pub(crate) fn keep_bag(&mut self, h: &Holder, id: i64, bag: LootBag) {
        match h {
            Holder::Body(m) => {
                if let Some(d) = self.units.get_mut(m).and_then(|u| u.mob.as_mut()) {
                    d.loot.insert(id, bag);
                }
            }
            Holder::Object(key) => {
                if let Some(o) = self.loot.objects.get_mut(key) {
                    o.bags.insert(id, bag);
                }
            }
        }
    }

    fn drop_bag(&mut self, h: &Holder, id: i64) {
        match h {
            Holder::Body(m) => {
                if let Some(d) = self.units.get_mut(m).and_then(|u| u.mob.as_mut()) {
                    d.loot.remove(&id);
                }
            }
            Holder::Object(key) => {
                if let Some(o) = self.loot.objects.get_mut(key) {
                    o.bags.remove(&id);
                }
            }
        }
    }

    /// The continent a holder's on and where.
    fn spot_of(&self, h: &Holder) -> Option<(String, [f64; 3])> {
        match h {
            Holder::Body(m) => self.units.get(m).map(|u| (u.body.continent.clone(), u.body.at)),
            Holder::Object(key) => self.loot.objects.get(key).map(|o| o.spot()),
        }
    }

    /// How far a player is from a holder's edge, or infinitely far on another continent.
    fn reach_of(&self, h: &Holder, id: i64) -> f64 {
        let Some(p) = self.units.get(&id) else {
            return f64::INFINITY;
        };
        match h {
            Holder::Body(m) => match self.units.get(m) {
                Some(u) if u.body.continent == p.body.continent => distance(p.body.at, u.body.at),
                _ => f64::INFINITY,
            },
            Holder::Object(key) => self
                .loot
                .objects
                .get(key)
                .map_or(f64::INFINITY, |o| o.reach(&p.body.continent, p.body.at)),
        }
    }

    /// Whether a holder is still there, on a continent.
    fn there(&self, h: &Holder, continent: &str) -> bool {
        match h {
            Holder::Body(m) => self.unit(*m, continent).is_some_and(|u| u.mob.is_some()),
            Holder::Object(key) => self
                .loot
                .objects
                .get(key)
                .is_some_and(|o| o.continent == continent),
        }
    }

    /// Tells a player whether a holder has something for it.
    pub(crate) fn tell_lootable(&mut self, id: i64, h: &Holder, has: bool) {
        let m = match h {
            Holder::Body(m) => LootableFromServer {
                id: *m,
                key: String::new(),
                has,
            },
            Holder::Object(key) => LootableFromServer {
                id: 0,
                key: self
                    .loot
                    .objects
                    .get(key)
                    .map_or_else(String::new, |o| format!("{LOOT_PREFIX}{}", o.lootable.id)),
                has,
            },
        };
        self.send(id, &ServerMessage::Lootable(m));
    }

    /// Every body that can hold loot.
    fn bodies(&self) -> Vec<Holder> {
        self.mob_ids().into_iter().map(Holder::Body).collect()
    }

    /// Gives each player who helped kill a mob a bag of its own, and tells them it's there.
    /// Players at the level cap and players who've fallen get one too. A party sharing the kill
    /// shares one bag, with parties (share_loot).
    pub(crate) fn drop_loot(&mut self, m: i64, groups: &[KillGroup]) {
        let Some(d) = self.units.get(&m).and_then(|u| u.mob.as_ref()) else {
            return;
        };
        if d.creature.is_none() || d.training || d.summon.is_some() || d.npc() {
            return;
        }
        for g in groups {
            if g.party {
                self.share_loot(m, g);
                continue;
            }
            let p = g.players[0];
            if self.bag_of(&Holder::Body(m), p).is_some() {
                continue;
            }
            let bag = self.roll_loot(m, p, true);
            if bag.empty() {
                continue;
            }
            self.keep_bag(&Holder::Body(m), p, bag);
            self.tell_lootable(p, &Holder::Body(m), true);
        }
    }

    /// A party's one bag of a kill, under its loot rule. A stub until parties come: a party
    /// sharing a kill gets no loot from it.
    fn share_loot(&mut self, _m: i64, _g: &KillGroup) {}

    /// The first of a player's class's primary stats, which gear rolls for.
    pub(crate) fn first_primary(&self, id: i64) -> String {
        self.units
            .get(&id)
            .and_then(|u| u.class())
            .and_then(|c| c.primary_stats.first().cloned())
            .unwrap_or_default()
    }

    /// Rolls what one player gets from a mob, with its quest items if `quests` says to.
    pub(crate) fn roll_loot(&mut self, m: i64, p: i64, quests: bool) -> LootBag {
        let Some(u) = self.units.get(&m) else {
            return LootBag::default();
        };
        let level = u.base.level;
        let plan = u
            .mob
            .as_ref()
            .and_then(|d| d.creature.as_ref())
            .and_then(|c| c.loot.clone())
            .unwrap_or_else(default_loot);
        let library = self.loot.items.clone();
        let primary = self.first_primary(p);
        let roll = (self.roll)();
        let mut bag = LootBag {
            gold: gold_drop(level, plan.gold_share(), roll),
            items: Vec::new(),
        };
        if (self.roll)() < plan.junk {
            let junk = junk_ids(&library);
            if !junk.is_empty() {
                let at = (((self.roll)() * junk.len() as f64) as usize).min(junk.len() - 1);
                bag.items.push(Some(Entry {
                    item: junk[at].clone(),
                    ..Entry::default()
                }));
            }
        }
        if (self.roll)() < plan.gear {
            let w = Wanted {
                level,
                primary,
                ..Wanted::default()
            };
            if let Some(e) = library.roll(&w, &mut || (self.roll)()) {
                bag.items.push(Some(e));
            }
        }
        for drop in &plan.items {
            if let Some(it) = library.item(&drop.item)
                && (self.roll)() < drop.chance
            {
                bag.items.push(Some(Entry {
                    item: it.id.clone(),
                    ..Entry::default()
                }));
            }
        }
        if quests {
            bag.items
                .extend(self.state.quest_drops(m, p).into_iter().map(Some));
        }
        bag.items.extend(self.profession_drops(m).into_iter().map(Some));
        bag
    }

    /// Rolls what the world's professions add to a mob's loot, whoever kills it: each drop that
    /// comes from its kind at its level, its chance of the time. Professions that share a
    /// material list the same drop, by id, and it rolls once, as the first profession by id has
    /// it.
    fn profession_drops(&mut self, m: i64) -> Vec<Entry> {
        let mut out = Vec::new();
        let Some(u) = self.units.get(&m) else {
            return out;
        };
        let level = u.base.level;
        let Some(c) = u.mob.as_ref().and_then(|d| d.creature.clone()) else {
            return out;
        };
        let (professions, library) = (self.loot.professions.clone(), self.loot.items.clone());
        let mut rolled: Vec<&str> = Vec::new();
        for drops in professions.values() {
            for d in drops {
                if rolled.contains(&d.id.as_str()) {
                    continue;
                }
                rolled.push(&d.id);
                if !d.fits(&c, level) || (self.roll)() >= d.chance {
                    continue;
                }
                let item = d.item_at(level, &library);
                if item.is_empty() {
                    continue;
                }
                let mut count = 1;
                if let Some([lo, hi]) = d.count {
                    let hi = hi.max(lo);
                    count = lo + (((self.roll)() * (hi - lo + 1) as f64) as i64).min(hi - lo);
                }
                if count > 0 {
                    out.push(Entry {
                        item,
                        count,
                        ..Entry::default()
                    });
                }
            }
        }
        out
    }

    /// Tells everyone with a bag on a holder that it's gone.
    pub(crate) fn loot_gone(&mut self, h: &Holder) {
        for id in self.bag_holders(h) {
            if self.present(id) {
                self.tell_lootable(id, h, false);
            }
        }
    }

    /// Tells a player which holders still hold something for it, as it enters.
    pub fn send_lootable(&mut self, id: i64) {
        for h in self.bodies() {
            if self.bag_of(&h, id).is_some_and(|b| !b.empty_for()) {
                self.tell_lootable(id, &h, true);
            }
        }
    }

    /// The body with an id on a player's continent, as a holder.
    fn body_holder(&self, id: i64, body: i64) -> Option<Holder> {
        let continent = &self.units.get(&id)?.body.continent;
        self.unit(body, continent)
            .filter(|u| u.mob.is_some())
            .map(|_| Holder::Body(body))
    }

    /// Whether a player can loot a holder, or why not.
    fn bag_in_reach(&self, id: i64, h: Option<&Holder>) -> Result<(), String> {
        if self.fallen(id) {
            return Err("You can't do that while you're dead.".to_string());
        }
        let Some(h) = h.filter(|h| self.bag_of(h, id).is_some()) else {
            return Err("There's nothing to loot.".to_string());
        };
        if self.reach_of(h, id) > LOOT_REACH_FT {
            return Err("You're too far away to loot that.".to_string());
        }
        Ok(())
    }

    /// Shows a player what a body holds for it, and those near it, or a placed object by key
    /// (openLoot in the protocol).
    pub fn open_loot(&mut self, id: i64, body: i64, key: &str) {
        if !self.present(id) {
            return;
        }
        let mut h = self.body_holder(id, body);
        if !key.is_empty() {
            h = self.fill_object(id, key);
            if h.is_none() {
                return;
            }
        }
        if let Err(why) = self.bag_in_reach(id, h.as_ref()) {
            self.answer(id, "error", &why);
            return;
        }
        let group = self.loot_group(id, h.expect("in reach"));
        self.loot.looting.insert(id, group);
        self.send_loot(id);
    }

    /// A body and the others within AREA_LOOT_FT of it that hold something for a player, nearest
    /// first, or an object alone.
    fn loot_group(&self, id: i64, h: Holder) -> Vec<Holder> {
        if matches!(h, Holder::Object(_)) {
            return vec![h];
        }
        let Some((continent, at)) = self.spot_of(&h) else {
            return vec![h];
        };
        let away = |o: &Holder| {
            self.spot_of(o)
                .map_or(f64::INFINITY, |(_, there)| distance(there, at))
        };
        let mut near: Vec<Holder> = self
            .bodies()
            .into_iter()
            .filter(|o| {
                *o != h
                    && self.bag_of(o, id).is_some_and(|b| !b.empty_for())
                    && self.spot_of(o).is_some_and(|(c, _)| c == continent)
                    && away(o) <= AREA_LOOT_FT
            })
            .collect();
        near.sort_by(|a, b| away(a).total_cmp(&away(b)));
        let mut out = vec![h];
        out.extend(near);
        out
    }

    /// The holders a player has open and still there, each with the slot its bag's first item has
    /// in the window: their items are numbered on from one bag to the next.
    fn open_slots(&self, id: i64) -> Vec<(Holder, usize)> {
        let mut out = Vec::new();
        let Some(continent) = self.units.get(&id).map(|u| u.body.continent.clone()) else {
            return out;
        };
        let mut n = 0;
        for h in self.loot.looting.get(&id).cloned().unwrap_or_default() {
            if let Some(bag) = self.bag_of(&h, id)
                && self.there(&h, &continent)
            {
                let len = bag.items.len();
                out.push((h, n));
                n += len;
            }
        }
        out
    }

    /// Moves what's in a slot of the holders a player has open into what it carries (takeLoot in
    /// the protocol): "gold", from all of them, "loot:N", or "all", which stops at the first item
    /// that doesn't fit. Holders it empties stop being lootable, and the window goes on with the
    /// rest.
    pub fn take_loot(&mut self, id: i64, body: i64, key: &str, at: &str) {
        if !self.present(id) {
            return;
        }
        let mut h = self.body_holder(id, body);
        if !key.is_empty() {
            h = self.object_held(id, key);
        }
        if let Err(why) = self.bag_in_reach(id, h.as_ref()) {
            self.answer(id, "error", &why);
            return;
        }
        let h = h.expect("in reach");
        if self.loot.looting.get(&id).and_then(|l| l.first()) != Some(&h) {
            self.loot.looting.insert(id, vec![h]);
        }
        let open = self.open_slots(id);
        if let Err(why) = self.take_from(id, &open, at) {
            self.answer(id, "error", &why);
        }
        let (mut left, mut emptied) = (Vec::new(), Vec::new());
        for (h, _) in open {
            if self.bag_of(&h, id).is_none_or(LootBag::empty_for) {
                self.drop_bag(&h, id);
                emptied.push(h);
            } else {
                left.push(h);
            }
        }
        let any = !left.is_empty();
        self.loot.looting.insert(id, left);
        if any {
            self.send_loot(id);
        }
        for h in emptied {
            self.tell_lootable(id, &h, false);
        }
    }

    fn take_from(&mut self, id: i64, open: &[(Holder, usize)], at: &str) -> Result<(), String> {
        if at == "all" {
            self.take_gold(id, open);
            for (h, _) in open {
                let len = self.bag_of(h, id).map_or(0, |b| b.items.len());
                for i in 0..len {
                    if !self.bag_of(h, id).is_some_and(|b| b.can_take(i)) {
                        continue;
                    }
                    self.take_item(id, h, i)?;
                }
            }
            return Ok(());
        }
        if at == "gold" {
            if !self.take_gold(id, open) {
                return Err("There's nothing there.".to_string());
            }
            return Ok(());
        }
        if let Some(n) = loot_slot(at) {
            for (h, first) in open.iter().rev() {
                if n >= *first {
                    let i = n - first;
                    if !self.bag_of(h, id).is_some_and(|b| b.can_take(i)) {
                        break;
                    }
                    return self.take_item(id, h, i);
                }
            }
        }
        Err("There's nothing there.".to_string())
    }

    /// Takes the gold from bags, in one line, or says there was none.
    fn take_gold(&mut self, id: i64, open: &[(Holder, usize)]) -> bool {
        let mut copper = 0;
        for (h, _) in open {
            if let Some(bag) = self.bag_mut(h, id) {
                copper += bag.gold;
                bag.gold = 0;
            }
        }
        if copper == 0 {
            return false;
        }
        self.add_gold(id, copper);
        self.answer(id, "status", &format!("You loot {}.", coin_words(copper)));
        true
    }

    fn take_item(&mut self, id: i64, h: &Holder, n: usize) -> Result<(), String> {
        let Some(e) = self.bag_of(h, id).and_then(|b| b.items[n].clone()) else {
            return Ok(());
        };
        let count = e.count.max(1);
        self.carry(id, &e, count)?;
        if let Some(bag) = self.bag_mut(h, id) {
            bag.items[n] = None;
        }
        let (it, _) = self.loot.items.resolve(&e);
        self.answer(id, "status", &format!("You receive {}.", it.name));
        Ok(())
    }

    /// An item in a slot as a player is shown it: a stand-in for bags' shownItem, with what loot
    /// needs to show.
    pub(crate) fn shown_item(&self, id: i64, at: &str, e: &Entry) -> ShownItem {
        let (it, known) = self.loot.items.resolve(e);
        let it = it.for_wearer(&self.first_primary(id));
        ShownItem {
            at: at.to_string(),
            name: it.name.clone(),
            quality: it.quality.clone(),
            item_level: it.item_level,
            slot: it.slot.clone(),
            armor_type: it.armor_type.clone(),
            weapon_type: it.weapon_type.clone(),
            icon: it.icon.clone(),
            description: it.description.clone(),
            stats: it.stats.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            colors: it.colors.clone(),
            count: e.count.max(1),
            lost: !known,
            ..ShownItem::default()
        }
    }

    /// Shows a player what the holders it has open hold for it, as the first of them.
    pub fn send_loot(&mut self, id: i64) {
        let open = self.open_slots(id);
        let Some((first, _)) = open.first() else {
            return;
        };
        let (mut shown, mut gold) = (Vec::new(), 0);
        for (h, start) in &open {
            let Some(bag) = self.bag_of(h, id) else {
                continue;
            };
            gold += bag.gold;
            for (i, e) in bag.items.iter().enumerate() {
                if let Some(e) = e
                    && bag.can_take(i)
                {
                    shown.push(self.shown_item(id, &format!("loot:{}", start + i), e));
                }
            }
        }
        let (body, key) = match first {
            Holder::Body(m) => (*m, String::new()),
            Holder::Object(k) => (
                0,
                self.loot
                    .objects
                    .get(k)
                    .map_or_else(String::new, |o| format!("{LOOT_PREFIX}{}", o.lootable.id)),
            ),
        };
        let m = ServerMessage::Loot(LootFromServer {
            id: body,
            key,
            items: shown,
            gold,
        });
        self.send(id, &m);
    }
}
