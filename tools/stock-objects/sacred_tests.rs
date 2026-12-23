use super::sacred::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 70] = [
    ("bell frame", 8.5),
    ("blood altar", 3.5),
    ("bone pile", 1.34),
    ("brazier", 7.95),
    ("broken headstones 1", 1.33),
    ("broken headstones 2", 1.12),
    ("broken headstones 3", 1.26),
    ("broken headstones 4", 1.26),
    ("candle rack", 4.32),
    ("censer", 10.5),
    ("column pair and lintel", 14.6),
    ("cross gravestone", 3.6),
    ("crypt stair", 2.0),
    ("effigy tomb", 3.7),
    ("fluted column", 16.0),
    ("giant stone head", 7.6),
    ("gong", 6.4),
    ("grave crosses 1", 3.25),
    ("grave crosses 2", 3.93),
    ("grave crosses 3", 4.15),
    ("grave crosses 4", 4.39),
    ("grave mound", 0.4),
    ("gravestone", 3.3),
    ("graveyard gate", 8.2),
    ("hangman's gallows", 12.1),
    ("headstones 1", 2.58),
    ("headstones 2", 3.75),
    ("headstones 3", 2.52),
    ("headstones 4", 3.65),
    ("headstones 5", 3.15),
    ("headstones 6", 2.64),
    ("holy water font", 3.77),
    ("idol", 5.7),
    ("leaning gravestone", 2.61),
    ("lectern", 3.96),
    ("lychgate", 12.8),
    ("marble altar", 3.9),
    ("mausoleum", 12.6),
    ("obelisk", 17.8),
    ("offering bowl", 1.3),
    ("open coffin", 1.65),
    ("open grave", 4.1),
    ("pedestal", 3.8),
    ("prayer mat", 0.09),
    ("praying statue", 7.5),
    ("reaper statue", 9.6),
    ("roadside shrine", 7.5),
    ("robed statue", 7.5),
    ("sarcophagus", 3.8),
    ("skull piles 1", 1.5),
    ("skull piles 2", 1.5),
    ("skull piles 3", 1.5),
    ("skull piles 4", 1.5),
    ("small shrine", 6.0),
    ("spiked iron fence", 5.2),
    ("stained glass panel", 8.05),
    ("standing brazier", 9.85),
    ("stone altar", 3.58),
    ("stone tomb", 2.95),
    ("sword statue", 8.3),
    ("temple column 1", 14.0),
    ("temple column 2", 18.0),
    ("temple column 3", 22.0),
    ("wall banner", 9.07),
    ("winged statue", 7.87),
    ("wooden coffin", 1.35),
    ("wooden grave markers 1", 3.31),
    ("wooden grave markers 2", 3.31),
    ("wooden grave markers 3", 3.31),
    ("wooden grave markers 4", 3.31),
];

#[test]
fn sacred_keep_their_old_heights() {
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
