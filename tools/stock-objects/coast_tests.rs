use super::coast::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 10] = [
    ("anchor", 6.25),
    ("beached boat", 5.57),
    ("crab pot", 2.08),
    ("fish crates", 4.4),
    ("fish drying rack", 5.7),
    ("harbour lamp", 14.5),
    ("mooring post", 4.0),
    ("net rack", 6.0),
    ("rowboat", 3.2),
    ("upturned boat", 3.2),
];

#[test]
fn coast_keep_their_old_heights() {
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
