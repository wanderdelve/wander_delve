//! upkeep_test.go's and kite_test.go's tests: the fight bot queues and spams its presses, plays as
//! sloppily as it's told, looks after itself, flees, rests and kites.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_rules::combat::{Ability, Class};

use super::controls::Controls;
use super::fight::{Fight, slowed_or_held};
use super::fight_tests::{Act, acts, arena, fight, fighter, hear};
use super::state::{Lasting, State};
use super::strategies::{Config, build};

/// fighter with a defensive brace and a self heal.
fn upkeep_class() -> Arc<Class> {
    let mut c = (*fighter()).clone();
    let more: Vec<Ability> = serde_json::from_value(json!([
        {"id": "brace", "level": 1, "target": "self", "tags": ["defensive"]},
        {"id": "patch", "level": 1, "target": "self", "effects": [{"type": "heal", "affects": "self"}]}
    ]))
    .unwrap();
    c.abilities.extend(more);
    Arc::new(c)
}

/// The goblin in melee, the bot already fighting it, knowing only its strike to fight with.
fn in_melee(mut config: serde_json::Value) -> (Fight, State, Controls) {
    let (mut s, c) = arena();
    s.class = Some(upkeep_class());
    let g = s.others.get_mut(&-1).unwrap();
    (g.at, g.health, g.max_health) = ([6.0, 0.0, 0.0], 100.0, 100.0);
    config["abilities"] = json!(["strike"]);
    (fight(config), s, c)
}

fn uses(got: Vec<Act>) -> Vec<&'static str> {
    got.into_iter()
        .filter_map(|a| match a {
            Act::Use(id, _) => Some(id),
            _ => None,
        })
        .collect()
}

fn me(s: &mut State) -> &mut wanderdelve_protocol::messages::Character {
    s.me.as_mut().unwrap()
}

#[test]
fn queuing_presses_inside_the_window() {
    for (config, at) in [
        (json!({}), 0.7),               // queue: from 0.35 s before the 1 s global cooldown ends
        (json!({"queue": false}), 1.0), // when it ends
        (json!({"spam": 10.0}), 0.5),   // from a second before, over and over
    ] {
        let (mut f, mut s, mut c) = in_melee(config.clone());
        assert_eq!(uses(acts(&mut f, &mut s, &mut c, 0.0)).len(), 1, "{config}");
        hear(
            &mut s,
            0.0,
            json!({"type": "used", "id": 1, "ability": "strike", "target": -1, "gcd": 1}),
        );
        let first = [0.5, 0.6, 0.7, 0.8, 0.9, 1.0]
            .into_iter()
            .find(|now| !uses(acts(&mut f, &mut s, &mut c, *now)).is_empty());
        assert_eq!(first, Some(at), "{config}");
    }
}

#[test]
fn sloppiness_delays_reactions_and_misses_presses() {
    let (mut f, _, _) = in_melee(json!({"sloppiness": "casual", "seed": 3.0}));
    assert_eq!((f.sloppy.name, f.sloppy.start), ("casual", 0.7));
    // It notices a thing a reaction after it's so, and forgets it once it isn't.
    assert!(!f.noticed("x", true, 10.0), "noticed at once");
    assert!(f.noticed("x", true, 11.0), "never noticed");
    f.noticed("x", false, 11.0);
    assert!(!f.noticed("x", true, 11.0), "remembered what stopped");
    f.noticed("on 1", true, 11.0);
    f.noticed("on 2", true, 11.0);
    f.forget_others("on ", &["on 2".to_string()]);
    assert!(!f.seen.contains_key("on 1") && f.seen.contains_key("on 2") && f.seen.contains_key("x"));
    // Over many presses, some are missed.
    let mut missed = 0;
    for i in 0..400 {
        let mut c = Controls::new();
        f.wait_till = 0.0;
        f.press(&mut c, "strike", -1, i as f64);
        c.report(i as f64);
        if !c
            .outbox
            .iter()
            .any(|m| matches!(m, wanderdelve_protocol::messages::ClientMessage::Use(_)))
        {
            missed += 1;
        }
    }
    assert!((10..=60).contains(&missed), "missed {missed} of 400");
    // Perfect play misses nothing and reacts at once.
    let (mut p, _, _) = in_melee(json!({}));
    assert!(p.reaction() == 0.0 && p.noticed("y", true, 0.0) && p.offset() == 0.0);
}

#[test]
fn upkeep_looks_after_the_bot() {
    // Low, it drinks a potion first, then braces, then heals.
    let (mut f, mut s, mut c) = in_melee(
        json!({"potion_below": 0.5, "potion": "stock-gameplay:health-potion", "defensive_below": 0.4, "heal_below": 0.3}),
    );
    me(&mut s).health = 20.0;
    assert_eq!(
        uses(acts(&mut f, &mut s, &mut c, 0.0)),
        ["item:stock-gameplay:health-potion"]
    );
    // The server says it failed, so it leaves the potion.
    hear(
        &mut s,
        0.1,
        json!({"type": "log", "kind": "error", "text": "too low"}),
    );
    assert_eq!(uses(acts(&mut f, &mut s, &mut c, 0.5)), ["brace"]);
    hear(
        &mut s,
        0.5,
        json!({"type": "used", "id": 1, "ability": "brace", "target": 0, "gcd": 1}),
    );
    hear(
        &mut s,
        0.5,
        json!({"type": "cooldown", "ability": "brace", "seconds": 60}),
    );
    assert_eq!(
        uses(acts(&mut f, &mut s, &mut c, 1.5)),
        ["mend"],
        "the first heal it has"
    );
}

#[test]
fn a_bot_flees_a_fight_its_losing() {
    let (mut f, mut s, mut c) = in_melee(json!({"flee_below": 0.3}));
    acts(&mut f, &mut s, &mut c, 0.0);
    me(&mut s).health = 20.0;
    acts(&mut f, &mut s, &mut c, 0.1);
    assert!(f.flee_from == -1 && c.forward != 0, "not fleeing");
    // Once the goblin's well behind and going the other way, it's got away.
    s.others.get_mut(&-1).unwrap().at = [c.at[0] + 70.0, 0.0, 0.0];
    acts(&mut f, &mut s, &mut c, 0.7);
    s.others.get_mut(&-1).unwrap().at = [c.at[0] + 90.0, 0.0, 0.0];
    acts(&mut f, &mut s, &mut c, 1.3);
    acts(&mut f, &mut s, &mut c, 1.4);
    assert_eq!((f.fled, f.flee_from), (1, 0));
}

#[test]
fn a_bot_rests_between_fights() {
    let (mut f, mut s, mut c) =
        in_melee(json!({"rest_below": 0.6, "food": "stock/pie", "drink": "stock/water"}));
    s.others.get_mut(&-1).unwrap().dead = true; // nothing to fight
    me(&mut s).health = 50.0;
    s.resources.insert("mana".into(), 20.0);
    s.max.insert("mana".into(), 100.0);
    assert_eq!(uses(acts(&mut f, &mut s, &mut c, 0.0)), ["item:stock/pie"]);
    assert_eq!(uses(acts(&mut f, &mut s, &mut c, 1.0)), ["item:stock/water"]);
    assert!(uses(acts(&mut f, &mut s, &mut c, 2.0)).is_empty());
    assert!(f.is_resting());
    me(&mut s).health = 100.0;
    s.resources.insert("mana".into(), 100.0);
    acts(&mut f, &mut s, &mut c, 20.0);
    assert!(!f.is_resting() && f.rested == 20.0, "rested {}", f.rested);
    // Something fighting it, it doesn't sit down.
    me(&mut s).health = 10.0;
    s.others.get_mut(&-1).unwrap().dead = false;
    hear(&mut s, 21.0, json!({"type": "aggro", "id": -1, "target": 1}));
    assert!(!f.resting(&s, &mut c, 21.0), "rested while hunted");
}

#[test]
fn upkeep_configs() {
    for config in [
        json!({"queue": "yes"}),
        json!({"potion_below": 2.0}),
        json!({"potion": 3.0}),
        json!({"spam": "x"}),
        json!({"seed": "x"}),
        json!({"kite": "yes"}),
    ] {
        let config: Config = serde_json::from_value(config).unwrap();
        assert!(build("fight", &config).is_err(), "took {config:?}");
    }
    let (f, _, _) = in_melee(json!({"kite": true}));
    assert!(f.kite);
}

#[test]
fn kiting_waits_for_a_root_or_slow() {
    let class: Class = serde_json::from_value(json!({"id": "k", "statuses": [
        {"id": "pin", "effects": [{"type": "control", "control": "root"}]},
        {"id": "slow", "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5}]},
        {"id": "dot", "effects": [{"type": "periodic"}]}
    ]}))
    .unwrap();
    let mut s = State {
        class: Some(Arc::new(class)),
        ..State::default()
    };
    for (status, want) in [("pin", true), ("slow", true), ("dot", false), ("unknown", false)] {
        s.lasting = [(-1, [(status.to_string(), Lasting::default())].into())].into();
        assert_eq!(slowed_or_held(&s, -1), want, "{status}");
    }
}

#[test]
fn a_kiting_caster_backs_off_a_slowed_mob_in_close() {
    let class: Class = serde_json::from_value(json!({"id": "k",
        "abilities": [{"id": "bolt", "level": 1, "target": "enemy", "range": 40}],
        "statuses": [{"id": "pin", "effects": [{"type": "control", "control": "root"}]}]}))
    .unwrap();
    let (mut s, mut c) = arena();
    s.class = Some(Arc::new(class));
    s.others.get_mut(&-1).unwrap().at = [6.0, 0.0, 0.0];
    hear(
        &mut s,
        0.0,
        json!({"type": "statusOn", "id": -1, "status": "pin", "lasts": 5}),
    );
    let mut f = fight(json!({"kite": true}));
    acts(&mut f, &mut s, &mut c, 0.0);
    assert!(c.at[0] < 0.0 && c.forward == 1, "it backs off west: {:?}", c.at);
}
