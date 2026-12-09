use std::sync::Arc;

use wanderdelve_protocol::messages::{Character, ShownStatus};
use wanderdelve_rules::combat::{Ability, Class, Status};

use crate::hud::Book;
use crate::scene::Scene;
use crate::usable::{Off, controls_on, facts, glows, off};

fn ability(json: serde_json::Value) -> Ability {
    serde_json::from_value(json).unwrap()
}

fn book() -> Book {
    let class = Class {
        id: "mage".into(),
        statuses: vec![
            serde_json::from_value::<Status>(serde_json::json!({
                "id": "hushed", "name": "Hushed", "effects": [{"type": "control", "control": "silence"}]
            }))
            .unwrap(),
        ],
        ..Default::default()
    };
    Book::of(&[Arc::new(class)])
}

/// You, at the origin, targeting a mob `ft` feet off.
fn scene(ft: f64) -> Scene {
    let mut scene = Scene::default();
    scene.you = Some(Character {
        id: 1,
        class: "mage".into(),
        target: -5,
        ..Default::default()
    });
    scene.near.insert(
        -5,
        Character {
            id: -5,
            at: [ft, 0.0, 0.0],
            health: 40.0,
            max_health: 80.0,
            ..Default::default()
        },
    );
    scene.resources.insert("mana".into(), 50.0);
    scene
}

#[test]
fn a_slot_is_off_when_its_target_is_out_of_reach_or_you_cant_pay() {
    let bolt = ability(serde_json::json!({
        "id": "bolt", "target": "enemy", "range": 30, "cost": [{"resource": "mana", "amount": 20}]
    }));
    let (book, near) = (book(), scene(30.0));
    let f = facts(&near, &book);
    assert_eq!(
        off(&near, &bolt, &f, &[]),
        Off::No,
        "30 ft plus both bodies' reach"
    );
    let far = scene(40.0);
    assert_eq!(off(&far, &bolt, &facts(&far, &book), &[]), Off::Far);
    let mut poor = scene(10.0);
    poor.resources.insert("mana".into(), 10.0);
    assert_eq!(off(&poor, &bolt, &facts(&poor, &book), &[]), Off::Short);
    let jab = ability(serde_json::json!({"id": "jab", "target": "enemy", "range": "melee"}));
    assert_eq!(off(&scene(14.0), &jab, &f, &[]), Off::No);
    assert_eq!(off(&scene(16.0), &jab, &f, &[]), Off::Far);
    let ward = ability(serde_json::json!({"id": "ward", "target": "self"}));
    assert_eq!(off(&far, &ward, &f, &[]), Off::No);
}

#[test]
fn a_slot_is_off_while_a_control_or_an_unmet_need_holds_it() {
    let book = book();
    let mut hushed = scene(10.0);
    if let Some(you) = hushed.you.as_mut() {
        you.statuses.push(ShownStatus {
            status: "hushed".into(),
            class: "mage".into(),
            ..Default::default()
        });
    }
    let controls = controls_on(hushed.you.as_ref().unwrap(), &book);
    assert_eq!(controls, ["silence"]);
    let fire = ability(serde_json::json!({"id": "fire", "school": "fire", "target": "enemy"}));
    let f = facts(&hushed, &book);
    assert_eq!(off(&hushed, &fire, &f, &controls), Off::Blocked);
    let finish = ability(serde_json::json!({
        "id": "finish", "target": "enemy", "requires": [{"health": "target", "below": 20}]
    }));
    let near = scene(10.0);
    assert_eq!(off(&near, &finish, &facts(&near, &book), &[]), Off::Blocked);
    assert_eq!(facts(&near, &book).target.unwrap().health, 40.0);
}

#[test]
fn a_slot_glows_while_a_window_its_needs_ask_for_is_open() {
    let book = book();
    let finish = ability(serde_json::json!({
        "id": "finish", "target": "enemy", "requires": [{"health": "target", "below": 60}]
    }));
    let near = scene(10.0);
    assert!(
        glows(&finish, &facts(&near, &book)),
        "the target's at half health"
    );
    let mut healthy = scene(10.0);
    healthy.near.get_mut(&-5).unwrap().health = 80.0;
    assert!(!glows(&finish, &facts(&healthy, &book)));
    let plain = ability(serde_json::json!({"id": "plain", "requires": [{"inCombat": false}]}));
    assert!(
        !glows(&plain, &facts(&near, &book)),
        "being out of combat opens no window"
    );
}
