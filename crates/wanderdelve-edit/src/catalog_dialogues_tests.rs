use serde_json::{Value, json};

use crate::catalog_dialogues::{Aim, ChoiceChange, unreachable, when_of, when_rows};
use crate::catalog_items_tests::catalog;
use crate::testing::fields;

#[test]
fn a_new_dialogue_has_no_problems_and_lines_go_under_new_keys() {
    let (_dir, mut c) = catalog();
    let id = c.add_dialogue().unwrap();
    assert!(c.check_dialogue(&id).unwrap().is_empty());
    assert_eq!(c.add_line(&id, [10.4, 20.6], "Hm.").unwrap(), "line2");
    assert_eq!(
        c.dialogue(&id).unwrap()["lines"]["line2"],
        json!({"text": "Hm.", "at": [10.0, 21.0], "choices": []})
    );
    assert_eq!(c.check_dialogue(&id).unwrap(), ["Nothing leads to \"line2\"."]);
    assert!(c.dialogues()[0].label.ends_with("Well met."));
}

#[test]
fn choices_aim_at_lines_or_actions_and_a_line_taken_away_closes_them() {
    let (_dir, mut c) = catalog();
    let id = c.add_dialogue().unwrap();
    let place = c.add_line(&id, [300.0, 0.0], "A mill, once.").unwrap();
    let ask = c
        .add_choice(&id, "hello", "What is this place?", &Aim::Line(place.clone()))
        .unwrap();
    assert_eq!(ask, 1);
    assert!(c.add_choice(&id, "hello", "x", &Aim::Do("dance".into())).is_err());
    assert!(
        c.add_choice(&id, "hello", "x", &Aim::Line("nowhere".into()))
            .is_err()
    );
    let heal = ChoiceChange {
        restore: Some(true),
        ..ChoiceChange::default()
    };
    c.change_choice(&id, "hello", ask, &heal).unwrap();
    let aim = ChoiceChange {
        aim: Some(Aim::parse("do:vendor")),
        ..ChoiceChange::default()
    };
    c.change_choice(&id, "hello", ask, &aim).unwrap();
    let choice = &c.dialogue(&id).unwrap()["lines"]["hello"]["choices"][ask];
    assert_eq!(
        *choice,
        json!({"text": "What is this place?", "restore": true, "do": "vendor"}),
        "restore stays"
    );
    c.change_choice(
        &id,
        "hello",
        ask,
        &ChoiceChange {
            aim: Some(Aim::Line(place.clone())),
            ..ChoiceChange::default()
        },
    )
    .unwrap();
    assert!(c.remove_line(&id, "hello").is_err(), "the start stays");
    c.remove_line(&id, &place).unwrap();
    assert_eq!(
        c.dialogue(&id).unwrap()["lines"]["hello"]["choices"][ask]["do"],
        "close"
    );
    c.move_choice(&id, "hello", ask, Some(0)).unwrap();
    assert_eq!(
        c.dialogue(&id).unwrap()["lines"]["hello"]["choices"][0]["text"],
        "What is this place?"
    );
    c.move_choice(&id, "hello", 0, None).unwrap();
    assert_eq!(
        c.dialogue(&id).unwrap()["lines"]["hello"]["choices"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn openings_keep_their_order_and_whens_are_checked_against_the_quests() {
    let (_dir, mut c) = catalog();
    let id = c.add_dialogue().unwrap();
    let after = c.add_line(&id, [0.0, 300.0], "Back again?").unwrap();
    let place = c.add_line(&id, [300.0, 300.0], "Still here.").unwrap();
    let done = fields(json!({"finished": ["qa000001"]}));
    c.set_opening(&id, &place, Some(&done)).unwrap();
    c.set_opening(&id, &after, Some(&done)).unwrap();
    c.open_earlier(&id, &after).unwrap();
    let d = c.dialogue(&id).unwrap();
    let order: Vec<&str> = d["openings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["line"].as_str().unwrap())
        .collect();
    assert_eq!(order, [after.as_str(), place.as_str()]);
    assert!(unreachable(&d).is_empty(), "openings lead to their lines");
    assert_eq!(
        c.check_dialogue(&id).unwrap().len(),
        2,
        "no quest qa000001 on the package's Lands"
    );
    assert!(
        c.set_opening(&id, &after, Some(&fields(json!({"done": ["x"]}))))
            .is_err()
    );
    c.remove_line(&id, &after).unwrap();
    c.set_opening(&id, &place, None).unwrap();
    assert_eq!(c.dialogue(&id).unwrap().get("openings"), None::<&Value>);
    c.remove_dialogue(&id, false).unwrap();
    assert!(c.dialogues().is_empty());
}

#[test]
fn a_when_is_rows_and_back_each_quest_once() {
    let row = |asks: &str, quest: &str| (asks.to_string(), quest.to_string());
    let when = json!({"finished": ["a", "b"], "notInLog": ["c"]});
    let mut rows = when_rows(&when);
    assert_eq!(
        rows,
        [row("finished", "a"), row("finished", "b"), row("notInLog", "c")]
    );
    assert_eq!(when_of(&rows).map(Value::Object), Some(when));
    rows = vec![
        row("inLog", "a"),
        row("inLog", "a"),
        row("finished", ""),
        row("odd", "b"),
    ];
    assert_eq!(when_of(&rows).map(Value::Object), Some(json!({"inLog": ["a"]})));
    assert_eq!(when_of(&[]), None);
}

#[test]
fn the_quests_to_ask_about_come_lowest_level_first_with_their_land_where_there_are_more() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = wanderdelve_source::Package::new(wanderdelve_source::Manifest::new("vale", "Vale"));
    let mut land = wanderdelve_source::land::Land::new("main").unwrap();
    for (id, q) in [
        ("rats0001", json!({"name": "Rats", "level": 9})),
        ("bread001", json!({"name": "Bread", "level": 2})),
    ] {
        land.records.insert("quests", id, fields(q)).unwrap();
    }
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let names = |dir: &std::path::Path| {
        let mut c = crate::catalog::Catalog::open(dir).unwrap();
        let names = c.quest_names().unwrap();
        names.into_iter().map(|(_, name)| name).collect::<Vec<_>>()
    };
    assert_eq!(names(dir.path()), ["Bread (2)", "Rats (9)"]);
    let isle = wanderdelve_source::land::Land::new("isle").unwrap();
    package.lands.insert("isle".into(), isle);
    package.write(dir.path()).unwrap();
    assert_eq!(names(dir.path()), ["Bread (2), main", "Rats (9), main"]);
}
