use super::village::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 19] = [
    ("barrel", 3.0),
    ("barrel stack", 6.0),
    ("bench", 1.75),
    ("chopping block", 3.61),
    ("crate", 2.0),
    ("crate stack", 4.6),
    ("handcart", 3.05),
    ("hanging sign", 9.0),
    ("lamp post", 9.0),
    ("large crate", 3.5),
    ("mailbox", 5.35),
    ("sack", 2.28),
    ("sack pile", 3.65),
    ("signpost", 8.0),
    ("stool", 1.9),
    ("table", 2.75),
    ("wagon wheel", 3.53),
    ("water bucket", 1.3),
    ("woodpile", 3.0),
];

#[test]
fn village_keep_their_old_heights() {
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
