use super::fort::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 15] = [
    ("archery target", 5.21),
    ("arrow barrel", 4.9),
    ("ballista", 4.57),
    ("banner pole", 16.65),
    ("battlement", 4.4),
    ("brazier", 9.2),
    ("cannon", 3.96),
    ("cannonball pile", 2.05),
    ("cold brazier", 4.87),
    ("portcullis", 11.0),
    ("sack wall", 3.64),
    ("supply crates", 5.2),
    ("training dummy", 7.2),
    ("watchfire", 11.62),
    ("weapon rack", 5.2),
];

#[test]
fn fort_keeps_its_old_heights() {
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
