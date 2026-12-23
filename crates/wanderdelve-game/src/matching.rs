//! Matching a save against a newer World: whatever a character has that the World no longer
//! defines is kept out of play, in the save's `hidden` table, and whatever hidden thing the World
//! defines again comes back.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use wanderdelve_protocol::rails::{
    AchievementProgress, Character, Entry, FoundSecret, KnownProfession, Position, QuestProgress, Standing,
};
use wanderdelve_rules::combat::{Build, Class};
use wanderdelve_rules::items::Library;
use wanderdelve_saves::{Hidden, KeptLetter, Saves};
use wanderdelve_source::manifest::Version;
use wanderdelve_world::World;
use wanderdelve_world::upgrades::{Give, Map, Upgrades};

/// The most items a letter carries, as the game's mail has it.
pub const LETTER_ITEMS: usize = 12;
/// How many slots a backpack has, as the game has it: a save keeps only those up to the last
/// filled.
pub const BACKPACK_SLOTS: usize = 20;

/// The ids of everything a World defines that a character can have.
#[derive(Debug, Clone, Default)]
pub struct Defined {
    /// Its items and the templates gear is rolled from.
    pub items: Arc<Library>,
    /// Its classes, by id, whose specializations and talents a character picks from.
    pub classes: BTreeMap<String, Arc<Class>>,
    /// Every ability a bar button can name: every class's, and the World's own.
    pub abilities: BTreeSet<String>,
    /// Its continents' keys and its dungeons' ids: where a character can be.
    pub places: BTreeSet<String>,
    /// Where each innkeeper stands, by its placed id: the homes a character can have.
    pub inns: BTreeMap<String, Position>,
    /// What each release of each package changed the ids of, to apply in order: `after` keeps
    /// those a Game hasn't had yet.
    pub upgrades: Vec<Upgrades>,
    pub quests: BTreeSet<String>,
    pub flags: BTreeSet<String>,
    /// Each profession, with its recipes, those left out for want of their makings too.
    pub professions: BTreeMap<String, BTreeSet<String>>,
    pub factions: BTreeSet<String>,
    /// Each place's secrets, by the key a found one names it by, for the places they're known
    /// of: they're in the ground, which `of` doesn't read. A found secret in a place not here is
    /// left as it is.
    pub secrets: BTreeMap<String, BTreeSet<String>>,
    pub achievements: BTreeSet<String>,
}

impl Defined {
    /// What `world` defines.
    pub fn of(world: &World) -> Defined {
        let ids = |list: &mut dyn Iterator<Item = &String>| list.cloned().collect::<BTreeSet<_>>();
        Defined {
            items: world.items.clone(),
            upgrades: world.upgrades.clone(),
            places: world
                .continents
                .iter()
                .map(|c| c.key.clone())
                .chain(world.dungeons.keys().cloned())
                .collect(),
            inns: world
                .placed
                .iter()
                .filter(|p| p.innkeeper)
                .map(|p| {
                    let at = Position {
                        continent: p.continent.clone(),
                        at: p.at.0,
                        yaw: 0.0,
                    };
                    (p.id.clone(), at)
                })
                .collect(),
            classes: world.classes.iter().map(|c| (c.id.clone(), c.clone())).collect(),
            abilities: world
                .classes
                .iter()
                .flat_map(|c| c.abilities.iter())
                .chain(&world.abilities)
                .map(|a| a.id.clone())
                .collect(),
            quests: ids(&mut world.quests.by_id.keys()),
            flags: ids(&mut world.flags.keys()),
            professions: world
                .professions
                .iter()
                .map(|(id, p)| {
                    let left_out = world.left_out.get(id).into_iter().flatten();
                    (
                        id.clone(),
                        p.recipes.iter().chain(left_out).map(|r| r.id.clone()).collect(),
                    )
                })
                .collect(),
            factions: ids(&mut world.factions.iter().map(|f| &f.id)),
            secrets: BTreeMap::new(),
            achievements: ids(&mut world.achievements.by_id.keys()),
        }
    }

    /// It with only the upgrades newer than the release of their package each of `pins` names:
    /// those a Game pinned to them hasn't had. A package it wasn't pinned to has none.
    pub fn after(mut self, pins: &BTreeMap<String, Version>) -> Defined {
        self.upgrades
            .retain(|u| pins.get(&u.package).is_some_and(|had| u.version > *had));
        self
    }

    /// Whether the World has the secret a found one's key names, if its place's are known.
    fn has_secret(&self, key: &str) -> Option<bool> {
        let place = key.strip_prefix("object:")?.rsplit_once(':')?.0;
        self.secrets.get(place).map(|s| s.contains(key))
    }

    /// Whether an upgrade maps a thing of `kind` by its id.
    fn mapped(&self, kind: Kind, thing: &str) -> bool {
        self.upgrades
            .iter()
            .any(|u| map_of(u, kind).keys().any(|k| names(kind, k, thing)))
    }

    /// Whether the World has the item or template an entry names. One that doesn't read as the
    /// game's entry, which the game would drop, isn't.
    pub fn knows(&self, e: &Entry) -> bool {
        let mut v = serde_json::to_value(e).unwrap_or_default();
        if e.rolled.template.is_empty()
            && let Some(o) = v.as_object_mut()
        {
            o.remove("rolled");
        }
        serde_json::from_value(v).is_ok_and(|e| self.items.resolve(&e).1)
    }
}

/// A kind of thing an upgrade maps.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Item,
    Quest,
    Flag,
    Recipe,
}

fn map_of(u: &Upgrades, kind: Kind) -> &Map {
    match kind {
        Kind::Item => &u.items,
        Kind::Quest => &u.quests,
        Kind::Flag => &u.flags,
        Kind::Recipe => &u.recipes,
    }
}

/// Whether an upgrade's key names `thing`: an item by its full id, or by the id it has in its
/// collection.
fn names(kind: Kind, key: &str, thing: &str) -> bool {
    key == thing
        || (kind == Kind::Item
            && !key.contains(['/', ':'])
            && thing.rsplit_once('/').is_some_and(|(_, own)| own == key))
}

/// What a map gives for `thing`, if it maps it.
fn gives<'a>(u: &'a Upgrades, kind: Kind, thing: &str) -> Option<&'a Vec<Give>> {
    map_of(u, kind)
        .iter()
        .find(|(k, _)| names(kind, k, thing))
        .map(|(_, g)| g)
}

/// The id of the item or template an entry names.
fn item_of(e: &Entry) -> String {
    match e.item.is_empty() {
        true => e.rolled.template.clone(),
        false => e.item.clone(),
    }
}

/// What matching did to one character: the kind and id of each thing hidden and brought back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Matched {
    pub character: i64,
    pub name: String,
    pub hidden: Vec<(String, String)>,
    pub restored: Vec<(String, String)>,
    /// How many items it's mailed, with no room for them.
    pub mailed: usize,
    /// The talents it had that don't fit now, as `tier id`, and a specialization that's gone,
    /// which are dropped, to be picked again.
    pub dropped: Vec<String>,
    /// How many of its bars' buttons were emptied, their abilities or items gone.
    pub emptied: usize,
    /// What upgrades turned into something else, by kind and old id.
    pub mapped: Vec<(String, String)>,
    /// Whether it was where the World has no place, so it was sent where homeward takes it.
    pub sent_home: bool,
}

impl Matched {
    /// Whether matching changed nothing.
    pub fn is_empty(&self) -> bool {
        self.hidden.is_empty()
            && self.restored.is_empty()
            && self.mailed == 0
            && self.dropped.is_empty()
            && self.emptied == 0
            && !self.sent_home
            && self.mapped.is_empty()
    }
}

/// A thing to keep out of play: its kind, its id and itself.
pub type ToHide = (String, String, Value);

/// What matching a character comes to: what to hide, the hidden rows to take away, what
/// changed, and the items to mail it, with no room for them.
#[derive(Debug, Default)]
pub struct Outcome {
    pub hide: Vec<ToHide>,
    pub unhide: Vec<i64>,
    pub matched: Matched,
    pub mail: Vec<Entry>,
}

/// Matches character `c` against what a World defines, given what of its is hidden already: it
/// takes out of `c` what's gone and puts back what's defined again. An item put back, or one in
/// a bag that's gone, goes to the first free slot of its backpack or bags, or else the mail.
pub fn match_character(c: &mut Character, hidden: &[Hidden], d: &Defined) -> Outcome {
    let mut m = Matching {
        out: Outcome {
            matched: Matched {
                character: c.id,
                name: c.name.clone(),
                ..Default::default()
            },
            ..Default::default()
        },
        placing: Vec::new(),
    };
    let id = c.id;
    for h in hidden.iter().filter(|h| h.character_id == id) {
        m.restore(c, h, d);
    }
    m.apply_upgrades(c, d);
    m.hide_gone(c, d);
    m.hide_items(c, d);
    m.place(c, d);
    m.drop_picks(c, d);
    m.empty_buttons(c, d);
    m.send_home(c, d);
    m.out.matched.mailed = m.out.mail.len();
    m.out
}

struct Matching {
    out: Outcome,
    /// Items to find room for.
    placing: Vec<Entry>,
}

impl Matching {
    /// Puts hidden thing `h` back into `c` if the World defines it again. One `c` has again
    /// already, as a quest taken anew, just goes.
    fn restore(&mut self, c: &mut Character, h: &Hidden, d: &Defined) {
        let back = match h.kind.as_str() {
            "quest" if d.quests.contains(&h.thing) || d.mapped(Kind::Quest, &h.thing) => {
                put_back(&mut c.quests, h, |q: &QuestProgress| &q.quest)
            }
            "flag" if d.flags.contains(&h.thing) || d.mapped(Kind::Flag, &h.thing) => {
                if !c.flags.contains(&h.thing) {
                    c.flags.push(h.thing.clone());
                }
                true
            }
            "profession" if d.professions.contains_key(&h.thing) => {
                put_back(&mut c.professions, h, |p: &KnownProfession| &p.id)
            }
            "recipe" => {
                let profession = h.value["profession"].as_str().unwrap_or_default();
                let defined = d
                    .professions
                    .get(profession)
                    .is_some_and(|r| r.contains(&h.thing))
                    || d.mapped(Kind::Recipe, &h.thing);
                match c.professions.iter_mut().find(|p| p.id == profession) {
                    Some(p) if defined => {
                        if !p.recipes.contains(&h.thing) {
                            p.recipes.push(h.thing.clone());
                        }
                        true
                    }
                    _ => false,
                }
            }
            "standing" if d.factions.contains(&h.thing) => {
                put_back(&mut c.standings, h, |s: &Standing| &s.faction)
            }
            "secret" if d.has_secret(&h.thing) != Some(false) => {
                put_back(&mut c.found, h, |f: &FoundSecret| &f.secret)
            }
            "achievement" if d.achievements.contains(&h.thing) => {
                put_back(&mut c.achievements, h, |a: &AchievementProgress| &a.id)
            }
            "title" if d.achievements.contains(&h.thing) => {
                if c.title.is_empty() {
                    c.title = h.thing.clone();
                }
                true
            }
            "item" => match serde_json::from_value::<Entry>(h.value.clone()) {
                Ok(e) if d.knows(&e) || d.mapped(Kind::Item, &item_of(&e)) => {
                    self.placing.push(e);
                    true
                }
                _ => false,
            },
            _ => false,
        };
        if back {
            self.out.unhide.push(h.id);
            self.out.matched.restored.push((h.kind.clone(), h.thing.clone()));
        }
    }

    /// Applies each upgrade in turn: what `c` has that one maps goes, and `c` gets what it maps
    /// it to.
    fn apply_upgrades(&mut self, c: &mut Character, d: &Defined) {
        for u in &d.upgrades {
            self.upgrade_items(c, u);
            for q in std::mem::take(&mut c.quests) {
                let Some(gives) = gives(u, Kind::Quest, &q.quest) else {
                    c.quests.push(q);
                    continue;
                };
                self.out.matched.mapped.push(("quest".into(), q.quest.clone()));
                for g in gives {
                    match g {
                        Give::Quest { quest } if !c.quests.iter().any(|p| p.quest == *quest) => {
                            c.quests.push(QuestProgress {
                                quest: quest.clone(),
                                ..q.clone()
                            })
                        }
                        g => self.give(c, g, 1, None),
                    }
                }
            }
            for flag in std::mem::take(&mut c.flags) {
                match gives(u, Kind::Flag, &flag) {
                    Some(gives) => {
                        self.out.matched.mapped.push(("flag".into(), flag));
                        gives.iter().for_each(|g| self.give(c, g, 1, None));
                    }
                    None => c.flags.push(flag),
                }
            }
            for k in 0..c.professions.len() {
                let profession = c.professions[k].id.clone();
                for r in std::mem::take(&mut c.professions[k].recipes) {
                    match gives(u, Kind::Recipe, &r) {
                        Some(gives) => {
                            self.out.matched.mapped.push(("recipe".into(), r));
                            gives.iter().for_each(|g| self.give(c, g, 1, Some(&profession)));
                        }
                        None => c.professions[k].recipes.push(r),
                    }
                }
            }
        }
    }

    /// Turns the items of `c` upgrade `u` maps, wherever they are, into what it maps them to.
    fn upgrade_items(&mut self, c: &mut Character, u: &Upgrades) {
        let mapped = |e: &Entry| gives(u, Kind::Item, &item_of(e)).cloned();
        let mut turned: Vec<(Entry, Vec<Give>)> = Vec::new();
        for (slot, e) in std::mem::take(&mut c.equipment) {
            match mapped(&e) {
                Some(g) => turned.push((e, g)),
                None => {
                    c.equipment.insert(slot, e);
                }
            }
        }
        let bags = c.bags.iter_mut().flatten().flat_map(|b| b.slots.iter_mut());
        for slot in c.backpack.iter_mut().chain(bags) {
            if let Some(g) = slot.as_ref().and_then(mapped)
                && let Some(e) = slot.take()
            {
                turned.push((e, g));
            }
        }
        for b in &mut c.bags {
            if let Some(g) = b.as_ref().and_then(|b| mapped(&b.item))
                && let Some(bag) = b.take()
            {
                self.placing.extend(bag.slots.into_iter().flatten());
                turned.push((bag.item, g));
            }
        }
        for e in std::mem::take(&mut self.placing) {
            match mapped(&e) {
                Some(g) => turned.push((e, g)),
                None => self.placing.push(e),
            }
        }
        for (e, gives) in turned {
            self.out.matched.mapped.push(("item".into(), item_of(&e)));
            for g in &gives {
                self.give(c, g, e.count.max(1), None);
            }
        }
    }

    /// Gives `c` one thing an upgrade maps something to, `times` over, a recipe to `profession`.
    fn give(&mut self, c: &mut Character, g: &Give, times: i64, profession: Option<&str>) {
        match g {
            Give::Item { item, count } => self.placing.push(Entry {
                item: item.clone(),
                count: count * times,
                ..Entry::default()
            }),
            Give::Gold { gold } => c.gold += gold * times,
            Give::Quest { quest } => {
                if !c.quests.iter().any(|q| q.quest == *quest) {
                    c.quests.push(QuestProgress {
                        quest: quest.clone(),
                        ..QuestProgress::default()
                    });
                }
            }
            Give::Flag { flag } => {
                if !c.flags.contains(flag) {
                    c.flags.push(flag.clone());
                }
            }
            Give::Recipe { recipe } => {
                let known = profession.and_then(|p| c.professions.iter_mut().find(|k| k.id == p));
                if let Some(p) = known
                    && !p.recipes.contains(recipe)
                {
                    p.recipes.push(recipe.clone());
                }
            }
        }
    }

    /// Takes out of `c` whatever the World doesn't define.
    fn hide_gone(&mut self, c: &mut Character, d: &Defined) {
        self.take(&mut c.quests, "quest", |q| &q.quest, |q| d.quests.contains(q));
        let flags = std::mem::take(&mut c.flags);
        for flag in flags {
            if d.flags.contains(&flag) {
                c.flags.push(flag);
            } else {
                self.note("flag", &flag, Value::Bool(true));
            }
        }
        self.take(
            &mut c.professions,
            "profession",
            |p| &p.id,
            |p| d.professions.contains_key(p),
        );
        for p in &mut c.professions {
            let recipes = &d.professions[&p.id];
            for r in std::mem::take(&mut p.recipes) {
                if recipes.contains(&r) {
                    p.recipes.push(r);
                } else {
                    self.out.hide.push((
                        "recipe".into(),
                        r.clone(),
                        serde_json::json!({"profession": p.id}),
                    ));
                    self.out.matched.hidden.push(("recipe".into(), r));
                }
            }
        }
        self.take(
            &mut c.standings,
            "standing",
            |s| &s.faction,
            |f| d.factions.contains(f),
        );
        self.take(
            &mut c.found,
            "secret",
            |f| &f.secret,
            |s| d.has_secret(s) != Some(false),
        );
        self.take(
            &mut c.achievements,
            "achievement",
            |a| &a.id,
            |a| d.achievements.contains(a),
        );
        if !c.title.is_empty() && !d.achievements.contains(&c.title) {
            let title = std::mem::take(&mut c.title);
            self.note("title", &title, Value::Null);
        }
    }

    /// Drops the specialization and talent picks of `c` that don't fit its class now, as the game
    /// would ignore them: one whose talent is gone, or that needs one above that's gone. A
    /// class that's gone keeps its picks.
    fn drop_picks(&mut self, c: &mut Character, d: &Defined) {
        let Some(class) = c.class.as_ref().and_then(|id| d.classes.get(id)) else {
            return;
        };
        let had = Build {
            specialization: c.specialization.clone().unwrap_or_default(),
            talents: c.talents.clone(),
        };
        let fits = class.allowed(&had, c.level);
        if !had.specialization.is_empty() && fits.specialization.is_empty() {
            self.out
                .matched
                .dropped
                .push(format!("specialization {}", had.specialization));
            c.specialization = None;
        }
        for (tier, talent) in &had.talents {
            if fits.talents.get(tier) != Some(talent) {
                self.out.matched.dropped.push(format!("{tier} {talent}"));
            }
        }
        c.talents = fits.talents;
    }

    /// Empties each bar button of `c` that names an ability or item's use the World doesn't
    /// have. System actions, and any other button with a kind it doesn't know, are left be.
    fn empty_buttons(&mut self, c: &mut Character, d: &Defined) {
        let gone = |b: &String| match b.split_once(':') {
            _ if b.is_empty() => false,
            Some(("item", item)) => d.items.item(item).is_none(),
            Some(_) => false,
            None => !d.abilities.contains(b),
        };
        for bars in [&mut c.bars, &mut c.phone_bars].into_iter().flatten() {
            for b in bars.iter_mut().flatten() {
                if gone(b) {
                    b.clear();
                    self.out.matched.emptied += 1;
                }
            }
        }
    }

    /// Sends `c` where homeward takes it if it's on a continent or in a dungeon the World hasn't
    /// got: its home innkeeper, or with none it has, its origin's arrival, where a character with
    /// no position starts.
    fn send_home(&mut self, c: &mut Character, d: &Defined) {
        let Some(at) = &c.position else { return };
        if d.places
            .contains(wanderdelve_world::dungeons::place_of(&at.continent))
        {
            return;
        }
        c.position = c.home.as_ref().and_then(|h| d.inns.get(h)).cloned();
        self.out.matched.sent_home = true;
    }

    /// Takes out of `c` the items the World doesn't define, wherever they are. What was in a bag
    /// that's gone is found room for.
    fn hide_items(&mut self, c: &mut Character, d: &Defined) {
        for (slot, e) in std::mem::take(&mut c.equipment) {
            if d.knows(&e) {
                c.equipment.insert(slot, e);
            } else {
                self.hide_item(e);
            }
        }
        for slot in &mut c.backpack {
            self.hide_in(slot, d);
        }
        for b in &mut c.bags {
            match b.take() {
                Some(bag) if !d.knows(&bag.item) => {
                    self.hide_item(bag.item);
                    for e in bag.slots.into_iter().flatten() {
                        if d.knows(&e) {
                            self.placing.push(e);
                        } else {
                            self.hide_item(e);
                        }
                    }
                }
                Some(mut bag) => {
                    for slot in &mut bag.slots {
                        self.hide_in(slot, d);
                    }
                    *b = Some(bag);
                }
                None => {}
            }
        }
    }

    /// Empties a slot holding an item the World doesn't define, hiding it.
    fn hide_in(&mut self, slot: &mut Option<Entry>, d: &Defined) {
        if slot.as_ref().is_some_and(|e| !d.knows(e))
            && let Some(e) = slot.take()
        {
            self.hide_item(e);
        }
    }

    fn hide_item(&mut self, e: Entry) {
        let thing = item_of(&e);
        self.note("item", &thing, serde_json::to_value(&e).unwrap_or_default());
    }

    /// Puts each item waiting for room in the first free slot of `c`'s backpack or bags, or in
    /// the mail. One an upgrade gives that the World doesn't define is hidden.
    fn place(&mut self, c: &mut Character, d: &Defined) {
        for e in std::mem::take(&mut self.placing) {
            if d.knows(&e) {
                self.placing.push(e);
            } else {
                self.hide_item(e);
            }
        }
        if !self.placing.is_empty() && c.backpack.len() < BACKPACK_SLOTS {
            c.backpack.resize(BACKPACK_SLOTS, None);
        }
        for e in std::mem::take(&mut self.placing) {
            let bags = c.bags.iter_mut().flatten().flat_map(|b| b.slots.iter_mut());
            match c.backpack.iter_mut().chain(bags).find(|s| s.is_none()) {
                Some(slot) => *slot = Some(e),
                None => self.out.mail.push(e),
            }
        }
    }

    /// Takes each of `list` whose id isn't `defined` out of it, to hide as a `kind`.
    fn take<T: Serialize>(
        &mut self,
        list: &mut Vec<T>,
        kind: &str,
        id: impl Fn(&T) -> &String,
        defined: impl Fn(&String) -> bool,
    ) {
        for t in std::mem::take(list) {
            if defined(id(&t)) {
                list.push(t);
            } else {
                let thing = id(&t).clone();
                self.note(kind, &thing, serde_json::to_value(&t).unwrap_or_default());
            }
        }
    }

    fn note(&mut self, kind: &str, thing: &str, value: Value) {
        self.out.hide.push((kind.into(), thing.into(), value));
        self.out.matched.hidden.push((kind.into(), thing.into()));
    }
}

/// Puts hidden `h` back on `list`, unless one with its id is there already. Whether `h` is done
/// with: true unless its value doesn't read as a `T`.
fn put_back<T: DeserializeOwned>(list: &mut Vec<T>, h: &Hidden, id: impl Fn(&T) -> &String) -> bool {
    if list.iter().any(|t| *id(t) == h.thing) {
        return true;
    }
    match serde_json::from_value(h.value.clone()) {
        Ok(t) => {
            list.push(t);
            true
        }
        Err(_) => false,
    }
}

/// Who letters of items with no room for them come from, and when they're sent and expire, as
/// the game's stamps.
#[derive(Debug, Clone, Default)]
pub struct Mailing {
    pub from: String,
    pub subject: String,
    pub body: String,
    pub sent_at: String,
    pub expires_at: String,
}

/// Matches every character in `saves` against what a World defines, and the items on letters
/// waiting in the mail, all in one transaction. Gives what changed for each character that
/// changed. Items with no room are mailed as `mailing` says.
pub fn match_save(
    saves: &mut Saves,
    d: &Defined,
    mailing: &Mailing,
) -> wanderdelve_saves::Result<Vec<Matched>> {
    let hidden = saves.hidden()?;
    let ids = saves.character_ids()?;
    let mut on_letters: BTreeMap<i64, Vec<Entry>> = BTreeMap::new();
    let mut letters = Vec::new();
    // Gone items come off a letter only to be hidden on its recipient. One to no character here
    // keeps them, so they aren't lost.
    for mut l in saves
        .letters()?
        .into_iter()
        .filter(|l| ids.contains(&l.recipient))
    {
        let (keep, gone): (Vec<Entry>, Vec<Entry>) = l.items.drain(..).partition(|e| d.knows(e));
        l.items = keep;
        if !gone.is_empty() {
            on_letters.entry(l.recipient).or_default().extend(gone);
            letters.push(l);
        }
    }
    let mut changed = Vec::new();
    let mut writes = Vec::new();
    for id in ids {
        let Some(mut c) = saves.character(id)? else {
            continue;
        };
        let mut out = match_character(&mut c, &hidden, d);
        for e in on_letters.remove(&id).into_iter().flatten() {
            let thing = item_of(&e);
            out.hide.push((
                "item".into(),
                thing.clone(),
                serde_json::to_value(&e).unwrap_or_default(),
            ));
            out.matched.hidden.push(("item".into(), thing));
        }
        if out.matched.is_empty() {
            continue;
        }
        for items in out.mail.chunks(LETTER_ITEMS) {
            letters.push(KeptLetter {
                from_name: mailing.from.clone(),
                recipient: id,
                subject: mailing.subject.clone(),
                body: mailing.body.clone(),
                items: items.to_vec(),
                sent_at: mailing.sent_at.clone(),
                expires_at: mailing.expires_at.clone(),
                ..KeptLetter::default()
            });
        }
        writes.push((c, out.hide, out.unhide));
        changed.push(out.matched);
    }
    saves.save_matched(&writes, &letters)?;
    Ok(changed)
}
