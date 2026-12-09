use serde_json::json;

use crate::looks::{AbilityLook, Looks, color};
use crate::timeline::{Event, On, timeline};

fn look(v: serde_json::Value) -> AbilityLook {
    serde_json::from_value(v).unwrap()
}

#[test]
fn a_cast_throws_its_bolt_and_lands_its_visuals_as_it_arrives() {
    let bolt = look(json!({
        "name": "Bolt", "school": "frost", "target": "enemy", "range": 120, "castTime": 2, "speed": 60,
        "effects": [{"type": "damage", "affects": "target"}],
        "visuals": [
            {"effect": "bolt", "when": "launch", "colors": ["#111111", "#222222"]},
            {"effect": "burst", "when": "impact"},
            {"effect": "embers", "when": "flight", "rate": 5}
        ]
    }));
    let line = timeline(&bolt, 30.0);
    let seen: Vec<(f64, String)> = line
        .events
        .iter()
        .map(|e| match &e.event {
            Event::Visual { on, visual, .. } => (e.at, format!("{} on {on:?}", visual.effect)),
            Event::Projectile {
                until,
                colors,
                trails,
                ..
            } => {
                assert_eq!(*colors, [color("#111111"), color("#222222")]);
                assert_eq!(trails[0].0.number("rate"), Some(5.0));
                (e.at, format!("projectile till {until}"))
            }
            other => (e.at, format!("{other:?}")),
        })
        .collect();
    assert_eq!(
        seen,
        [
            (2.0, "projectile till 2.5".into()),
            (2.5, "burst on Target".into())
        ]
    );
    assert!(line.duration > 2.5);
}

#[test]
fn a_visual_held_by_the_cast_lasts_the_cast_or_channel() {
    let lasts = |extra: serde_json::Value| {
        let mut v =
            json!({"target": "enemy", "visuals": [{"effect": "motes", "when": "cast", "duration": "cast"}]});
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        match &timeline(&look(v), 5.0).events[0].event {
            Event::Visual { duration, .. } => *duration,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(lasts(json!({"castTime": 2.5})), Some(2.5));
    assert_eq!(
        lasts(json!({"castTime": 2, "channel": {"duration": 3}})),
        Some(5.0)
    );
    assert_eq!(lasts(json!({})), Some(0.0));
}

#[test]
fn a_channel_lands_its_impacts_on_each_tick() {
    let drain = look(json!({
        "target": "enemy", "range": 60, "channel": {"duration": 3, "ticks": 3},
        "visuals": [{"effect": "sparks", "when": "impact"}]
    }));
    let ats: Vec<f64> = timeline(&drain, 30.0).events.iter().map(|e| e.at).collect();
    assert_eq!(ats, [1.0, 2.0, 3.0]);
}

#[test]
fn a_melee_swing_leaves_a_trail_and_a_big_one_shakes() {
    let heave =
        look(json!({"target": "enemy", "range": "melee", "animation": "bigAttack", "school": "physical"}));
    let line = timeline(&heave, 5.0);
    assert!(
        matches!(&line.events[0].event, Event::Visual { on: On::Caster, visual, .. } if visual.effect == "ribbon")
    );
    assert!(line.events.iter().any(
        |e| matches!(e.event, Event::Shake { strength } if strength == 0.1) && (e.at - 0.3).abs() < 1e-9
    ));
}

#[test]
fn an_area_effect_marks_what_it_covers_on_the_ground() {
    let quake = look(json!({
        "target": "ground", "range": 90,
        "effects": [{"type": "damage", "affects": "enemies", "around": "ground", "radius": 20}],
        "visuals": [{"effect": "ring", "when": "impact"}]
    }));
    let line = timeline(&quake, 30.0);
    assert!(line.events.iter().any(
        |e| matches!(&e.event, Event::Area { radius, around, .. } if *radius == 20.0 && around == "ground")
    ));
    assert!(
        line.events
            .iter()
            .any(|e| matches!(e.event, Event::Visual { on: On::Ground, .. }))
    );
}

#[test]
fn looks_come_from_the_classes_json() {
    let looks = Looks::of(&[json!({
        "id": "druid",
        "abilities": [{"id": "spark", "visuals": [{"effect": "motes", "when": "impact", "texture": "star"}]}],
        "statuses": [{"id": "roots", "description": "Held fast.", "aura": {"effect": "decal", "duration": "status"}}]
    })]);
    let spark = looks.ability("druid", "spark").unwrap();
    assert_eq!(spark.visuals[0].text("texture"), Some("star"));
    assert_eq!(
        looks
            .status("druid", "roots")
            .unwrap()
            .aura
            .as_ref()
            .unwrap()
            .effect,
        "decal"
    );
    assert!(looks.ability("druid", "nope").is_none());
    assert_eq!(looks.status("druid", "roots").unwrap().description, "Held fast.");
}

#[test]
fn every_stock_ability_reads_its_look() {
    for name in ["cleric", "druid", "knight", "monk"] {
        let raw = std::fs::read(format!(
            "{}/../../data/stock/classes/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let class: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        let looks = Looks::of(std::slice::from_ref(&class));
        for a in class["abilities"].as_array().unwrap() {
            let id = a["id"].as_str().unwrap();
            let look = looks.ability(class["id"].as_str().unwrap(), id);
            assert!(look.is_some(), "{name} {id}");
            timeline(look.unwrap(), 30.0);
        }
    }
}
