use serde_json::json;

use super::*;
use crate::testing::{fields, flat, hills, opened};

/// A World up to level 30 with a wolf and a nameless creature placed, and one quest.
fn world() -> (tempfile::TempDir, Catalog, Facts) {
    let mut package = hills();
    let mut put = |kind: &str, id: &str, r| package.records.insert(kind, id, fields(r)).unwrap();
    put(
        "world",
        "settings",
        json!({"name": "Hills", "levelCap": 30, "continents": [{"key": "main"}]}),
    );
    put("creatures", "wolf", json!({"id": "wolf", "name": "Wolf"}));
    put("npcs", "miller", json!({"id": "miller", "name": "Miller"}));
    let mut land = flat(1);
    let mut put = |kind: &str, r: Value| {
        let id = r["id"].as_str().unwrap().to_string();
        land.records.insert(kind, &id, fields(r)).unwrap();
    };
    put(
        "spawns",
        json!({"id": "wolf0001", "creature": "wolf", "at": [10, null, 10]}),
    );
    put(
        "spawns",
        json!({"id": "miller01", "npc": "miller", "at": [20, null, 10]}),
    );
    put(
        "quests",
        json!({"id": "hunt", "name": "The hunt", "giver": "miller01",
        "turnIn": "miller01", "objectives": [{"id": "wolves", "kill": "wolf", "count": 1}]}),
    );
    let (dir, _) = opened(package, land);
    let empty = tempfile::tempdir().unwrap();
    let facts = Facts::of(&World::open_among(dir.path(), empty.path()).unwrap());
    let catalog = Catalog::open(dir.path()).unwrap();
    (dir, catalog, facts)
}

#[test]
fn facts_name_what_a_world_places_and_its_quests() {
    let (_dir, _, facts) = world();
    assert_eq!(facts.stock.level_cap, 30);
    let pair = |id: &str, name: &str| BTreeMap::from([(id.to_string(), name.to_string())]);
    assert_eq!(facts.placed, pair("wolf", "Wolf"), "no NPCs");
    assert_eq!(facts.quests, pair("hunt", "The hunt"));
}

#[test]
fn one_turned_on_leaves_the_others_its_template_covers_off() {
    let (_dir, mut c, facts) = world();
    c.achievement_stock("stock/level", false).unwrap();
    c.achievement_stock("stock/coin/10000", false).unwrap();
    c.achievement_stock_on("stock/level/20", &facts).unwrap();
    assert_eq!(
        c.achievement_file().unwrap()["off"],
        json!(["stock/coin/10000", "stock/level/10", "stock/level/30"])
    );
    c.achievement_stock_on("stock/coin/10000", &facts).unwrap();
    let all = c.achievements(&facts).unwrap();
    let off: Vec<_> = all["off"].as_array().unwrap().iter().map(|a| &a["id"]).collect();
    assert_eq!(off, ["stock/level/10", "stock/level/30"]);
}

#[test]
fn what_no_lands_place_and_quests_there_arent_are_problems() {
    let (_dir, mut c, facts) = world();
    let mut add = |name: &str, r: Value| {
        let mut r = fields(r);
        r.extend(fields(json!({"name": name, "text": "", "category": "General"})));
        c.put_achievement(None, &r).unwrap();
    };
    add("Fine", json!({"killEach": ["wolf"]}));
    add("Bears", json!({"kill": {"creature": "bear", "count": 1}}));
    add("Lost", json!({"questsDone": {"quests": ["hunt", "lost"]}}));
    let all = c.achievements(&facts).unwrap();
    let said: Vec<_> = all["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["text"])
        .collect();
    assert_eq!(said, ["no Land places bear", "no quest lost"]);
}
