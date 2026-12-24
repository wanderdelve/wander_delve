use super::farmyard::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 87] = [
    ("apple crate", 1.8),
    ("beanpoles 1", 6.0),
    ("beanpoles 2", 6.0),
    ("beanpoles 3", 6.0),
    ("brake wheel", 11.8),
    ("butter churn", 5.4),
    ("cabbages 1", 0.9),
    ("cabbages 2", 0.93),
    ("cabbages 3", 0.85),
    ("cabbages 4", 0.79),
    ("carrot tops 1", 0.73),
    ("carrot tops 2", 0.92),
    ("carrot tops 3", 0.72),
    ("chicken coop", 5.6),
    ("cider press", 7.1),
    ("corn 1", 7.42),
    ("corn 2", 7.36),
    ("corn 3", 7.23),
    ("corn 4", 7.12),
    ("corn shock", 6.0),
    ("feed trough", 1.8),
    ("grain silo", 20.0),
    ("grapevines 1", 5.0),
    ("grapevines 2", 5.0),
    ("grapevines 3", 5.0),
    ("hay piles 1", 2.63),
    ("hay piles 2", 2.18),
    ("hay piles 3", 2.37),
    ("hay piles 4", 2.89),
    ("hen roost", 4.63),
    ("ladder 1", 3.3),
    ("ladder 2", 3.3),
    ("large waterwheel", 24.7),
    ("long rail fence 1", 4.15),
    ("long rail fence 2", 4.15),
    ("long stone wall 1", 2.55),
    ("long stone wall 2", 2.55),
    ("milk cans", 2.55),
    ("millstones", 9.0),
    ("nesting boxes", 6.1),
    ("orchard ladder", 10.78),
    ("pig pen", 3.2),
    ("pitchfork", 7.0),
    ("potato sacks", 2.3),
    ("pumpkin", 2.12),
    ("pumpkins 1", 1.25),
    ("pumpkins 2", 1.64),
    ("pumpkins 3", 1.51),
    ("pumpkins 4", 1.68),
    ("rabbit hutch", 4.1),
    ("rail fence 1", 3.76),
    ("rail fence 10", 4.02),
    ("rail fence 11", 4.26),
    ("rail fence 12", 3.99),
    ("rail fence 13", 3.85),
    ("rail fence 14", 3.69),
    ("rail fence 15", 4.41),
    ("rail fence 16", 3.79),
    ("rail fence 17", 3.88),
    ("rail fence 18", 4.17),
    ("rail fence 19", 3.79),
    ("rail fence 2", 3.98),
    ("rail fence 20", 4.11),
    ("rail fence 21", 4.24),
    ("rail fence 22", 3.88),
    ("rail fence 23", 3.78),
    ("rail fence 24", 4.04),
    ("rail fence 3", 4.32),
    ("rail fence 4", 4.42),
    ("rail fence 5", 4.2),
    ("rail fence 6", 4.42),
    ("rail fence 7", 4.0),
    ("rail fence 8", 4.31),
    ("rail fence 9", 3.83),
    ("rake", 6.05),
    ("round haystack", 10.0),
    ("scarecrow with hat", 7.8),
    ("scythe", 6.06),
    ("seed furrows", 0.6),
    ("wheat 1", 3.37),
    ("wheat 2", 3.39),
    ("wheat 3", 3.37),
    ("wheat 4", 3.38),
    ("wheelbarrow of dung", 2.2),
    ("windmill sails, bottom", 22.85),
    ("windmill sails, top", 22.06),
    ("windvane post", 12.7),
];

#[test]
fn farmyard_keep_their_old_heights() {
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
