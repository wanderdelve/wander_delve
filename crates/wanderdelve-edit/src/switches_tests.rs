use serde_json::{Map, Value, json};
use wanderdelve_world::switches::Condition;

use crate::Editing;
use crate::switches::SwitchChange;
use crate::testing::{fields, flat, hills, opened};
use crate::units::Who;

/// A Land of two flat chunks at 10 ft, instanced or not, with creature wolf.
fn open(instanced: bool) -> (tempfile::TempDir, Editing) {
    let mut package = hills();
    let wolf = fields(json!({"id": "wolf", "name": "Wolf", "levels": [2, 4]}));
    package.records.insert("creatures", "wolf", wolf).unwrap();
    let mut land = flat(2);
    if instanced {
        let boundary = json!([[0, 0], [2000, 0], [2000, 4000], [0, 4000]]);
        let settings = json!({"levels": [1, 5], "sizes": [1], "boundary": boundary});
        land.settings.insert("instanced".into(), settings);
    }
    opened(package, land)
}

fn when(v: Value) -> Condition {
    serde_json::from_value(v).unwrap()
}

fn says(e: &Editing) -> Vec<String> {
    e.switches_not_ready()
        .into_iter()
        .map(|f| format!("{} {}: {}", f.kind, f.id, f.say))
        .collect()
}

#[test]
fn an_instanced_land_s_switch_is_added_changed_and_taken_away() {
    let (_dir, mut e) = open(true);
    let boss = e
        .place_unit(&Who::Creature("wolf".into()), &[100.0, 200.0], 0.0)
        .unwrap();
    let mut changes = Map::new();
    changes.insert("group".into(), json!("alpha"));
    e.change_units(std::slice::from_ref(&boss.id), &changes).unwrap();
    let change = SwitchChange {
        name: Some("Gate up".into()),
        ..SwitchChange::default()
    };
    let s = e
        .add_switch(when(json!({"groupDead": "alpha"})), &change)
        .unwrap();
    assert_eq!((s.id.as_str(), s.name.as_str()), ("gate-up", "Gate up"));
    let fight = SwitchChange {
        fight: Some("alpha".into()),
        ..SwitchChange::default()
    };
    assert_eq!(e.change_switch("gate-up", &fight).unwrap().fight, "alpha");
    let a_unit = SwitchChange {
        fight: Some(boss.id.clone()),
        ..SwitchChange::default()
    };
    assert!(
        e.change_switch("gate-up", &a_unit)
            .unwrap_err()
            .contains("no unit is in group"),
        "a fight is a group's, not a unit's"
    );
    let nobody = SwitchChange {
        fight: Some("ghost".into()),
        ..SwitchChange::default()
    };
    assert!(
        e.change_switch("gate-up", &nobody)
            .unwrap_err()
            .contains("no unit is in group ghost")
    );
    let empty = when(json!({"and": []}));
    assert!(
        e.add_switch(empty, &SwitchChange::default())
            .unwrap_err()
            .contains("joins nothing")
    );
    assert_eq!(e.switches().len(), 1);
    assert_eq!(says(&e), Vec::<String>::new());
    e.remove_switch("gate-up").unwrap();
    assert!(e.switches().is_empty());

    let (_dir, mut plain) = open(false);
    let refused = plain.add_switch(when(json!({"groupDead": "x"})), &SwitchChange::default());
    assert!(refused.unwrap_err().contains("only an instanced Land"));
}

#[test]
fn a_switch_naming_what_the_land_hasn_t_got_and_a_unit_waiting_on_no_switch_are_not_ready() {
    let (_dir, mut e) = open(true);
    let wolf = e
        .place_unit(&Who::Creature("wolf".into()), &[100.0, 200.0], 0.0)
        .unwrap();
    let all = json!({"and": [{"phase": {"group": "ghost", "phase": "burn"}}, {"groupDead": "pack"}, {"used": "lever"}, {"switch": "other"}]});
    e.add_switch(when(all), &SwitchChange::default()).unwrap();
    let mut changes = Map::new();
    changes.insert("appears".into(), json!("missing"));
    e.change_units(std::slice::from_ref(&wolf.id), &changes).unwrap();
    assert_eq!(
        says(&e),
        [
            "switch switch: no unit is in group ghost",
            "switch switch: no unit is in group pack",
            "switch switch: there's no object lever",
            "switch switch: there's no switch other",
            &format!(
                "unit {}: it appears by switch missing, which there isn't",
                wolf.id
            ),
        ]
    );
    let mut changes = Map::new();
    changes.insert("group".into(), json!("pack"));
    e.change_units(std::slice::from_ref(&wolf.id), &changes).unwrap();
    assert!(!says(&e).iter().any(|s| s.contains("group pack")));
}
