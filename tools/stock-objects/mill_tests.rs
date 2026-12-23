use super::mill::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 12] = [
    ("bark heap", 1.8),
    ("cut stumps", 1.67),
    ("log chute", 6.8),
    ("log pile", 5.5),
    ("plank stack", 3.0),
    ("saw bench", 4.7),
    ("sawdust pile", 2.0),
    ("sawhorse", 3.2),
    ("sawhorse with log", 5.5),
    ("single log", 2.15),
    ("timber crane", 14.16),
    ("waterwheel", 15.77),
];

#[test]
fn mill_keep_their_old_heights() {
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
