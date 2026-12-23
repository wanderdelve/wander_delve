use super::walls::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 32] = [
    ("candle shelf", 6.15),
    ("crossed axes", 7.54),
    ("crossed swords", 7.54),
    ("dangling chain", 8.2),
    ("framed painting 1", 7.0),
    ("framed painting 2", 7.0),
    ("framed painting 3", 7.0),
    ("grand painting", 8.0),
    ("grand portrait", 9.0),
    ("hanging chains", 7.2),
    ("heraldic crest", 7.3),
    ("long tapestry", 11.3),
    ("mounted antlers", 8.12),
    ("mounted boar head", 6.3),
    ("mounted stag head", 7.94),
    ("narrow hanging", 9.2),
    ("plaque", 6.2),
    ("portrait 1", 6.8),
    ("portrait 2", 6.8),
    ("portrait 3", 6.8),
    ("sea chart", 7.0),
    ("shield and spears", 8.56),
    ("short tapestry", 8.3),
    ("small painting 1", 6.4),
    ("small painting 2", 6.4),
    ("small painting 3", 6.4),
    ("wall candle", 6.25),
    ("wall lamp", 6.3),
    ("wall manacles", 5.9),
    ("wall map", 7.0),
    ("wall weapon rack", 8.7),
    ("wide tapestry", 10.3),
];

#[test]
fn walls_keep_their_old_heights() {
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
