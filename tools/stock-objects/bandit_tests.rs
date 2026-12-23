use super::bandit::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 11] = [
    ("bedroll", 1.1),
    ("campfire", 5.55),
    ("cook spit", 4.0),
    ("large tent", 12.0),
    ("lean-to", 5.58),
    ("lookout post", 16.0),
    ("loot pile", 2.2),
    ("spiked barricade", 4.64),
    ("tent", 5.13),
    ("wanted poster", 6.0),
    ("weapon rack", 7.0),
];

#[test]
fn bandit_keep_their_old_heights() {
    let heights: BTreeMap<String, f64> = build()
        .into_iter()
        .map(|m| {
            let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
            wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
                .unwrap_or_else(|e| panic!("{}: {e}", m.name));
            (m.name, d["height"].as_f64().unwrap())
        })
        .collect();
    assert_eq!(heights.len(), OLD.len());
    let off: Vec<String> = OLD
        .iter()
        .filter(|(name, high)| (heights[*name] - high).abs() > (high * 0.12).max(0.1))
        .map(|(name, high)| format!("{name}: {} for {high}", heights[*name]))
        .collect();
    assert!(off.is_empty(), "{off:#?}");
}
