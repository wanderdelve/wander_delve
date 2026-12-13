//! A placed object's loot and whether it's a secret, as the Pick tool's fields hold them, as the
//! old browser editor's were: the table it rolls from, the level it rolls for, how long it takes
//! to fill again or that it fills once, and the items it always has a chance of. A secret keeps
//! its loot to a secret's rules: no table or level, each item every time, filled once.

use serde_json::{Map, Value, json};

/// The table a loot starts with.
pub const FIRST_TABLE: &str = "stock-items:crate";
/// How long loot takes to fill again unless it says, hours.
pub const DEFAULT_REFILL_HOURS: f64 = wanderdelve_world::loot::DEFAULT_REFILL / 3600.0;

/// One item it always has a chance of, as typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub item: String,
    pub chance: String,
    pub least: String,
    pub most: String,
}

/// Its loot as typed: the table, blank for its items only, the level, blank for its zone's
/// middle, the hours it takes to fill again, blank for the default, or that it fills once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loot {
    pub table: String,
    /// A table of its own, from its file, kept as it is.
    pub own_table: Option<Value>,
    pub level: String,
    pub hours: String,
    pub once: bool,
    pub items: Vec<Item>,
}

/// A number written plainly.
fn shown(v: &Value) -> String {
    match v.as_f64() {
        Some(n) if n.fract() == 0.0 => format!("{n:.0}"),
        Some(n) => n.to_string(),
        None => String::new(),
    }
}

impl Loot {
    /// The loot `v` says, or None for none.
    pub fn of(v: Option<&Value>) -> Option<Loot> {
        let loot = v?.as_object()?;
        let refill = loot.get("refill");
        let items = loot
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|i| {
                let count = i.get("count").and_then(Value::as_array);
                let end = |n: usize| count.and_then(|c| c.get(n)).map(shown).unwrap_or_default();
                Item {
                    item: i
                        .get("item")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    chance: i.get("chance").map(shown).unwrap_or_default(),
                    least: end(0),
                    most: end(1),
                }
            })
            .collect();
        Some(Loot {
            table: loot
                .get("table")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            own_table: loot.get("table").filter(|t| t.is_object()).cloned(),
            level: loot.get("level").map(shown).unwrap_or_default(),
            hours: refill
                .and_then(Value::as_f64)
                .map(|s| shown(&json!((s / 3600.0 * 100.0).round() / 100.0)))
                .unwrap_or_default(),
            once: refill.is_some_and(|r| r == "never"),
            items,
        })
    }

    /// A loot players can take from: a crate's table.
    pub fn new() -> Loot {
        Loot {
            table: FIRST_TABLE.to_string(),
            ..Loot::default()
        }
    }

    /// What's wrong with what's typed, as sentences: it's not kept till they're put right.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let number = |s: &str| s.trim().parse::<f64>().ok();
        let whole = |s: &str| number(s).filter(|n| n.fract() == 0.0 && *n >= 1.0);
        if !self.level.trim().is_empty() && whole(&self.level).is_none() {
            out.push("its level needs to be a whole number, 1 or more".to_string());
        }
        if !self.once && !self.hours.trim().is_empty() && number(&self.hours).is_none_or(|h| h <= 0.0) {
            out.push("the hours it takes to fill again need to be a number over 0".to_string());
        }
        for i in &self.items {
            let what = if i.item.trim().is_empty() {
                "an item"
            } else {
                i.item.trim()
            };
            if i.item.trim().is_empty() {
                out.push("each item needs naming".to_string());
            }
            if !i.chance.trim().is_empty() && number(&i.chance).is_none_or(|c| !(0.0..=1.0).contains(&c)) {
                out.push(format!("{what}'s chance needs to be from 0 to 1"));
            }
            let least = if i.least.trim().is_empty() {
                Some(1.0)
            } else {
                whole(&i.least)
            };
            let most = if i.most.trim().is_empty() {
                least
            } else {
                whole(&i.most)
            };
            match (least, most) {
                (Some(l), Some(m)) if l <= m => {}
                _ => out.push(format!(
                    "{what}'s count needs whole numbers, the least no more than the most"
                )),
            }
        }
        out
    }

    /// The loot as a file keeps it, once nothing's wrong with it: what's left at its default left
    /// out.
    pub fn value(&self) -> Option<Value> {
        if !self.problems().is_empty() {
            return None;
        }
        let mut out = Map::new();
        if let Some(own) = &self.own_table {
            out.insert("table".into(), own.clone());
        } else if !self.table.trim().is_empty() {
            out.insert("table".into(), json!(self.table.trim()));
        }
        if let Ok(level) = self.level.trim().parse::<u64>() {
            out.insert("level".into(), json!(level));
        }
        if self.once {
            out.insert("refill".into(), json!("never"));
        } else if let Ok(hours) = self.hours.trim().parse::<f64>()
            && hours != DEFAULT_REFILL_HOURS
        {
            out.insert("refill".into(), json!((hours * 3600.0).round() as u64));
        }
        let items: Vec<Value> = self
            .items
            .iter()
            .map(|i| {
                let mut item = Map::new();
                item.insert("item".into(), json!(i.item.trim()));
                if let Ok(chance) = i.chance.trim().parse::<f64>()
                    && chance != 1.0
                {
                    item.insert("chance".into(), json!(chance));
                }
                let least = i.least.trim().parse::<u64>().unwrap_or(1);
                let most = i.most.trim().parse::<u64>().unwrap_or(least);
                if (least, most) != (1, 1) {
                    item.insert("count".into(), json!([least, most]));
                }
                Value::Object(item)
            })
            .collect();
        if !items.is_empty() {
            out.insert("items".into(), Value::Array(items));
        }
        Some(Value::Object(out))
    }

    /// Kept to a secret's rules: no table or level, each item every time with the least of its
    /// count, filled once.
    pub fn as_secret(&self) -> Loot {
        let mut out = self.clone();
        out.table.clear();
        out.own_table = None;
        out.level.clear();
        out.hours.clear();
        out.once = true;
        for i in &mut out.items {
            i.chance.clear();
            i.most = i.least.clone();
        }
        out
    }
}

/// Whether an object's a secret, and counted in its zone if it is, as its settings say.
pub fn secret_of(settings: Option<&Map<String, Value>>) -> Option<bool> {
    match settings?.get("secret")? {
        Value::Bool(true) => Some(true),
        v if v == "uncounted" => Some(false),
        _ => None,
    }
}

/// The settings that make an object a secret, counted in its zone or not, or not one for None,
/// its loot, `loot`, kept to a secret's rules.
pub fn secret_settings(secret: Option<bool>, loot: Option<&Loot>) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert(
        "secret".into(),
        match secret {
            None => Value::Null,
            Some(true) => json!(true),
            Some(false) => json!("uncounted"),
        },
    );
    if let (Some(_), Some(loot)) = (secret, loot)
        && let Some(v) = loot.as_secret().value()
    {
        out.insert("loot".into(), v);
    }
    out
}

/// What's wrong with a secret, as sentences: none for one that isn't.
pub fn secret_problems(settings: Option<&Map<String, Value>>) -> Vec<String> {
    let Some(s) = settings else {
        return Vec::new();
    };
    if secret_of(Some(s)).is_none() {
        return Vec::new();
    }
    let loot = s.get("loot");
    if s.get("text").is_none() && loot.is_none() {
        return vec!["a secret needs loot, text to read or both".to_string()];
    }
    let Some(loot) = Loot::of(loot) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if !loot.table.is_empty() || loot.own_table.is_some() {
        out.push(
            "a secret's loot can't name a table: it never rolls, so it holds only its items".to_string(),
        );
    }
    if !loot.level.is_empty() {
        out.push("a secret's loot has no table, so no level to roll for".to_string());
    }
    for i in &loot.items {
        if !i.chance.is_empty() && i.chance != "1" {
            out.push(format!("a secret's {} needs to drop every time", i.item));
        }
        if i.least != i.most {
            out.push(format!("a secret's {} needs one count, not a range", i.item));
        }
    }
    if !loot.once && !loot.hours.is_empty() {
        out.push("a secret fills only once".to_string());
    }
    out
}
