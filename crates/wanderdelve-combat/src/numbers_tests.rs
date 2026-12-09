//! abilityNumbers_test.go's tests: what an ability comes to for a unit, for its tooltip.

use std::sync::Arc;

use wanderdelve_rules::combat::Class;

use crate::harness::Fight;

/// A class with a hit from 10 to 20, a burn and a shield (abilityNumbers_test.go's tipClass).
fn tips(curve: &str) -> Arc<Class> {
    let raw = format!(
        r#"{{"id":"tips0001","name":"Tips","primaryStats":["intellect"],
        "abilities":[
            {{"id":"hit00001","name":"Hit","level":1,"target":"enemy","range":120,"school":"fire",{curve}"effects":[{{"type":"damage","affects":"target","amount":{{"base":[10,20]}},"param":"hit"}}]}},
            {{"id":"burn0001","name":"Burn","level":1,"target":"enemy","range":120,"school":"fire","effects":[{{"type":"status","affects":"target","status":"burning","duration":12}}]}},
            {{"id":"ward0001","name":"Ward","level":1,"target":"self","effects":[{{"type":"status","affects":"self","status":"warded"}}]}},
            {{"id":"later001","name":"Later","level":50,"target":"enemy","effects":[{{"type":"damage","affects":"target","amount":5}}]}}],
        "statuses":[
            {{"id":"burning","name":"Burning","duration":60,"effects":[{{"type":"periodic","every":2,"does":"damage","school":"fire","amount":5,"param":"tick"}}]}},
            {{"id":"warded","name":"Warded","duration":10,"effects":[{{"type":"absorb","amount":100}}]}}]}}"#
    );
    let mut c: Class = serde_json::from_str(&raw).expect("a class");
    c.with_builtins();
    Arc::new(c)
}

fn numbers(class: Arc<Class>, id: &str) -> Vec<wanderdelve_protocol::messages::AbilityNumber> {
    let mut f = Fight::new();
    let p = f.enter(1, Some(class), 10);
    let now = f.now();
    f.cm.numbers_of(p, id, now)
}

#[test]
fn ability_numbers_are_what_a_use_comes_to() {
    let plain = numbers(tips(""), "hit00001");
    assert_eq!(plain.len(), 1);
    let hit = &plain[0];
    assert_eq!(
        (hit.kind.as_str(), hit.school.as_str(), hit.param.as_str()),
        ("damage", "fire", "hit")
    );
    assert!(hit.min > 0.0 && hit.max > hit.min, "{hit:?}");
    let curved = &numbers(tips(r#""levelCurve":[[1,3]],"#), "hit00001")[0];
    assert!(
        curved.max > 2.9 * hit.max && curved.max < 3.1 * hit.max,
        "{curved:?} against {hit:?}"
    );
    let burn = numbers(tips(""), "burn0001");
    assert_eq!((burn[0].kind.as_str(), burn[0].duration), ("status", 12.0));
    assert_eq!(
        (burn[1].kind.as_str(), burn[1].ticks, burn[1].every),
        ("periodic", 6, 2.0)
    );
    let ward = numbers(tips(""), "ward0001");
    assert_eq!((ward[1].kind.as_str(), ward[1].min), ("absorb", 100.0));
    assert!(numbers(tips(""), "later001").is_empty(), "not learned yet");
}
