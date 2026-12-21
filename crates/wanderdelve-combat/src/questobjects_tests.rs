//! questobjects_test.go's, questitems_test.go's and questacts_test.go's tests: using placed
//! objects and a quest's own pools for its objectives, items that drop only for those on a quest,
//! and acts at creatures.

use serde_json::json;
use wanderdelve_world::areas::Area;
use wanderdelve_world::quests::{Quest, QuestObject, Quests, pool_objects};

use crate::lore_tests::{HOLS, MEAN, give, quest, quester_in, quests, stand_by, talk_to, world};

fn more_quests() -> Vec<Quest> {
    let list = json!([
        {"id": "well0001", "name": "Bless the Well", "giver": "hols",
         "objectives": [{"id": "a", "use": "well0001", "text": "Bless the well", "time": 2}]},
        {"id": "herb0001", "name": "Herbs", "giver": "hols",
         "objectPools": [{"id": "herbs", "type": "herb", "show": 1,
                          "spots": [{"at": [900, 900]}, {"at": [910, 900]}]}],
         "objectives": [{"id": "a", "use": "pool:herbs", "count": 2, "text": "Pick herbs"}]},
        {"id": "maps0001", "name": "Here and There", "giver": "hols",
         "objectPools": [{"id": "reeds", "type": "herb", "spots": [{"at": [800, 800]}]}],
         "objectives": [{"id": "a", "use": "well0001", "text": "Bless the well", "mapAreas": ["hill0001"]},
                        {"id": "b", "use": "pool:reeds", "text": "Pick reeds",
                         "mapAreas": ["pool:reeds", [[1, 2], [3, 4], [5, 0]], "gone0001", "pool:gone"]}]},
        {"id": "ears0001", "name": "Goblin Ears", "giver": "hols",
         "objectives": [{"id": "a", "bring": "pelt0001", "count": 1,
                         "drops": [{"creature": "gobl0001", "chance": 1}]}]},
        {"id": "furs0001", "name": "Furs", "giver": "hols",
         "objectives": [{"id": "a", "bring": "pelt0001", "count": 3}]},
        {"id": "zapp0001", "name": "Shock It", "giver": "hols",
         "objectives": [{"id": "a", "count": 1, "text": "Zap a goblin",
                         "act": [{"ability": "zap", "creature": "gobl0001"}]}]},
        {"id": "camp0001", "name": "The Goblin Camp", "giver": "hols",
         "objectives": [{"id": "a", "kill": "gobl0001", "area": "camp0001"},
                        {"id": "b", "bring": "pelt0001", "count": 1,
                         "drops": [{"creature": "gobl0001", "area": "camp0001", "chance": 1}]}]},
        {"id": "hill0002", "name": "The Goblins on the Hill", "giver": "hols",
         "objectives": [{"id": "a", "kill": "gobl0001", "area": "hill0001"},
                        {"id": "b", "bring": "pelt0001", "count": 1,
                         "drops": [{"creature": "gobl0001", "area": "hill0001", "chance": 1}]}]}
    ]);
    serde_json::from_value::<Vec<Quest>>(list)
        .unwrap()
        .into_iter()
        .map(|mut q| {
            q.continent = "main".into();
            q
        })
        .collect()
}

fn well() -> QuestObject {
    QuestObject {
        id: "well0001".into(),
        r#type: "well".into(),
        x: 210.0,
        z: 210.0,
        edge: 2.0,
        ..QuestObject::default()
    }
}

/// The mage, with the well quest and the others above on Hollis.
fn objects_quester() -> (crate::harness::Fight, i64) {
    let mut w = world();
    let mut all = quests();
    all.extend(more_quests());
    let mut objects = vec![well()];
    for q in &all {
        objects.extend(pool_objects(q, |_, _| 1.0));
    }
    w.quests = Quests::new(all);
    w.objects = [("main".to_string(), objects)].into();
    // Round where the goblin's placed, and not the hill.
    w.areas.get_mut("main").unwrap().push(Area {
        id: "camp0001".into(),
        points: vec![[780.0, 750.0], [820.0, 750.0], [820.0, 850.0], [780.0, 850.0]],
    });
    quester_in(w)
}

/// How far a player's got with a quest's objectives.
fn done(f: &crate::harness::Fight, p: i64, id: &str) -> i64 {
    let q = quest(f, p, id).expect("not on it");
    q.have
        .iter()
        .filter(|(k, _)| !k.starts_with("used:"))
        .map(|(_, n)| n)
        .sum()
}

fn take(f: &mut crate::harness::Fight, p: i64, id: &str) {
    talk_to(f, p, HOLS);
    f.cm.quest_accept(p, HOLS, "", "", id);
    assert!(quest(f, p, id).is_some(), "{id} wasn't taken");
}

#[test]
fn a_new_character_entering_is_told_of_an_object_that_gives_it_a_quest() {
    let mut w = world();
    let sign = QuestObject {
        id: "sign0001".into(),
        r#type: "sign".into(),
        x: 210.0,
        z: 210.0,
        ..QuestObject::default()
    };
    let given: Quest = serde_json::from_value(json!(
        {"id": "news0001", "name": "New Here", "giverObject": "sign0001", "turnIn": "hols",
         "objectives": []}
    ))
    .unwrap();
    w.quests = Quests::new(vec![Quest {
        continent: "main".into(),
        ..given
    }]);
    w.objects = [("main".to_string(), vec![sign.clone()])].into();
    let (mut f, p) = quester_in(w);
    f.heard(p, &[]);
    f.cm.greet_quests(p);
    let shown = f.heard(p, &["questObjects"]);
    let objects = &shown.last().expect("not told of the sign")["objects"];
    assert_eq!(objects[0]["key"], sign.key().as_str());
    assert_eq!(objects[0]["quests"][0]["id"], "news0001");
}

#[test]
fn using_an_object_takes_time_counts_and_uses_it_up() {
    let (mut f, p) = objects_quester();
    let key = well().key();
    assert!(!f.cm.usable_objects(p).contains_key(&key), "not before the quest");
    take(&mut f, p, "well0001");
    let shown = f.heard(p, &["questObjects"]);
    let objects = &shown.last().expect("no questObjects")["objects"];
    assert_eq!(objects[0]["key"], key.as_str());
    assert_eq!(objects[0]["reach"], 17.0, "use reach past its edge");
    // Hollis stands at (200, 200), 14 ft from the well: near enough.
    assert!(f.cm.use_object(p, &key));
    let using = f.heard(p, &["objectUsing"]);
    assert_eq!(using[0]["label"], "Bless the well");
    assert_eq!(using[0]["time"], 2.0);
    f.pass(1.0);
    assert_eq!(done(&f, p, "well0001"), 0, "not yet");
    f.pass(1.5);
    let q = quest(&f, p, "well0001").unwrap();
    assert_eq!(done(&f, p, "well0001"), 1);
    assert_eq!(q.have(&format!("used:{key}")), 1, "used up for it");
    assert!(f.cm.usable_objects(p).is_empty());
}

#[test]
fn moving_off_or_walking_away_stops_a_use() {
    let (mut f, p) = objects_quester();
    take(&mut f, p, "well0001");
    f.cm.get_mut(p).unwrap().body.at = [400.0, 0.0, 400.0];
    f.heard(p, &[]);
    f.cm.use_object(p, &well().key());
    let said: Vec<_> = f.heard(p, &["log"]).iter().map(|m| m["text"].clone()).collect();
    assert_eq!(said, ["You're too far away to use that."]);
    stand_by(&mut f, p, HOLS);
    f.cm.use_object(p, &well().key());
    f.cm.stop_using(p);
    f.pass(3.0);
    assert_eq!(done(&f, p, "well0001"), 0);
}

#[test]
fn a_pool_shows_some_of_its_objects_and_another_comes_as_one_is_used() {
    let (mut f, p) = objects_quester();
    take(&mut f, p, "herb0001");
    let first = f.cm.pooled_objects(p);
    assert_eq!(first.len(), 1, "show 1");
    let o = first[0].clone();
    f.cm.get_mut(p).unwrap().body.at = [o.x + 3.0, 0.0, o.z];
    f.heard(p, &[]);
    assert!(f.cm.use_object(p, &o.key()), "no time, so it's done at once");
    assert_eq!(done(&f, p, "herb0001"), 1);
    let next = f.cm.pooled_objects(p);
    assert_eq!(next.len(), 1);
    assert_ne!(next[0].key(), o.key(), "the other spot");
}

#[test]
fn a_creature_drops_a_quest_item_only_for_one_on_the_quest() {
    let (mut f, p) = objects_quester();
    assert!(f.cm.quest_drops(MEAN, p).is_empty());
    take(&mut f, p, "ears0001");
    let drops = f.cm.quest_drops(MEAN, p);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].item, "pelt0001");
    give(&mut f, p, "pelt0001", 1);
    assert!(f.cm.quest_drops(MEAN, p).is_empty(), "not once it has enough");
}

#[test]
fn a_creature_from_a_quests_area_counts_wherever_its_led_and_one_from_elsewhere_doesnt() {
    let (mut f, p) = objects_quester();
    take(&mut f, p, "camp0001");
    // Led off to the hill, it's still from the camp.
    f.cm.get_mut(MEAN).unwrap().body.at = [550.0, 0.0, 550.0];
    let drops = f.cm.quest_drops(MEAN, p);
    assert_eq!(drops.len(), 1, "what it drops");
    assert_eq!(drops[0].item, "pelt0001");
    f.cm.credit_quest_kill(MEAN, &[p]);
    assert_eq!(done(&f, p, "camp0001"), 1, "its kill");

    let (mut f, p) = objects_quester();
    take(&mut f, p, "hill0002");
    f.cm.get_mut(MEAN).unwrap().body.at = [550.0, 0.0, 550.0];
    assert!(f.cm.quest_drops(MEAN, p).is_empty(), "not from the hill");
    f.cm.credit_quest_kill(MEAN, &[p]);
    assert_eq!(done(&f, p, "hill0002"), 0, "not from the hill");
}

#[test]
fn casting_at_a_creature_counts_toward_an_act() {
    let (mut f, p) = objects_quester();
    take(&mut f, p, "zapp0001");
    let at = f.at(MEAN);
    f.cm.get_mut(p).unwrap().body.at = [at[0] + 10.0, 0.0, at[2]];
    f.heard(p, &[]);
    f.use_on(p, "zap", MEAN);
    f.tick();
    assert_eq!(done(&f, p, "zapp0001"), 1);
}

/// The lore library with a kit that makes a ring from it and two pelts, by a well.
fn with_kit(f: &mut crate::harness::Fight) {
    let mut l = crate::lore_tests::library();
    let kit = json!({"id": "kit00001", "name": "Kit", "quality": "common", "stack": 5,
        "makes": {"item": "ring0001", "uses": [{"item": "pelt0001", "count": 2}], "near": "well"}});
    l.add_items("test", vec![serde_json::from_value(kit).unwrap()]);
    f.cm.set_items(std::sync::Arc::new(l));
}

fn slot_of(f: &crate::harness::Fight, p: i64, item: &str) -> String {
    let b = f.cm.bags(p);
    let k = b
        .carried()
        .position(|e| e.as_ref().is_some_and(|e| e.item == item))
        .unwrap();
    format!("bag:{k}")
}

#[test]
fn an_item_makes_another_near_its_object_using_what_it_takes() {
    let (mut f, p) = objects_quester();
    with_kit(&mut f);
    give(&mut f, p, "kit00001", 1);
    give(&mut f, p, "pelt0001", 1);
    f.cm.get_mut(p).unwrap().body.at = [400.0, 0.0, 400.0];
    f.heard(p, &[]);
    let kit = slot_of(&f, p, "kit00001");
    f.cm.use_item(p, &kit, 0);
    stand_by(&mut f, p, HOLS);
    f.cm.use_item(p, &kit, 0);
    give(&mut f, p, "pelt0001", 1);
    f.cm.use_item(p, &kit, 0);
    let said: Vec<_> = f.heard(p, &["log"]).iter().map(|m| m["text"].clone()).collect();
    assert_eq!(said, ["You can't use that here.", "You need 2 Pelt."]);
    let b = f.cm.bags(p);
    assert_eq!(
        (
            b.holding("kit00001"),
            b.holding("pelt0001"),
            b.holding("ring0001")
        ),
        (0, 0, 1)
    );
    let shown = f.cm.shown_item(
        p,
        "bag:0",
        &wanderdelve_rules::items::Entry {
            item: "kit00001".into(),
            ..Default::default()
        },
    );
    assert!(shown.makes);
    assert_eq!(shown.use_text, "Makes Ring, using 2 Pelt.");
}

#[test]
fn bags_mark_what_quests_want_and_come_again_as_that_changes() {
    let (mut f, p) = objects_quester();
    give(&mut f, p, "pelt0001", 1);
    f.heard(p, &[]);
    take(&mut f, p, "ears0001");
    assert!(f.heard(p, &["inventory"]).is_empty(), "it has the one it needs");
    take(&mut f, p, "furs0001");
    let wanted = |m: &serde_json::Value| m["items"][0]["wanted"] == true;
    let sent = f.heard(p, &["inventory"]);
    assert!(sent.last().is_some_and(wanted), "it wants 3");
    give(&mut f, p, "pelt0001", 2);
    let sent = f.heard(p, &["inventory"]);
    assert!(sent.last().is_some_and(|m| !wanted(m)), "it has them all");
}

#[test]
fn the_quest_log_outlines_what_each_objective_not_yet_done_shows_on_the_map() {
    let (mut f, p) = objects_quester();
    take(&mut f, p, "maps0001");
    let areas = |f: &mut crate::harness::Fight| {
        let logs = f.heard(p, &["questLog"]);
        logs.last().expect("no quest log")["quests"][0]["map"]["areas"].clone()
    };
    let shown = areas(&mut f);
    assert_eq!(shown.as_array().unwrap().len(), 3, "{shown}");
    assert_eq!(
        shown[0],
        json!({"continent": "main", "points": [[500.0, 500.0], [600.0, 500.0], [600.0, 600.0], [500.0, 600.0]]})
    );
    // Round a pool's one spot, 30 ft out.
    assert_eq!(
        shown[1]["points"],
        json!([
            [770.0, 800.0],
            [778.8, 778.8],
            [800.0, 770.0],
            [821.2, 778.8],
            [830.0, 800.0],
            [821.2, 821.2],
            [800.0, 830.0],
            [778.8, 821.2]
        ])
    );
    assert_eq!(shown[2]["points"], json!([[1.0, 2.0], [3.0, 4.0], [5.0, 0.0]]));
    // The well blessed, its area goes and the reeds' stay.
    assert!(f.cm.use_object(p, &well().key()));
    assert_eq!(areas(&mut f).as_array().unwrap().len(), 2);
}
