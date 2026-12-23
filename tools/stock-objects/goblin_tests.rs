use super::goblin::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 13] = [
    ("big gear", 7.17),
    ("contraption", 6.5),
    ("crude machine", 10.2),
    ("explosives crate", 4.5),
    ("gear heap", 1.5),
    ("goblin lamp", 8.24),
    ("oil drum", 3.13),
    ("oil drums", 3.13),
    ("pipes", 6.0),
    ("scaffold", 12.0),
    ("scrap pile", 2.0),
    ("shack wall", 8.0),
    ("smokestack", 24.6),
];

#[test]
fn goblin_keep_their_old_heights() {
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
