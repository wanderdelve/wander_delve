//! tactics_test.go's tests: a mob's abilities used by priority, rotation or at random, and its
//! onDeath ability as it dies.

use serde_json::json;
use wanderdelve_rules::combat::mob_ability_scale;

use crate::harness::{Fight, class_of, goblin};

const MEAN: i64 = -2;

/// The hostile goblin with three instant abilities, each on a cooldown, and one it uses as it
/// dies, by the tactics given, a player by it, and `seconds` gone by (tactics_test.go's
/// tacticalWorld and tactical).
fn tactical(tactics: &str, order: &[&str], seconds: f64) -> (Fight, i64) {
    let hit = |id: &str, n: f64, cooldown: f64| {
        json!({"id": id, "target": "enemy", "gcd": 0, "range": 200, "cooldown": cooldown,
            "effects": [{"type": "damage", "affects": "target", "amount": n}]})
    };
    let burst = json!({"id": "burs0001", "target": "none", "castTime": 3, "cost": [{"resource": "rage", "amount": 999}],
        "effects": [{"type": "damage", "affects": "enemies", "around": "self", "radius": 300, "amount": 7}]});
    let mut c = goblin("gobl0001", "Goblin", "hostile");
    c.kit = Some(class_of(json!({
        "id": "creatures/gobl0001",
        "abilities": [hit("aaaa0001", 1.0, 60.0), hit("bbbb0001", 2.0, 60.0), hit("cccc0001", 4.0, 1.0), burst],
    })));
    c.on_death = "burs0001".into();
    c.tactics.r#type = tactics.into();
    c.tactics.abilities = order.iter().map(|s| s.to_string()).collect();
    let (mut f, p) = Fight::goblins_as(0.99, c);
    for _ in 0..(seconds / 0.05) as i64 {
        f.pass(0.05);
    }
    (f, p)
}

/// The abilities a unit was heard using, in order.
fn abilities_used(f: &mut Fight, p: i64, id: i64) -> Vec<String> {
    f.heard(p, &["used"])
        .iter()
        .filter(|u| u["id"] == id)
        .map(|u| u["ability"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn priority_tactics_use_the_first_ready() {
    let (mut f, p) = tactical("priority", &["bbbb0001", "cccc0001", "aaaa0001"], 0.3);
    let got = abilities_used(&mut f, p, MEAN);
    assert!(
        got.len() >= 3 && got[0] == "bbbb0001" && got[1] == "cccc0001" && got[2] == "aaaa0001",
        "used {got:?}"
    );
}

#[test]
fn rotation_tactics_wait_their_turn() {
    let (mut f, p) = tactical("rotation", &["cccc0001", "aaaa0001"], 2.5);
    let got = abilities_used(&mut f, p, MEAN);
    // c, a, then c again once it's off cooldown, then waits on a's minute.
    assert_eq!(got, ["cccc0001", "aaaa0001", "cccc0001"], "used {got:?}");
}

#[test]
fn random_tactics_use_any_ready() {
    let (mut f, p) = tactical("", &[], 0.3);
    let got = abilities_used(&mut f, p, MEAN);
    assert!(got.len() >= 3, "used {got:?}");
    assert!(
        !got.iter().any(|id| id == "burs0001"),
        "it used its onDeath ability in the fight"
    );
}

#[test]
fn a_mob_uses_its_on_death_ability_as_it_dies() {
    let (mut f, p) = tactical("priority", &[], 0.1);
    let health = f.cm.get(p).unwrap().health;
    let now = f.now();
    let n = f.cm.get(MEAN).unwrap().health + 1.0;
    f.cm.harm(Some(p), MEAN, n, &mut Default::default(), None, now);
    assert!(f.cm.get(MEAN).unwrap().body.dead, "it didn't die");
    f.pass(0.05);
    let got = abilities_used(&mut f, p, MEAN);
    assert_eq!(got, ["burs0001"], "used {got:?}");
    let level = f.cm.get(MEAN).unwrap().base.level;
    let now = f.cm.get(p).unwrap().health;
    assert!(
        (now - (health - 7.0 * mob_ability_scale(level))).abs() <= 1e-9,
        "health {now}, from {health}"
    );
}
