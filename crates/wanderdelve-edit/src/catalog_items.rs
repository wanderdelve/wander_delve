//! The items editor, as the old browser editor had it (`items/itemEditor.js`, `itemFile.js`,
//! `itemStats.js` and `lootTables.js`): a package's items and loot tables. An item's stats are kept
//! as plain numbers, and the editor's three ways to arrive at them only decide how: standard (the
//! budget its slot, item level and quality give, shared among a primary stat, stamina and one to
//! three secondaries as the stock templates do), held to the budget by hand, or free. The budget
//! and the sharing are the game's own (`wanderdelve_rules::items`).

use serde::Serialize;
use serde_json::{Map, Value, json};
use wanderdelve_rules::items::{
    ARMOR_TYPES, Item, OFF_HANDS, ONE_HANDED, PRIMARIES, QUALITIES, SECONDARIES, Stats, TWO_HANDED, cost,
    is_weapon, most_secondaries, spent, spread,
};

use crate::catalog::Catalog;

pub const ITEMS: &str = "items";
pub const LOOT_TABLES: &str = "loot-tables";

/// The slots an item can go in, and what each is called; "" is not worn.
pub const SLOTS: [(&str, &str); 17] = [
    ("head", "Head"),
    ("neck", "Neck"),
    ("shoulders", "Shoulders"),
    ("back", "Back"),
    ("chest", "Chest"),
    ("wrists", "Wrists"),
    ("hands", "Hands"),
    ("waist", "Waist"),
    ("legs", "Legs"),
    ("feet", "Feet"),
    ("finger", "Finger"),
    ("trinket", "Trinket"),
    ("oneHand", "One-Hand"),
    ("mainHand", "Main Hand"),
    ("twoHand", "Two-Hand"),
    ("offHand", "Off Hand"),
    ("", "Not worn"),
];

/// The slots armor has a type in.
pub const ARMOR_SLOTS: [&str; 6] = ["head", "shoulders", "chest", "hands", "legs", "feet"];

/// The kinds an item can declare, in place of the one the game works out, and what each is.
pub const DECLARED_KINDS: [(&str, &str); 9] = [
    ("gear", "gear to wear"),
    ("tool", "a gathering tool"),
    ("consumable", "something you use up"),
    ("quest", "a quest item"),
    ("material", "a material"),
    ("recipe", "a recipe"),
    ("bag", "a bag"),
    ("other", "other"),
    ("junk", "junk"),
];

/// The weapon types a slot can hold; none for a slot that holds none.
pub fn weapon_types_for(slot: &str) -> &'static [&'static str] {
    match slot {
        "oneHand" | "mainHand" => ONE_HANDED,
        "twoHand" => TWO_HANDED,
        "offHand" => OFF_HANDS,
        _ => &[],
    }
}

/// Necks and rings carry no primary stat: their share goes to secondaries.
fn has_primary(slot: &str) -> bool {
    !matches!(slot, "neck" | "finger")
}

/// How standard stats are shared: the primary stat, `primary` for whichever the wearer uses or
/// one of PRIMARIES or "" for none, the secondaries, and the first secondary's percent of two.
#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq)]
pub struct Choice {
    pub primary: String,
    pub secondaries: Vec<String>,
    pub split: u32,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice {
            primary: "primary".into(),
            secondaries: vec!["critRating".into(), "hasteRating".into()],
            split: 50,
        }
    }
}

/// The way an item's stats were arrived at.
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Standard: a Choice gives them.
    Guided,
    /// By hand, within the budget.
    Budget,
    /// By hand, any amount.
    Free,
}

/// An item's budget and what its stats come to, and how they were arrived at.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Budget {
    pub budget: f64,
    pub spent: f64,
    pub mode: Mode,
    /// The standard choice that gives its stats, where one does.
    pub choice: Option<Choice>,
}

/// An item as the game reads it from its record.
fn read_item(record: &Map<String, Value>) -> Item {
    serde_json::from_value(Value::Object(record.clone())).unwrap_or_default()
}

fn stats_of(record: &Map<String, Value>) -> Stats {
    record
        .get("stats")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_f64()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// How many points of stats an item could have, as the game has it. Its slot is the editor's:
/// one or two handed, finger or trinket, as the game's item budget names them.
pub fn budget_of(record: &Map<String, Value>) -> f64 {
    read_item(record).budget()
}

/// The stats a standard choice gives an item.
pub fn guided_stats(record: &Map<String, Value>, choice: &Choice) -> Stats {
    let slot = record.get("slot").and_then(Value::as_str).unwrap_or("");
    let uses_primary = has_primary(slot) && !choice.primary.is_empty();
    let secondary = if uses_primary { 1.0 } else { 3.0 };
    let mut weights = Stats::new();
    weights.insert("stamina".into(), 2.0);
    if uses_primary {
        weights.insert(choice.primary.clone(), 2.0);
    }
    let s = &choice.secondaries;
    if s.len() > 2 {
        for stat in s {
            weights.insert(stat.clone(), secondary / s.len() as f64);
        }
    } else {
        let split = f64::from(choice.split);
        match (s.first(), s.get(1)) {
            (Some(a), Some(b)) => {
                weights.insert(a.clone(), secondary * split / 100.0);
                weights.insert(b.clone(), secondary * (100.0 - split) / 100.0);
            }
            (Some(a), None) => {
                weights.insert(a.clone(), secondary);
            }
            _ => {}
        }
    }
    let id = record.get("id").and_then(Value::as_str).unwrap_or("");
    spread(budget_of(record), &weights, id)
}

/// The standard choice that gives an item's stats, or None if none does. The numbers can't always
/// say which split it was, so this takes the first that matches.
pub fn choice_for(record: &Map<String, Value>) -> Option<Choice> {
    let stats = stats_of(record);
    let quality = record.get("quality").and_then(Value::as_str).unwrap_or("");
    let slot = record.get("slot").and_then(Value::as_str).unwrap_or("");
    let is_primary = |k: &str| k == "primary" || PRIMARIES.contains(&k);
    let primaries: Vec<&String> = stats.keys().filter(|k| is_primary(k)).collect();
    let secondaries: Vec<String> = stats
        .keys()
        .filter(|k| SECONDARIES.contains(&k.as_str()))
        .cloned()
        .collect();
    if primaries.len() > 1 || secondaries.len() as i64 > most_secondaries(quality) {
        return None;
    }
    if stats
        .keys()
        .any(|k| k != "stamina" && !is_primary(k) && !SECONDARIES.contains(&&**k))
    {
        return None;
    }
    let primary = match primaries.first() {
        Some(p) => p.to_string(),
        None if has_primary(slot) => String::new(),
        None => "primary".into(),
    };
    let splits: &[u32] = match secondaries.len() {
        2 => &[50, 60, 70, 80, 90, 40, 30, 20, 10],
        n if n > 2 => &[50],
        _ => &[100],
    };
    let mut reversed = secondaries.clone();
    reversed.reverse();
    for order in [secondaries, reversed] {
        for &split in splits {
            let choice = Choice {
                primary: primary.clone(),
                secondaries: order.clone(),
                split,
            };
            if guided_stats(record, &choice) == stats {
                return Some(choice);
            }
        }
    }
    None
}

/// The standard choice an item's stats came from: the default where it gives them, since a small
/// budget can round a secondary away and leave the numbers fitting a simpler choice too, or else
/// choice_for's.
pub fn standard_choice(record: &Map<String, Value>) -> Option<Choice> {
    let stats = stats_of(record);
    if !stats.is_empty() && guided_stats(record, &Choice::default()) == stats {
        return Some(Choice::default());
    }
    choice_for(record)
}

/// The way an item's stats open: standard if a choice gives them or it has none, held to the
/// budget if they fit it, otherwise free.
pub fn mode_of(record: &Map<String, Value>) -> Mode {
    let stats = stats_of(record);
    if stats.is_empty() || choice_for(record).is_some() {
        Mode::Guided
    } else if spent(&stats) <= budget_of(record) + 0.5 {
        Mode::Budget
    } else {
        Mode::Free
    }
}

/// The most of `stat` that fits in an item's budget beside its other stats.
pub fn most_of(record: &Map<String, Value>, stat: &str) -> f64 {
    let mut others = stats_of(record);
    others.insert(stat.into(), 0.0);
    let c = cost(stat);
    if c <= 0.0 {
        return 0.0;
    }
    ((budget_of(record) - spent(&others)) / c + 1e-9).floor().max(0.0)
}

/// An item's stats cut down to fit its budget, keeping their proportions.
pub fn fitted(record: &Map<String, Value>) -> Stats {
    let stats = stats_of(record);
    if spent(&stats) <= budget_of(record) {
        return stats;
    }
    let weights: Stats = stats
        .iter()
        .map(|(k, n)| (k.clone(), n.abs() * cost(k)))
        .collect();
    let id = record.get("id").and_then(Value::as_str).unwrap_or("");
    spread(budget_of(record), &weights, id)
}

/// Sets an item's slot, keeping its armor or weapon type where that still fits.
fn set_slot(r: &mut Map<String, Value>, slot: &str) {
    if slot.is_empty() {
        r.remove("slot");
    } else {
        r.insert("slot".into(), json!(slot));
    }
    if !ARMOR_SLOTS.contains(&slot) {
        r.remove("armorType");
    } else if !r.contains_key("armorType") {
        r.insert("armorType".into(), json!("leather"));
    }
    let kinds = weapon_types_for(slot);
    let now = r
        .get("weaponType")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if kinds.is_empty() {
        r.remove("weaponType");
    } else if !kinds.contains(&now.as_str()) {
        r.insert("weaponType".into(), json!(kinds[0]));
    }
    let weapon = r.get("weaponType").and_then(Value::as_str).unwrap_or("");
    if !is_weapon(weapon) {
        r.remove("caster");
    }
}

/// Sets an item's weapon type, keeping its caster mark only on a weapon, and starting a wand as one.
fn set_weapon_type(r: &mut Map<String, Value>, kind: &str) {
    let was = r
        .get("weaponType")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    r.insert("weaponType".into(), json!(kind));
    if !is_weapon(kind) {
        r.remove("caster");
    } else if kind == "wand" && was != "wand" {
        r.insert("caster".into(), json!(true));
    }
}

/// An item without the keys that are empty, as its record should hold it.
fn cleaned(r: &mut Map<String, Value>) {
    if r.get("stats")
        .and_then(Value::as_object)
        .is_some_and(Map::is_empty)
    {
        r.remove("stats");
    }
    for key in ["description", "icon", "kind"] {
        if r.get(key).is_some_and(|v| v.as_str() == Some("") || v.is_null()) {
            r.remove(key);
        }
    }
}

/// What's wrong with an item, as sentences.
pub fn item_problems(r: &Map<String, Value>) -> Vec<String> {
    let mut out = crate::catalog_lore::readable_problems(r);
    let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("");
    if s("name").trim().is_empty() {
        out.push("it has no name".into());
    }
    if !QUALITIES.contains(&s("quality")) {
        out.push(format!("its quality is one of {}", QUALITIES.join(", ")));
    }
    if !r.get("itemLevel").and_then(Value::as_i64).is_some_and(|l| l >= 1) {
        out.push("its item level is 1 or more".into());
    }
    let slot = s("slot");
    if !SLOTS.iter().any(|(k, _)| *k == slot) {
        out.push(format!("it has no slot {slot}"));
    }
    if ARMOR_SLOTS.contains(&slot) && !ARMOR_TYPES.contains(&s("armorType")) {
        out.push(format!("its armor type is one of {}", ARMOR_TYPES.join(", ")));
    }
    let kinds = weapon_types_for(slot);
    if !kinds.is_empty() && !kinds.contains(&s("weaponType")) {
        out.push(format!("its weapon type is one of {}", kinds.join(", ")));
    }
    if r.contains_key("kind") && !DECLARED_KINDS.iter().any(|(k, _)| *k == s("kind")) {
        out.push(format!(
            "its kind is one of {}",
            DECLARED_KINDS.map(|(k, _)| k).join(", ")
        ));
    }
    for (stat, n) in stats_of(r) {
        if cost(&stat) <= 0.0 && stat != "primary" {
            out.push(format!("{stat} isn't a stat gear has"));
        } else if n < 0.0 || n.fract() != 0.0 {
            out.push(format!("its {stat} is a whole number, 0 or more"));
        }
    }
    if let Err(e) = serde_json::from_value::<Item>(Value::Object(r.clone())) {
        out.push(format!("the game can't read it: {e}"));
    }
    out
}

/// An item as the list shows it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ItemRow {
    pub id: String,
    pub name: String,
    pub quality: String,
    #[serde(rename = "itemLevel")]
    pub item_level: i64,
    pub slot: String,
}

/// What's wrong with a loot table, as sentences. `known(item)` says whether an item it names is
/// there. `own`: it's a placed object's own, with no id.
pub fn loot_table_problems(table: &Map<String, Value>, known: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let share = |v: &Value| v.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n));
    let count_ok = |v: &Value| {
        v.as_array().is_some_and(|a| {
            a.len() == 2
                && a.iter().all(|n| n.as_i64().is_some_and(|n| n >= 1))
                && a[0].as_i64() <= a[1].as_i64()
        })
    };
    let bands = table
        .get("bands")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if bands.is_empty() {
        out.push("it has no bands".into());
    }
    let mut froms = std::collections::BTreeSet::new();
    for band in &bands {
        let from = band.get("from").and_then(Value::as_i64);
        let at = format!("its band from {}", from.map_or("?".into(), |f| f.to_string()));
        match from {
            Some(f) if f >= 1 => {
                if !froms.insert(f) {
                    out.push(format!("it has two bands from {f}"));
                }
            }
            _ => out.push(format!("{at} isn't from a level of 1 or more")),
        }
        if !band.get("gold").and_then(Value::as_f64).is_some_and(|g| g >= 0.0) {
            out.push(format!("{at} has no gold, 0 or more"));
        }
        if band.get("gear").is_some_and(|g| !share(g)) {
            out.push(format!("{at}'s gear chance isn't from 0 to 1"));
        }
        for pool in band.get("pools").and_then(Value::as_array).into_iter().flatten() {
            if !pool.get("chance").is_some_and(share) {
                out.push(format!("a pool in {at} has no chance from 0 to 1"));
            }
            let items = pool
                .get("items")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if items.is_empty() {
                out.push(format!("a pool in {at} has no items"));
            }
            for item in items.iter().filter_map(Value::as_str) {
                if !known(item) {
                    out.push(format!("a pool in {at} names item {item}, which isn't there"));
                }
            }
            if pool.get("count").is_some_and(|c| !count_ok(c)) {
                out.push(format!(
                    "a pool in {at} has a count that isn't [least, most], 1 or more"
                ));
            }
        }
    }
    out
}

impl Catalog {
    /// The package's own items, by name.
    pub fn items(&self) -> Vec<ItemRow> {
        let mut out: Vec<ItemRow> = self
            .of(ITEMS)
            .map(|(id, r)| {
                let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                ItemRow {
                    id: id.to_string(),
                    name: s("name"),
                    quality: s("quality"),
                    item_level: r.get("itemLevel").and_then(Value::as_i64).unwrap_or(0),
                    slot: s("slot"),
                }
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Item `id`, the package's own.
    pub fn item(&self, id: &str) -> Result<Map<String, Value>, String> {
        self.get(ITEMS, id)
            .cloned()
            .ok_or_else(|| format!("there's no item {id}"))
    }

    /// Changes `r` by `fields`, each set or with null taken away: the slot and weapon type by their
    /// rules, standard stats worked out again after what the budget hangs on changes.
    fn change_fields(r: &mut Map<String, Value>, fields: &Map<String, Value>) {
        let was = standard_choice(r);
        for (key, value) in fields {
            match key.as_str() {
                "id" => {}
                "slot" => set_slot(r, value.as_str().unwrap_or("")),
                "weaponType" if value.is_string() => set_weapon_type(r, value.as_str().unwrap_or("")),
                _ if value.is_null() => {
                    r.remove(key);
                }
                _ => {
                    r.insert(key.clone(), value.clone());
                }
            }
        }
        let shaping = ["slot", "weaponType", "quality", "itemLevel"];
        if !fields.contains_key("stats")
            && shaping.iter().any(|k| fields.contains_key(*k))
            && let Some(choice) = was
            && !stats_of(r).is_empty()
        {
            let stats = guided_stats(r, &choice);
            r.insert("stats".into(), json!(stats));
        }
        cleaned(r);
    }

    /// Adds an item named `name` with `fields`, uncommon, item level 50, for the chest in leather
    /// unless they say, with standard stats unless they give some. Gives its id.
    pub fn add_item(&mut self, name: &str, fields: &Map<String, Value>) -> Result<String, String> {
        let id = match fields.get("id").and_then(Value::as_str) {
            Some(id) if self.get(ITEMS, id).is_some() => return Err(format!("there's an item {id} already")),
            Some(id) => id.to_string(),
            None => self.new_id(ITEMS, name),
        };
        let mut r = Map::new();
        r.insert("id".into(), json!(id));
        r.insert("name".into(), json!(name.trim()));
        r.insert("quality".into(), json!("uncommon"));
        r.insert("itemLevel".into(), json!(50));
        set_slot(&mut r, "chest");
        Self::change_fields(&mut r, fields);
        if !fields.contains_key("stats") && budget_of(&r) > 0.0 {
            let stats = guided_stats(&r, &Choice::default());
            r.insert("stats".into(), json!(stats));
            cleaned(&mut r);
        }
        let problems = item_problems(&r);
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        self.set_record(ITEMS, &id, Some(r))?;
        Ok(id)
    }

    /// Changes item `id` by `fields`, each set or with null taken away. Gives it as changed.
    pub fn change_item(
        &mut self,
        id: &str,
        fields: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        let mut r = self.item(id)?;
        Self::change_fields(&mut r, fields);
        let problems = item_problems(&r);
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        self.set_record(ITEMS, id, Some(r.clone()))?;
        Ok(r)
    }

    /// Gives item `id` the stats a standard choice makes. Gives them.
    pub fn guide_item(&mut self, id: &str, choice: &Choice) -> Result<Stats, String> {
        if !choice.primary.is_empty()
            && choice.primary != "primary"
            && !PRIMARIES.contains(&choice.primary.as_str())
        {
            return Err(format!(
                "the primary stat is primary, one of {}, or none",
                PRIMARIES.join(", ")
            ));
        }
        let quality = self
            .item(id)?
            .get("quality")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if choice.secondaries.len() as i64 > most_secondaries(&quality) {
            return Err(format!(
                "a {quality} item has {} secondaries at most",
                most_secondaries(&quality)
            ));
        }
        if let Some(s) = choice
            .secondaries
            .iter()
            .find(|s| !SECONDARIES.contains(&s.as_str()))
        {
            return Err(format!("{s} isn't one of {}", SECONDARIES.join(", ")));
        }
        if choice.split > 100 {
            return Err("the split is a percent".into());
        }
        let r = self.item(id)?;
        let stats = guided_stats(&r, choice);
        let mut fields = Map::new();
        fields.insert("stats".into(), json!(stats));
        self.change_item(id, &fields)?;
        Ok(stats)
    }

    /// Cuts item `id`'s stats down to its budget, keeping their proportions. Gives them.
    pub fn fit_item(&mut self, id: &str) -> Result<Stats, String> {
        let stats = fitted(&self.item(id)?);
        let mut fields = Map::new();
        fields.insert("stats".into(), json!(stats));
        self.change_item(id, &fields)?;
        Ok(stats)
    }

    /// Item `id`'s budget, what its stats come to, and how they were arrived at.
    pub fn item_budget(&self, id: &str) -> Result<Budget, String> {
        let r = self.item(id)?;
        Ok(Budget {
            budget: budget_of(&r),
            spent: spent(&stats_of(&r)),
            mode: mode_of(&r),
            choice: standard_choice(&r),
        })
    }

    /// What of the package's own names item `id`: its loot tables.
    pub fn naming_item(&self, id: &str) -> Vec<String> {
        self.of(LOOT_TABLES)
            .filter(|(_, t)| {
                t.get("bands")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .any(|b| {
                        b.get("pools")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .any(|p| {
                                p.get("items")
                                    .and_then(Value::as_array)
                                    .into_iter()
                                    .flatten()
                                    .any(|i| i.as_str() == Some(id))
                            })
                    })
            })
            .map(|(t, _)| format!("loot table {t}"))
            .collect()
    }

    /// Takes items away. One that the package's loot tables name stays, unless `anyway`.
    pub fn remove_items(&mut self, ids: &[String], anyway: bool) -> Result<(), String> {
        for id in ids {
            self.item(id)?;
            let naming = self.naming_item(id);
            if !anyway && !naming.is_empty() {
                return Err(format!("{} name {id}", naming.join(", ")));
            }
        }
        for id in ids {
            self.set_record(ITEMS, id, None)?;
        }
        Ok(())
    }

    /// Whether item `id`, as the package names it, is there among the packages read.
    pub fn knows_item(&mut self, id: &str) -> bool {
        // Another package's can only be checked once the packages are read.
        self.named(ITEMS, id).is_some() || self.set().is_none() && id.contains(':')
    }

    /// The package's own loot tables, by id.
    pub fn loot_tables_own(&self) -> Vec<(String, String)> {
        self.of(LOOT_TABLES)
            .map(|(id, t)| {
                (
                    id.to_string(),
                    t.get("name").and_then(Value::as_str).unwrap_or(id).to_string(),
                )
            })
            .collect()
    }

    /// Sets loot table `id` to `table`, checked first. A table names the package's items by id and
    /// others' as `<package>:<id>`.
    pub fn put_loot_table(&mut self, id: &str, table: &Map<String, Value>) -> Result<(), String> {
        let mut unknown = Vec::new();
        for item in table
            .get("bands")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .flat_map(|b| {
                b.get("pools")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
            })
            .flat_map(|p| {
                p.get("items")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
            })
            .filter_map(|i| i.as_str().map(str::to_string))
        {
            if !self.knows_item(&item) {
                unknown.push(item);
            }
        }
        let problems = loot_table_problems(table, &|i| !unknown.iter().any(|u| u == i));
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        self.set_record(LOOT_TABLES, id, Some(table.clone()))
    }

    /// Takes loot table `id` away.
    pub fn remove_loot_table(&mut self, id: &str) -> Result<(), String> {
        if self.get(LOOT_TABLES, id).is_none() {
            return Err(format!("there's no loot table {id}"));
        }
        self.set_record(LOOT_TABLES, id, None)
    }
}
