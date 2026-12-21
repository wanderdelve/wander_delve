use std::collections::BTreeMap;

use wanderdelve_protocol::messages::AbilityNumber;
use wanderdelve_rules::combat::Ability;

use crate::hud::{Shown, StatusView, status_under};
use crate::tips::{Facts, ability_tip, described, seconds, status_tip};

fn number(kind: &str, param: &str, min: f64, max: f64) -> AbilityNumber {
    AbilityNumber {
        kind: kind.into(),
        param: param.into(),
        min,
        max,
        ..Default::default()
    }
}

#[test]
fn a_status_tooltip_says_its_name_stacks_time_left_and_what_it_does() {
    let s = StatusView {
        name: "Living Flame".into(),
        stacks: 2,
        left: Some(65.2),
        ..Default::default()
    };
    let tip = status_tip(&s, "Burns for 4 a second.");
    assert_eq!(tip.name, "Living Flame");
    assert_eq!(
        tip.rows,
        [("2 stacks".to_string(), "1:06 left".to_string(), false)]
    );
    assert_eq!(tip.words, "Burns for 4 a second.");
    let once = StatusView {
        name: "Fortitude".into(),
        stacks: 1,
        ..Default::default()
    };
    assert!(status_tip(&once, "").rows.is_empty());
    let shown = Shown {
        statuses: vec![(
            egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(20.0, 20.0)),
            s.clone(),
        )],
        ..Default::default()
    };
    assert_eq!(status_under(&shown, egui::pos2(15.0, 15.0)), Some(&s));
    assert_eq!(status_under(&shown, egui::pos2(35.0, 15.0)), None);
}

#[test]
fn a_description_names_its_numbers_and_lists_the_rest() {
    let numbers = [
        number("damage", "hit", 10.0, 14.0),
        AbilityNumber {
            school: "fire".into(),
            every: 2.0,
            ticks: 3,
            does: "damage".into(),
            ..number("periodic", "burn", 4.0, 4.0)
        },
    ];
    let (text, lines) = described("Strikes for {hit}, then {nope}.", Some(&numbers));
    assert_eq!(text, "Strikes for 10 to 14, then {nope}.");
    assert_eq!(lines, ["4 Fire damage every 2 sec, 12 in all"]);
    assert_eq!(described("Strikes for {hit}.", None).0, "Strikes for ....");
    assert_eq!(described("A {curly thing}", None).0, "A {curly thing}");
    assert_eq!(seconds(90.0), "1.5 min");
    assert_eq!(seconds(1.5), "1.5 sec");
}

#[test]
fn an_ability_tooltip_says_its_cost_range_cast_cooldown_and_what_it_does() {
    let ability: Ability = serde_json::from_value(serde_json::json!({
        "id": "fireball", "name": "Fireball", "range": 120, "castTime": 2.5, "cooldown": 8,
        "cost": [{"resource": "mana", "amount": 30}],
        "requires": [{"wielding": "twoHanded"}]
    }))
    .unwrap();
    let have = BTreeMap::from([("mana".to_string(), 20.0)]);
    let numbers = [number("damage", "hit", 40.0, 40.0)];
    let facts = Facts {
        resources: Some(&have),
        cooldown_left: 3.2,
        numbers: Some(&numbers),
    };
    let tip = ability_tip(&ability, "Hurls fire for {hit}.", &facts);
    assert_eq!(tip.name, "Fireball");
    assert_eq!(
        tip.rows,
        [
            ("30 mana".to_string(), "120 ft range".to_string(), true),
            ("2.5 sec cast".to_string(), "8 sec cooldown".to_string(), false),
        ]
    );
    let lines: Vec<&str> = tip.lines.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(lines, ["Requires Two-Handed Weapon", "Cooldown remaining: 4 sec"]);
    assert_eq!(tip.words, "Hurls fire for 40.");
    let melee: Ability = serde_json::from_value(serde_json::json!({"id": "jab", "range": "melee"})).unwrap();
    let tip = ability_tip(&melee, "", &Facts::default());
    assert_eq!(tip.name, "jab");
    assert_eq!(
        tip.rows,
        [
            (String::new(), "Melee Range".to_string(), false),
            ("Instant".to_string(), String::new(), false)
        ]
    );
}

#[test]
fn a_tooltip_asks_for_its_numbers_again_once_theyre_two_seconds_old() {
    let mut numbers = crate::tips::Numbers::default();
    assert!(numbers.ask("bolt", 0.0));
    assert!(!numbers.ask("bolt", 1.0));
    assert_eq!(numbers.of("bolt"), None);
    numbers.heard("bolt", &[number("damage", "hit", 5.0, 6.0)], 1.2);
    assert_eq!(numbers.of("bolt").map(<[_]>::len), Some(1));
    assert!(numbers.ask("bolt", 2.1));
    assert!(
        numbers.of("bolt").is_some(),
        "the last ones show while it asks again"
    );
    numbers.clear();
    assert_eq!(numbers.of("bolt"), None);
}

#[test]
fn an_items_tooltip_says_what_the_item_says() {
    use wanderdelve_protocol::messages::ShownItem;
    let item = ShownItem {
        name: "Health Potion".into(),
        quality: "common".into(),
        r#use: "item:stock-gameplay:health-potion".into(),
        use_text: "Restores 40 health.".into(),
        ..Default::default()
    };
    let tip = crate::tips::item_tip(&item, 3);
    assert_eq!(tip.name, "Health Potion");
    let lines: Vec<&str> = tip.lines.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        lines.iter().any(|l| l.contains("Restores 40 health.")),
        "{lines:?}"
    );
}
