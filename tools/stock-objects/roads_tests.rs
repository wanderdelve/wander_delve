use super::roads::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 11] = [
    ("broken cart", 3.63),
    ("cobble patch", 0.2),
    ("dry stone wall", 3.95),
    ("edge stone", 0.6),
    ("ford stones", 0.8),
    ("hitching post", 4.0),
    ("milestone", 3.5),
    ("stepping stones", 0.6),
    ("stone lantern", 6.0),
    ("waymark post", 3.6),
    ("wayside shrine", 4.2),
];

#[test]
fn roads_keep_their_old_heights() {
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
