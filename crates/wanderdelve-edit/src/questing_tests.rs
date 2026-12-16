use serde_json::json;
use wanderdelve_source::land::{Chunk, Land};

use super::*;
use crate::testing::{fields, hills, opened};

/// A flat Land with zone "vale", hubs "Mill" and "Ford" 1,000 ft apart in it, and a miller named
/// Ada placed by the mill.
pub(crate) fn open() -> (tempfile::TempDir, Editing) {
    let mut package = hills();
    let miller = fields(json!({"name": "Miller"}));
    package.records.insert("npcs", "miller", miller).unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(160));
    let mut put = |kind: &str, r: Value| {
        let id = r["id"].as_str().unwrap().to_string();
        land.records.insert(kind, &id, fields(r)).unwrap();
    };
    let square = json!([[0, 0], [2000, 0], [2000, 2000], [0, 2000]]);
    put("zones", json!({"id": "vale", "name": "Vale", "points": square}));
    put(
        "hubs",
        json!({"id": "mill", "name": "Mill", "type": "town", "at": [500, 500]}),
    );
    put(
        "hubs",
        json!({"id": "ford", "name": "Ford", "type": "town", "at": [1500, 500], "reach": 100}),
    );
    put(
        "spawns",
        json!({"id": "ada", "npc": "miller", "name": "Ada", "at": [600, null, 500], "levels": 5}),
    );
    opened(package, land)
}

fn change(e: &mut Editing, id: &str, r: Value) {
    e.change_note(id, Some(&fields(r))).unwrap();
}

fn plan(e: &mut Editing, id: &str) -> Protoquest {
    let plans = e.quest_plans("vale").unwrap();
    plans.quests.into_iter().find(|q| q.id == id).unwrap()
}

/// Each line's protoquests, by key.
fn lines(e: &mut Editing) -> Vec<Vec<String>> {
    e.quest_plans("vale")
        .unwrap()
        .lines
        .into_iter()
        .map(|l| l.quests)
        .collect()
}

#[test]
fn protoquests_move_in_and_between_lines() {
    let (_dir, mut e) = open();
    let line = e.add_quest_line("vale", "The flood").unwrap();
    let [a, b, c] = ["A", "B", "C"].map(|n| e.add_protoquest("vale", n, Some(&line)).unwrap());
    let loose = e.add_protoquest("vale", "Loose", None).unwrap();
    assert_eq!(lines(&mut e), [[a.clone(), b.clone(), c.clone()]]);
    assert_eq!(
        (plan(&mut e, &a).line, plan(&mut e, &loose).line),
        (Some(line.clone()), None)
    );

    e.put_in_line(&a, Some(&line), Some(2)).unwrap();
    assert_eq!(
        lines(&mut e),
        [[b.clone(), a.clone(), c.clone()]],
        "to where C was"
    );
    e.put_in_line(&c, Some(&line), Some(0)).unwrap();
    assert_eq!(lines(&mut e), [[c.clone(), b.clone(), a.clone()]]);
    e.put_in_line(&c, Some(&line), None).unwrap();
    assert_eq!(
        lines(&mut e),
        [[c.clone(), b.clone(), a.clone()]],
        "there already"
    );
    e.put_in_line(&loose, Some(&line), Some(99)).unwrap();
    assert_eq!(lines(&mut e)[0][3], loose);

    let other = e.add_quest_line("vale", "The fair").unwrap();
    e.put_in_line(&b, Some(&other), None).unwrap();
    assert_eq!(plan(&mut e, &b).line, Some(other.clone()));
    assert!(
        !lines(&mut e).iter().any(|l| l.contains(&b) && l.len() > 1),
        "out of the first"
    );
    e.put_in_line(&b, None, None).unwrap();
    assert_eq!(plan(&mut e, &b).line, None);
    assert!(plan(&mut e, &b).note.get("chain").is_none());
    assert!(e.put_in_line(&b, Some("nope"), None).is_err());
    assert!(e.put_in_line("nope", None, None).is_err());
    assert!(e.add_protoquest("vale", "D", Some("nope")).is_err() && e.add_quest_line("moor", "X").is_err());

    // One that names a line its list leaves out still comes at its end.
    change(&mut e, &format!("quests/{b}"), json!({ "chain": line }));
    assert_eq!(plan(&mut e, &b).line, Some(line.clone()));

    change(&mut e, &format!("quests/{a}"), json!({"after": [c, b]}));
    e.remove_protoquest(&c).unwrap();
    assert_eq!(plan(&mut e, &a).after, [b.as_str()]);
    assert!(!lines(&mut e).iter().flatten().any(|q| *q == c));
    e.remove_quest_line(&line).unwrap();
    assert_eq!((lines(&mut e).len(), plan(&mut e, &a).line), (1, None));
    assert!(e.remove_quest_line(&line).is_err() && e.remove_protoquest(&c).is_err());
}

#[test]
fn a_protoquest_goes_by_its_givers_hub() {
    let (_dir, mut e) = open();
    let id = e.add_protoquest("vale", "Flour", None).unwrap();
    assert_eq!((plan(&mut e, &id).at, plan(&mut e, &id).hub), (None, None));
    let note = format!("quests/{id}");
    let mut spot = |r: Value| {
        change(&mut e, &note, r);
        let p = plan(&mut e, &id);
        (p.at, p.hub, p.hand_in)
    };
    let mill = (Some([500.0, 500.0]), Some("mill".to_string()));
    assert_eq!(spot(json!({"giver": " ada "})), (mill.0, mill.1.clone(), None));
    assert_eq!(
        spot(json!({"giver": "Mill", "handIn": "ford"})),
        (mill.0, mill.1.clone(), Some("ford".into()))
    );
    assert_eq!(spot(json!({"handIn": "Ada"})).2, None, "the same hub");
    assert_eq!(
        spot(json!({"giver": "Nobody"})),
        (None, None, Some("mill".into()))
    );
    // One not placed yet, by the hub its plan names.
    let bo = e.add_npc_plan("vale", "Bo").unwrap();
    change(&mut e, &format!("npcs/{bo}"), json!({"hub": "ford"}));
    change(&mut e, &note, json!({"giver": "Bo"}));
    assert_eq!(plan(&mut e, &id).hub.as_deref(), Some("ford"));
    // Out of any hub's reach, where they stand.
    e.move_units(&["ada".into()], [0.0, 0.0, 1400.0], 0.0).unwrap();
    change(&mut e, &note, json!({"giver": "Ada", "handIn": null}));
    let p = plan(&mut e, &id);
    assert_eq!((p.at, p.hub), (Some([600.0, 1900.0]), None));
}

#[test]
fn a_quest_made_from_a_plan_has_its_id_and_what_the_plan_says() {
    let (_dir, mut e) = open();
    let id = e.add_protoquest("vale", "Flour", None).unwrap();
    let said = json!({"level": "14, or so", "giver": "Ada", "summary": "Grind it.", "after": ["x"]});
    change(&mut e, &format!("quests/{id}"), said);
    assert_eq!(
        (plan(&mut e, &id).level, plan(&mut e, &id).made),
        (Some(14), false)
    );
    let quest = e.make_quest(&id).unwrap();
    let expected = json!({"id": id, "name": "Flour", "level": 14, "zone": "vale", "giver": "ada",
        "text": {"summary": "Grind it."}, "objectives": []});
    assert_eq!(Value::Object(quest), expected);
    let p = plan(&mut e, &id);
    assert!(p.made && p.after == ["x"]);
    assert!(e.make_quest(&id).unwrap_err().contains("already"));
    assert!(e.make_quest("nope").is_err());
    // The quest goes on without its plan, which a line can still hold it by.
    e.remove_protoquest(&id).unwrap();
    assert!(e.quest_plans("vale").unwrap().quests.is_empty());
    let line = e.add_quest_line("vale", "The flood").unwrap();
    e.put_in_line(&id, Some(&line), None).unwrap();
    let p = plan(&mut e, &id);
    assert_eq!(
        (p.name.as_str(), p.level, p.hub.as_deref()),
        ("Flour", Some(14), Some("mill"))
    );
}

#[test]
fn a_planned_npc_is_placed_with_its_id_and_name() {
    let (_dir, mut e) = open();
    let bo = e.add_npc_plan("vale", "Bo").unwrap();
    change(
        &mut e,
        &format!("npcs/{bo}"),
        json!({"hub": "ford", "traits": ["kind"]}),
    );
    let all = e.npc_plans("vale").unwrap();
    let shown: Vec<_> = all.iter().map(|n| (n.name.as_str(), n.placed, n.at)).collect();
    assert_eq!(
        shown,
        [
            ("Bo", false, Some([1500.0, 500.0])),
            ("Ada", true, Some([600.0, 500.0]))
        ]
    );
    let placed = e.place_npc_plan(&bo, "miller", &[1510.0, 500.0], 90.0).unwrap();
    assert_eq!(
        (placed.id.as_str(), placed.settings["name"].as_str()),
        (bo.as_str(), Some("Bo"))
    );
    let all = e.npc_plans("vale").unwrap();
    assert_eq!(
        (all.len(), all[1].placed, all[1].hub.as_deref()),
        (2, true, Some("ford"))
    );
    assert!(
        e.place_npc_plan(&bo, "miller", &[0.0, 0.0], 0.0)
            .unwrap_err()
            .contains("already")
    );
    assert!(e.place_npc_plan("nope", "miller", &[0.0, 0.0], 0.0).is_err());
    // One whose note names no zone is in its hub's.
    change(&mut e, "npcs/cy", json!({"hub": "mill"}));
    assert_eq!(e.npc_plans("vale").unwrap()[0].name, "cy");
    assert!(e.add_npc_plan("moor", "Di").is_err());
}

#[test]
fn quests_given_near_a_hub_are_found_and_linked_to_it() {
    let (_dir, mut e) = open();
    let [near, far] = ["Near", "Far"].map(|n| e.new_quest(n).unwrap());
    let mut quest = e.made_quest(&near).unwrap().clone();
    quest.insert("giver".into(), json!("ada"));
    e.edit_quest(&near, Some(quest)).unwrap();
    assert_eq!(e.quests_near_hub("mill").unwrap(), [near.as_str()]);
    assert!(e.quests_near_hub("ford").unwrap().is_empty() && e.quests_near_hub("nope").is_err());
    let both = [near.clone(), far.clone()];
    e.link_quests(&both, Some("mill")).unwrap();
    assert!(e.quests_near_hub("mill").unwrap().is_empty(), "linked already");
    assert!(both.iter().all(|q| e.made_quest(q).unwrap()["hub"] == "mill"));
    e.link_quests(std::slice::from_ref(&far), None).unwrap();
    assert!(e.made_quest(&far).unwrap().get("hub").is_none());
    assert!(e.link_quests(&both, Some("nope")).is_err());
    assert!(e.link_quests(&["nope".into()], None).is_err());
}

#[test]
fn a_giver_goes_by_its_kinds_name_and_its_own_zones_comes_first() {
    let (_dir, mut e) = open();
    let square = json!([[2100, 0], [2500, 0], [2500, 500], [2100, 500]]);
    let moor = fields(json!({"id": "moor", "name": "Moor", "points": square}));
    e.put_row("zones", "moor", Some(moor)).unwrap();
    let far = fields(json!({"id": "aaa", "npc": "miller", "at": [2200, null, 100], "levels": 5}));
    e.put_row("spawns", "aaa", Some(far)).unwrap();
    let near = fields(json!({"id": "zzz", "npc": "miller", "at": [1510, null, 500], "levels": 5}));
    e.put_row("spawns", "zzz", Some(near)).unwrap();
    let id = e.add_protoquest("vale", "Flour", None).unwrap();
    change(&mut e, &format!("quests/{id}"), json!({"giver": "Miller"}));
    assert_eq!(plan(&mut e, &id).hub.as_deref(), Some("ford"));
    assert_eq!(e.make_quest(&id).unwrap()["giver"], "zzz");
}

#[test]
fn plans_on_two_lands_get_ids_of_their_own() {
    let (_dir, mut e) = open();
    let a = e.add_protoquest("vale", "Wolves", None).unwrap();
    let mut other = Land::new("other").unwrap();
    let wolves = fields(json!({"name": "Wolves"}));
    let note = format!("quests/{a}");
    other.records.insert(NOTES, &note, wolves).unwrap();
    e.package.lands.insert("other".into(), other);
    e.remove_protoquest(&a).unwrap();
    assert_ne!(e.add_protoquest("vale", "Wolves", None).unwrap(), a);
}

#[test]
fn a_line_lets_go_of_another_zones_quest() {
    let (_dir, mut e) = open();
    let line = e.add_quest_line("vale", "The flood").unwrap();
    let id = e.add_protoquest("vale", "Flour", Some(&line)).unwrap();
    change(&mut e, &format!("quests/{id}"), json!({"zone": "moor"}));
    assert_eq!(lines(&mut e), [[id.clone()]]);
    e.put_in_line(&id, Some(&line), Some(0)).unwrap();
    e.put_in_line(&id, None, None).unwrap();
    assert!(lines(&mut e)[0].is_empty());
}

#[test]
fn a_hub_taken_away_leaves_no_quest_or_plan_naming_it() {
    let (_dir, mut e) = open();
    let quest = e.new_quest("Flour").unwrap();
    e.link_quests(std::slice::from_ref(&quest), Some("mill")).unwrap();
    change(&mut e, "npcs/cy", json!({"hub": "mill"}));
    e.end_stroke();
    e.remove_pins("hubs", &["mill".into()]).unwrap();
    e.end_stroke();
    assert!(e.made_quest(&quest).unwrap().get("hub").is_none());
    let cy = e.npc_plans("vale").unwrap().remove(0);
    assert_eq!((cy.id.as_str(), cy.hub), ("cy", None), "still in the zone");
    e.undo();
    assert_eq!(e.made_quest(&quest).unwrap()["hub"], "mill", "all one change");
    assert_eq!(e.npc_plans("vale").unwrap()[0].hub.as_deref(), Some("mill"));
}
