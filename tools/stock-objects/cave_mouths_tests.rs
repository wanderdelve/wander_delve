use super::cave_mouths::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height. One happens to be near pi.
#[allow(clippy::approx_constant)]
const OLD: [(&str, f64); 12] = [
    ("mine portal 1", 13.43),
    ("mine portal 2", 13.04),
    ("mine portal 3", 13.5),
    ("mouth boulders 1", 3.28),
    ("mouth boulders 2", 3.19),
    ("mouth boulders 3", 3.14),
    ("mouth lintel 1", 3.54),
    ("mouth lintel 2", 3.6),
    ("mouth lintel 3", 3.77),
    ("mouth side rock 1", 6.88),
    ("mouth side rock 2", 7.82),
    ("mouth side rock 3", 7.9),
];

#[test]
fn cave_mouths_keep_their_old_heights() {
    let heights: BTreeMap<String, f64> = build()
        .into_iter()
        .map(|m| {
            let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
            wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
                .unwrap_or_else(|e| panic!("{}: {e}", m.name));
            (m.name, d["height"].as_f64().unwrap())
        })
        .collect();
    assert_eq!(heights.len(), OLD.len() + 9, "and the nine newer pieces");
    let off: Vec<String> = OLD
        .iter()
        .filter(|(name, high)| (heights[*name] - high).abs() > (high * 0.12).max(0.1))
        .map(|(name, high)| format!("{name}: {} for {high}", heights[*name]))
        .collect();
    assert!(off.is_empty(), "{off:#?}");
}

#[test]
fn the_newer_mouth_pieces_fit_the_4_ft_grid() {
    let all = build();
    for (name, wide) in [
        ("mouth overhang 1", 8.0),
        ("mouth overhang 2", 12.0),
        ("mouth overhang 3", 16.0),
    ] {
        let m = all.iter().find(|m| m.name == name).unwrap();
        let reach = |p: &crate::kit::Piece| p.at[0].abs() + p.size[0] / 2.0;
        let w = 2.0 * m.pieces.iter().map(reach).fold(0.0, f64::max);
        assert!((w - wide).abs() < 1.5, "{name}: {w} wide");
    }
    for name in ["mouth lip 1", "mouth rubble 3"] {
        let m = all.iter().find(|m| m.name == name).unwrap();
        assert_eq!(m.tags, ["cave", "mouth", "natural"]);
    }
}
