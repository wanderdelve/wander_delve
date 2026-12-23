use super::household::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 15] = [
    ("bed", 3.4),
    ("candlestick", 2.24),
    ("cauldron", 3.08),
    ("chair", 3.4),
    ("chest", 2.53),
    ("cooking pot on tripod", 4.9),
    ("cot", 2.0),
    ("dresser with plates", 6.0),
    ("hearth", 11.5),
    ("loom", 5.0),
    ("rug", 0.14),
    ("shelf", 6.0),
    ("spinning wheel", 4.5),
    ("table setting", 0.7),
    ("wardrobe", 6.85),
];

#[test]
fn every_household_thing_builds_near_its_old_height() {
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
