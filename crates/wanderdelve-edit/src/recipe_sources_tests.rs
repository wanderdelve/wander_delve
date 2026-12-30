use serde_json::{Value, json};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use super::*;
use crate::Editing;
use crate::testing::fields;

/// A World with a zone of levels 4 to 6, "vale", a thousand feet square, the professions
/// herbalism, skinning, fishing and brewing, and the Land records in `land`, each with its kind.
pub(crate) fn world(land: &[(&str, Value)]) -> (tempfile::TempDir, Editing) {
    world_with(land, &[])
}

/// The same, with the items in `items` besides, each by its id in a folder.
fn world_with(land: &[(&str, Value)], items: &[(&str, Value)]) -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut put = |kind: &str, id: &str, r: Value| {
        let mut r = fields(r);
        // An item in a folder says only its own part.
        r.insert("id".into(), json!(id.rsplit('/').next()));
        package.records.insert(kind, id, r).unwrap();
    };
    let listed =
        json!({"herbalism": "herbalism", "skinning": "skinning", "fishing": "fishing", "brewing": "brewing"});
    let settings = json!({"name": "Hills", "professions": listed});
    put("world", "settings", settings);
    for id in [
        "sage", "hide", "vial", "fang", "brew", "tonic", "ale", "trout", "still",
    ] {
        let mut name = id.to_string();
        name[..1].make_ascii_uppercase();
        put("items", &format!("goods/{id}"), json!({"name": name}));
    }
    put(
        "items",
        "goods/crate",
        json!({"name": "Crate", "makes": {"item": "goods/still"}}),
    );
    for (id, item) in items {
        put("items", id, item.clone());
    }
    let wolf = json!({"name": "Wolf", "skinnable": true,
        "loot": {"items": [{"item": "goods/fang", "chance": 0.5}]}});
    put("creatures", "wolf", wolf);
    put("npcs", "trader", json!({"name": "Trader"}));
    let loot = |item: &str| json!([{"item": format!("goods/{item}")}]);
    let nodes = json!([{"id": "sage", "name": "Sage", "level": 4, "loot": loot("sage")}]);
    put(
        "professions",
        "herbalism",
        json!({"name": "Herbalism", "gathers": {"from": "node"}, "nodes": nodes}),
    );
    put(
        "professions",
        "skinning",
        json!({"name": "Skinning", "gathers": {"from": "corpse"}, "corpses": [{"id": "hide", "loot": loot("hide")}]}),
    );
    put(
        "professions",
        "fishing",
        json!({"name": "Fishing", "gathers": {"from": "water"},
            "catches": [{"id": "trout", "item": "goods/trout", "waters": ["river"]}]}),
    );
    let use_of = |items: &[&str]| -> Value {
        items
            .iter()
            .map(|i| json!({"item": format!("goods/{i}"), "count": 1}))
            .collect()
    };
    let makes = |i: &str| json!({"item": format!("goods/{i}"), "count": 1});
    let recipes = json!([
        {"id": "brew", "learn": 20, "gray": 60, "cost": 10, "reagents": use_of(&["sage", "vial"]), "makes": makes("brew")},
        {"id": "tonic", "name": "Strong Tonic", "learn": 20, "gray": 60, "reagents": use_of(&["brew"]),
            "tool": "goods/still", "makes": makes("tonic")},
        {"id": "ale", "learn": 1, "gray": 40, "reagents": use_of(&["fang"]), "makes": makes("ale")},
        {"id": "spare", "learn": 1, "gray": 40, "ifNeeded": true, "reagents": use_of(&["vial"]), "makes": makes("brew")},
    ]);
    put(
        "professions",
        "brewing",
        json!({"name": "Brewing", "recipes": recipes}),
    );

    let mut own = Land::new("main").unwrap();
    own.ground.insert(0, 0, Chunk::flat(160));
    let mut put = |kind: &str, r: &Value| {
        let id = r["id"].as_str().unwrap();
        own.records.insert(kind, id, fields(r.clone())).unwrap();
    };
    let square = json!([[0, 0], [1000, 0], [1000, 1000], [0, 1000]]);
    put(
        "zones",
        &json!({"id": "vale", "name": "Vale", "points": square, "levels": [4, 6]}),
    );
    for (kind, r) in land {
        put(kind, r);
    }
    package.lands.insert("main".into(), own);
    package.write(dir.path()).unwrap();
    let mut e = Editing::open(dir.path(), None).unwrap();
    let packages = tempfile::tempdir().unwrap();
    e.read_biomes(&[packages.path().to_path_buf()]).unwrap();
    (dir, e)
}

pub(crate) fn trader(sells: &[&str]) -> (&'static str, Value) {
    let sells: Vec<String> = sells.iter().map(|i| format!("goods/{i}")).collect();
    (
        "spawns",
        json!({"id": "trader1", "npc": "trader", "at": [100, null, 100], "vendor": {"sells": sells}}),
    )
}

pub(crate) fn wolf(k: usize, levels: [i64; 2]) -> (&'static str, Value) {
    let at = json!([100 + k * 10, null, 200]);
    (
        "spawns",
        json!({"id": format!("wolf{k:04}"), "creature": "wolf", "at": at, "levels": levels}),
    )
}

pub(crate) fn point(k: usize) -> (&'static str, Value) {
    let at = json!([100 + k * 10, 300]);
    (
        "gathering-points",
        json!({"id": format!("sage{k:04}"), "profession": "herbalism", "at": at}),
    )
}

fn reports(e: &Editing) -> Vec<RecipeReport> {
    recipe_report(&e.world_as_edited().unwrap())
}

fn recipe<'a>(all: &'a [RecipeReport], id: &str) -> &'a RecipeReport {
    all.iter().find(|r| r.recipe == id).unwrap()
}

#[test]
fn a_recipe_works_when_everything_it_uses_comes_from_somewhere() {
    let mut land = vec![trader(&["vial", "crate"])];
    land.extend((0..13).map(point));
    let (_dir, e) = world(&land);
    let all = reports(&e);
    assert_eq!(all.len(), 4, "those left out too");
    let brew = recipe(&all, "brew");
    assert!(brew.works && brew.learnable && brew.counts(), "{brew:?}");
    assert_eq!((brew.name.as_str(), brew.level), ("Brew", 4));
    let [sage, vial] = &brew.ingredients[..] else {
        panic!("two things")
    };
    assert_eq!(sage.tier, Some(Tier::Common), "13 points");
    let from = &sage.sources[0];
    assert_eq!(
        (from.kind, from.text.as_str()),
        ("node", "gathered from Sage (Herbalism)")
    );
    assert_eq!(from.levels, Some([4, 6]));
    assert!((from.near.unwrap() - 13.0).abs() < 1e-9);
    assert_eq!(
        (vial.tier, vial.sources[0].text.as_str()),
        (None, "sold by Trader")
    );

    let tonic = recipe(&all, "tonic");
    assert_eq!(tonic.name, "Strong Tonic");
    assert!(
        tonic.works && !tonic.learnable && !tonic.counts(),
        "nothing teaches it"
    );
    let still = tonic.ingredients.last().unwrap();
    assert!(still.tool && still.works);
    assert_eq!(still.sources[0].text, "from opening Crate");

    let spare = recipe(&all, "spare");
    assert!(!spare.works && spare.missing.is_empty());
    assert_eq!(
        spare.left.as_deref(),
        Some("only if needed, and something else gives Brew")
    );
}

#[test]
fn an_item_that_teaches_a_recipe_makes_it_learnable() {
    let scroll = json!({"name": "Scroll", "teaches": "brewing/tonic"});
    let (_dir, e) = world_with(&[trader(&["vial", "crate"])], &[("goods/scroll", scroll)]);
    assert!(recipe(&reports(&e), "tonic").learnable);
}

#[test]
fn whats_missing_says_why_and_whats_made_waits_on_it() {
    let (_dir, e) = world(&[trader(&["vial"])]);
    let all = reports(&e);
    assert_eq!(recipe(&all, "brew").missing, ["Sage: no points spawn Sage"]);
    assert_eq!(recipe(&all, "ale").missing, ["Fang: Wolf isn't placed"]);
    // With no sage, the spare is needed, and gives the brew.
    assert!(recipe(&all, "spare").works);
    let tonic = recipe(&all, "tonic");
    assert_eq!(tonic.missing, ["Still: nothing gives it"], "nobody sells crates");
    assert!(tonic.ingredients[0].works);

    let (_dir, e) = world(&[]);
    let all = reports(&e);
    let why = &recipe(&all, "tonic").missing[0];
    assert!(why.contains("Brew: Brewing: Brew isn't there"), "{why}");
    let why = &recipe(&all, "spare").missing[0];
    assert!(
        why.starts_with("Vial: nothing gives it: no creature drops it"),
        "{why}"
    );
}

#[test]
fn a_drop_is_as_common_as_the_kills_near_the_recipes_level() {
    let ale = |wolves: Vec<(&str, Value)>| {
        let (_dir, e) = world(&wolves);
        let all = reports(&e);
        let i = recipe(&all, "ale").ingredients[0].clone();
        (i.tier, i.sources[0].near, recipe(&all, "ale").counts())
    };
    // Half of them drop one, so four are 2 a round of kills.
    assert_eq!(
        ale((0..4).map(|k| wolf(k, [1, 2])).collect()),
        (Some(Tier::Common), Some(2.0), true)
    );
    assert_eq!(
        ale(vec![wolf(0, [5, 5])]),
        (Some(Tier::Uncommon), Some(0.5), true)
    );
    // One of levels 3 to 10 is shared among the 8 of them, and only 3 to 6 are near.
    assert_eq!(
        ale(vec![wolf(0, [3, 10])]),
        (Some(Tier::Uncommon), Some(0.25), true)
    );
    assert_eq!(ale(vec![wolf(0, [4, 10])]).0, Some(Tier::Rare));
    assert_eq!(
        ale(vec![wolf(0, [30, 30])]),
        (Some(Tier::NoneNear), Some(0.0), false)
    );
}
