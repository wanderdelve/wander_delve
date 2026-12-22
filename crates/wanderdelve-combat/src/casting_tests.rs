//! Casting: what holds up the next cast and what doesn't.

use serde_json::json;

use crate::harness::Fight;

#[test]
fn a_bolt_in_flight_doesnt_hold_up_the_next_cast() {
    let (mut f, p) = Fight::goblins(0.99);
    f.add_abilities(
        p,
        json!([{"id": "slow", "target": "enemy", "range": 60, "castTime": 1, "speed": 5,
                "effects": [{"type": "damage", "affects": "target", "amount": 1}]}]),
    );
    f.teleport(p, "main", [100.0, 0.0, 20.0]); // 40 ft from the calm goblin: 8 s in flight
    f.pass(0.1);
    f.use_on(p, "slow", -3);
    f.pass(1.6); // cast, and past the global cooldown
    assert!(!f.casting(p));
    f.use_on(p, "slow", -3);
    let refused = f.heard(p, &["error"]);
    assert!(f.casting(p), "the second cast started: {refused:?}");
}

#[test]
fn the_mages_bolt_queues_during_its_cast_and_isnt_held_by_its_flight() {
    let mage: serde_json::Value = serde_json::from_str(include_str!(
        "../../../stock/stock-gameplay/records/classes/mage.json"
    ))
    .unwrap();
    let (mut f, p) = Fight::goblins(0.99);
    f.add_abilities(
        p,
        json!([mage["abilities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "bboltmag")
            .unwrap()]),
    );
    f.teleport(p, "main", [100.0, 0.0, -40.0]); // 100 ft from the calm goblin, facing it
    f.pass(0.1);
    f.use_on(p, "bboltmag", -3);
    assert!(
        f.casting(p),
        "the first began: {:?}",
        f.heard(p, &["refused", "error"])
    );
    f.pass(2.3); // near the end of its 2.5 s cast
    f.use_on(p, "bboltmag", -3);
    let said = f.heard(p, &["refused", "error"]);
    f.pass(0.4);
    assert!(f.casting(p), "the queued bolt began as the first ended: {said:?}");
}
