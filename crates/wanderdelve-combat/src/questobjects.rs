//! Using placed objects for quests, items that drop only for those on a quest, and acts
//! (game/questobjects.go, questitems.go, questacts.go). An object can be used by anyone with an
//! unfinished objective on it. Once used it's used up for that player alone: until the quest is
//! over, kept with its progress as used:<object key>, or for the quest's objectsReturn seconds.
//! One that takes time is stopped by moving. A quest's source items drop only while you're on
//! it and need more, and go as it ends. Casting an ability or using an item on a creature adds to
//! an act objective, each creature once while it lives.

use std::collections::{BTreeMap, BTreeSet};

use wanderdelve_protocol::messages::{
    NpcQuest, ObjectUsingFromServer, PoolObject, QuestObject as ShownObject, QuestObjectsFromServer,
    ServerMessage,
};
use wanderdelve_rules::combat::{Ability, item_ability_id};
use wanderdelve_rules::items::{Entry, Item, ItemUsed, Makes};
use wanderdelve_world::loot::Lootable;
use wanderdelve_world::quests::{Act, Objective, POOL_PREFIX, Quest, QuestObject, SourceItem, there};

use crate::combat::Combat;
use crate::lore::{USED_PREFIX, Using};
use crate::quests::{Side, from_object, object_reach};
use crate::state::CombatState;
use crate::time::{Time, seconds};

/// How far you can move before a use is stopped.
pub const USE_MOVE_FT: f64 = 0.5;

/// An object a player can use now.
#[derive(Debug, Clone)]
pub struct Usable {
    pub object: QuestObject,
    pub time: f64,
    pub label: String,
    /// Using it lights it, so play draws it out till then.
    pub unlit: bool,
}

fn same(a: &QuestObject, b: &QuestObject) -> bool {
    a.key() == b.key() && a.pool == b.pool
}

/// The ids of the object pools an objective uses.
fn pools_of(o: &Objective) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(id) = o.r#use.strip_prefix(POOL_PREFIX) {
        out.push(id.to_string());
    }
    out.extend(
        o.drops
            .iter()
            .filter(|d| !d.pool.is_empty())
            .map(|d| d.pool.clone()),
    );
    out.extend(
        o.act
            .iter()
            .filter(|a| !a.pool.is_empty())
            .map(|a| a.pool.clone()),
    );
    out
}

/// Whether an ability is the one an act names, its own or its item's.
fn act_by(act: &Act, a: &Ability) -> bool {
    (!act.ability.is_empty() && act.ability == a.id)
        || (!act.item.is_empty() && item_ability_id(&act.item) == a.id)
}

impl<S: CombatState> Combat<S> {
    /// The objectives of the quests a player's on that aren't met yet.
    fn open_objectives(&self, id: i64) -> Vec<(Quest, Objective)> {
        let w = &self.lore.world;
        let Some(lore) = self.lore.players.get(&id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (qid, state) in &lore.quests {
            let Some(q) = w.quests.get(qid).filter(|_| state.open()) else {
                continue;
            };
            for o in &q.objectives {
                if self.have_of(id, o, state) < o.need() {
                    out.push((q.clone(), o.clone()));
                }
            }
        }
        out
    }

    /// Each source item of each quest a player's on that it holds fewer of than the quest needs.
    fn open_sources(&self, id: i64) -> Vec<(Quest, SourceItem)> {
        let w = &self.lore.world;
        let Some(lore) = self.lore.players.get(&id) else {
            return Vec::new();
        };
        let b = self.bags(id);
        let mut out = Vec::new();
        for (qid, state) in &lore.quests {
            let Some(q) = w.quests.get(qid).filter(|_| state.open()) else {
                continue;
            };
            for s in &q.source_items {
                if b.holding(&s.item) < s.need() {
                    out.push((q.clone(), s.clone()));
                }
            }
        }
        out
    }

    /// Whether an object's used up for a player for a quest.
    fn used_up(&self, id: i64, q: &Quest, o: &QuestObject) -> bool {
        let Some(lore) = self.lore.players.get(&id) else {
            return false;
        };
        lore.used_till.get(&o.key()).is_some_and(|t| t.after(self.now()))
            || lore
                .quests
                .get(&q.id)
                .is_some_and(|s| s.have(&format!("{USED_PREFIX}{}", o.key())) > 0)
    }

    /// The objects of a quest's pool a player sees: `show` of them, in an order of its own rolled
    /// when it first needs one, passing over those used for it, so another comes as one goes.
    fn pool_shown(&mut self, id: i64, q: &Quest, pool: &str) -> Vec<QuestObject> {
        let objects = self.lore.world.pool_objects(q, pool);
        let Some(def) = q.object_pool(pool).cloned() else {
            return Vec::new();
        };
        if objects.is_empty() {
            return Vec::new();
        }
        let r = q.pool_ref(pool);
        let mut order = self.lore(id).pool_order.get(&r).cloned().unwrap_or_default();
        if order.len() != objects.len() {
            order = (0..objects.len()).collect();
            for k in (1..order.len()).rev() {
                let j = (((self.roll)() * (k + 1) as f64) as usize).min(k);
                order.swap(k, j);
            }
            self.lore_mut(id).pool_order.insert(r, order.clone());
        }
        let show = if def.show == 0 { objects.len() } else { def.show };
        order
            .iter()
            .map(|k| &objects[*k])
            .filter(|o| !self.used_up(id, q, o))
            .take(show)
            .cloned()
            .collect()
    }

    /// The quests' own objects a player sees on its continent: those of the pools its unfinished
    /// objectives and source items use.
    pub(crate) fn pooled_objects(&mut self, id: i64) -> Vec<QuestObject> {
        let Some(continent) = self.units.get(&id).map(|u| u.body.continent.clone()) else {
            return Vec::new();
        };
        let mut seen = BTreeSet::new();
        let mut wanted = Vec::new();
        for (q, o) in self.open_objectives(id) {
            for pool in pools_of(&o) {
                wanted.push((q.clone(), pool));
            }
        }
        for (q, s) in self.open_sources(id) {
            for d in s.drops.iter().filter(|d| !d.pool.is_empty()) {
                wanted.push((q.clone(), d.pool.clone()));
            }
        }
        let mut out = Vec::new();
        for (q, pool) in wanted {
            if q.continent == continent && seen.insert(q.pool_ref(&pool)) {
                out.extend(self.pool_shown(id, &q, &pool));
            }
        }
        out
    }

    /// What a player can use now, on its continent, by key.
    pub(crate) fn usable_objects(&mut self, id: i64) -> BTreeMap<String, Usable> {
        let Some(continent) = self.units.get(&id).map(|u| u.body.continent.clone()) else {
            return BTreeMap::new();
        };
        let shown = self.pooled_objects(id);
        let w = self.lore.world.clone();
        let b = self.bags(id);
        let mut out: BTreeMap<String, Usable> = BTreeMap::new();
        let mut add =
            |cm: &Self, q: &Quest, object: Option<QuestObject>, time: f64, label: &str, unlit: bool| {
                let Some(object) = object else { return };
                if cm.used_up(id, q, &object)
                    || !cm.object_there(id, &object.id, [object.x, object.z])
                    || (!object.pool.is_empty() && !shown.iter().any(|s| same(s, &object)))
                {
                    return;
                }
                out.entry(object.key()).or_insert_with(|| Usable {
                    object,
                    time,
                    label: label.to_string(),
                    unlit,
                });
            };
        for (q, o) in self.open_objectives(id) {
            if q.continent != continent {
                continue;
            }
            if there(&q.continent, &o.r#use).0 == continent {
                for object in w.used_by(&q, &o) {
                    add(self, &q, Some(object), o.time, &o.text, o.lights);
                }
            }
            for d in &o.drops {
                let label = self.objective_label(&o, &q);
                for object in w.objects_for(&q, d) {
                    add(self, &q, Some(object), d.time, &label, false);
                }
            }
            for act in &o.act {
                if !act.pool.is_empty() && b.holding(&act.item) > 0 {
                    for object in w.pool_objects(&q, &act.pool) {
                        add(self, &q, Some(object), act.time, &o.text, false);
                    }
                }
                let (c, oid) = there(&q.continent, &act.object);
                if !act.object.is_empty() && c == continent && b.holding(&act.item) > 0 {
                    add(
                        self,
                        &q,
                        w.object_named(c, oid).cloned(),
                        act.time,
                        &o.text,
                        false,
                    );
                }
            }
        }
        for (q, s) in self.open_sources(id) {
            if q.continent != continent {
                continue;
            }
            let name = self.item_name(&s.item);
            for d in &s.drops {
                for object in w.objects_for(&q, d) {
                    add(self, &q, Some(object), d.time, &name, false);
                }
            }
        }
        out
    }

    fn item_name(&self, item: &str) -> String {
        let e = Entry {
            item: item.to_string(),
            ..Entry::default()
        };
        self.loot.items.resolve(&e).0.name
    }

    /// The placed objects on a continent that give or take quests for a player, with those quests.
    pub(crate) fn objects_with_quests(&self, id: i64, continent: &str) -> Vec<(QuestObject, Vec<NpcQuest>)> {
        let w = self.lore.world.clone();
        let mut out = Vec::new();
        for o in w.objects.get(continent).into_iter().flatten() {
            if o.id.is_empty() || !self.object_there(id, &o.id, [o.x, o.z]) {
                continue;
            }
            let quests = self.quests_at(id, &Side::Object(Box::new(o.clone()), continent.to_string()));
            if !quests.is_empty() {
                out.push((o.clone(), quests));
            }
        }
        out
    }

    /// Tells a player what it can use, the objects that give or take quests for it, and the
    /// quests' own objects it sees.
    pub fn send_quest_objects(&mut self, id: i64) {
        let Some(continent) = self.units.get(&id).map(|u| u.body.continent.clone()) else {
            return;
        };
        let usable = self.usable_objects(id);
        let mut objects: Vec<ShownObject> = usable
            .iter()
            .map(|(key, u)| ShownObject {
                key: key.clone(),
                r#type: u.object.r#type.clone(),
                at: [u.object.x, u.object.z],
                time: u.time,
                label: u.label.clone(),
                unlit: u.unlit,
                reach: object_reach(&u.object),
                quests: Vec::new(),
            })
            .collect();
        for (o, quests) in self.objects_with_quests(id, &continent) {
            if usable.contains_key(&o.key()) {
                continue;
            }
            objects.push(ShownObject {
                key: o.key(),
                r#type: o.r#type.clone(),
                at: [o.x, o.z],
                reach: object_reach(&o),
                quests,
                ..ShownObject::default()
            });
        }
        objects.sort_by(|a, b| a.key.cmp(&b.key));
        let mut pooled: Vec<PoolObject> = self
            .pooled_objects(id)
            .into_iter()
            .map(|o| {
                let spot = o.spot.clone().unwrap_or_default();
                PoolObject {
                    key: o.key(),
                    r#type: o.r#type.clone(),
                    at: [o.x, o.z],
                    y: spot.y,
                    yaw: spot.yaw,
                    scale: spot.scale,
                    colors: spot.colors.unwrap_or_default(),
                }
            })
            .collect();
        pooled.sort_by(|a, b| a.key.cmp(&b.key));
        self.send(
            id,
            &ServerMessage::QuestObjects(QuestObjectsFromServer { objects, pooled }),
        );
    }

    /// Starts using an object (useObject), or opens the quests it gives or takes. It says
    /// whether the object was one for quests.
    pub fn use_object(&mut self, id: i64, key: &str) -> bool {
        if !self.present(id) || self.lore(id).using.as_ref().is_some_and(|u| u.craft.is_none()) {
            return true;
        }
        self.stop_using(id); // a craft under way
        if self.fallen(id) {
            let why = self.dead_message(id);
            self.answer(id, "error", why);
            return true;
        }
        if self.start_gather(id, key) {
            return true;
        }
        if let Some((o, continent)) = self.quest_object_at(id, key)
            && !self
                .quests_at(id, &Side::Object(Box::new(o), continent))
                .is_empty()
        {
            return self.open_object(id, key);
        }
        let Some(u) = self.usable_objects(id).remove(key) else {
            self.answer(id, "error", "You can't use that.");
            return false;
        };
        let at = self.units.get(&id).map(|u| u.body.at).unwrap_or_default();
        if from_object(at, &u.object) > object_reach(&u.object) {
            self.answer(id, "error", "You're too far away to use that.");
            return true;
        }
        if u.time <= 0.0 {
            self.finish_using(id, &u);
            return true;
        }
        let until = self.now().add(seconds(u.time));
        self.lore_mut(id).using = Some(Using {
            key: key.to_string(),
            until,
            ..Using::default()
        });
        let m = ObjectUsingFromServer {
            label: u.label.clone(),
            time: u.time,
        };
        self.send(id, &ServerMessage::ObjectUsing(m));
        true
    }

    /// Stops what a player's using, if anything.
    pub fn stop_using(&mut self, id: i64) {
        let Some(was) = self.lore_mut(id).using.take() else {
            return;
        };
        if let Some(climb) = was.climb {
            self.tell_climbing(id, &was.key, climb.up, 0.0);
        }
        let m = ObjectUsingFromServer {
            label: String::new(),
            time: 0.0,
        };
        self.send(id, &ServerMessage::ObjectUsing(m));
    }

    /// Finishes uses that are due and brings back objects that are, as combat ticks.
    pub(crate) fn check_object_uses(&mut self, now: Time) {
        for id in self.player_ids() {
            if let Some(using) = self.lore(id).using {
                let due = !using.until.after(now);
                if self.fallen(id) {
                    self.stop_using(id);
                } else if self.check_gather(id) {
                    // hurt, so it stopped
                } else if due && let Some(climb) = using.climb {
                    self.stop_using(id);
                    self.finish_climb(id, &using.key, climb);
                } else if due && using.gather {
                    self.stop_using(id);
                    self.finish_gather(id, &using.key);
                } else if due && let Some(job) = using.craft {
                    self.lore_mut(id).using = None;
                    self.craft_done(id, job);
                } else if due {
                    self.stop_using(id);
                    if let Some(u) = self.usable_objects(id).remove(&using.key) {
                        self.finish_using(id, &u);
                    }
                }
            }
            let lore = self.lore_mut(id);
            let before = lore.used_till.len();
            lore.used_till.retain(|_, t| t.after(now));
            if lore.used_till.len() != before {
                self.send_quest_objects(id);
            }
        }
    }

    /// The acts of an objective a player can do at an object now: those at it whose item it
    /// carries.
    fn acts_at(&self, id: i64, q: &Quest, o: &Objective, object: &QuestObject) -> bool {
        let b = self.bags(id);
        o.act.iter().any(|act| {
            if (act.object.is_empty() && act.pool.is_empty())
                || act.item.is_empty()
                || b.holding(&act.item) == 0
            {
                return false;
            }
            if !act.pool.is_empty() {
                return object.pool == q.pool_ref(&act.pool);
            }
            there(&q.continent, &act.object).1 == object.id && object.pool.is_empty()
        })
    }

    /// Whether an objective uses an object, or a player can act at it, and which of its drops
    /// come from it.
    fn serves(&self, id: i64, q: &Quest, o: &Objective, object: &QuestObject) -> (bool, Vec<f64>) {
        let w = &self.lore.world;
        let used = w.used_by(q, o).iter().any(|u| same(u, object)) || self.acts_at(id, q, o, object);
        let drops = o
            .drops
            .iter()
            .filter(|d| w.objects_for(q, d).iter().any(|u| same(u, object)))
            .map(|d| d.chance)
            .collect();
        (used, drops)
    }

    /// Gives a player what using an object earns it, and uses the object up for it.
    fn finish_using(&mut self, id: i64, u: &Usable) {
        let object = &u.object;
        let mut found = Vec::new();
        let mut quests: BTreeMap<String, Quest> = BTreeMap::new();
        for (q, o) in self.open_objectives(id) {
            let (used, drops) = self.serves(id, &q, &o, object);
            if used || !drops.is_empty() {
                quests.insert(q.id.clone(), q.clone());
            }
            for chance in drops {
                if (self.roll)() < chance {
                    found.push(o.bring.clone());
                }
            }
        }
        let w = self.lore.world.clone();
        for (q, s) in self.open_sources(id) {
            for d in &s.drops {
                if w.objects_for(&q, d).iter().any(|u| same(u, object)) {
                    quests.insert(q.id.clone(), q.clone());
                    if (self.roll)() < d.chance {
                        found.push(s.item.clone());
                    }
                }
            }
        }
        for item in found {
            let e = Entry {
                item,
                ..Entry::default()
            };
            if let Err(why) = self.give(id, &e, 1) {
                self.answer(id, "error", &why);
                return;
            }
        }
        let now = self.now();
        for (qid, q) in &quests {
            if q.objects_return > 0.0 {
                let until = now.add(seconds(q.objects_return));
                self.lore_mut(id).used_till.insert(object.key(), until);
                continue;
            }
            if let Some(s) = self.lore_mut(id).quests.get_mut(qid) {
                s.have.insert(format!("{USED_PREFIX}{}", object.key()), 1);
            }
            self.save_quest(id, qid);
        }
        let object = object.clone();
        self.credit(id, &mut |cm, q, o| cm.serves(id, q, o, &object).0);
        self.send_quest_objects(id);
    }

    /// What a body holds for one player because of the quests it's on.
    pub(crate) fn quest_drops(&mut self, m: i64, id: i64) -> Vec<Entry> {
        let Some(creature) = self
            .mob_of(m)
            .and_then(|d| d.creature.as_ref())
            .map(|c| c.id.clone())
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (_, o) in self.open_objectives(id) {
            for d in &o.drops {
                if d.creature == creature && self.came_from(m, &d.area) && (self.roll)() < d.chance {
                    out.push(o.bring.clone());
                }
            }
        }
        for (_, s) in self.open_sources(id) {
            for d in &s.drops {
                if d.creature == creature && self.came_from(m, &d.area) && (self.roll)() < d.chance {
                    out.push(s.item.clone());
                }
            }
        }
        out.into_iter()
            .map(|item| Entry {
                item,
                ..Entry::default()
            })
            .collect()
    }

    /// Whether a player may open a lootable object: any it may, unless a quest's objective
    /// points at it, when only those who can use it for one may (questGate).
    pub(crate) fn quest_gate(&mut self, id: i64, continent: &str, lootable: &Lootable) -> bool {
        let w = self.lore.world.clone();
        let Some(object) = w.object_named(continent, &lootable.id) else {
            return true;
        };
        if !w.pointed_at(object) {
            return true;
        }
        self.usable_objects(id).contains_key(&object.key())
    }

    /// Counts an ability that went off at a creature toward its caster's act objectives, each
    /// creature once while it lives.
    pub(crate) fn credit_act(&mut self, u: i64, a: &Ability, target: i64) {
        if target == 0 || !self.present(u) || self.lore.players.get(&u).is_none_or(|l| l.quests.is_empty()) {
            return;
        }
        let Some(m) = self.units.get(&target).filter(|m| !m.body.dead) else {
            return;
        };
        let Some(creature) = m
            .mob
            .as_ref()
            .and_then(|d| d.creature.as_ref())
            .map(|c| c.id.clone())
        else {
            return;
        };
        let mut acted = Vec::new();
        self.credit(u, &mut |cm, q, o| {
            let key = format!("{u}|{}|{}", q.id, o.id);
            let done = cm.mob_of(target).is_some_and(|d| d.acted_on.contains(&key));
            let counts = o
                .act
                .iter()
                .any(|act| act_by(act, a) && act.creature == creature && cm.came_from(target, &act.area));
            if done || !counts || acted.contains(&key) {
                return false;
            }
            acted.push(key);
            true
        });
        if let Some(d) = self.mob_mut(target) {
            d.acted_on.extend(acted);
        }
    }

    /// The label an objective's drop shows on an object.
    fn objective_label(&self, o: &Objective, q: &Quest) -> String {
        self.objective_text(o, q)
    }
}

/// How near an object of its `near` type an item has to be used to make another.
pub const MAKE_NEAR_FT: f64 = 30.0;

impl<S: CombatState> Combat<S> {
    /// The items a player's open quests want more of: those it's to bring more of than it
    /// holds, and source items it holds too few of.
    pub(crate) fn wanted_items(&self, id: i64) -> BTreeSet<String> {
        let w = &self.lore.world;
        let Some(lore) = self.lore.players.get(&id) else {
            return BTreeSet::new();
        };
        let b = self.bags(id);
        let mut out = BTreeSet::new();
        for (qid, state) in &lore.quests {
            let Some(q) = w.quests.get(qid).filter(|_| state.open()) else {
                continue;
            };
            for o in &q.objectives {
                if !o.bring.is_empty() && b.holding(&o.bring) < o.need() {
                    out.insert(o.bring.clone());
                }
            }
        }
        out.extend(self.open_sources(id).into_iter().map(|(_, s)| s.item));
        out
    }

    pub(crate) fn wanted_key(&self, id: i64) -> String {
        self.wanted_items(id).into_iter().collect::<Vec<_>>().join("\n")
    }

    /// Sends a player its bags again when what its quests want has changed since they were last
    /// sent, so their marks follow.
    pub(crate) fn send_wanted(&mut self, id: i64) {
        if self
            .lore
            .players
            .get(&id)
            .is_some_and(|l| l.wanted_sent != self.wanted_key(id))
        {
            self.send_bags(id);
        }
    }

    /// Uses an item, by the id its bags hold it as, to make what its `makes` says: near an object of a type, if it names one,
    /// using up the item and what else it takes, and only maybe working.
    pub(crate) fn make_from(&mut self, id: i64, item: &str, it: &Item) {
        let Some(m) = &it.makes else { return };
        let level = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .map_or(0, |f| f.level);
        if it.required_level > 0 && level < it.required() {
            let why = format!("You need to be level {} to use {}.", it.required(), it.name);
            self.answer(id, "error", &why);
            return;
        }
        let Some(u) = self.units.get(&id) else { return };
        let (continent, at) = (u.body.continent.clone(), u.body.at);
        if !m.near.is_empty()
            && self
                .lore
                .world
                .objects_near(&continent, &m.near, at[0], at[2], MAKE_NEAR_FT)
                .is_empty()
        {
            self.answer(id, "error", "You can't use that here.");
            return;
        }
        let mut used = vec![ItemUsed {
            item: item.to_string(),
            ..ItemUsed::default()
        }];
        used.extend(m.uses.iter().cloned());
        let mut need: BTreeMap<String, i64> = BTreeMap::new();
        for u in &used {
            *need.entry(u.item.clone()).or_default() += u.amount();
        }
        let b = self.bags(id);
        for (item, n) in &need {
            if b.holding(item) < *n {
                let why = format!("You need {n} {}.", self.item_name(item));
                self.answer(id, "error", &why);
                return;
            }
        }
        if let Some(b) = self.loot.bags.get_mut(&id) {
            for u in &used {
                b.take_item(&u.item, u.amount());
            }
        }
        if (self.roll)() >= m.odds() {
            self.bags_changed(id);
            self.answer(id, "status", &format!("{} came to nothing.", it.name));
            return;
        }
        let made = Entry {
            item: m.item.clone(),
            ..Entry::default()
        };
        if let Err(why) = self.give(id, &made, m.amount()) {
            for u in &used {
                let back = Entry {
                    item: u.item.clone(),
                    ..Entry::default()
                };
                let _ = self.give(id, &back, u.amount()); // fits: it was just taken
            }
            self.answer(id, "error", &why);
            return;
        }
        self.quests_changed(id);
    }

    /// What using an item that makes another does, in words.
    pub(crate) fn makes_text(&self, m: &Makes) -> String {
        let made = self.item_name(&m.item);
        let mut text = if m.amount() > 1 {
            format!("Makes {} {made}", m.amount())
        } else {
            format!("Makes {made}")
        };
        for (k, u) in m.uses.iter().enumerate() {
            let sep = if k == 0 {
                ", using "
            } else if k == m.uses.len() - 1 {
                " and "
            } else {
                ", "
            };
            text += &format!("{sep}{} {}", u.amount(), self.item_name(&u.item));
        }
        if m.odds() < 1.0 {
            text += ", if it works";
        }
        text + "."
    }
}
