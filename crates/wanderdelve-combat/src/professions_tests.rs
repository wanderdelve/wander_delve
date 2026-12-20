//! professions_test.go's, crafting_test.go's, breakdown_test.go's, inspiration_test.go's,
//! gathering_test.go's and fishing_test.go's tests, on a world of their own: the guard trains
//! smithing up to Journeyman, and the world has mining, skinning and fishing, which gather, and
//! herbalism.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;
use wanderdelve_rules::items::{Item, Library};
use wanderdelve_world::creatures::Trains;
use wanderdelve_world::gathering::{GatherPoint, Gathering, Pool, Station};
use wanderdelve_world::professions::Profession;
use wanderdelve_world::{Creature, Placed};

use crate::harness::Fight;
use crate::lore_tests::{give, npc, placing, quester_in, world};
use crate::professions::{INSPIRATION_EVERY, Known, ProfessionWorld};
use crate::time::secs;
use crate::{Held, StatusKey};

const GARD: i64 = -11;

fn professions() -> Vec<Profession> {
    let ranks = json!([
        {"name": "Apprentice", "max": 75, "level": 1, "cost": 10},
        {"name": "Journeyman", "max": 150, "level": 10, "cost": 100},
        {"name": "Expert", "max": 225, "level": 20, "cost": 1000}
    ]);
    serde_json::from_value(json!([
        {"id": "smithing", "name": "Smithing", "kind": "primary", "ranks": ranks, "recipes": [
            {"id": "belt", "learn": 1, "gray": 31, "time": 2, "makes": {"item": "test/belt0001"},
             "reagents": [{"item": "test/ingt0001", "count": 2}]},
            {"id": "bracers", "learn": 1, "cost": 10},
            {"id": "mace", "name": "Iron Mace", "learn": 15, "cost": 50},
            {"id": "hammer", "learn": 20, "makes": {"item": "test/hamr0001"}},
            {"id": "nails", "learn": 1, "gray": 31, "makes": {"item": "test/nail0001", "count": 5},
             "reagents": [{"item": "test/ingt0001"}]},
            {"id": "plate", "learn": 1, "gray": 31, "makes": {"item": "test/belt0001"}, "tool": "test/tool0001",
             "station": "anvil", "reagents": [{"item": "test/ingt0001"}]},
            {"id": "salvage", "learn": 1, "breaksDown": [
                {"skill": 1, "qualities": ["uncommon"], "levels": [1, 20], "loot": [{"item": "test/dust0001", "count": [2, 2]}]}]},
            {"id": "muse", "learn": 1, "gray": 31, "inspiration": true, "makes": {"item": "test/gem0001"},
             "reagents": [{"item": "test/ingt0001"}]}
        ]},
        {"id": "mining", "name": "Mining", "kind": "primary", "ranks": ranks,
         "gathers": {"from": "node", "tool": "test/pick0001"},
         "nodes": [{"id": "copper", "name": "Copper Vein", "skill": 1, "gray": 100, "object": "vein",
                    "loot": [{"item": "test/ore0001"}]},
                   {"id": "iron", "name": "Iron Vein", "skill": 50, "object": "vein", "loot": [{"item": "test/ore0001"}]}]},
        {"id": "skinning", "name": "Skinning", "kind": "secondary", "ranks": ranks, "gathers": {"from": "corpse"},
         "corpses": [{"id": "hides", "loot": [{"item": "test/hide0001"}]}]},
        {"id": "fishing", "name": "Fishing", "kind": "secondary", "ranks": ranks, "gathers": {"from": "water"},
         "catches": [{"id": "trout", "item": "test/fish0001", "waters": ["lake"]},
                     {"id": "eel", "item": "test/eel0001", "pool": "eels"}]},
        {"id": "herbalism", "name": "Herbalism", "kind": "primary", "ranks": ranks}
    ]))
    .unwrap()
}

fn library() -> Library {
    let mut l = crate::lore_tests::library();
    let it = |v| serde_json::from_value::<Item>(v).unwrap();
    let plain = |id: &str, name: &str| it(json!({"id": id, "name": name, "quality": "common", "stack": 20}));
    l.add_items(
        "test",
        vec![
            plain("belt0001", "Belt"),
            plain("hamr0001", "War Hammer"),
            plain("nail0001", "Nails"),
            plain("ingt0001", "Ingot"),
            plain("tool0001", "Smith's Hammer"),
            plain("dust0001", "Dust"),
            plain("gem0001", "Gem"),
            plain("ore0001", "Ore"),
            plain("hide0001", "Hide"),
            plain("fish0001", "Trout"),
            plain("eel0001", "Eel"),
            plain("pick0001", "Mining Pick"),
            it(
                json!({"id": "plan0001", "name": "Plans: War Hammer", "quality": "common", "stack": 5,
                      "teaches": "smithing/hammer"}),
            ),
            it(
                json!({"id": "pole0001", "name": "Fishing Pole", "quality": "common",
                      "gatherTool": {"profession": "fishing", "bonus": 5}}),
            ),
            it(
                json!({"id": "lure0001", "name": "Lure", "quality": "common", "stack": 20,
                      "boost": {"profession": "fishing", "skill": 25, "duration": 600}}),
            ),
            it(
                json!({"id": "boot0001", "name": "Green Boots", "quality": "uncommon", "itemLevel": 10,
                      "slot": "feet", "armorType": "cloth"}),
            ),
        ],
    );
    l
}

/// Two copper points far apart, an anvil by the guard, and an eel pool.
fn profession_world() -> ProfessionWorld {
    let point = |id: &str, at: [f64; 2]| GatherPoint {
        id: id.into(),
        profession: "mining".into(),
        at,
        nodes: vec!["copper".into()],
        ..GatherPoint::default()
    };
    ProfessionWorld {
        professions: professions()
            .into_iter()
            .map(|p| (p.id.clone(), Arc::new(p)))
            .collect(),
        gathering: [(
            "main".to_string(),
            Gathering {
                points: vec![
                    point("pnt00001", [120.0, 120.0]),
                    point("pnt00002", [3000.0, 3000.0]),
                ],
                ..Gathering::default()
            },
        )]
        .into(),
        stations: [(
            "main".to_string(),
            vec![Station {
                id: String::new(),
                tags: vec!["anvil".into()],
                x: 300.0,
                z: 220.0,
                edge: 2.0,
            }],
        )]
        .into(),
        pools: [(
            "main".to_string(),
            vec![Pool {
                profession: "fishing".into(),
                node: "eels".into(),
                x: 1000.0,
                z: 1030.0,
                edge: 5.0,
            }],
        )]
        .into(),
        ..ProfessionWorld::default()
    }
}

/// A level `level` mage with 1000 copper by the guard, who trains smithing to Journeyman, and
/// with the professions `has`.
fn trainee(level: i64, has: &[(&str, Known)]) -> (Fight, i64) {
    let (mut f, p) = quester_in(world());
    f.cm.set_items(Arc::new(library()));
    f.cm.set_profession_world(Arc::new(profession_world()));
    let mut gard: Placed = placing("gard", [300.0, 200.0]);
    gard.trains = Some(Trains {
        profession: "smithing".into(),
        up_to: "Journeyman".into(),
    });
    f.cm.add_placed(GARD, &gard, npc("guar0001", "Guard"), None);
    let known: BTreeMap<String, Known> = has.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    f.cm.set_professions(p, known);
    f.cm.loot.bags.get_mut(&p).unwrap().gold = 1000;
    if let Some(fi) = f.cm.get_mut(p).unwrap().fighter.as_mut() {
        fi.level = level;
    }
    f.cm.get_mut(p).unwrap().body.at = [305.0, 0.0, 200.0];
    f.heard(p, &[]);
    (f, p)
}

fn known(skill: i64, rank: &str, recipes: &[&str]) -> Known {
    Known {
        skill,
        rank: rank.into(),
        recipes: recipes.iter().map(|r| r.to_string()).collect(),
        ..Known::default()
    }
}

fn smith(skill: i64, recipes: &[&str]) -> (Fight, i64) {
    trainee(5, &[("smithing", known(skill, "Apprentice", recipes))])
}

fn open_training(f: &mut Fight, p: i64) {
    f.cm.talk(p, GARD);
    f.cm.talk_do(p, GARD, "train");
}

fn training(f: &mut Fight, p: i64) -> Value {
    f.heard(p, &["trainer"]).pop().expect("no training")
}

/// Each rank in a trainer message as "name known why".
fn ranks_of(m: &Value) -> Vec<String> {
    m["ranks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            format!(
                "{} {} {}",
                r["name"].as_str().unwrap(),
                r["known"],
                r["why"].as_str().unwrap()
            )
        })
        .collect()
}

fn last_log(f: &mut Fight, p: i64) -> String {
    let got = f.heard(p, &["log"]);
    let m = got.last().expect("something in the log");
    format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap())
}

fn skill(f: &Fight, p: i64, profession: &str) -> i64 {
    f.cm.crafter(p).unwrap().known[profession].skill
}

fn holding(f: &Fight, p: i64, item: &str) -> i64 {
    f.cm.bags(p).holding(item)
}

fn knack(f: &mut Fight, p: i64, profession: &str, skill: i64, speed: f64) {
    let def = serde_json::from_value(json!({"id": "knack",
        "effects": [{"type": "knack", "profession": profession, "skill": skill, "speed": speed}]}))
    .unwrap();
    let now = f.now();
    f.cm.add_status(
        p,
        StatusKey::new("knack", p),
        Held::new(Arc::new(def), "", None, now),
        now,
    );
}

#[test]
fn a_trainer_teaches_a_profession_with_its_starter_recipes() {
    let (mut f, p) = trainee(5, &[]);
    open_training(&mut f, p);
    let m = training(&mut f, p);
    assert_eq!(
        ranks_of(&m),
        ["Apprentice false ", "Journeyman false Learn Apprentice first."]
    );
    assert_eq!(m["skill"], 0);
    f.cm.train(p, GARD, "Apprentice", "");
    let shown = f.heard(p, &["professions"]).pop().expect("no professions sent");
    let s = &shown["professions"][0];
    assert_eq!(
        (&s["skill"], &s["max"], &s["rank"]),
        (&json!(1), &json!(75), &json!("Apprentice"))
    );
    assert_eq!(s["recipes"], json!(["belt", "muse", "nails", "plate", "salvage"]));
    assert_eq!(f.cm.bags(p).gold, 990);
    let saved = f.cm.state.professions_saved.last().unwrap().clone();
    assert_eq!(
        (saved.1.as_str(), saved.2.map(|k| k.skill)),
        ("smithing", Some(1))
    );
}

#[test]
fn the_next_rank_needs_skill_near_the_cap_and_the_level() {
    let (mut f, p) = smith(49, &["belt"]);
    open_training(&mut f, p);
    assert_eq!(
        ranks_of(&training(&mut f, p))[1],
        "Journeyman false Needs 50 skill."
    );
    f.cm.train(p, GARD, "Journeyman", "");
    assert_eq!(last_log(&mut f, p), "error: Needs 50 skill.");
    f.cm.set_professions(
        p,
        [("smithing".to_string(), known(50, "Apprentice", &["belt"]))].into(),
    );
    f.cm.train(p, GARD, "Journeyman", "");
    assert_eq!(last_log(&mut f, p), "error: Needs level 10.");
    f.cm.train(p, GARD, "Expert", "");
    assert_eq!(last_log(&mut f, p), "error: They don't teach that.");
}

#[test]
fn a_trainer_says_what_kind_of_thing_is_in_the_way() {
    let (mut f, p) = smith(50, &["belt"]);
    open_training(&mut f, p);
    let m = training(&mut f, p);
    let blocked: Vec<_> = m["ranks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["blockedBy"].clone())
        .collect();
    assert_eq!(blocked, [json!(""), json!("level")]);
    let recipes: Vec<_> = m["recipes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            format!(
                "{} {}",
                r["name"].as_str().unwrap(),
                r["blockedBy"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(recipes, ["bracers ", "Iron Mace "]);
    f.cm.loot.bags.get_mut(&p).unwrap().gold = 5;
    f.cm.set_professions(
        p,
        [("smithing".to_string(), known(10, "Apprentice", &["belt"]))].into(),
    );
    open_training(&mut f, p);
    let m = training(&mut f, p);
    assert_eq!(m["recipes"][0]["blockedBy"], "cost");
    assert_eq!(m["recipes"][1]["blockedBy"], "skill");
}

#[test]
fn two_primary_professions_at_most() {
    let (mut f, p) = trainee(
        5,
        &[
            ("mining", known(1, "Apprentice", &[])),
            ("herbalism", known(1, "Apprentice", &[])),
            ("fishing", known(1, "Apprentice", &[])),
        ],
    );
    open_training(&mut f, p);
    f.cm.train(p, GARD, "Apprentice", "");
    assert_eq!(
        last_log(&mut f, p),
        "error: You can have 2 primary professions. Unlearn one first."
    );
    f.cm.unlearn(p, "herbalism");
    f.cm.train(p, GARD, "Apprentice", "");
    assert_eq!(last_log(&mut f, p), "reply: You've learned Apprentice Smithing.");
}

#[test]
fn a_trainer_offers_its_training() {
    let (f, _) = trainee(5, &[]);
    let offers: Vec<_> =
        f.cm.talk_of(GARD)
            .unwrap()
            .offers
            .into_iter()
            .map(|o| (o.r#do, o.text))
            .collect();
    assert_eq!(
        offers,
        [("train".to_string(), "Train me in smithing.".to_string())]
    );
}

#[test]
fn unlearning_is_saved_and_needs_the_profession() {
    let (mut f, p) = smith(10, &["belt"]);
    f.cm.unlearn(p, "smithing");
    assert_eq!(last_log(&mut f, p), "reply: You've unlearned Smithing.");
    assert_eq!(f.cm.state.professions_saved.last().unwrap().2, None);
    f.cm.unlearn(p, "smithing");
    assert_eq!(last_log(&mut f, p), "error: You don't have that profession.");
}

#[test]
fn a_trainer_teaches_the_recipes_with_a_cost() {
    let (mut f, p) = smith(10, &["belt"]);
    open_training(&mut f, p);
    f.cm.train(p, GARD, "", "mace");
    assert_eq!(last_log(&mut f, p), "error: Needs 15 skill.");
    f.cm.train(p, GARD, "", "bracers");
    assert_eq!(last_log(&mut f, p), "reply: You've learned bracers.");
    assert_eq!(f.cm.bags(p).gold, 990);
    assert!(
        f.cm.crafter(p).unwrap().known["smithing"]
            .recipes
            .contains("bracers")
    );
    f.cm.train(p, GARD, "", "hammer");
    assert_eq!(last_log(&mut f, p), "error: They don't teach that.");
}

#[test]
fn a_recipe_item_teaches_its_recipe_and_is_used_up() {
    let (mut f, p) = smith(20, &["belt"]);
    give(&mut f, p, "test/plan0001", 2);
    let place = "bag:0";
    f.cm.use_item_at(p, place, 0);
    assert_eq!(last_log(&mut f, p), "reply: You've learned War Hammer.");
    assert_eq!(holding(&f, p, "test/plan0001"), 1);
    f.cm.use_item_at(p, place, 0);
    assert_eq!(last_log(&mut f, p), "error: You know it.");
    assert_eq!(holding(&f, p, "test/plan0001"), 1);
}

#[test]
fn a_recipe_item_needs_its_profession() {
    let (mut f, p) = trainee(5, &[]);
    give(&mut f, p, "test/plan0001", 1);
    f.cm.use_item_at(p, "bag:0", 0);
    assert_eq!(last_log(&mut f, p), "error: Needs Smithing.");
}

#[test]
fn a_knack_gives_skill_ahead_and_quicker_actions() {
    let (mut f, p) = smith(10, &["belt"]);
    knack(&mut f, p, "smithing", 10, 0.5);
    assert_eq!(f.cm.skill_in(p, "smithing"), 20);
    give(&mut f, p, "test/ingt0001", 2);
    f.cm.craft(p, "smithing/belt", 1, "");
    let bar = f.heard(p, &["objectUsing"]).pop().unwrap();
    assert_eq!(bar["time"], 1.0);
}

#[test]
fn the_crafting_window_lists_your_recipes_with_what_they_need() {
    let (mut f, p) = smith(10, &["belt", "plate"]);
    give(&mut f, p, "test/ingt0001", 5);
    f.cm.get_mut(p).unwrap().body.at = [800.0, 0.0, 800.0];
    f.cm.open_crafting(p, "smithing");
    let m = f.heard(p, &["crafting"]).pop().expect("no crafting");
    let belt = &m["recipes"][0];
    assert_eq!(
        (&belt["name"], &belt["color"], &belt["can"]),
        (&json!("Belt"), &json!("orange"), &json!(2))
    );
    assert_eq!(
        belt["reagents"][0],
        json!({"name": "Ingot", "icon": "", "count": 2, "have": 5})
    );
    let plate = &m["recipes"][1];
    assert_eq!(
        (
            &plate["tool"],
            &plate["toolHave"],
            &plate["station"],
            &plate["stationNear"]
        ),
        (
            &json!("Smith's Hammer"),
            &json!(false),
            &json!("anvil"),
            &json!(false)
        )
    );
}

#[test]
fn crafting_takes_its_time_uses_the_reagents_and_raises_the_skill() {
    let (mut f, p) = smith(10, &["belt"]);
    give(&mut f, p, "test/ingt0001", 5);
    f.cm.craft(p, "smithing/belt", 2, "");
    f.pass(1.0);
    assert_eq!(holding(&f, p, "test/belt0001"), 0);
    f.pass(1.2);
    assert_eq!(
        (holding(&f, p, "test/belt0001"), holding(&f, p, "test/ingt0001")),
        (1, 3)
    );
    assert_eq!(skill(&f, p, "smithing"), 11);
    f.pass(2.2);
    assert_eq!(
        (holding(&f, p, "test/belt0001"), holding(&f, p, "test/ingt0001")),
        (2, 1)
    );
    f.cm.craft(p, "smithing/belt", 1, "");
    assert_eq!(last_log(&mut f, p), "error: You need 2 Ingot.");
    f.cm.craft(p, "smithing/hammer", 1, "");
    assert_eq!(last_log(&mut f, p), "error: You don't know that recipe.");
}

#[test]
fn a_recipe_with_no_time_makes_them_all_at_once() {
    let (mut f, p) = smith(10, &["nails"]);
    give(&mut f, p, "test/ingt0001", 3);
    f.cm.craft(p, "smithing/nails", 3, "");
    assert_eq!(
        (holding(&f, p, "test/nail0001"), holding(&f, p, "test/ingt0001")),
        (15, 0)
    );
}

#[test]
fn crafting_needs_the_tool_and_station() {
    let (mut f, p) = smith(10, &["plate"]);
    give(&mut f, p, "test/ingt0001", 3);
    f.cm.get_mut(p).unwrap().body.at = [800.0, 0.0, 800.0];
    f.cm.craft(p, "smithing/plate", 1, "");
    assert_eq!(last_log(&mut f, p), "error: You need a Smith's Hammer.");
    give(&mut f, p, "test/tool0001", 1);
    f.cm.craft(p, "smithing/plate", 1, "");
    assert_eq!(last_log(&mut f, p), "error: You need to be near an anvil.");
    f.cm.get_mut(p).unwrap().body.at = [305.0, 0.0, 200.0];
    f.cm.craft(p, "smithing/plate", 1, "");
    assert_eq!(holding(&f, p, "test/belt0001"), 1);
}

#[test]
fn a_station_effect_counts_as_every_station() {
    let (mut f, p) = smith(10, &["plate"]);
    give(&mut f, p, "test/ingt0001", 1);
    give(&mut f, p, "test/tool0001", 1);
    f.cm.get_mut(p).unwrap().body.at = [800.0, 0.0, 800.0];
    let def = serde_json::from_value(json!({"id": "forge", "effects": [{"type": "station"}]})).unwrap();
    let now = f.now();
    f.cm.add_status(
        p,
        StatusKey::new("forge", p),
        Held::new(Arc::new(def), "", None, now),
        now,
    );
    f.cm.craft(p, "smithing/plate", 1, "");
    assert_eq!(holding(&f, p, "test/belt0001"), 1);
}

#[test]
fn the_skill_stops_at_the_ranks_most() {
    let (mut f, p) = smith(75, &["nails"]);
    give(&mut f, p, "test/ingt0001", 1);
    f.set_dice(0.0);
    f.cm.craft(p, "smithing/nails", 1, "");
    assert_eq!(skill(&f, p, "smithing"), 75);
}

#[test]
fn a_breakdown_turns_gear_into_materials() {
    let (mut f, p) = smith(10, &["salvage"]);
    give(&mut f, p, "test/boot0001", 1);
    f.cm.open_crafting(p, "smithing");
    let m = f.heard(p, &["crafting"]).pop().unwrap();
    let salvage = m["recipes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "salvage")
        .unwrap()
        .clone();
    assert_eq!(
        (&salvage["can"], &salvage["breaks"][0]["at"]),
        (&json!(1), &json!("bag:0"))
    );
    f.cm.craft(p, "smithing/salvage", 1, "bag:0");
    assert_eq!(
        (holding(&f, p, "test/boot0001"), holding(&f, p, "test/dust0001")),
        (0, 2)
    );
    f.cm.craft(p, "smithing/salvage", 1, "bag:0");
    assert_eq!(last_log(&mut f, p), "error: You can't break down Dust.");
    f.cm.craft(p, "smithing/salvage", 1, "bag:5");
    assert_eq!(last_log(&mut f, p), "error: There's nothing there to break down.");
}

#[test]
fn inspiration_comes_a_day_at_a_time_and_recipes_spend_it() {
    let (mut f, p) = smith(10, &["muse"]);
    f.cm.open_crafting(p, "smithing"); // starts its inspiration
    give(&mut f, p, "test/ingt0001", 5);
    f.cm.craft(p, "smithing/muse", 1, "");
    assert_eq!(holding(&f, p, "test/gem0001"), 1);
    f.cm.craft(p, "smithing/muse", 1, "");
    assert_eq!(
        last_log(&mut f, p),
        "error: You need a moment of inspiration. The next comes in 24 hours."
    );
    f.wait(secs(INSPIRATION_EVERY));
    f.cm.craft(p, "smithing/muse", 1, "");
    assert_eq!(holding(&f, p, "test/gem0001"), 2);
}

/// The key of the copper node up, and where it is: one of the two points has one.
fn copper(f: &Fight) -> (String, [f64; 3]) {
    let g = &f.cm.crafts.nodes.groups[0];
    let i = *g.up.keys().next().expect("a node up");
    let at = g.points[i].at;
    (format!("node:{}", g.points[i].id), [at[0] + 5.0, 0.0, at[1]])
}

/// A miner with a pick by the copper node up.
fn miner() -> (Fight, i64, String) {
    let (mut f, p) = trainee(5, &[("mining", known(10, "Apprentice", &[]))]);
    give(&mut f, p, "test/pick0001", 1);
    let (key, at) = copper(&f);
    f.cm.get_mut(p).unwrap().body.at = at;
    f.heard(p, &[]);
    (f, p, key)
}

#[test]
fn nodes_are_shared_gathered_once_each_and_come_back() {
    let (mut f, p, key) = miner();
    f.cm.send_nodes(p);
    let nodes = f.heard(p, &["nodes"]).pop().expect("no nodes");
    assert_eq!(nodes["nodes"][0]["key"], key.as_str());
    assert!(f.cm.use_object(p, &key));
    f.pass(1.6);
    assert_eq!(holding(&f, p, "test/ore0001"), 1);
    assert_eq!(skill(&f, p, "mining"), 11);
    assert_eq!(f.heard(p, &["nodes"]).pop().unwrap()["nodes"], json!([]));
    f.cm.use_object(p, &key);
    assert_eq!(last_log(&mut f, p), "error: There's nothing there to gather.");
    let q = f.enter(2, None, 5);
    f.cm.set_professions(q, [("mining".to_string(), known(10, "Apprentice", &[]))].into());
    give(&mut f, q, "test/pick0001", 1);
    f.cm.get_mut(q).unwrap().body.at = f.at(p);
    f.cm.use_object(q, &key);
    f.pass(1.6);
    assert_eq!(holding(&f, q, "test/ore0001"), 1);
    f.pass(61.0);
    assert!(f.cm.crafts.nodes.groups[0].up.is_empty());
    f.pass(601.0);
    assert_eq!(f.cm.crafts.nodes.groups[0].up.len(), 1);
}

#[test]
fn a_status_reveals_its_professions_nodes_as_far_as_it_reaches_and_no_farther() {
    let (mut f, p, _) = miner();
    let sense: wanderdelve_rules::combat::Status = serde_json::from_value(json!({
        "id": "sense", "name": "Sense", "kind": "buff",
        "effects": [{"type": "revealGathering", "profession": "mining", "radius": 600}]
    }))
    .unwrap();
    let vein = copper(&f).1;
    // How the vein's told from `ft` east of it: whether it's revealed, or None where it isn't told.
    let told = |f: &mut Fight, ft: f64| {
        f.cm.get_mut(p).unwrap().body.at = [vein[0] + ft, 0.0, vein[2]];
        f.cm.send_nodes(p);
        let nodes = f.heard(p, &["nodes"]).pop()?;
        let node = nodes["nodes"].get(0)?.clone();
        Some(node["revealed"] == json!(true))
    };
    assert_eq!(told(&mut f, 0.0), Some(false));
    assert!(!f.cm.reveals_nodes(p));
    let now = f.now();
    let held = Held::new(Arc::new(sense), "", None, now);
    f.cm.add_status(p, StatusKey::new("sense", p), held, now);
    let nodes = f.heard(p, &["nodes"]).pop().expect("told as it comes");
    assert_eq!(nodes["nodes"][0]["revealed"], true);
    assert!(f.cm.reveals_nodes(p));
    assert!(!told(&mut f, 700.0).unwrap_or(false), "past its reach");
    assert_eq!(told(&mut f, 500.0), Some(true));
}

#[test]
fn being_hurt_or_unskilled_stops_a_gather() {
    let (mut f, p, key) = miner();
    f.cm.use_object(p, &key);
    f.cm.get_mut(p).unwrap().health -= 10.0;
    f.pass(1.6);
    assert_eq!(holding(&f, p, "test/ore0001"), 0);
    assert!(f.cm.lore(p).using.is_none());
    let (mut f, p) = trainee(5, &[]);
    let (key, at) = copper(&f);
    f.cm.get_mut(p).unwrap().body.at = at;
    f.cm.use_object(p, &key);
    assert_eq!(
        last_log(&mut f, p),
        "error: You need Mining to gather from Copper Vein."
    );
}

#[test]
fn anyone_can_skin_a_body_once() {
    let (mut f, p) = trainee(5, &[("skinning", known(10, "Apprentice", &[]))]);
    let wolf = Arc::new(Creature {
        id: "wolf0001".into(),
        name: "Wolf".into(),
        skinnable: true,
        reaction: "neutral".into(),
        ..Creature::default()
    });
    f.cm.add_placed(-20, &placing("wolf", [310.0, 200.0]), wolf, None);
    assert!(f.cm.can_be_skinned(-20));
    let now = f.now();
    f.cm.harm(Some(p), -20, 1e6, &mut Default::default(), None, now);
    assert!(f.cm.get(-20).unwrap().body.dead);
    f.cm.use_object(p, "skin:-20");
    f.pass(1.6);
    assert_eq!(holding(&f, p, "test/hide0001"), 1);
    assert!(!f.cm.can_be_skinned(-20));
    f.cm.use_object(p, "skin:-20");
    assert_eq!(last_log(&mut f, p), "error: You can't skin that.");
}

/// Ground at 0 with a lake 5 ft deep north of z = 1020.
struct Shore;

impl NavGround for Shore {
    fn at(&self, _: f64, z: f64) -> Result<Option<Sample>> {
        let wet = z > 1020.0;
        Ok(Some(Sample {
            water: if wet { 5.0 } else { f64::NAN },
            water_type: if wet { "lake" } else { "" },
            ..Sample::default()
        }))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// A fisher with a pole on the shore at (1100, 1000), facing the lake.
fn fisher() -> (Fight, i64) {
    let (mut f, p) = trainee(5, &[("fishing", known(10, "Apprentice", &[]))]);
    f.cm.state.grounds.insert("main".into(), Arc::new(Shore));
    give(&mut f, p, "test/pole0001", 1);
    let u = f.cm.get_mut(p).unwrap();
    u.body.at = [1100.0, 0.0, 1000.0];
    u.body.yaw = 0.0;
    f.heard(p, &[]);
    (f, p)
}

#[test]
fn casting_a_line_catches_what_bites_if_you_reel_in_time() {
    let (mut f, p) = fisher();
    f.cm.use_item_at(p, "bag:0", 0);
    assert!(f.cm.fishing(p));
    f.cm.reel(p);
    assert_eq!(last_log(&mut f, p), "reply: You reel in too soon.");
    f.cm.use_item_at(p, "bag:0", 0);
    f.pass(12.0);
    assert_eq!(f.heard(p, &["fishing"]).pop().unwrap()["bite"], true);
    f.cm.reel(p);
    assert_eq!(holding(&f, p, "test/fish0001"), 1);
    assert_eq!(skill(&f, p, "fishing"), 11);
    f.cm.use_item_at(p, "bag:0", 0);
    f.pass(16.0);
    assert_eq!(last_log(&mut f, p), "reply: The fish got away.");
}

#[test]
fn a_lure_adds_skill_and_stopping_takes_the_line_in() {
    let (mut f, p) = fisher();
    give(&mut f, p, "test/lure0001", 2);
    f.cm.use_item_at(p, "bag:1", 0);
    assert_eq!(
        last_log(&mut f, p),
        "status: Lure adds 25 to your Fishing skill for 10 minutes."
    );
    assert_eq!(holding(&f, p, "test/lure0001"), 1);
    let pr = f.cm.crafts.world.professions["fishing"].clone();
    assert_eq!(f.cm.gather_skill(p, &pr), 10 + 5 + 25);
    f.cm.use_item_at(p, "bag:0", 0);
    f.cm.stop_fishing(p, "");
    assert!(!f.cm.fishing(p));
}

#[test]
fn you_cant_fish_on_dry_land_or_where_nothing_bites() {
    let (mut f, p) = fisher();
    f.cm.get_mut(p).unwrap().body.yaw = std::f64::consts::PI;
    f.cm.use_item_at(p, "bag:0", 0);
    assert_eq!(last_log(&mut f, p), "error: There's no water ahead to fish in.");
    let (mut f, p) = trainee(5, &[]);
    give(&mut f, p, "test/pole0001", 1);
    f.cm.use_item_at(p, "bag:0", 0);
    assert_eq!(last_log(&mut f, p), "error: You don't know Fishing.");
}
