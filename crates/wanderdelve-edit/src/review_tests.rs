use serde_json::json;
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use super::*;
use crate::testing::fields;

/// A Land of one flat chunk at 40 ft, with zone "vale" over its northwest, hubs "mill" in it and
/// "far" outside, a miller who sells a sword and trains cooking, and `units` and `quests`.
fn open(units: &[Value], quests: &[Value]) -> (tempfile::TempDir, Editing, Catalog) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut put = |kind: &str, id: &str, r: Value| {
        package.records.insert(kind, id, fields(r)).unwrap();
    };
    put("creatures", "wolf", json!({"name": "Wolf"}));
    put(
        "creatures",
        "dire",
        json!({"name": "Dire Wolf", "levels": [40, 50]}),
    );
    put("npcs", "miller", json!({"name": "Miller"}));
    let sword = json!({"name": "Sword", "slot": "mainHand", "weaponType": "sword"});
    put("items", "gear/sword", sword);
    put(
        "items",
        "hood",
        json!({"name": "Hood", "slot": "head", "armorType": "cloth"}),
    );
    put("items", "cloak", json!({"name": "Cloak", "slot": "back"}));
    put("items", "ring", json!({"name": "Ring", "slot": "finger"}));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(160));
    let mut put = |kind: &str, r: &Value| {
        let id = r["id"].as_str().unwrap();
        land.records.insert(kind, id, fields(r.clone())).unwrap();
    };
    let outline = json!([[0, 0], [2000, 0], [2000, 2000], [0, 2000]]);
    put("zones", &json!({"id": "vale", "name": "Vale", "points": outline}));
    put(
        "hubs",
        &json!({"id": "mill", "name": "Mill", "at": [500, 500], "levels": [3, 5], "goal": 1.0}),
    );
    put(
        "hubs",
        &json!({"id": "far", "name": "Far", "at": [3000, 500], "levels": [20, 30]}),
    );
    put(
        "spawns",
        &json!({"id": "miller1", "npc": "miller", "at": [600, null, 500], "levels": [5, 5],
        "vendor": {"sells": ["sword"]}, "trains": {"profession": "cooking"}}),
    );
    for u in units {
        put("spawns", u);
    }
    for q in quests {
        put("quests", q);
    }
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    let catalog = Catalog::open(dir.path()).unwrap();
    (dir, editing, catalog)
}

fn wolf(id: &str, levels: [i64; 2], x: f64, pack: &str) -> Value {
    json!({"id": id, "creature": "wolf", "at": [x, null, 500], "levels": levels, "pack": pack})
}

fn whys(found: &[Found]) -> Vec<(&str, &str)> {
    found.iter().map(|f| (f.id.as_str(), f.why.as_str())).collect()
}

#[test]
fn levels_of_experience_add_up_from_where_they_start() {
    assert_eq!(levels_xp(1.0, 1), to_next_level(1));
    assert_eq!(
        levels_xp(1.5, 5),
        (to_next_level(5) as f64 + to_next_level(6) as f64 / 2.0).round() as i64
    );
    assert_eq!(levels_xp(0.0, 5), 0);
    assert_eq!(
        (levels_text([3, 3]), levels_text([3, 5])),
        ("level 3".into(), "levels 3 to 5".into())
    );
}

#[test]
fn a_hub_counts_its_quests_and_whos_in_reach_and_falls_short_of_its_goal() {
    let quest = |id: &str| json!({"id": id, "name": id, "level": 4, "hub": "mill", "zone": "vale"});
    let (_dir, e, mut c) = open(&[], &[quest("one")]);
    let hubs = e.zone_hubs("vale", &mut c).unwrap();
    assert_eq!(hubs.len(), 1, "the one in the zone");
    let h = &hubs[0];
    assert_eq!((h.quests, h.xp), (1, quest_experience(4)));
    assert_eq!((h.goal, h.reach), (Some(to_next_level(3)), 400.0));
    assert_eq!((h.vendors, h.repairs), (1, 1), "swords wear out");
    assert!(h.trains.contains("cooking"));
    let found = hub_problems(&hubs);
    assert_eq!(whys(&found), [("mill", "short")]);
    assert_eq!(h.short(), Some(4));
    let goals = e.hub_goals("vale").unwrap();
    assert_eq!((goals[0].xp, goals[0].wanted), (h.xp, h.wanted));
    assert_eq!(
        (goals[0].vendors, goals[0].trains.len()),
        (0, 0),
        "not looked for"
    );
    assert_eq!(h.wanted, Some(5), "1,400 and a quarter more, at about 353 each");
    assert_eq!(found[0].fixes[0], "add about 4 quests for levels 3 to 5");

    let quests: Vec<Value> = ["a", "b", "c"].map(quest).into();
    let (_dir, e, mut c) = open(&[], &quests);
    assert_eq!(
        hub_problems(&e.zone_hubs("vale", &mut c).unwrap()),
        [],
        "over 75% of it"
    );
    let mut bare = hubs[0].clone();
    (bare.levels, bare.name) = (None, String::new());
    let found = hub_problems(&[bare]);
    assert_eq!(
        (found[0].why.as_str(), found[0].name.as_str()),
        ("nolevels", "an unnamed hub")
    );
}

#[test]
fn mobs_too_high_for_the_zone_are_grouped_by_kind_and_levels() {
    let units = [
        wolf("low", [1, 1], 100.0, ""),
        wolf("fits", [6, 7], 200.0, ""),
        wolf("high1", [8, 9], 300.0, ""),
        wolf("high2", [8, 9], 400.0, ""),
        wolf("outside", [60, 60], 3000.0, ""),
    ];
    let (_dir, mut e, mut c) = open(&units, &[]);
    let mobs = e.zone_mobs("vale").unwrap();
    let over: Vec<_> = mobs.iter().map(|m| (m.id.as_str(), m.over)).collect();
    assert_eq!(over.len(), 4);
    assert!(over.contains(&("low", Some(-4))) && over.contains(&("high1", Some(4))));
    let found = e.review("vale", &mut c).unwrap().mobs;
    assert_eq!(whys(&found), [("high1", "high")]);
    assert_eq!(found[0].name, "2 × Wolf");
    assert_eq!(found[0].say, "levels 8 to 9: 4 over the zone's highest, 5");
    assert_eq!(
        found[0].fixes,
        ["make them level 7, or move them to a zone that fits"]
    );
    let found = mob_problems(&mobs, None);
    assert_eq!(found[0].say, "it has no levels, so its 4 mobs can't be judged");
    assert_eq!(mob_problems(&[], None), []);
}

#[test]
fn a_pack_in_short_gaps_is_fine_and_one_with_a_long_gap_is_told() {
    let units = [
        wolf("a1", [3, 3], 100.0, "near"),
        wolf("a3", [3, 3], 500.0, "near"),
        wolf("a2", [3, 3], 300.0, "near"),
        wolf("b1", [3, 3], 100.0, "split"),
        wolf("b2", [3, 3], 200.0, "split"),
        wolf("b3", [3, 3], 500.0, "split"),
    ];
    let (_dir, mut e, mut c) = open(&units, &[]);
    let found = e.review("vale", &mut c).unwrap().mobs;
    assert_eq!(whys(&found), [("b3", "spread")]);
    assert_eq!(found[0].name, "pack split");
    assert!(found[0].say.contains("b3 is 300 ft from b2"), "{}", found[0].say);
}

#[test]
fn gear_no_quest_rewards_is_asked_for_a_group_at_a_time() {
    let rewards = json!({"items": [{"item": "sword"}, {"item": "ring"}, {"item": "lost"}],
        "choice": [{"item": "hood"}, {"item": "cloak"}]});
    let quest = json!({"id": "one", "name": "One", "level": 4, "zone": "vale", "rewards": rewards});
    let other = json!({"id": "two", "name": "Two", "level": 4, "zone": "far", "rewards": rewards});
    let (_dir, mut e, mut c) = open(&[], &[quest]);
    let found = e.review("vale", &mut c).unwrap().rewards;
    let groups: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        groups,
        ["cloth", "leather", "chain", "one-hand", "two-hand", "off hand"]
    );
    assert_eq!(
        found[0].say,
        "no quest in the zone rewards cloth shoulders, chest, wrists, hands, waist, legs, feet"
    );
    assert!(!found[3].say.contains("sword"));
    assert_eq!(found[5].say, "no quest in the zone rewards off hand shield, orb");
    let (_dir, mut e, mut c) = open(&[], &[other]);
    let found = e.review("vale", &mut c).unwrap().rewards;
    assert_eq!(found[3].say, "no quest in the zone rewards a cloak");
    let high = reward_problems(&BTreeSet::new(), Some([38, 45]));
    assert!(high.iter().any(|f| f.name == "plate"), "over level 40");
}

#[test]
fn secrets_that_break_their_rules_and_roads_in_trouble_are_the_zones_own() {
    let (_dir, mut e, mut c) = open(&[], &[]);
    let ok = e.review("vale", &mut c).unwrap();
    assert!(ok.paths.is_empty() && ok.secrets.is_empty() && !ok.is_fine());
    assert!(Review::default().is_fine());
    e.terrain().edit_all(|_, placed| {
        for (id, x) in [("chest1", 100.0), ("chest2", 3000.0)] {
            let chest = json!({"kind": "chest", "at": [x, 100.0], "turn": 0.0, "scale": 1.0, "id": id,
                "settings": {"id": id, "secret": true}});
            placed.add(serde_json::from_value(chest).unwrap()).unwrap();
        }
        Vec::new()
    });
    for z in [600.0, 3000.0] {
        let pins = vec![[600.0, z], [1400.0, z]];
        let way = crate::roads::RoadRoute {
            pins,
            ..Default::default()
        };
        e.route_road(&way).unwrap();
        let (at, radius, height) = ([1000.0, z], 60.0, 40.0);
        e.apply(&crate::ops::Op::Raise { at, radius, height }).unwrap();
    }
    let found = e.review("vale", &mut c).unwrap();
    assert_eq!(whys(&found.secrets), [("chest1", "secret")]);
    assert_eq!(
        (found.secrets[0].name.as_str(), found.secrets[0].at),
        ("chest", Some([100.0, 100.0]))
    );
    assert_eq!(found.paths.len(), 1);
    assert!(e.review("nowhere", &mut c).is_err());
}

#[test]
fn a_quest_that_opens_anothers_says_who_to_see() {
    let npc =
        |id: &str, name: &str, x: f64| json!({"id": id, "npc": "miller", "name": name, "at": [x, null, 500]});
    let units = [
        npc("bran", "Brannick", 700.0),
        npc("aubin", "Keeper Aubin of the Abbey", 900.0),
    ];
    let quest = |id: &str, giver: &str, after: &[&str], done: &str| {
        json!({"id": id, "name": id, "level": 4, "zone": "vale", "giver": giver, "after": after,
            "text": {"offer": "Go.", "done": done}})
    };
    let found = |done: &str, next: &str, turn_in: &str| {
        let mut first = quest("foxes", "bran", &[], done);
        if !turn_in.is_empty() {
            first["turnIn"] = json!(turn_in);
        }
        let (_dir, mut e, mut c) = open(&units, &[first, quest("wisps", next, &["foxes"], "")]);
        let mut found = e.review("vale", &mut c).unwrap().hubs;
        found.retain(|f| f.kind == "quest");
        found
    };
    let said = found("Six. You'll do, of course.", "aubin", "");
    assert_eq!(whys(&said), [("foxes", "sends")]);
    assert_eq!(
        said[0].say,
        "it opens wisps (wisps) from Keeper Aubin of the Abbey, but its `done` words don't name them"
    );
    assert_eq!(said[0].at, Some([900.0, 500.0]), "where they are");
    assert_eq!(found("Aubin wants a word, at the jetty.", "aubin", ""), []);
    assert_eq!(found("See the Keeper.", "aubin", ""), [], "a title will do");
    assert_eq!(found("Six.", "bran", ""), [], "they offer it themselves");
    assert_eq!(found("Six.", "aubin", "aubin"), [], "as does who takes it");
    assert_eq!(
        found("Six.", "nobody", ""),
        [],
        "a giver that isn't there is another check's"
    );

    // Only the last of those that open it has to: here "roots", which comes after "foxes".
    let quests = [
        quest("foxes", "bran", &[], "Six."),
        quest("roots", "bran", &["foxes"], "Five."),
        quest("wisps", "aubin", &["foxes", "roots"], ""),
    ];
    let (_dir, mut e, mut c) = open(&units, &quests);
    let mut found = e.review("vale", &mut c).unwrap().hubs;
    found.retain(|f| f.kind == "quest");
    assert_eq!(whys(&found), [("roots", "sends")]);
}

#[test]
fn mobs_reaching_under_or_over_the_zone_are_pointed_out_each_way() {
    let mob = |id: &str, levels: [i64; 2]| MobReview {
        id: id.into(),
        name: "Wolf".into(),
        levels,
        at: [0.0, 0.0],
        over: Some(levels[1] - 20),
        under: Some(10 - levels[0]),
    };
    let mobs = [
        mob("fits", [8, 22]),
        mob("low", [5, 12]),
        mob("high", [15, 25]),
        mob("both", [4, 30]),
    ];
    let found = mob_problems(&mobs, Some([10, 20]));
    assert_eq!(
        whys(&found),
        [
            ("both", "low"),
            ("low", "low"),
            ("both", "high"),
            ("high", "high")
        ]
    );
    let low = found.iter().find(|f| f.id == "low").unwrap();
    assert_eq!(low.say, "levels 5 to 12: 5 under the zone's lowest, 10");
    assert_eq!(
        low.fixes[0],
        "make it levels 8 to 12, or move it to a zone that fits"
    );
}

#[test]
fn a_mob_with_no_levels_is_judged_at_those_its_creature_suggests() {
    let units = [
        json!({"id": "plain", "creature": "wolf", "at": [600, null, 500]}),
        json!({"id": "dire", "creature": "dire", "at": [700, null, 500]}),
        json!({"id": "tamed", "creature": "dire", "at": [800, null, 500], "levels": [4, 5]}),
    ];
    let (_dir, mut e, mut c) = open(&units, &[]);
    let levels: Vec<_> = e
        .zone_mobs("vale")
        .unwrap()
        .into_iter()
        .map(|m| (m.id, m.levels))
        .collect();
    assert!(levels.contains(&("plain".into(), [1, 1])), "{levels:?}");
    assert!(levels.contains(&("dire".into(), [40, 50])), "{levels:?}");
    assert!(levels.contains(&("tamed".into(), [4, 5])), "{levels:?}");
    let found = e.review("vale", &mut c).unwrap().mobs;
    assert_eq!(whys(&found), [("dire", "high")]);
}
