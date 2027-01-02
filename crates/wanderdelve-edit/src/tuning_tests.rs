use serde_json::json;

use crate::Editing;
use crate::groups::{Difficulty, GroupChange};
use crate::groups_tests::keep;
use crate::units::{KIND, Unit};

/// Places `creature` in group `group` and size `size`, with `settings` too.
fn unit(e: &mut Editing, id: &str, creature: &str, group: &str, size: i64, settings: serde_json::Value) {
    let serde_json::Value::Object(mut settings) = settings else {
        unreachable!()
    };
    settings.insert("group".into(), json!(group));
    settings.insert("size".into(), json!(size));
    let u = Unit {
        id: id.into(),
        creature: creature.into(),
        npc: String::new(),
        at: (0.0, Some(0.0), 0.0),
        yaw: 0.0,
        settings,
    };
    e.put_rows(KIND, &[u], &[]).unwrap();
}

#[test]
fn a_group_s_units_weigh_as_elites_against_a_target_its_difficulty_and_size_set() {
    let (_dir, mut e) = keep();
    let main = e.package.lands.get_mut("main").unwrap();
    main.settings
        .insert("instanced".into(), json!({"levels": [1, 1], "sizes": [1, 5]}));
    let hard = GroupChange {
        difficulty: Some(Difficulty::Hard),
        ..GroupChange::default()
    };
    e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    e.add_group([5.0, 0.0, 0.0], &hard).unwrap();
    e.add_group([10.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    let elite = json!({"classification": "elite"});
    // The first: an elite and two normals for one, fine; the same for five, under.
    unit(&mut e, "a1", "wolf", "chapel-1", 1, elite.clone());
    unit(&mut e, "a2", "wolf", "chapel-1", 1, json!({}));
    unit(&mut e, "a3", "wolf", "chapel-1", 1, json!({}));
    unit(&mut e, "a4", "wolf", "chapel-1", 5, elite.clone());
    // The second, hard: five elites and a solo pull for one, over.
    for i in 0..5 {
        unit(&mut e, &format!("b{i}"), "lich", "chapel-2", 1, elite.clone());
    }
    unit(
        &mut e,
        "b5",
        "lich",
        "chapel-2",
        1,
        json!({"classification": "elite", "soloPull": true}),
    );
    // The third, a boss's, is left to sims.
    unit(
        &mut e,
        "c1",
        "lich",
        "chapel-3",
        1,
        json!({"classification": "boss"}),
    );
    let rows = e.group_tuning(None).unwrap();
    let seen: Vec<(&str, i64, f64, f64, &str)> = rows
        .iter()
        .map(|r| (r.group.as_str(), r.size, r.weight, r.target, r.verdict))
        .collect();
    assert_eq!(
        seen,
        [
            ("chapel-1", 1, 2.0, 2.5, "fine"),
            ("chapel-1", 5, 1.0, 5.0, "under"),
            ("chapel-2", 1, 7.5, 3.5, "over"),
        ]
    );
    let five = e.group_tuning(Some(5)).unwrap();
    assert_eq!(five.len(), 1);
    assert!(e.group_tuning(Some(3)).is_err(), "no size 3");

    let noted: Vec<(String, String)> = e.tuning_noted().into_iter().map(|f| (f.id, f.why)).collect();
    assert_eq!(
        noted,
        [
            ("chapel-1".to_string(), "under-tuned".to_string()),
            ("chapel-2".to_string(), "over-tuned".to_string())
        ]
    );
    let say = &e.tuning_noted()[0].say;
    assert_eq!(
        say,
        "in size 5 it has 1 unit, weighing about 1.0 elites against a normal target of 5.0"
    );
}

#[test]
fn a_healer_weighs_more_and_an_npc_nothing() {
    let (_dir, mut e) = keep();
    let main = e.package.lands.get_mut("main").unwrap();
    main.settings
        .insert("instanced".into(), json!({"levels": [1, 1], "sizes": [1]}));
    let Some(serde_json::Value::Object(shaman)) =
        Some(json!({"name": "Shaman", "family": "wolves", "tags": ["healer"]}))
    else {
        unreachable!()
    };
    e.package.records.insert("creatures", "shaman", shaman).unwrap();
    e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    unit(
        &mut e,
        "s1",
        "shaman",
        "chapel-1",
        1,
        json!({"classification": "elite"}),
    );
    let rows = e.group_tuning(None).unwrap();
    assert_eq!(rows[0].weight, 1.5);
}

#[test]
fn adding_a_size_is_undone_and_redone_whole() {
    let (_dir, mut e) = keep();
    let main = e.package.lands.get_mut("main").unwrap();
    main.settings
        .insert("instanced".into(), json!({"levels": [1, 1], "players": 1}));
    e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    unit(&mut e, "a1", "wolf", "chapel-1", 1, json!({}));
    e.end_stroke();
    let copies = e.add_size(3, 1).unwrap();
    e.end_stroke();
    assert_eq!((e.sizes(), copies.len(), e.units().len()), (vec![1, 3], 1, 2));
    e.undo();
    assert_eq!((e.sizes(), e.units().len()), (vec![1], 1));
    assert_eq!(
        e.package.lands["main"].settings["instanced"]["players"], 1,
        "as it was"
    );
    e.redo();
    assert_eq!((e.sizes(), e.units().len()), (vec![1, 3], 2));
    assert!(e.add_size(0, 1).is_err());
}
