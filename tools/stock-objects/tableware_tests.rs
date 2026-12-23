use super::tableware::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 53] = [
    ("book", 0.2),
    ("book piles 1", 0.73),
    ("book piles 2", 0.99),
    ("book piles 3", 1.76),
    ("book piles 4", 1.95),
    ("bottles 1", 1.6),
    ("bottles 2", 1.61),
    ("bottles 3", 1.55),
    ("bottles 4", 1.61),
    ("bowl of stew", 0.44),
    ("bread basket", 0.9),
    ("bread loaf", 0.47),
    ("candelabra", 3.95),
    ("candle", 1.15),
    ("candle dish", 0.95),
    ("cauldron", 2.58),
    ("chandelier", 11.4),
    ("clay jug", 1.6),
    ("clay pots 1", 1.95),
    ("clay pots 2", 1.83),
    ("clay pots 3", 1.88),
    ("clay pots 4", 1.88),
    ("clay pots 5", 2.05),
    ("cooking pot", 1.3),
    ("cooking tripod", 4.15),
    ("fish on a plate", 0.24),
    ("fruit bowl", 1.05),
    ("frying pan", 0.16),
    ("goblet", 1.2),
    ("ham hock", 0.9),
    ("hand lantern", 1.4),
    ("hanging lantern", 9.6),
    ("inkwell and quill", 1.31),
    ("oil lamp", 0.6),
    ("open book", 0.15),
    ("plate", 0.09),
    ("potted plant", 2.75),
    ("scroll", 0.3),
    ("scroll piles 1", 0.81),
    ("scroll piles 2", 0.81),
    ("scroll piles 3", 0.81),
    ("tankard", 0.9),
    ("urns 1", 3.28),
    ("urns 2", 2.75),
    ("urns 3", 2.89),
    ("urns 4", 2.79),
    ("urns 5", 3.23),
    ("vase of flowers", 2.13),
    ("wheel of cheese", 0.5),
    ("window box", 1.43),
    ("wine bottle", 1.7),
    ("wooden bowl", 0.4),
    ("wooden mug", 0.85),
];

#[test]
fn tableware_keep_their_old_heights() {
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
