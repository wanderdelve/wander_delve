use super::woodland::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 9] = [
    ("animal burrow", 1.5),
    ("beast bones", 2.43),
    ("berry bush", 2.95),
    ("hollow log", 3.7),
    ("mushroom ring", 1.1),
    ("spider egg sacs", 3.96),
    ("spider web", 10.0),
    ("wildflowers", 1.73),
    ("wolf den", 6.5),
];

#[test]
fn every_woodland_thing_builds_near_its_old_height() {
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
