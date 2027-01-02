//! A copy's switches: turned on by a group all dead, an area entered, a boss's phase and other
//! switches, latched, seen by its players as flags; units held back till one turns on; and a
//! group's fight's own switches going off when it resets.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_world::switches::{Switch, fight_flag, switch_flag};

use crate::harness::{Fight, goblin, placing};

const MEAN: i64 = -2;

fn switches(v: serde_json::Value) -> Vec<Switch> {
    serde_json::from_value(v).unwrap()
}

fn kill(f: &mut Fight, m: i64) {
    let now = f.now();
    f.cm.dies(m, now);
}

fn has(f: &Fight, p: i64, flag: &str) -> bool {
    f.cm.flags(p).contains(flag)
}

/// Puts the mean goblin alone in group `boss`, giving its placing.
fn mean_a_boss(f: &mut Fight) -> wanderdelve_world::Placed {
    let d = f.cm.mob_mut(MEAN).unwrap();
    d.placing.group = "boss".into();
    d.placing.clone()
}

#[test]
fn a_death_turns_a_switch_on_for_good_and_brings_in_who_it_held_back() {
    let (mut f, p) = Fight::goblins(0.5);
    let defs = switches(json!([
        {"id": "gate", "when": {"groupDead": "boss"}},
        {"id": "both", "when": {"and": [{"switch": "gate"}, {"not": {"groupDead": "other"}}]}},
    ]));
    let mean = mean_a_boss(&mut f);
    f.cm.add_switches("main", &defs, &[mean]);
    let mut late = placing("late", "gobl0001", [130.0, 0.0, 140.0], 1);
    late.appears = "both".into();
    f.cm.hold_placed(-9, &late, Arc::new(goblin("gobl0001", "Goblin", "hostile")), None);
    assert!(f.cm.get(-9).is_none(), "held back");
    assert!(!has(&f, p, &switch_flag("gate")));

    kill(&mut f, MEAN);
    assert!(f.cm.switch_on("main", "gate") && f.cm.switch_on("main", "both"));
    assert!(has(&f, p, &switch_flag("gate")) && has(&f, p, &switch_flag("both")));
    assert!(f.cm.get(-9).is_some(), "it comes in as its switch turns on");
    f.cm.come_back(MEAN);
    assert!(f.cm.switch_on("main", "gate"), "it stays on");
}

#[test]
fn a_group_all_dead_and_an_area_entered_turn_switches_on() {
    let (mut f, p) = Fight::goblins(0.5);
    let mut a = placing("mean", "gobl0001", [100.0, 0.0, 140.0], 1);
    a.group = "pack".into();
    let mut b = placing("calm", "gobl0002", [100.0, 0.0, 160.0], 1);
    b.group = "pack".into();
    let at = f.cm.get(p).unwrap().body.at;
    let (x, z) = (at[0], at[2]);
    let around = json!([
        [x - 5.0, z - 5.0],
        [x + 5.0, z - 5.0],
        [x + 5.0, z + 5.0],
        [x - 5.0, z + 5.0]
    ]);
    let defs = switches(json!([
        {"id": "cleared", "when": {"groupDead": "pack"}},
        {"id": "seen", "when": {"entered": around}},
    ]));
    f.cm.add_switches("main", &defs, &[a, b]);
    kill(&mut f, MEAN);
    assert!(!f.cm.switch_on("main", "cleared"), "one of two");
    kill(&mut f, -3);
    assert!(f.cm.switch_on("main", "cleared"));
    assert!(!f.cm.switch_on("main", "seen"));
    f.cm.entered_areas(p);
    assert!(f.cm.switch_on("main", "seen"));
}

#[test]
fn a_fight_shows_as_a_flag_and_its_own_switches_go_off_when_it_resets() {
    let (mut f, p) = Fight::goblins(0.5);
    let at = f.cm.get(p).unwrap().body.at;
    let (x, z) = (at[0], at[2]);
    let around = json!([
        [x - 5.0, z - 5.0],
        [x + 5.0, z - 5.0],
        [x + 5.0, z + 5.0],
        [x - 5.0, z + 5.0]
    ]);
    let defs = switches(json!([
        {"id": "lit", "when": {"entered": around}, "fight": "boss"},
        {"id": "kept", "when": {"entered": around}},
    ]));
    let mean = mean_a_boss(&mut f);
    f.cm.add_switches("main", &defs, &[mean]);
    let now = f.now();
    f.cm.engage(MEAN, p, now);
    assert!(has(&f, p, &fight_flag("boss")), "its door shuts");
    f.cm.entered_areas(p);
    assert!(f.cm.switch_on("main", "lit") && f.cm.switch_on("main", "kept"));

    let now = f.now();
    f.cm.give_up(MEAN, now);
    assert!(!has(&f, p, &fight_flag("boss")), "its door opens on a wipe");
    assert!(!f.cm.switch_on("main", "lit"), "its fight's switch resets");
    assert!(f.cm.switch_on("main", "kept"), "the run's stays");
    f.cm.entered_areas(p);
    assert!(f.cm.switch_on("main", "lit"), "and can come on again");

    let now = f.now();
    f.cm.engage(MEAN, p, now);
    kill(&mut f, MEAN);
    assert!(!has(&f, p, &fight_flag("boss")), "open for good once it's dead");
}

#[test]
fn a_lever_in_reach_is_used_once_turning_its_switch_on_and_comes_back_when_its_fight_resets() {
    use wanderdelve_world::quests::QuestObject;
    let (mut f, p) = Fight::goblins(0.5);
    let at = f.cm.get(p).unwrap().body.at;
    let lever = |x: f64| QuestObject {
        id: format!("lever{x}"),
        r#type: "lever".into(),
        x: at[0] + x,
        z: at[2],
        edge: 1.0,
        ..QuestObject::default()
    };
    let objects = crate::places::PlaceObjects {
        levers: vec![lever(2.0), lever(80.0)],
        ..Default::default()
    };
    f.cm.add_place("main", &objects);
    let defs = switches(json!([
        {"id": "bridge", "when": {"used": "lever2"}, "fight": "boss"},
        {"id": "far", "when": {"used": "lever80"}},
    ]));
    let mean = mean_a_boss(&mut f);
    f.cm.add_switches("main", &defs, &[mean]);
    let keys = |f: &Fight| f.cm.levers_for(p).into_iter().map(|o| o.key).collect::<Vec<_>>();
    assert_eq!(keys(&f), ["switch:lever2", "switch:lever80"]);

    assert!(f.cm.use_object(p, "switch:lever80"));
    assert!(!f.cm.switch_on("main", "far"), "too far away");
    let now = f.now();
    f.cm.engage(MEAN, p, now);
    assert!(f.cm.use_object(p, "switch:lever2"));
    assert!(f.cm.switch_on("main", "bridge"));
    assert_eq!(keys(&f), ["switch:lever80"], "used");
    let now = f.now();
    f.cm.give_up(MEAN, now);
    assert!(!f.cm.switch_on("main", "bridge"));
    assert_eq!(
        keys(&f),
        ["switch:lever2", "switch:lever80"],
        "it can be used again"
    );
}

#[test]
fn a_group_fights_while_any_of_its_units_does() {
    let (mut f, p) = Fight::goblins(0.5);
    for m in [MEAN, -3] {
        f.cm.mob_mut(m).unwrap().placing.group = "court".into();
    }
    let now = f.now();
    f.cm.engage(MEAN, p, now);
    f.cm.engage(-3, p, now);
    assert!(has(&f, p, &fight_flag("court")));
    let now = f.now();
    f.cm.give_up(MEAN, now);
    assert!(has(&f, p, &fight_flag("court")), "the other still fights");
    let now = f.now();
    f.cm.give_up(-3, now);
    assert!(!has(&f, p, &fight_flag("court")));
    assert!(!has(&f, p, &fight_flag("mean")), "a unit's own fight has no flag");
}
