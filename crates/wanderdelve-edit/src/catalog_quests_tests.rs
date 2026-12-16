use serde_json::{Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::{Manifest, Package};

use crate::catalog::Catalog;
use crate::catalog_items_tests::fields;
use crate::catalog_quests::{Known, chain_layout, quest_pay, quest_problems, with_kind};

/// A package with a Land holding an NPC, a field and a zone, and a dialogue asking about quest
/// "asked001".
fn package() -> (tempfile::TempDir, Catalog) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("vale", "Vale"));
    let dialogue = json!({"id": "talk0001", "start": "a", "lines": [{"id": "a", "when": [{"quest": "asked001", "is": "done"}]}]});
    package
        .records
        .insert("dialogues", "talk0001", fields(dialogue))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    for (kind, id, r) in [
        (
            "spawns",
            "farmer01",
            json!({"id": "farmer01", "npc": "farmfolk", "at": [0, 0, 0], "levels": 5}),
        ),
        (
            "regions",
            "field001",
            json!({"id": "field001", "points": [[0, 0], [10, 0], [10, 10]]}),
        ),
        ("zones", "vale0001", json!({"id": "vale0001"})),
    ] {
        land.records.insert(kind, id, fields(r)).unwrap();
    }
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let c = Catalog::open(dir.path()).unwrap();
    (dir, c)
}

#[test]
fn quests_are_added_changed_and_saved_on_their_land() {
    let (dir, mut c) = package();
    let id = c.add_quest("main", "Rats", "farmer01", "vale0001").unwrap();
    let problems = c.check_quest(&id).unwrap();
    assert_eq!(problems, ["it has no offer text", "it has no summary"]);
    c.change_quest(
        &id,
        &fields(json!({"text": {"offer": "Rats!", "summary": "Kill rats."}, "level": 12})),
    )
    .unwrap();
    assert!(c.check_quest(&id).unwrap().is_empty());
    assert!(c.change_quest(&id, &fields(json!({"objectives": []}))).is_err());

    let a = c.add_objective(&id, "reach").unwrap();
    let b = c.add_objective(&id, "talk").unwrap();
    assert_eq!((a.as_str(), b.as_str()), ("a", "b"));
    assert!(
        c.check_quest(&id)
            .unwrap()
            .iter()
            .any(|p| p == "objective a has no reach target")
    );
    c.put_objective(&id, &json!({"id": "a", "reach": "field001", "text": "Get there"}))
        .unwrap();
    c.put_objective(&id, &json!({"id": "b", "talk": "nobody01"}))
        .unwrap();
    assert_eq!(
        c.check_quest(&id).unwrap(),
        ["objective b's NPC nobody01 isn't here"]
    );
    c.move_objective(&id, "b", 0).unwrap();
    c.set_objective_kind(&id, "b", "kill").unwrap();
    let q = c.quest(&id).unwrap().1;
    assert_eq!(q["objectives"][0], json!({"id": "b", "kill": ""}));
    c.remove_objective(&id, "b").unwrap();
    c.save().unwrap();

    let saved =
        std::fs::read_to_string(dir.path().join(format!("lands/main/records/quests/{id}.json"))).unwrap();
    assert!(saved.contains("field001"));
    assert_eq!(
        c.pay_of_quest(&id).unwrap().xp,
        wanderdelve_rules::combat::quest_experience(12)
    );

    c.remove_quest(&id, false).unwrap();
    assert!(c.undo());
    assert!(c.quest(&id).is_ok(), "undone on the Land too");
}

#[test]
fn a_quest_something_names_stays() {
    let (_dir, mut c) = package();
    let first = c.add_quest("main", "First", "farmer01", "").unwrap();
    let then = c.add_quest("main", "Then", "farmer01", "").unwrap();
    c.change_quest(&then, &fields(json!({"after": [first]}))).unwrap();
    assert!(
        c.remove_quest(&first, false)
            .unwrap_err()
            .contains(&format!("quest {then}"))
    );
    let chain = c.quest_chain(None).unwrap();
    assert_eq!((chain.cards[&first].0, chain.cards[&then].0), (0, 1));
    c.change_quest(&then, &fields(json!({"next": first, "breadcrumbFor": first})))
        .unwrap();
    c.remove_quest(&first, true).unwrap();
    let (_, then) = c.quest(&then).unwrap();
    for k in ["after", "next", "breadcrumbFor"] {
        assert!(then.get(k).is_none(), "{k} names it still");
    }
}

#[test]
fn the_quest_checks_follow_the_old_editor() {
    let known = Known {
        creatures: Some(["rat".to_string()].into()),
        spawned: Some([("rat".to_string(), vec![(20, 22)])].into()),
        ..Default::default()
    };
    let q = json!({
        "name": "Rats", "level": 5, "giver": "x", "startItem": "y",
        "text": {"offer": "o", "summary": "s"},
        "objectives": [{"id": "a", "kill": "rat"}, {"id": "a", "use": "pool:none", "text": "t"}],
        "rewards": {"choice": [{"item": "z"}], "mail": {"from": "Mum"}},
    });
    let problems = quest_problems(&q, &known);
    for want in [
        "it has more than one giver",
        "an item starts it, so it needs someone to hand it in to",
        "objective a's creature rat is only at levels 20 to 22, more than 3 from the quest's level 5",
        "two objectives are a",
        "objective a uses a pool the quest hasn't got",
        "a choice of one reward: make it a plain reward",
        "its mailed reward needs who it's from and a subject",
    ] {
        assert!(problems.iter().any(|p| p == want), "{want} in {problems:?}");
    }
    assert_eq!(
        with_kind(&json!({"id": "c", "kill": "rat", "count": 3}), "standing").unwrap(),
        json!({"id": "c", "standing": "", "atLeast": "friendly"})
    );
    let pay = quest_pay(&json!({"level": 10, "cost": 5, "rewards": {"xpScale": 0.5}}));
    assert_eq!((pay.money, pay.xp * 2 - pay.worked_xp <= 1), (0, true));
    // A loop is broken where it's found, and a quest linking to nothing goes last.
    let looped = chain_layout(&[
        json!({"id": "a", "after": ["b"]}),
        json!({"id": "b", "after": ["a"]}),
    ]);
    assert_eq!(looped.links.len(), 2);
    let chain = chain_layout(&[
        json!({"id": "a"}),
        json!({"id": "b", "after": ["a"]}),
        json!({"id": "c"}),
    ]);
    assert_eq!(
        [chain.cards["a"].0, chain.cards["b"].0, chain.cards["c"].0],
        [0, 1, 2]
    );
    let _: Value = json!(chain);
}

#[test]
fn an_objectives_map_areas_follow_its_own_and_leave_those_set_by_hand() {
    let (_dir, mut c) = package();
    let id = c.add_quest("main", "Rats", "farmer01", "").unwrap();
    c.add_objective(&id, "reach").unwrap();
    let marks = |c: &mut Catalog, o: Value| {
        let mut c_o = o;
        c_o["id"] = json!("a");
        let (_, before) = c.quest(&id).unwrap();
        let mut q = before.clone();
        q.insert("objectives".into(), json!([c_o]));
        crate::catalog_quests::follow_map_areas(Some(&before), &mut q);
        q["objectives"][0]["mapAreas"].clone()
    };
    c.put_objective(&id, &json!({"id": "a", "reach": "field001", "text": "Go"}))
        .unwrap();
    assert_eq!(
        c.quest(&id).unwrap().1["objectives"][0]["mapAreas"],
        json!(["field001"])
    );
    let drawn = json!([[0, 0], [1, 0], [1, 1]]);
    let hand = json!(["field001", drawn, "byhand01"]);
    assert_eq!(
        marks(&mut c, json!({"reach": "other001", "mapAreas": hand})),
        json!([drawn, "byhand01", "other001"])
    );
    assert_eq!(
        marks(&mut c, json!({"reach": "field001"})),
        Value::Null,
        "taken off by hand"
    );
    assert_eq!(
        marks(
            &mut c,
            json!({"bring": "pelt", "drops": [{"creature": "wolf", "area": "woods001"}, {"pool": "p1"}]})
        ),
        json!(["woods001", "pool:p1"])
    );
    assert_eq!(marks(&mut c, json!({"use": "pool:p2"})), json!(["pool:p2"]));
    c.set_objective_kind(&id, "a", "talk").unwrap();
    assert!(c.quest(&id).unwrap().1["objectives"][0].get("mapAreas").is_none());
}

#[test]
fn a_save_that_fails_partway_can_be_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("vale", "Vale"));
    for land in ["east", "west"] {
        package.lands.insert(land.into(), Land::new(land).unwrap());
    }
    package.write(dir.path()).unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    for land in ["east", "west"] {
        let quest = fields(json!({"id": "quest001", "name": land}));
        c.set_land_record(land, "quests", "quest001", Some(quest))
            .unwrap();
    }
    // A file where the first Land's records go.
    let blocked = dir.path().join("lands/east/records");
    std::fs::remove_dir_all(&blocked).ok();
    std::fs::write(&blocked, "in the way").unwrap();
    assert!(c.save().is_err() && c.changed());
    std::fs::remove_file(&blocked).unwrap();
    c.save().unwrap();
    let saved = Package::read(dir.path()).unwrap();
    for land in ["east", "west"] {
        let quest = saved.lands[land].records.get("quests", "quest001").unwrap();
        assert_eq!(quest["name"], land);
    }
}
