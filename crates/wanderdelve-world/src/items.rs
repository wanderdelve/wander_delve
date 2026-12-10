//! A world's items, templates and loot tables (worlds/items.go, loottables.go): the stock items the
//! game ships, which every world has after its own, as the collection "stock", the world's own
//! collections that world.json lists, and its professions' items as collections by the
//! profession's id. Loot tables are the stock ones with the world's loot-tables.json over them.

use std::collections::BTreeMap;

use serde::Deserialize;
use wanderdelve_rules::combat::{Class, item_class};
use wanderdelve_rules::items::{Item, Library, STOCK_COLLECTION, Template};

use crate::loot::LootTable;
use crate::source::Source;

const STOCK_ITEMS: &str = include_str!("../../../data/stock/items.json");
const STOCK_TEMPLATES: &str = include_str!("../../../data/stock/item-templates.json");
const STOCK_LOOT_TABLES: &str = include_str!("../../../data/stock/loot-tables.json");

#[derive(Deserialize, Default)]
#[serde(default)]
struct ItemsFile {
    items: Vec<Option<Item>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TemplatesFile {
    templates: Vec<Option<Template>>,
}

/// What a collection, or an item or template in one, can be called: `^[a-z0-9][a-z0-9_-]*$`.
pub fn collection_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// The stock collection's items, with their bare ids.
pub fn stock_items() -> Vec<Item> {
    let f: ItemsFile = serde_json::from_str(STOCK_ITEMS).expect("stock-items.json");
    f.items.into_iter().flatten().collect()
}

fn stock_templates() -> Vec<Template> {
    let f: TemplatesFile = serde_json::from_str(STOCK_TEMPLATES).expect("stock-item-templates.json");
    f.templates.into_iter().flatten().collect()
}

/// Items and templates a collection keeps: those with an id that can be one.
fn named<T>(list: Vec<Option<T>>, id: fn(&T) -> &str) -> Vec<T> {
    list.into_iter()
        .flatten()
        .filter(|t| collection_id(id(t)))
        .collect()
}

/// The world's items and templates, from the collection files world.json lists by id and the
/// professions' collections, alphabetically, and then the stock ones. It leaves out a collection
/// whose id or file it can't read, one with a profession's id, and items and templates with no id
/// (readItems).
pub(crate) fn read_items(
    source: &Source,
    item_collections: &BTreeMap<String, String>,
    template_collections: &BTreeMap<String, String>,
    professions: BTreeMap<String, Vec<Item>>,
) -> Library {
    let mut lib = Library::default();
    let mut collections: BTreeMap<String, Vec<Item>> = BTreeMap::new();
    for (id, path) in each_collection(item_collections) {
        if professions.contains_key(id) {
            tracing::warn!("worlds: skipping item collection {id}: a profession has that id");
            continue;
        }
        // A collection's items are records items/<file>/<id>, its file items/<file>.json.
        let Some(file) = path.strip_prefix("items/").and_then(|p| p.strip_suffix(".json")) else {
            tracing::warn!("worlds: skipping item collection {id}: its file, {path}, isn't in items/");
            continue;
        };
        let prefix = format!("{file}/");
        let items: Vec<Option<Item>> = source
            .records("items")
            .into_iter()
            .filter(|(i, _)| i.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('/')))
            .map(|(i, v)| match serde_json::from_value(v) {
                Ok(item) => Some(item),
                Err(e) => {
                    tracing::warn!("worlds: skipping item {i}: {e}");
                    None
                }
            })
            .collect();
        if items.is_empty() {
            tracing::warn!("worlds: skipping item collection {id}: there's no {path}");
            continue;
        }
        collections.insert(id.to_string(), named(items, |it| &it.id));
    }
    collections.extend(professions);
    for (id, list) in collections {
        lib.add_items(&id, list);
    }
    lib.add_items(STOCK_COLLECTION, stock_items());
    for (id, path) in each_collection(template_collections) {
        let read = source
            .asset(path)
            .map(|raw| serde_json::from_slice::<TemplatesFile>(&raw))
            .transpose();
        match read {
            Ok(Some(f)) => lib.add_templates(id, named(f.templates, |t| &t.id)),
            Ok(None) => tracing::warn!("worlds: skipping item template collection {id}: there's no {path}"),
            Err(e) => tracing::warn!("worlds: skipping item template collection {id}: {e}"),
        }
    }
    lib.add_templates(STOCK_COLLECTION, stock_templates());
    lib
}

/// A world's collections, by id, leaving out those whose id can't be one.
fn each_collection(collections: &BTreeMap<String, String>) -> impl Iterator<Item = (&str, &str)> {
    collections.iter().filter_map(|(id, path)| {
        if !collection_id(id) || id == STOCK_COLLECTION {
            tracing::warn!("worlds: skipping collection {id:?}: it can't be called that");
            return None;
        }
        Some((id.as_str(), path.as_str()))
    })
}

/// What's wrong with a loot table, or None.
fn problem(t: &LootTable) -> Option<String> {
    if t.id.is_empty() {
        return Some("it has no id".into());
    }
    if t.bands.is_empty() {
        return Some("it has no bands".into());
    }
    for b in &t.bands {
        if b.pools.iter().any(|p| p.items.is_empty()) {
            return Some(format!("a pool in its band from {} has no items", b.from));
        }
    }
    None
}

/// Puts a table's bands lowest first.
fn sort_bands(t: &mut LootTable) {
    t.bands.sort_by_key(|b| b.from);
}

/// The stock loot tables and the world's loot-tables.json over them, by id. One that isn't whole
/// is left out and logged (readLootTables).
pub(crate) fn read_loot_tables(source: &Source) -> BTreeMap<String, LootTable> {
    let stock: Vec<LootTable> = serde_json::from_str(STOCK_LOOT_TABLES).expect("stock-loot-tables.json");
    let own: Vec<LootTable> = source
        .records("loot-tables")
        .into_iter()
        .filter_map(|(id, v)| match serde_json::from_value(v) {
            Ok(t) => Some(t),
            Err(e) => {
                tracing::warn!("worlds: skipping loot table {id}: {e}");
                None
            }
        })
        .collect();
    let mut out = BTreeMap::new();
    for mut t in stock.into_iter().chain(own) {
        if let Some(p) = problem(&t) {
            tracing::warn!("worlds: skipping loot table {}: {p}", t.id.trim());
            continue;
        }
        sort_bands(&mut t);
        out.insert(t.id.clone(), t);
    }
    out
}

/// A placed object's own loot table, as its settings give it, with its items' full ids, or None
/// with a problem logged (lootTableOf's own table).
pub fn own_loot_table(object: &str, raw: &serde_json::Value, lib: &Library) -> Option<LootTable> {
    let mut own: LootTable = match serde_json::from_value(raw.clone()) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("worlds: object {object}'s loot table: {e}");
            return None;
        }
    };
    own.id = format!("object:{object}");
    if let Some(p) = problem(&own) {
        tracing::warn!("worlds: object {object}'s loot table: {p}");
        return None;
    }
    sort_bands(&mut own);
    for b in &mut own.bands {
        for p in &mut b.pools {
            for item in &mut p.items {
                *item = lib.item_id(item).to_string();
            }
        }
    }
    Some(own)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;

    #[test]
    fn says_what_a_collection_can_be_called() {
        assert!(collection_id("custom_items"));
        assert!(collection_id("a-1"));
        assert!(!collection_id("Custom"));
        assert!(!collection_id("-a"));
        assert!(!collection_id(""));
    }

    #[test]
    fn reads_the_worlds_items_over_the_stock_ones() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("world.json"), "{}").unwrap();
        std::fs::create_dir(dir.path().join("items")).unwrap();
        std::fs::write(
            dir.path().join("items/mine.json"),
            r#"{"items": [{"id": "oat-cake", "name": "Our Oat Cake"}, {"id": "Bad"}, null]}"#,
        )
        .unwrap();
        let files = Source::from(Files::open(dir.path()).unwrap());
        let mut collections = BTreeMap::new();
        collections.insert("mine".to_string(), "items/mine.json".to_string());
        collections.insert("stock".to_string(), "items/mine.json".to_string());
        let lib = read_items(&files, &collections, &BTreeMap::new(), BTreeMap::new());
        assert_eq!(
            lib.item("oat-cake").unwrap().name,
            "Our Oat Cake",
            "the world's own come first"
        );
        assert!(lib.item("stock/oat-cake").is_some());
        assert!(lib.item("mine/Bad").is_none());
        assert!(!lib.templates.is_empty(), "the stock templates");
        let tables = read_loot_tables(&files);
        assert!(tables["stock/crate"].band(1).is_some());
    }
}

/// What the items you can use carry, each as a class of its own as `item_classes` makes it, as
/// JSON, for what reads more of it than the game plays, such as how its ability looks: the
/// ability as item:<item id> and each status as item:<item id>:<its id>.
pub fn item_class_jsons(lib: &Library) -> Vec<serde_json::Value> {
    let mut ids: Vec<&String> = lib.items.keys().collect();
    ids.sort();
    let mut out = Vec::new();
    for id in ids {
        let it = &lib.items[id];
        let Some(r#use) = &it.r#use else { continue };
        let Ok(mut ability) = serde_json::from_str::<serde_json::Value>(r#use.get()) else {
            continue;
        };
        if !ability.is_object() {
            continue;
        }
        ability["id"] = wanderdelve_rules::combat::item_ability_id(id).into();
        let mut statuses: Vec<serde_json::Value> = it
            .statuses
            .as_ref()
            .and_then(|s| serde_json::from_str(s.get()).ok())
            .unwrap_or_default();
        for s in statuses.iter_mut().filter(|s| s.is_object()) {
            let own = s["id"].as_str().unwrap_or_default().to_string();
            s["id"] = format!("{}:{own}", wanderdelve_rules::combat::item_ability_id(id)).into();
        }
        out.push(serde_json::json!({
            "id": format!("{}{id}", wanderdelve_rules::combat::ITEM_CLASS_PREFIX),
            "abilities": [ability],
            "statuses": statuses,
        }));
    }
    out
}

/// What the items you can use carry, each as a class of its own, in a steady order. An item
/// whose `use` can't be read is left out.
pub fn item_classes(lib: &Library) -> Vec<Class> {
    let mut ids: Vec<&String> = lib.items.keys().collect();
    ids.sort();
    let mut out = Vec::new();
    for id in ids {
        let it = &lib.items[id];
        let Some(r#use) = &it.r#use else { continue };
        let statuses = it.statuses.as_ref().map_or("", |s| s.get());
        match item_class(id, r#use.get(), statuses) {
            Ok(c) => out.push(c),
            Err(e) => tracing::warn!("worlds: item {id}: {e}"),
        }
    }
    out
}

#[cfg(test)]
mod item_class_tests {
    use super::*;

    #[test]
    fn usable_items_carry_their_abilities_as_classes() {
        let mut lib = Library::default();
        lib.add_items(STOCK_COLLECTION, stock_items());
        let classes = item_classes(&lib);
        let cake = classes
            .iter()
            .find(|c| c.id == "items/stock/oat-cake")
            .expect("the oat cake's class");
        assert!(cake.ability("item:stock/oat-cake").is_some());
        assert!(classes.iter().all(|c| c.abilities.len() == 1), "one ability each");
    }
}
