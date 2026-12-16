//! The factions editor, as the old browser editor had it (`factions/factionFile.js` and
//! `factionEditor.js`): a package's reputation factions, groups a character earns standing with
//! from Hated to Exalted. They aren't sides players take. Each has a name, text and group for the
//! reputation panel, the standing characters start at, whether it can be set at war, the factions
//! that share in what's gained with it, and the areas it keeps characters below a standing out of.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value, json};
use wanderdelve_source::names::{own_id, qualify};
use wanderdelve_world::factions::{MAX_POINTS, MIN_POINTS, STANDINGS};

use crate::catalog::Catalog;

pub const FACTIONS: &str = "factions";

/// The standings' ids, lowest first.
pub fn standing_ids() -> Vec<&'static str> {
    STANDINGS.iter().map(|s| s.id).collect()
}

/// A faction as the list shows it: what its start says, a standing's name or its points.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FactionRow {
    pub id: String,
    pub name: String,
    pub group: String,
    pub start: String,
}

/// What names a faction, for warning before it's taken away: how many of each.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Uses {
    pub factions: usize,
    pub mobs: usize,
    pub creatures: usize,
    pub quests: usize,
    pub items: usize,
    pub professions: usize,
}

impl Uses {
    pub fn any(&self) -> bool {
        self.factions + self.mobs + self.creatures + self.quests + self.items + self.professions > 0
    }
}

/// What a faction's start says: a standing's name, or its points.
pub fn start_words(start: Option<&Value>) -> String {
    match start {
        Some(Value::Number(n)) => format!("{n} points"),
        Some(Value::String(s)) => STANDINGS
            .iter()
            .find(|st| st.id == s)
            .map_or("Neutral".into(), |st| st.name.to_string()),
        _ => "Neutral".into(),
    }
}

/// What's wrong with a faction, as sentences. `names` are every faction there is, by id, its
/// own among them. `areas` are each continent's area ids, where they're known.
pub fn faction_problems(
    f: &Map<String, Value>,
    names: &BTreeMap<String, String>,
    areas: Option<&BTreeMap<String, BTreeSet<String>>>,
) -> Vec<String> {
    let mut out = Vec::new();
    let s = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let (id, name) = (s("id"), s("name"));
    if name.trim().is_empty() {
        out.push("it needs a name".into());
    }
    for (other, n) in names {
        if *other != id && n.trim().to_lowercase() == name.trim().to_lowercase() && !name.trim().is_empty() {
            out.push(format!("another faction is called {n}"));
        }
    }
    let ids = standing_ids();
    match f.get("start") {
        None => {}
        Some(Value::String(st)) if !ids.contains(&st.as_str()) => {
            out.push(format!("there's no standing {st}"))
        }
        Some(Value::String(_)) => {}
        Some(v) if v.as_i64().is_some_and(|n| (MIN_POINTS..=MAX_POINTS).contains(&n)) => {}
        Some(_) => out.push(format!(
            "its start is a standing or points from {MIN_POINTS} to {MAX_POINTS}"
        )),
    }
    for link in f.get("links").and_then(Value::as_array).into_iter().flatten() {
        let to = link.get("faction").and_then(Value::as_str).unwrap_or("");
        if to == id {
            out.push("it's linked to itself".into());
        } else if !names.contains_key(to) {
            let to = if to.is_empty() { "(none)" } else { to };
            out.push(format!("it's linked to faction {to}, which isn't there"));
        }
        let share = link.get("share").and_then(Value::as_f64).unwrap_or(0.0);
        let called = names.get(to).map_or(to, String::as_str);
        if share == 0.0 {
            out.push(format!("its link to {called} shares nothing"));
        } else if !(-2.0..=2.0).contains(&share) {
            out.push(format!("its link to {called} shares from -2 to 2"));
        }
    }
    for c in f.get("closes").and_then(Value::as_array).into_iter().flatten() {
        let continent = c.get("continent").and_then(Value::as_str).unwrap_or("");
        let area = c.get("area").and_then(Value::as_str).unwrap_or("");
        match areas {
            Some(a) if !a.contains_key(continent) => {
                let continent = if continent.is_empty() {
                    "(no continent)"
                } else {
                    continent
                };
                out.push(format!(
                    "it closes an area on {continent}, which isn't a Land of the package"
                ));
            }
            _ if area.is_empty() => out.push("it closes an area it doesn't name".into()),
            Some(a) if !a[continent].contains(area) => {
                out.push(format!("it closes area {area}, which isn't on {continent}"))
            }
            _ => {}
        }
        if !c
            .get("below")
            .and_then(Value::as_str)
            .is_some_and(|b| ids.contains(&b))
        {
            out.push(format!("it closes area {area} below no standing"));
        }
    }
    out
}

/// Whether a list of standing changes, such as a creature's `reputation`, names faction `id`.
fn changes(list: Option<&Value>, id: &str) -> bool {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|c| c.get("faction").and_then(Value::as_str) == Some(id))
}

fn needs(r: &Map<String, Value>, id: &str) -> bool {
    r.get("requiresStanding")
        .and_then(|n| n.get("faction"))
        .and_then(Value::as_str)
        == Some(id)
}

/// Whether `v` or anything in it, as a profession's ranks and recipes, needs standing with `id`.
fn needs_within(v: &Value, id: &str) -> bool {
    match v {
        Value::Object(r) => needs(r, id) || r.values().any(|v| needs_within(v, id)),
        Value::Array(all) => all.iter().any(|v| needs_within(v, id)),
        _ => false,
    }
}

impl Catalog {
    /// Every faction there is, among the packages read and its own, as the package names it, its
    /// own by id and another's as `<package>:<id>`, to its name.
    pub fn faction_names(&mut self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let slug = self.slug().to_string();
        for from in self.packages() {
            if let Ok(Some(records)) = self.package_records(&from) {
                for (id, r) in records.of(FACTIONS) {
                    let name = r.get("name").and_then(Value::as_str).unwrap_or(id);
                    let id = if from == slug {
                        id.to_string()
                    } else {
                        qualify(&from, id)
                    };
                    out.insert(id, name.to_string());
                }
            }
        }
        out
    }

    /// The package's own factions, by group then name.
    pub fn factions(&self) -> Vec<FactionRow> {
        let mut out: Vec<FactionRow> = self
            .of(FACTIONS)
            .map(|(id, f)| FactionRow {
                id: id.to_string(),
                name: f.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                group: f.get("group").and_then(Value::as_str).unwrap_or("").to_string(),
                start: start_words(f.get("start")),
            })
            .collect();
        out.sort_by(|a, b| a.group.cmp(&b.group).then_with(|| a.name.cmp(&b.name)));
        out
    }

    /// Faction `id`, the package's own.
    pub fn faction(&self, id: &str) -> Result<Map<String, Value>, String> {
        self.get(FACTIONS, id)
            .cloned()
            .ok_or_else(|| format!("there's no faction {id}"))
    }

    /// Each of the package's Lands' area ids, by the Land's key.
    pub fn areas(&mut self) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
        let f = wanderdelve_source::files::Folder::open(self.folder()).map_err(|e| e.to_string())?;
        let mut out: BTreeMap<String, BTreeSet<String>> = f
            .folders("lands")
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|k| (k, BTreeSet::new()))
            .collect();
        for (land, id, _) in self.land_records(crate::areas::KIND)? {
            out.entry(land).or_default().insert(id);
        }
        Ok(out)
    }

    /// What's wrong with faction record `f`, among the factions there are.
    pub fn check_faction(&mut self, f: &Map<String, Value>) -> Result<Vec<String>, String> {
        let mut names = self.faction_names();
        if let (Some(id), Some(name)) = (
            f.get("id").and_then(Value::as_str),
            f.get("name").and_then(Value::as_str),
        ) {
            names.insert(id.to_string(), name.to_string());
        }
        let areas = self.areas()?;
        Ok(faction_problems(f, &names, Some(&areas)))
    }

    /// Adds a faction named `name`. Gives its id, eight letters and digits.
    pub fn add_faction(&mut self, name: &str) -> Result<String, String> {
        let mut taken: BTreeSet<String> = self
            .faction_names()
            .keys()
            .map(|id| own_id(id).to_string())
            .collect();
        let n = taken.len() as f64;
        let id = crate::building::new_id(name, [n, 0.0, 0.0], &mut taken);
        let mut f = Map::new();
        f.insert("id".into(), json!(id));
        f.insert("name".into(), json!(name.trim()));
        let problems = self.check_faction(&f)?;
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        self.set_record(FACTIONS, &id, Some(f))?;
        Ok(id)
    }

    /// Changes faction `id`'s fields: name, text, group, start, peaceful, links and closes, null
    /// taking one away. Gives it as changed.
    pub fn change_faction(
        &mut self,
        id: &str,
        fields: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        const KEYS: [&str; 8] = [
            "name", "text", "group", "start", "peaceful", "links", "closes", "notes",
        ];
        let mut f = self.faction(id)?;
        for (key, value) in fields {
            if !KEYS.contains(&key.as_str()) {
                return Err(format!("a faction has no field {key}"));
            }
            if value.is_null() || value.as_array().is_some_and(Vec::is_empty) || value.as_str() == Some("") {
                f.remove(key);
            } else {
                f.insert(key.clone(), value.clone());
            }
        }
        if f.get("peaceful") == Some(&json!(false)) {
            f.remove("peaceful");
        }
        let problems = self.check_faction(&f)?;
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        self.set_record(FACTIONS, id, Some(f.clone()))?;
        Ok(f)
    }

    /// What names faction `id`: other factions' links, the package's creatures and NPCs, items and
    /// professions, and its Lands' mobs and quests.
    pub fn faction_uses(&mut self, id: &str) -> Result<Uses, String> {
        let mut uses = Uses::default();
        let slug = self.slug().to_string();
        for from in self.packages() {
            let own = from == slug;
            let named = if own { id.to_string() } else { qualify(&slug, id) };
            if let Ok(Some(records)) = self.package_records(&from) {
                uses.factions += records
                    .of(FACTIONS)
                    .filter(|(f, r)| !(own && *f == id) && changes(r.get("links"), &named))
                    .count();
            }
        }
        uses.creatures = ["creatures", "npcs"]
            .iter()
            .flat_map(|kind| self.of(kind))
            .filter(|(_, c)| {
                c.get("faction").and_then(Value::as_str) == Some(id) || changes(c.get("reputation"), id)
            })
            .count();
        uses.items = self.of("items").filter(|(_, i)| needs(i, id)).count();
        uses.professions = self
            .of("professions")
            .filter(|(_, p)| p.values().any(|v| needs_within(v, id)))
            .count();
        uses.mobs = self
            .land_records("spawns")?
            .iter()
            .filter(|(_, _, m)| {
                m.get("faction").and_then(Value::as_str) == Some(id) || changes(m.get("reputation"), id)
            })
            .count();
        uses.quests = self
            .land_records("quests")?
            .iter()
            .filter(|(_, _, q)| {
                needs(q, id)
                    || changes(q.get("rewards").and_then(|r| r.get("reputation")), id)
                    || q.get("objectives")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .any(|o| o.get("standing").and_then(Value::as_str) == Some(id))
            })
            .count();
        Ok(uses)
    }

    /// Takes faction `id` away. One something names stays, unless `anyway`.
    pub fn remove_faction(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        self.faction(id)?;
        let uses = self.faction_uses(id)?;
        if !anyway && uses.any() {
            return Err(format!(
                "it's named by {} factions, {} mobs, {} creatures and NPCs, {} quests, {} items and {} \
                 professions",
                uses.factions, uses.mobs, uses.creatures, uses.quests, uses.items, uses.professions
            ));
        }
        self.set_record(FACTIONS, id, None)
    }
}
