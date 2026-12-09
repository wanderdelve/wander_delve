//! questobjects_test.go's, questitems_test.go's and questacts_test.go's tests: using placed
//! objects and a quest's own pools for its objectives, items that drop only for those on a quest,
//! and acts at creatures.

use serde_json::json;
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
        {"id": "ears0001", "name": "Goblin Ears", "giver": "hols",
         "objectives": [{"id": "a", "bring": "pelt0001", "count": 1,
                         "drops": [{"creature": "gobl0001", "chance": 1}]}]},
        {"id": "zapp0001", "name": "Shock It", "giver": "hols",
         "objectives": [{"id": "a", "count": 1, "text": "Zap a goblin",
                         "act": [{"ability": "zap", "creature": "gobl0001"}]}]}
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
