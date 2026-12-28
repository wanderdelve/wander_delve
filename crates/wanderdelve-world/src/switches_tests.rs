use crate::switches::*;
use serde_json::json;

#[derive(Default)]
struct Seen {
    died: Vec<&'static str>,
    used: Vec<&'static str>,
    on: Vec<&'static str>,
}

impl Facts for Seen {
    fn died(&self, unit: &str) -> bool {
        self.died.contains(&unit)
    }
    fn group_dead(&self, group: &str) -> bool {
        group == "pack"
    }
    fn used(&self, object: &str) -> bool {
        self.used.contains(&object)
    }
    fn entered(&self, area: &[[f64; 2]]) -> bool {
        area.first() == Some(&[0.0, 0.0])
    }
    fn phase(&self, unit: &str, phase: &str) -> bool {
        unit == "hydra" && phase == "burn"
    }
    fn on(&self, switch: &str) -> bool {
        self.on.contains(&switch)
    }
}

fn read(v: serde_json::Value) -> Condition {
    serde_json::from_value(v).unwrap()
}

#[test]
fn a_condition_sums_its_facts_with_and_or_xor_and_not() {
    let all_lit = read(json!({"and": [{"used": "b1"}, {"used": "b2"}]}));
    let mut seen = Seen {
        used: vec!["b1"],
        ..Seen::default()
    };
    assert!(!all_lit.holds(&seen));
    seen.used.push("b2");
    assert!(all_lit.holds(&seen));
    let one = read(json!({"xor": [{"died": "a"}, {"died": "b"}, {"switch": "gate"}]}));
    seen.died = vec!["a", "b"];
    assert!(!one.holds(&seen), "two of three");
    seen.on = vec!["gate"];
    assert!(one.holds(&seen), "three of three is odd");
    let rest = read(json!({"or": [{"groupDead": "pack"}, {"not": {"entered": [[0, 0], [10, 0], [0, 10]]}}]}));
    assert!(rest.holds(&seen));
    assert!(read(json!({"phase": {"unit": "hydra", "phase": "burn"}})).holds(&seen));
}

#[test]
fn a_switch_reads_from_its_record_and_names_what_its_condition_does() {
    let r = json!({"name": "Gate up", "when": {"and": [{"died": "boss"}, {"used": "lever"}, {"switch": "bridge"}]}, "fight": "boss"});
    let switches = read_switches("fen", vec![("gate".into(), r.clone())]);
    let s = &switches[0];
    assert_eq!(
        (s.id.as_str(), s.shown(), s.fight.as_str()),
        ("gate", "Gate up", "boss")
    );
    let named = s.when.named();
    assert_eq!(named.units, ["boss"]);
    assert_eq!(named.objects, ["lever"]);
    assert_eq!(named.switches, ["bridge"]);

    let bad = |v: serde_json::Value| switch_problem(v.as_object().unwrap());
    assert_eq!(bad(r.clone()), None);
    assert!(
        bad(json!({"when": {"and": []}}))
            .unwrap()
            .contains("joins nothing")
    );
    assert!(
        bad(json!({"when": {"entered": [[0, 0], [1, 1]]}}))
            .unwrap()
            .contains("three corners")
    );
    assert!(bad(json!({"when": {"lit": "x"}})).is_some(), "not a condition");
    assert!(bad(json!({})).is_some(), "needs when");
}
