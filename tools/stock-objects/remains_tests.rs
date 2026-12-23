use super::remains::build;
use std::collections::BTreeMap;

/// Every one of the remains, and its old height.
const OLD: [(&str, f64); 42] = [
    ("antler pile", 1.16),
    ("ash piles 1", 0.26),
    ("ash piles 2", 0.29),
    ("ash piles 3", 0.22),
    ("beast carcass", 2.77),
    ("big nest", 1.4),
    ("blood spatter 1", 0.07),
    ("blood spatter 2", 0.07),
    ("blood spatter 3", 0.07),
    ("bone pile", 1.0),
    ("charred beams 1", 1.28),
    ("charred beams 2", 1.16),
    ("charred beams 3", 1.15),
    ("charred post", 9.1),
    ("cocoon cluster 1", 3.0),
    ("cocoon cluster 2", 3.3),
    ("cocoon cluster 3", 3.16),
    ("collapsed rafters", 7.58),
    ("drying fish rack", 6.64),
    ("egg sac", 2.1),
    ("eggs 1", 1.17),
    ("eggs 2", 1.05),
    ("eggs 3", 1.26),
    ("eggs 4", 1.37),
    ("giant ribcage", 7.36),
    ("giant skull", 8.31),
    ("loose bones 1", 0.23),
    ("loose bones 2", 0.23),
    ("loose bones 3", 0.23),
    ("loose bones 4", 0.23),
    ("loose bones 5", 0.23),
    ("mammoth tusks", 10.75),
    ("mounted antlers", 8.3),
    ("scorch mark", 0.07),
    ("skeleton in armor", 3.9),
    ("skeletons 1", 0.65),
    ("skeletons 2", 0.65),
    ("skeletons 3", 0.65),
    ("skeletons 4", 0.65),
    ("spider cocoon", 8.6),
    ("trophy pole", 9.95),
    ("wolf trap", 0.6),
];

#[test]
fn every_one_of_the_remains_builds_near_its_old_height() {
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
