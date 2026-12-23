use super::street::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 53] = [
    ("barrel fire", 7.25),
    ("baskets 1", 1.46),
    ("baskets 2", 1.72),
    ("baskets 3", 1.25),
    ("baskets 4", 1.51),
    ("cart axle", 3.7),
    ("cart of produce", 1.9),
    ("chimney pot", 2.48),
    ("cobbled drain", 0.14),
    ("covered stall", 7.57),
    ("crossroads sign", 9.0),
    ("double lamp post", 10.3),
    ("drinking fountain", 5.0),
    ("empty crates", 2.9),
    ("flower cart", 3.2),
    ("fruit stall", 2.85),
    ("garden bench", 1.8),
    ("hay bale", 2.0),
    ("horse trough", 1.85),
    ("low stone wall 1", 1.78),
    ("low stone wall 2", 1.72),
    ("low stone wall 3", 1.79),
    ("low stone wall 4", 1.76),
    ("market bell", 9.1),
    ("milestone", 3.8),
    ("notice board", 8.4),
    ("picket fence 1", 3.6),
    ("picket fence 2", 3.6),
    ("pillory", 5.8),
    ("plank footbridge", 4.0),
    ("push cart", 11.1),
    ("raised toll bar", 23.05),
    ("road marker", 4.0),
    ("shop sign", 8.05),
    ("standing torch", 7.37),
    ("stepping logs 1", 0.47),
    ("stepping logs 2", 0.47),
    ("stepping logs 3", 0.47),
    ("stocks", 4.0),
    ("stone archway", 14.0),
    ("stone bridge", 5.21),
    ("stone lantern", 5.1),
    ("stone well", 7.4),
    ("striped awning", 8.43),
    ("town fountain", 8.7),
    ("village lamp", 9.15),
    ("wall torch", 6.95),
    ("wanted poster", 6.0),
    ("water pump", 5.22),
    ("wattle fence", 4.0),
    ("well curb", 5.0),
    ("wooden park bench", 3.4),
    ("wrought iron gate", 8.0),
];

#[test]
fn street_keep_their_old_heights() {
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
