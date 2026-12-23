use super::ruins::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 11] = [
    ("broken pillar", 7.0),
    ("broken statue", 7.13),
    ("broken steps", 3.11),
    ("dead tree", 12.66),
    ("fallen column", 2.2),
    ("fallen masonry", 3.25),
    ("grave mound", 1.6),
    ("iron fence", 5.4),
    ("ruined arch", 13.3),
    ("ruined wall", 8.0),
    ("tomb", 3.5),
];

#[test]
fn ruins_keep_their_old_heights() {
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
