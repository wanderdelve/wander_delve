//! A package's creature abilities: its kits, named sets of abilities any creature can pick and set
//! the parameters of, each with the statuses they put on, and its own abilities, which its
//! creatures pick by id. A creature names a kit's ability `<kit>/<id>`.

use serde_json::{Map, Value, json};

use crate::catalog::Catalog;

pub const KITS: &str = "kits";
pub const ABILITIES: &str = "abilities";
/// A kit's lists of parts, and what each part is called.
pub const KIT_LISTS: [(&str, &str); 2] = [("abilities", "ability"), ("statuses", "status")];
/// The kinds of record whose creatures pick abilities.
const PICKERS: [&str; 2] = ["creatures", "npcs"];

/// The ids of the abilities record `r` picks, its death's, its phases' and its layers' too.
fn picks(r: &Map<String, Value>) -> impl Iterator<Item = &str> {
    let layered = r
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .flat_map(|l| {
            let tactics = l.get("tactics").and_then(Value::as_array).into_iter().flatten();
            own_picks(l).chain(tactics.filter_map(Value::as_str))
        });
    own_picks(r)
        .chain(r.get("onDeath").and_then(Value::as_str))
        .chain(layered)
}

/// The ids of the abilities a record or one of its layers picks, and its phases use.
fn own_picks(r: &Map<String, Value>) -> impl Iterator<Item = &str> {
    let listed = r
        .get("abilities")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str().or_else(|| p.get("id")?.as_str()));
    let phased = ["phases", "intermissions"]
        .into_iter()
        .filter_map(|k| r.get(k)?.as_array())
        .flatten()
        .flat_map(|p| {
            let tactics = p["tactics"]["abilities"].as_array().into_iter().flatten();
            tactics
                .chain(p.get("enter"))
                .chain(p.get("leave"))
                .filter_map(Value::as_str)
        });
    listed.chain(phased)
}

impl Catalog {
    /// The package's kits' ids, in order.
    pub fn kits(&self) -> Vec<String> {
        self.of(KITS).map(|(id, _)| id.to_string()).collect()
    }

    /// Kit `id`.
    pub fn kit(&self, id: &str) -> Result<Map<String, Value>, String> {
        self.get(KITS, id).cloned().ok_or(format!("there's no kit {id}"))
    }

    /// A new empty kit named by `name`, giving its id.
    pub fn add_kit(&mut self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Err("a kit needs a name".into());
        }
        let id = self.new_id(KITS, name);
        let kit = json!({"id": id, "abilities": [], "statuses": []});
        self.set_record(KITS, &id, kit.as_object().cloned())?;
        Ok(id)
    }

    /// Takes kit `id` away, unless a creature picks one of its abilities and not `anyway`.
    pub fn remove_kit(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        let kit = self.kit(id)?;
        let pickers: Vec<String> = parts(&kit, "abilities")
            .iter()
            .filter_map(|a| a.get("id").and_then(Value::as_str))
            .flat_map(|a| self.ability_pickers(&format!("{id}/{a}")))
            .collect();
        if !anyway && !pickers.is_empty() {
            return Err(format!("{} pick its abilities", pickers.join(", ")));
        }
        self.set_record(KITS, id, None)
    }

    /// Adds a new part to kit `kit`'s `list`, giving its id: an ability of its own name, or a
    /// status.
    pub fn add_kit_part(&mut self, kit: &str, list: &str) -> Result<String, String> {
        let one = kit_list(list)?;
        let mut k = self.kit(kit)?;
        let held = parts(&k, list);
        let taken = |id: &str| {
            held.iter()
                .any(|p| p.get("id").and_then(Value::as_str) == Some(id))
        };
        let id = (1..)
            .map(|n| format!("{one}-{n}"))
            .find(|id| !taken(id))
            .expect("one's free");
        let part = match list {
            "abilities" => json!({"id": id, "ability": {"name": "New ability", "target": "enemy"}}),
            _ => json!({"id": id, "name": "New status"}),
        };
        let mut all = held;
        all.push(part);
        k.insert(list.into(), Value::Array(all));
        self.set_record(KITS, kit, Some(k))?;
        Ok(id)
    }

    /// Puts `part` in kit `kit`'s `list` in place of the one of its id.
    pub fn put_kit_part(&mut self, kit: &str, list: &str, part: &Value) -> Result<(), String> {
        kit_list(list)?;
        let id = part
            .get("id")
            .and_then(Value::as_str)
            .ok_or("a kit's part needs an id")?;
        let mut k = self.kit(kit)?;
        let mut all = parts(&k, list);
        let at = all
            .iter()
            .position(|p| p.get("id").and_then(Value::as_str) == Some(id))
            .ok_or(format!("kit {kit} has no {list} {id}"))?;
        all[at] = part.clone();
        k.insert(list.into(), Value::Array(all));
        self.set_record(KITS, kit, Some(k))
    }

    /// Takes part `id` out of kit `kit`'s `list`, unless it's an ability a creature picks and
    /// not `anyway`.
    pub fn remove_kit_part(&mut self, kit: &str, list: &str, id: &str, anyway: bool) -> Result<(), String> {
        kit_list(list)?;
        let pickers = match list {
            "abilities" => self.ability_pickers(&format!("{kit}/{id}")),
            _ => vec![],
        };
        if !anyway && !pickers.is_empty() {
            return Err(format!("{} pick it", pickers.join(", ")));
        }
        let mut k = self.kit(kit)?;
        let mut all = parts(&k, list);
        all.retain(|p| p.get("id").and_then(Value::as_str) != Some(id));
        k.insert(list.into(), Value::Array(all));
        self.set_record(KITS, kit, Some(k))
    }

    /// The package's own creature abilities' ids, in order.
    pub fn creature_abilities(&self) -> Vec<String> {
        self.of(ABILITIES).map(|(id, _)| id.to_string()).collect()
    }

    /// The package's own creature ability `id`.
    pub fn creature_ability(&self, id: &str) -> Result<Map<String, Value>, String> {
        self.get(ABILITIES, id)
            .cloned()
            .ok_or(format!("there's no ability {id}"))
    }

    /// A new creature ability named `name`, giving its id.
    pub fn add_creature_ability(&mut self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Err("an ability needs a name".into());
        }
        let id = self.new_id(ABILITIES, name);
        let a = json!({"id": id, "name": name.trim(), "target": "enemy"});
        self.set_record(ABILITIES, &id, a.as_object().cloned())?;
        Ok(id)
    }

    /// Puts `ability` in place of creature ability `id`.
    pub fn put_creature_ability(&mut self, id: &str, ability: Map<String, Value>) -> Result<(), String> {
        self.creature_ability(id)?;
        self.set_record(ABILITIES, id, Some(ability))
    }

    /// Takes creature ability `id` away, unless a creature picks it and not `anyway`.
    pub fn remove_creature_ability(&mut self, id: &str, anyway: bool) -> Result<(), String> {
        self.creature_ability(id)?;
        let pickers = self.ability_pickers(id);
        if !anyway && !pickers.is_empty() {
            return Err(format!("{} pick it", pickers.join(", ")));
        }
        self.set_record(ABILITIES, id, None)
    }

    /// The package's creatures and NPCs that pick ability `id`, by id, in order.
    pub fn ability_pickers(&self, id: &str) -> Vec<String> {
        PICKERS
            .iter()
            .flat_map(|kind| self.of(kind))
            .filter(|(_, r)| picks(r).any(|p| p == id))
            .map(|(rid, _)| rid.to_string())
            .collect()
    }

    /// How the first of the package's creatures and NPCs that picks ability `id` looks, if one does.
    pub fn picker_look(&self, id: &str) -> Option<Value> {
        PICKERS
            .iter()
            .flat_map(|kind| self.of(kind))
            .find(|(_, r)| picks(r).any(|p| p == id))
            .and_then(|(_, r)| r.get("look").cloned())
    }
}

/// Kit `k`'s parts in `list`.
fn parts(k: &Map<String, Value>, list: &str) -> Vec<Value> {
    k.get(list).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// What a part of kit list `list` is called, or why it isn't one.
fn kit_list(list: &str) -> Result<&'static str, String> {
    KIT_LISTS
        .iter()
        .find(|(l, _)| *l == list)
        .map(|(_, one)| *one)
        .ok_or(format!("a kit has no list {list}"))
}
