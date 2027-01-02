//! Kits are named sets of abilities that any creature can pick from and set the parameters of
//! (the Go server's worlds/kits.go). Packages keep them as kits/<id>.json: the World's own go by
//! their ids, and another package's by `<slug>:<id>`, such as `stock-gameplay:beast`, its
//! abilities `stock-gameplay:beast/bite`.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use wanderdelve_rules::combat::{Ability, Status};

use crate::source::Source;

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
    /// The fewest and most players it's on for, by the group size its mob is built for, either
    /// left open; None for every size.
    pub group_sizes: Option<[Option<i64>; 2]>,
}

impl AbilityPick {
    /// Whether a mob built for `size` players has it.
    pub fn on_for(&self, size: i64) -> bool {
        self.group_sizes
            .is_none_or(|[lo, hi]| lo.is_none_or(|lo| size >= lo) && hi.is_none_or(|hi| size <= hi))
    }
}

impl<'de> Deserialize<'de> for AbilityPick {
    /// Reads an id alone, or {id, params, groupSizes}.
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
                #[serde(default, rename = "groupSizes")]
                group_sizes: Option<[Option<i64>; 2]>,
            },
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Id(id) => AbilityPick {
                id,
                ..AbilityPick::default()
            },
            Raw::Full {
                id,
                params,
                group_sizes,
            } => AbilityPick {
                id,
                params,
                group_sizes,
            },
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

/// The other packages' kits, each as the World names it, `<slug>:<id>`, with what it names of its
/// own, `<id>/<name>`, named so too, and what else it names named as the World names it (`seen`). One whose id isn't its file's name is left out.
fn others(source: &Source) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for (slug, id, mut v) in source.others_records("kits") {
        if v["id"].as_str() != Some(id.as_str()) || !kit_id_ok(&id) {
            tracing::warn!("worlds: skipping {slug}'s kit {id}: its id has to be its name, {id}");
            continue;
        }
        source.seen(slug, "kits", &mut v);
        let key = source.as_seen(slug, &id);
        own_casts_named(&mut v, &id);
        source.own_parts_seen(slug, &id, &mut v);
        v["id"] = Value::String(key.clone());
        out.push((key, v));
    }
    out
}

/// Every kit: the other packages', `<slug>:<id>`, and the world's own, from kits/<id>.json. A
/// kit whose id isn't its file's name is left out.
pub(crate) fn read_kits(source: &Source) -> Kits {
    let mut out = Kits::new();
    for (key, v) in others(source) {
        match serde_json::from_value::<Kit>(v) {
            Ok(k) => {
                out.insert(key, Arc::new(k));
            }
            Err(e) => tracing::warn!("worlds: skipping kit {key}: {e}"),
        }
    }
    for (id, mut v) in source.records("kits") {
        own_casts_named(&mut v, &id);
        let (id, p) = (id.as_str(), format!("kits/{id}"));
        match serde_json::from_value::<Kit>(v).map(Some) {
            Err(e) => tracing::warn!("worlds: skipping {p}: {e}"),
            Ok(None) => {}
            Ok(Some(k)) if k.id != id || !kit_id_ok(id) => {
                tracing::warn!("worlds: skipping {p}: its id has to be its name, {id}")
            }
            Ok(Some(k)) => {
                out.insert(id.to_string(), Arc::new(k));
            }
        }
    }
    out
}

/// Names a kit's castAbility of one of its own abilities by its bare name, anywhere in its
/// abilities and statuses, as the kit's, `<kit>/<name>`, so a creature that picks from the kit
/// finds it.
fn own_casts_named(v: &mut Value, kit: &str) {
    let own: Vec<String> = v["abilities"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["id"].as_str().map(str::to_string))
        .collect();
    fn walk(v: &mut Value, kit: &str, own: &[String]) {
        match v {
            Value::Object(map) => {
                if map.get("type").and_then(Value::as_str) == Some("castAbility")
                    && let Some(Value::String(name)) = map.get_mut("ability")
                    && !name.contains('/')
                    && own.contains(name)
                {
                    *name = format!("{kit}/{name}");
                }
                map.values_mut().for_each(|v| walk(v, kit, own));
            }
            Value::Array(list) => list.iter_mut().for_each(|v| walk(v, kit, own)),
            _ => {}
        }
    }
    for part in ["abilities", "statuses"] {
        if let Some(list) = v.get_mut(part) {
            walk(list, kit, &own);
        }
    }
}

/// Whether an ability or status id is a kit's, <kit>/<name>, rather than the world's own.
pub fn from_kit(id: &str) -> bool {
    id.contains('/')
}

/// A kit's ability as a creature picks it, with its params set, under its id <kit>/<name>.
pub fn kit_ability(kits: &Kits, pick: &AbilityPick) -> Result<Ability, String> {
    serde_json::from_value(kit_ability_json(kits, pick)?).map_err(|e| e.to_string())
}

/// Each kit's statuses as JSON, the other packages' and the world's own, by kit, for what reads
/// more of them than the game plays, such as how they look. A kit `read_kits` leaves out is left
/// out here too.
pub(crate) fn kit_status_jsons(source: &Source) -> BTreeMap<String, Vec<Value>> {
    let statuses = |v: &Value| v["statuses"].as_array().cloned().unwrap_or_default();
    let kits = read_kits(source);
    let mut out: BTreeMap<String, Vec<Value>> = others(source)
        .into_iter()
        .filter(|(key, _)| kits.contains_key(key))
        .map(|(key, v)| (key, statuses(&v)))
        .collect();
    for (id, v) in source.records("kits") {
        if kits.contains_key(&id) {
            out.insert(id, statuses(&v));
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

/// The stock kits, as a World among the test package set names them.
#[cfg(test)]
pub(crate) fn stock_kits() -> Kits {
    let (_dir, source) = crate::testworld::TestWorld::new("{}", &[]).source();
    read_kits(&source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_sets_its_params_within_their_range() {
        let pick = AbilityPick {
            id: "stock-gameplay:beast/bite".into(),
            params: [("damage".to_string(), 20.0), ("cooldown".to_string(), 9999.0)].into(),
            ..AbilityPick::default()
        };
        let a = kit_ability(&stock_kits(), &pick).unwrap();
        assert!(
            a.id == "stock-gameplay:beast/bite" && a.cooldown == 300.0,
            "got id {}, cooldown {}",
            a.id,
            a.cooldown
        );
        let got = &a.effects[0].amount;
        assert!(got.min == 20.0 && got.max == 20.0, "damage {got:?}");
    }

    #[test]
    fn every_shipped_ability_reads_with_its_defaults() {
        let kits = stock_kits();
        assert!(kits.contains_key("stock-gameplay:beast"));
        for k in kits.values() {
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
                kit_ability(&kits, &pick).unwrap();
            }
        }
    }

    #[test]
    fn a_frenzy_waits_for_the_health_its_pick_sets() {
        for kit in ["beast", "humanoid"] {
            let pick = AbilityPick {
                id: format!("stock-gameplay:{kit}/frenzy"),
                params: [("below".to_string(), 40.0)].into(),
                ..AbilityPick::default()
            };
            let a = kit_ability(&stock_kits(), &pick).unwrap();
            let got = serde_json::to_value(&a.requires).unwrap();
            assert_eq!(got[0]["below"], 40.0, "{kit}: {got}");
            assert_eq!(
                got[1]["not"]["status"],
                format!("stock-gameplay:{kit}/frenzied"),
                "{kit}: {got}"
            );
        }
    }

    #[test]
    fn a_pick_is_on_for_the_group_sizes_its_bounds_hold() {
        let read = |v: serde_json::Value| serde_json::from_value::<AbilityPick>(v).unwrap();
        let any = read(serde_json::json!("beast/bite"));
        assert!(any.on_for(1) && any.on_for(40));
        let big = read(serde_json::json!({"id": "beast/bite", "groupSizes": [3, null]}));
        assert!(!big.on_for(2) && big.on_for(3) && big.on_for(40));
        let small = read(serde_json::json!({"id": "beast/bite", "groupSizes": [null, 2]}));
        assert!(small.on_for(1) && small.on_for(2) && !small.on_for(3));
        let some =
            read(serde_json::json!({"id": "beast/bite", "groupSizes": [2, 4], "params": {"damage": 9}}));
        assert!(!some.on_for(1) && some.on_for(4) && !some.on_for(5) && some.params["damage"] == 9.0);
    }

    #[test]
    fn a_kits_id_is_its_name() {
        assert!(kit_id_ok("frogfolk") && kit_id_ok("a-1"));
        assert!(!kit_id_ok("Frog") && !kit_id_ok("1frog") && !kit_id_ok("") && !kit_id_ok(&"a".repeat(33)));
    }
}
