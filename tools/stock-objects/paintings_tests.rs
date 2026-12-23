use super::paintings::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 42] = [
    ("flowers and a potted plant", 6.46),
    ("flowers in a vase", 6.91),
    ("painting of a cliff above blossom trees", 7.41),
    ("painting of a dark wood", 6.64),
    ("painting of a deep forest", 6.84),
    ("painting of a forest's edge", 6.31),
    ("painting of a marsh wood", 6.84),
    ("painting of a meadow with lone trees", 6.4),
    ("painting of a pine forest", 8.11),
    ("painting of a shore under autumn trees", 6.84),
    ("painting of a snowfield", 7.25),
    ("painting of an island across the water", 6.86),
    ("painting of bluebells", 6.36),
    ("painting of late snow on the moors", 7.41),
    ("painting of open grassland", 6.86),
    ("painting of pines on a bare slope", 6.29),
    ("painting of poppies", 6.45),
    ("painting of stony hills", 6.66),
    ("painting of the moors", 7.04),
    ("painting of the sea at dusk", 7.11),
    ("painting of trees in blossom", 6.75),
    ("portrait of a bearded smith", 6.46),
    ("portrait of a grey-bearded elder", 7.04),
    ("portrait of a horned sage", 7.04),
    ("portrait of a knight", 8.01),
    ("portrait of a lady in black", 7.81),
    ("portrait of a lady in blue", 7.11),
    ("portrait of a merchant", 6.64),
    ("portrait of a painted hunter", 6.86),
    ("portrait of a priestess", 7.31),
    ("portrait of a red-haired woman", 6.95),
    ("portrait of a scarred sellsword", 6.44),
    ("portrait of a scholar with long ears", 6.46),
    ("portrait of a tusked chieftain", 6.84),
    ("portrait of a young noble", 7.81),
    ("portrait of an old woman", 6.55),
    ("still life with a ham", 6.34),
    ("still life with a lamp and scroll", 6.54),
    ("still life with books and a candle", 6.55),
    ("still life with bread and cheese", 6.64),
    ("still life with fish", 6.46),
    ("still life with fruit", 6.71),
];

#[test]
fn paintings_keep_their_old_heights() {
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
