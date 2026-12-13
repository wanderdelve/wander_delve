//! The professions editor, as the old browser editor had it (`professions/professionFile.js`,
//! `professionRules.js` and `professionEditor.js`): the professions a World lists, by the name it
//! gives each, and their recipes, items, nodes, corpses, catches and drops. A package's own
//! profession is edited as it is. Another package's is edited through the World's change to it, a
//! record whose `$overrides` names it: each entry there replaces the profession's own with its id
//! or comes after them, and `remove` takes entries away, all but items, which loot and quests
//! name.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::catalog::Catalog;

pub const PROFESSIONS: &str = "professions";
const OVERRIDES: &str = "$overrides";
const WORLD: (&str, &str) = ("world", "settings");

/// The lists of entries a profession has, each kept by id, and what one of each is called.
pub const ENTRY_LISTS: [(&str, &str); 6] = [
    ("recipes", "recipe"),
    ("items", "item"),
    ("nodes", "node"),
    ("corpses", "corpse"),
    ("catches", "catch"),
    ("drops", "drop"),
];

/// The lists a change to another package's profession can take entries away from.
const REMOVABLE: [&str; 5] = ["nodes", "corpses", "catches", "drops", "recipes"];

/// A profession as the list shows it: the name the World lists it by, the record it's read from,
/// whether it's the package's own, and whether the World changes it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ProfessionRow {
    pub name: String,
    pub id: String,
    pub title: String,
    pub own: bool,
    pub changed: bool,
    pub listed: bool,
}

fn list_of(p: &Map<String, Value>, list: &str) -> Vec<Value> {
    p.get(list).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn id_of(e: &Value) -> &str {
    e.get("id").and_then(Value::as_str).unwrap_or("")
}

/// A profession with a change laid over it: its entries added, each replacing the one with its id,
/// and those it removes taken away, and its notes.
pub fn with_change(base: &Map<String, Value>, change: &Map<String, Value>) -> Map<String, Value> {
    let mut out = base.clone();
    for (list, _) in ENTRY_LISTS {
        let mut entries = list_of(&out, list);
        for e in list_of(change, list) {
            match entries.iter().position(|x| id_of(x) == id_of(&e)) {
                Some(i) => entries[i] = e,
                None => entries.push(e),
            }
        }
        let gone: Vec<String> = change
            .get("remove")
            .and_then(|r| r.get(list))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        entries.retain(|e| !gone.iter().any(|g| g == id_of(e)));
        if !entries.is_empty() {
            out.insert(list.into(), json!(entries));
        }
    }
    if let Some(n) = change.get("notes") {
        out.insert("notes".into(), n.clone());
    }
    out
}

/// A new entry for `list`, with id `id`.
pub fn new_entry(list: &str, id: &str) -> Result<Value, String> {
    Ok(match list {
        "recipes" => json!({"id": id, "learn": 1, "gray": 40, "reagents": []}),
        "items" => {
            json!({"id": id, "name": "New item", "icon": "powder-bag", "quality": "common", "itemLevel": 1, "price": 10, "stack": 20})
        }
        "nodes" => json!({"id": id, "name": "New node", "level": 1, "object": "", "loot": []}),
        "corpses" => json!({"id": id, "loot": []}),
        "catches" => json!({"id": id, "item": ""}),
        "drops" => json!({"id": id, "from": {"type": "humanoid"}, "chance": 0.01}),
        _ => return Err(format!("a profession has no list {list}")),
    })
}

/// An id from `base` that `entries` haven't got: lowercase words joined by dashes, numbered when
/// taken.
pub fn free_id(entries: &[Value], base: &str) -> String {
    let taken: BTreeSet<&str> = entries.iter().map(id_of).collect();
    let mut start: String = base
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    start = start
        .split('-')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if start.is_empty() {
        start = "new".into();
    }
    if !taken.contains(start.as_str()) {
        return start;
    }
    (2..)
        .map(|n| format!("{start}-{n}"))
        .find(|id| !taken.contains(id.as_str()))
        .expect("a free id")
}

/// Every item a profession's entries name, with where.
fn item_refs(p: &Map<String, Value>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let loot = |where_: &str, list: Option<&Value>, out: &mut Vec<(String, String)>| {
        for (i, l) in list.and_then(Value::as_array).into_iter().flatten().enumerate() {
            out.push((format!("{where_}'s loot {}", i + 1), s(l, "item")));
        }
    };
    if let Some(tool) = p
        .get("gathers")
        .and_then(|g| g.get("tool"))
        .and_then(Value::as_str)
        && !tool.is_empty()
    {
        out.push(("its gathering tool".into(), tool.to_string()));
    }
    for r in list_of(p, "recipes") {
        let w = format!("recipe {}", id_of(&r));
        for (i, g) in r
            .get("reagents")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            out.push((format!("{w}'s reagent {}", i + 1), s(g, "item")));
        }
        if let Some(t) = r.get("tool").and_then(Value::as_str) {
            out.push((format!("{w}'s tool"), t.to_string()));
        }
        if let Some(m) = r.get("makes") {
            out.push((format!("{w}'s made item"), s(m, "item")));
        }
        for (i, b) in r
            .get("breaksDown")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            loot(&format!("{w}'s breakdown {}", i + 1), b.get("loot"), &mut out);
        }
    }
    for n in list_of(p, "nodes") {
        loot(&format!("node {}", id_of(&n)), n.get("loot"), &mut out);
    }
    for c in list_of(p, "corpses") {
        loot(&format!("corpse {}", id_of(&c)), c.get("loot"), &mut out);
    }
    for c in list_of(p, "catches") {
        out.push((format!("catch {}", id_of(&c)), s(&c, "item")));
    }
    for d in list_of(p, "drops") {
        if d.get("item").is_some() {
            out.push((format!("drop {}", id_of(&d)), s(&d, "item")));
        }
        for (i, t) in d
            .get("tiered")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            out.push((
                format!("drop {}'s tier {}", id_of(&d), i + 1),
                t.as_str().unwrap_or("").to_string(),
            ));
        }
    }
    out
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// What's wrong with profession `p` as the World makes it, as sentences. `known(item)` says
/// whether an item is there. `professions` are the names of the World's professions.
pub fn profession_problems(
    p: &Map<String, Value>,
    known: &dyn Fn(&str) -> bool,
    professions: &BTreeSet<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    if p.get("name").and_then(Value::as_str).is_none_or(str::is_empty) {
        out.push("It needs a name.".into());
    }
    for (list, one) in ENTRY_LISTS {
        let mut seen = BTreeSet::new();
        for e in list_of(p, list) {
            let id = id_of(&e);
            if id.is_empty() {
                out.push(format!("A {one} has no id."));
            } else if !seen.insert(id.to_string()) {
                out.push(format!("Two {list} have the id {id}."));
            }
        }
    }
    let top = list_of(p, "ranks")
        .iter()
        .filter_map(|r| r.get("max").and_then(Value::as_i64))
        .max()
        .unwrap_or(i64::MAX);
    for r in list_of(p, "recipes") {
        let id = id_of(&r);
        let makes = r.get("makes").and_then(|m| m.get("item")).is_some();
        let breaks = r
            .get("breaksDown")
            .and_then(Value::as_array)
            .is_some_and(|b| !b.is_empty());
        if !makes && !breaks {
            out.push(format!("Recipe {id} makes nothing and breaks nothing down."));
        }
        if makes && breaks {
            out.push(format!(
                "Recipe {id} both makes an item and breaks gear down; pick one."
            ));
        }
        let learn = r.get("learn").and_then(Value::as_i64).unwrap_or(1);
        // One learned at the top of the profession's skill has none left to give, so it's gray
        // from the start.
        if learn < top && r.get("gray").and_then(Value::as_i64).is_some_and(|g| g <= learn) {
            out.push(format!("Recipe {id} goes gray at or before the skill it needs."));
        }
        for key in ["needs", "without"] {
            for n in r
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if !professions.contains(n) {
                    out.push(format!("Recipe {id} names {n}, which the World doesn't have."));
                }
            }
        }
    }
    for d in list_of(p, "drops") {
        let item = d.get("item").is_some();
        let tiers = d
            .get("tiered")
            .and_then(Value::as_array)
            .is_some_and(|t| !t.is_empty());
        if !item && !tiers {
            out.push(format!(
                "Drop {} drops nothing: give it an item or tiers.",
                id_of(&d)
            ));
        }
        if item && tiers {
            out.push(format!("Drop {} has an item and tiers; pick one.", id_of(&d)));
        }
    }
    let nodes: BTreeSet<String> = list_of(p, "nodes").iter().map(|n| id_of(n).to_string()).collect();
    for c in list_of(p, "catches") {
        if let Some(pool) = c.get("pool").and_then(Value::as_str)
            && !nodes.contains(pool)
        {
            out.push(format!(
                "Catch {}'s pool {pool} isn't one of its nodes.",
                id_of(&c)
            ));
        }
    }
    for (where_, id) in item_refs(p) {
        if id.is_empty() {
            out.push(format!("{} has no item.", capital(&where_)));
        } else if !known(&id) {
            out.push(format!(
                "{} is {id}, which isn't an item there.",
                capital(&where_)
            ));
        }
    }
    for n in list_of(p, "nodes") {
        if n.get("loot").and_then(Value::as_array).is_none_or(Vec::is_empty) {
            out.push(format!("Node {} gives nothing.", id_of(&n)));
        }
    }
    for c in list_of(p, "corpses") {
        if c.get("loot").and_then(Value::as_array).is_none_or(Vec::is_empty) {
            out.push(format!("Corpse {} gives nothing.", id_of(&c)));
        }
    }
    out
}

impl Catalog {
    /// The professions the World lists, by the name it gives each, to the record each is: its own
    /// by id, another package's as `<package>:<id>`. A package that isn't a World lists its own.
    pub fn listed_professions(&self) -> BTreeMap<String, String> {
        match self
            .get(WORLD.0, WORLD.1)
            .and_then(|w| w.get("professions"))
            .and_then(Value::as_object)
        {
            Some(m) => m
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect(),
            None => self
                .of(PROFESSIONS)
                .filter(|(_, p)| !p.contains_key(OVERRIDES))
                .map(|(id, _)| (id.to_string(), id.to_string()))
                .collect(),
        }
    }

    /// The World's change to another package's profession `target`, `<package>:<id>`: its record's
    /// id and the change.
    fn change_to(&self, target: &str) -> Option<(String, Map<String, Value>)> {
        self.of(PROFESSIONS)
            .find(|(_, p)| p.get(OVERRIDES).and_then(Value::as_str) == Some(target))
            .map(|(id, p)| (id.to_string(), p.clone()))
    }

    /// The World's professions and its own, by name.
    pub fn professions(&mut self) -> Vec<ProfessionRow> {
        let listed = self.listed_professions();
        let mut out: Vec<ProfessionRow> = Vec::new();
        for (name, id) in &listed {
            let own = !id.contains(':');
            let title = self
                .named(PROFESSIONS, id)
                .and_then(|p| p.get("name").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_else(|| name.clone());
            out.push(ProfessionRow {
                name: name.clone(),
                id: id.clone(),
                title,
                own,
                changed: !own && self.change_to(id).is_some(),
                listed: true,
            });
        }
        let ids: BTreeSet<String> = listed.values().cloned().collect();
        let unlisted: Vec<(String, String)> = self
            .of(PROFESSIONS)
            .filter(|(id, p)| !p.contains_key(OVERRIDES) && !ids.contains(*id))
            .map(|(id, p)| {
                (
                    id.to_string(),
                    p.get("name").and_then(Value::as_str).unwrap_or(id).to_string(),
                )
            })
            .collect();
        for (id, title) in unlisted {
            out.push(ProfessionRow {
                name: id.clone(),
                id,
                title,
                own: true,
                changed: false,
                listed: false,
            });
        }
        out
    }

    /// The record profession `name` is read from: a name the World lists, or one of its own ids.
    fn profession_id(&self, name: &str) -> Result<String, String> {
        if let Some(id) = self.listed_professions().get(name) {
            return Ok(id.clone());
        }
        if self
            .get(PROFESSIONS, name)
            .is_some_and(|p| !p.contains_key(OVERRIDES))
        {
            return Ok(name.to_string());
        }
        Err(format!("there's no profession {name}"))
    }

    /// Profession `name` as the World makes it: its own as it is, another package's with the
    /// World's change laid over.
    pub fn profession(&mut self, name: &str) -> Result<Map<String, Value>, String> {
        let id = self.profession_id(name)?;
        if !id.contains(':') {
            return self
                .get(PROFESSIONS, &id)
                .cloned()
                .ok_or_else(|| format!("there's no profession {id}"));
        }
        let base = self
            .named(PROFESSIONS, &id)
            .ok_or_else(|| format!("{id} isn't among the packages read: read them with --packages"))?;
        Ok(match self.change_to(&id) {
            Some((_, change)) => with_change(&base, &change),
            None => base,
        })
    }

    /// Whether item `id`, as a profession names it, is there: a profession's own as
    /// `<profession>/<item>`, the package's own by id, or another package's as `<package>:<id>`,
    /// which can only be checked once the packages are read.
    fn knows_profession_item(&mut self, id: &str, made: &BTreeMap<String, BTreeSet<String>>) -> bool {
        if let Some((prof, item)) = id.rsplit_once('/') {
            return made.get(prof).is_some_and(|items| items.contains(item));
        }
        self.named("items", id).is_some() || self.set().is_none() && id.contains(':')
    }

    /// What's wrong with profession `name` as the World makes it.
    pub fn check_profession(&mut self, name: &str) -> Result<Vec<String>, String> {
        let p = self.profession(name)?;
        let listed = self.listed_professions();
        let mut made: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        // A profession's items are named by the name the World lists it under, or by its record,
        // another package's as <package>:<id>.
        for (n, rid) in &listed {
            if let Ok(q) = self.profession(n) {
                let items: BTreeSet<String> = list_of(&q, "items")
                    .iter()
                    .map(|e| id_of(e).to_string())
                    .collect();
                made.insert(rid.clone(), items.clone());
                made.insert(n.clone(), items);
            }
        }
        made.insert(
            name.to_string(),
            list_of(&p, "items")
                .iter()
                .map(|e| id_of(e).to_string())
                .collect(),
        );
        let mut unknown = BTreeSet::new();
        for (_, item) in item_refs(&p) {
            if !item.is_empty() && !self.knows_profession_item(&item, &made) {
                unknown.insert(item);
            }
        }
        let names: BTreeSet<String> = listed.into_keys().collect();
        Ok(profession_problems(&p, &|i| !unknown.contains(i), &names))
    }

    /// Adds a profession of the package's own named `name`, with the ranks a stock one has, and
    /// lists it in the World under its id. Gives its id.
    pub fn add_profession(&mut self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Err("a profession needs a name".into());
        }
        let id = self.new_id(PROFESSIONS, name);
        if self.listed_professions().contains_key(&id) {
            return Err(format!("the World lists a profession as {id} already"));
        }
        let p = json!({
            "id": id, "name": name.trim(), "kind": "primary",
            "ranks": [
                {"name": "Apprentice", "max": 75, "level": 5, "cost": 10},
                {"name": "Journeyman", "max": 150, "level": 10, "cost": 500},
                {"name": "Expert", "max": 225, "level": 20, "cost": 5000},
                {"name": "Artisan", "max": 300, "level": 35, "cost": 50000},
            ],
        });
        let Value::Object(p) = p else { unreachable!() };
        self.set_record(PROFESSIONS, &id, Some(p))?;
        if self.get(WORLD.0, WORLD.1).is_some() {
            self.list_profession(&id, &id)?;
        }
        Ok(id)
    }

    /// Changes a profession of the package's own: its name, kind, icon, description, ranks,
    /// needs, gathers or notes, null taking one away. Another package's can change only its notes.
    pub fn change_profession(&mut self, name: &str, fields: &Map<String, Value>) -> Result<(), String> {
        const KEYS: [&str; 8] = [
            "name",
            "kind",
            "icon",
            "description",
            "ranks",
            "needs",
            "gathers",
            "notes",
        ];
        let id = self.profession_id(name)?;
        for key in fields.keys() {
            if !KEYS.contains(&key.as_str()) {
                return Err(format!(
                    "{key} isn't set here: its entries have their own commands"
                ));
            }
            if id.contains(':') && key != "notes" {
                return Err(format!(
                    "{id} is another package's: only its entries and notes can change"
                ));
            }
        }
        if id.contains(':') {
            return self.edit_change(&id, |c| {
                match fields.get("notes") {
                    Some(Value::Null) | None => c.remove("notes"),
                    Some(n) => c.insert("notes".into(), n.clone()),
                };
                Ok(())
            });
        }
        let mut p = self
            .get(PROFESSIONS, &id)
            .cloned()
            .ok_or_else(|| format!("there's no profession {id}"))?;
        for (k, v) in fields {
            if v.is_null() {
                p.remove(k);
            } else {
                p.insert(k.clone(), v.clone());
            }
        }
        if p.get("name")
            .and_then(Value::as_str)
            .is_none_or(|n| n.trim().is_empty())
        {
            return Err("a profession needs a name".into());
        }
        self.set_record(PROFESSIONS, &id, Some(p))
    }

    /// Changes the World's change to another package's profession `target`, making it if there's
    /// none, and taking it away when it changes nothing.
    fn edit_change(
        &mut self,
        target: &str,
        f: impl FnOnce(&mut Map<String, Value>) -> Result<(), String>,
    ) -> Result<(), String> {
        let (rid, mut change) = match self.change_to(target) {
            Some(c) => c,
            None => {
                let own = target.rsplit(':').next().unwrap_or(target);
                let rid = self.new_id(PROFESSIONS, own);
                let mut m = Map::new();
                m.insert(OVERRIDES.into(), json!(target));
                (rid, m)
            }
        };
        f(&mut change)?;
        let empty = change.keys().all(|k| k == OVERRIDES || k == "id");
        self.set_record(PROFESSIONS, &rid, (!empty).then_some(change))
    }

    /// Sets entry `entry` of `list` in profession `name`, in place of the one with its id or after
    /// the rest.
    pub fn put_entry(&mut self, name: &str, list: &str, entry: &Value) -> Result<(), String> {
        if !ENTRY_LISTS.iter().any(|(l, _)| *l == list) {
            return Err(format!("a profession has no list {list}"));
        }
        if id_of(entry).is_empty() || !entry.is_object() {
            return Err("an entry is an object with an id".into());
        }
        let id = self.profession_id(name)?;
        let put = |entries: &mut Vec<Value>| match entries.iter().position(|e| id_of(e) == id_of(entry)) {
            Some(i) => entries[i] = entry.clone(),
            None => entries.push(entry.clone()),
        };
        if !id.contains(':') {
            let mut p = self
                .get(PROFESSIONS, &id)
                .cloned()
                .ok_or_else(|| format!("there's no profession {id}"))?;
            let mut entries = list_of(&p, list);
            put(&mut entries);
            p.insert(list.into(), json!(entries));
            return self.set_record(PROFESSIONS, &id, Some(p));
        }
        let base = self
            .named(PROFESSIONS, &id)
            .ok_or_else(|| format!("{id} isn't among the packages read"))?;
        let same = list_of(&base, list).iter().any(|e| e == entry);
        self.edit_change(&id, |c| {
            let mut entries = list_of(c, list);
            entries.retain(|e| id_of(e) != id_of(entry));
            if !same {
                entries.push(entry.clone());
            }
            if entries.is_empty() {
                c.remove(list);
            } else {
                c.insert(list.into(), json!(entries));
            }
            unremove(c, list, id_of(entry));
            Ok(())
        })
    }

    /// Adds a new entry to `list` of profession `name`, from `base` or with a template's fields.
    /// Gives its id.
    pub fn add_entry(&mut self, name: &str, list: &str, base: Option<&Value>) -> Result<String, String> {
        let p = self.profession(name)?;
        let entries = list_of(&p, list);
        let one = ENTRY_LISTS
            .iter()
            .find(|(l, _)| *l == list)
            .map(|(_, o)| *o)
            .unwrap_or("entry");
        let (id, mut entry) = match base {
            Some(b) => {
                let id = free_id(&entries, &format!("{} copy", id_of(b)));
                (id, b.clone())
            }
            None => {
                let id = free_id(&entries, &format!("new {one}"));
                (id.clone(), new_entry(list, &id)?)
            }
        };
        entry["id"] = json!(id);
        self.put_entry(name, list, &entry)?;
        Ok(id)
    }

    /// Takes entry `entry` of `list` away from profession `name`. Another package's items can't
    /// go, since loot and quests name them.
    pub fn remove_entry(&mut self, name: &str, list: &str, entry: &str) -> Result<(), String> {
        let id = self.profession_id(name)?;
        if !list_of(&self.profession(name)?, list)
            .iter()
            .any(|e| id_of(e) == entry)
        {
            return Err(format!("{name} has no {list} entry {entry}"));
        }
        if !id.contains(':') {
            let mut p = self
                .get(PROFESSIONS, &id)
                .cloned()
                .ok_or_else(|| format!("there's no profession {id}"))?;
            let mut entries = list_of(&p, list);
            entries.retain(|e| id_of(e) != entry);
            if entries.is_empty() {
                p.remove(list);
            } else {
                p.insert(list.into(), json!(entries));
            }
            return self.set_record(PROFESSIONS, &id, Some(p));
        }
        let base = self
            .named(PROFESSIONS, &id)
            .ok_or_else(|| format!("{id} isn't among the packages read"))?;
        let theirs = list_of(&base, list).iter().any(|e| id_of(e) == entry);
        if theirs && !REMOVABLE.contains(&list) {
            return Err(format!("{id}'s own items can't go: loot and quests name them"));
        }
        self.edit_change(&id, |c| {
            let mut entries = list_of(c, list);
            entries.retain(|e| id_of(e) != entry);
            if entries.is_empty() {
                c.remove(list);
            } else {
                c.insert(list.into(), json!(entries));
            }
            if theirs {
                let remove = c.entry("remove").or_insert_with(|| json!({}));
                let gone = remove
                    .as_object_mut()
                    .ok_or("its change's remove isn't an object")?
                    .entry(list)
                    .or_insert_with(|| json!([]));
                if let Some(g) = gone.as_array_mut()
                    && !g.iter().any(|v| v.as_str() == Some(entry))
                {
                    g.push(json!(entry));
                }
            }
            Ok(())
        })
    }

    /// Lists profession `id`, the package's own by id or another's as `<package>:<id>`, in the
    /// World under `name`.
    pub fn list_profession(&mut self, name: &str, id: &str) -> Result<(), String> {
        if !wanderdelve_source::records::is_word(name) {
            return Err(format!("{name} isn't a name: lowercase letters, digits, - and _"));
        }
        if self.named(PROFESSIONS, id).is_none() && (self.set().is_some() || !id.contains(':')) {
            return Err(format!("there's no profession {id}"));
        }
        let mut world = self
            .get(WORLD.0, WORLD.1)
            .cloned()
            .ok_or("the package isn't a World: it has no world settings")?;
        let listed = world.entry("professions").or_insert_with(|| json!({}));
        listed
            .as_object_mut()
            .ok_or("its professions aren't an object")?
            .insert(name.into(), json!(id));
        self.set_record(WORLD.0, WORLD.1, Some(world))
    }

    /// Stops the World listing profession `name`.
    pub fn unlist_profession(&mut self, name: &str) -> Result<(), String> {
        let mut world = self
            .get(WORLD.0, WORLD.1)
            .cloned()
            .ok_or("the package isn't a World: it has no world settings")?;
        let gone = world
            .get_mut("professions")
            .and_then(Value::as_object_mut)
            .and_then(|m| m.remove(name));
        if gone.is_none() {
            return Err(format!("the World doesn't list {name}"));
        }
        self.set_record(WORLD.0, WORLD.1, Some(world))
    }

    /// Takes a profession of the package's own away, and its listing.
    pub fn remove_profession(&mut self, id: &str) -> Result<(), String> {
        if self
            .get(PROFESSIONS, id)
            .is_none_or(|p| p.contains_key(OVERRIDES))
        {
            return Err(format!("there's no profession {id} of the package's own"));
        }
        let names: Vec<String> = self
            .listed_professions()
            .into_iter()
            .filter(|(_, v)| v == id)
            .map(|(k, _)| k)
            .collect();
        if self.get(WORLD.0, WORLD.1).is_some() {
            for n in names {
                self.unlist_profession(&n)?;
            }
        }
        self.set_record(PROFESSIONS, id, None)
    }
}

/// Takes `entry` out of a change's `remove` for `list`, now it's put back.
fn unremove(c: &mut Map<String, Value>, list: &str, entry: &str) {
    let Some(remove) = c.get_mut("remove").and_then(Value::as_object_mut) else {
        return;
    };
    if let Some(g) = remove.get_mut(list).and_then(Value::as_array_mut) {
        g.retain(|v| v.as_str() != Some(entry));
        if g.is_empty() {
            remove.remove(list);
        }
    }
    if remove.is_empty() {
        c.remove("remove");
    }
}
