//! Kits are named sets of abilities that any creature can pick from and set the parameters of. The
//! game ships some, the Go server's `kits/` (the same as client/src/creatures/kits/, which play and
//! /create read), and a world can add its own in kits/<id>.json (the Go server's worlds/kits.go).

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use serde::Deserialize;
use serde_json::Value;
use wanderdelve_rules::combat::{Ability, Status};

use crate::files::Files;
use crate::shipped::KIT_FILES;

/// A set of abilities, and the statuses they put on.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Kit {
    pub id: String,
    pub abilities: Vec<KitAbility>,
    pub statuses: Vec<Status>,
}

/// A kit's ability: an ability, as its defaults have it, and what a creature can set.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct KitAbility {
    pub id: String,
    pub params: BTreeMap<String, KitParam>,
    pub ability: Value,
}

/// A number a creature can set on a kit's ability: where in the ability it goes, its default and
/// the least and most it can be.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct KitParam {
    pub name: String,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub at: Vec<String>,
}

/// Kits by id.
pub type Kits = BTreeMap<String, Arc<Kit>>;

/// One of a creature's abilities: the id of one of the world's own, from abilities/<id>.json, or
/// of one from any kit, <kit>/<name>, with the params it sets.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AbilityPick {
    pub id: String,
    pub params: BTreeMap<String, f64>,
}

impl<'de> Deserialize<'de> for AbilityPick {
    /// Reads an id alone, or {id, params}.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<AbilityPick, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Id(String),
            Full {
                #[serde(default)]
                id: String,
                #[serde(default)]
                params: BTreeMap<String, f64>,
            },
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Id(id) => AbilityPick {
                id,
                params: BTreeMap::new(),
            },
            Raw::Full { id, params } => AbilityPick { id, params },
        })
    }
}

/// Whether a kit's id, and so its file's name, is one it can be: a lowercase letter, then up to 31
/// lowercase letters, digits and dashes.
fn kit_id_ok(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && id.len() <= 32
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Every kit the game ships, by id. The game ships these files, so one it can't read panics.
pub static STOCK_KITS: LazyLock<Kits> = LazyLock::new(|| {
    let mut out = Kits::new();
    for (name, raw) in KIT_FILES {
        let k: Kit = serde_json::from_str(raw).unwrap_or_else(|e| panic!("kits/{name}.json: {e}"));
        if k.id != *name || !kit_id_ok(name) {
            panic!("kits/{name}.json: its id has to be its name, {name}");
        }
        out.insert(k.id.clone(), Arc::new(k));
    }
    out
});

/// The game's kits and the world's own, from kits/<id>.json. A world kit whose id isn't its file's
/// name, or is one the game ships, is left out, so a shipped kit's abilities always mean the same.
pub(crate) fn read_kits(files: &Files) -> Kits {
    let mut out = STOCK_KITS.clone();
    for p in files.list("kits").unwrap_or_default() {
        let Some(id) = p.strip_prefix("kits/").and_then(|f| f.strip_suffix(".json")) else {
            continue;
        };
        match files.json::<Kit>(&p) {
            Err(e) => tracing::warn!("worlds: skipping {p}: {e}"),
            Ok(None) => {}
            Ok(Some(k)) if k.id != id || !kit_id_ok(id) => {
                tracing::warn!("worlds: skipping {p}: its id has to be its name, {id}")
            }
            Ok(Some(_)) if STOCK_KITS.contains_key(id) => {
                tracing::warn!("worlds: skipping {p}: the game ships a {id} kit")
            }
            Ok(Some(k)) => {
                out.insert(id.to_string(), Arc::new(k));
            }
        }
    }
    out
}

/// Whether an ability or status id is a kit's, <kit>/<name>, rather than the world's own.
pub fn from_kit(id: &str) -> bool {
    id.contains('/')
}

/// A kit's ability as a creature picks it, with its params set, under its id <kit>/<name>.
pub fn kit_ability(kits: &Kits, pick: &AbilityPick) -> Result<Ability, String> {
    serde_json::from_value(kit_ability_json(kits, pick)?).map_err(|e| e.to_string())
}

/// Each kit's statuses as JSON, the game's and the world's own, by kit, for what reads more of
/// them than the game plays, such as how they look. A world kit `read_kits` leaves out is left
/// out here too.
pub(crate) fn kit_status_jsons(files: &Files) -> BTreeMap<String, Vec<Value>> {
    let statuses = |v: &Value| v["statuses"].as_array().cloned().unwrap_or_default();
    let mut out: BTreeMap<String, Vec<Value>> = KIT_FILES
        .iter()
        .filter_map(|(name, raw)| Some((name.to_string(), statuses(&serde_json::from_str(raw).ok()?))))
        .collect();
    let kits = read_kits(files);
    for p in files.list("kits").unwrap_or_default() {
        let Some(id) = p.strip_prefix("kits/").and_then(|f| f.strip_suffix(".json")) else {
            continue;
        };
        if STOCK_KITS.contains_key(id) || !kits.contains_key(id) {
            continue;
        }
        if let Ok(Some(v)) = files.json::<Value>(&p) {
            out.insert(id.to_string(), statuses(&v));
        }
    }
    out
}

/// A kit's ability as a creature picks it, as JSON, with its params set, under its id
/// <kit>/<name>.
pub fn kit_ability_json(kits: &Kits, pick: &AbilityPick) -> Result<Value, String> {
    let (kit_name, name) = pick.id.split_once('/').unwrap_or((pick.id.as_str(), ""));
    let Some(k) = kits.get(kit_name) else {
        return Err(format!("there's no {kit_name} kit"));
    };
    let Some(s) = k.abilities.iter().find(|s| s.id == name) else {
        return Err(format!("the {kit_name} kit hasn't got {name}"));
    };
    let mut tree = s.ability.clone();
    if !tree.is_object() {
        return Err(format!("{}: its ability isn't an object", pick.id));
    }
    for (key, p) in &s.params {
        let v = pick.params.get(key).copied().unwrap_or(p.default);
        let v = v.max(p.min).min(p.max);
        for at in &p.at {
            if !set_at(&mut tree, at, v) {
                return Err(format!(
                    "{}: param {key} goes at {at}, which it hasn't got",
                    pick.id
                ));
            }
        }
    }
    for key in pick.params.keys() {
        if !s.params.contains_key(key) {
            tracing::warn!("worlds: {} has no param {key}", pick.id);
        }
    }
    tree["id"] = Value::String(pick.id.clone());
    Ok(tree)
}

/// A number as Go's JSON writes a float: whole ones without a point, so they read as integers too.
fn number(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        Value::from(v as i64)
    } else {
        Value::from(v)
    }
}

/// Puts v at a dotted path in a JSON tree, such as effects.0.amount, and says whether the path's
/// there. The last step can be new on an object.
fn set_at(tree: &mut Value, at: &str, v: f64) -> bool {
    let steps: Vec<&str> = at.split('.').collect();
    let mut node = tree;
    for (i, step) in steps.iter().enumerate() {
        let last = i == steps.len() - 1;
        node = match node {
            Value::Object(m) => {
                if last {
                    m.insert(step.to_string(), number(v));
                    return true;
                }
                match m.get_mut(*step) {
                    Some(next) => next,
                    None => return false,
                }
            }
            Value::Array(list) => {
                let Ok(n) = step.parse::<usize>() else {
                    return false;
                };
                let Some(next) = list.get_mut(n) else {
                    return false;
                };
                if last {
                    *next = number(v);
                    return true;
                }
                next
            }
            _ => return false,
        };
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_sets_its_params_within_their_range() {
        let pick = AbilityPick {
            id: "beast/bite".into(),
            params: [("damage".to_string(), 20.0), ("cooldown".to_string(), 9999.0)].into(),
        };
        let a = kit_ability(&STOCK_KITS, &pick).unwrap();
        assert!(
            a.id == "beast/bite" && a.cooldown == 300.0,
            "got id {}, cooldown {}",
            a.id,
            a.cooldown
        );
        let got = &a.effects[0].amount;
        assert!(got.min == 20.0 && got.max == 20.0, "damage {got:?}");
    }

    #[test]
    fn every_shipped_ability_reads_with_its_defaults() {
        for k in STOCK_KITS.values() {
            for s in &k.abilities {
                for (key, p) in &s.params {
                    assert!(
                        p.default >= p.min && p.default <= p.max,
                        "{}/{}: {key}'s default is out of its range",
                        k.id,
                        s.id
                    );
                }
                let pick = AbilityPick {
                    id: format!("{}/{}", k.id, s.id),
                    ..AbilityPick::default()
                };
                kit_ability(&STOCK_KITS, &pick).unwrap();
            }
        }
    }

    #[test]
    fn a_kits_id_is_its_name() {
        assert!(kit_id_ok("frogfolk") && kit_id_ok("a-1"));
        assert!(!kit_id_ok("Frog") && !kit_id_ok("1frog") && !kit_id_ok("") && !kit_id_ok(&"a".repeat(33)));
    }
}
