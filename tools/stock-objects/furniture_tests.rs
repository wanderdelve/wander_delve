use super::furniture::build;
use std::collections::BTreeMap;

/// Every piece of furniture, and its old height, which rooms are furnished to.
const OLD: [(&str, f64); 61] = [
    ("armchair", 4.1),
    ("bathtub", 2.4),
    ("birdcage", 6.2),
    ("blanket box", 1.8),
    ("bookshelf 1", 6.),
    ("bookshelf 2", 6.),
    ("bookshelf 3", 6.),
    ("bookshelf 4", 6.),
    ("bunk bed", 6.6),
    ("coat rack", 5.6),
    ("cold fireplace", 14.),
    ("cot", 1.35),
    ("cradle", 1.6),
    ("cushion", 0.45),
    ("double bed", 3.),
    ("dresser", 3.),
    ("empty shelves", 6.),
    ("flat chest", 1.8),
    ("floor rug", 0.09),
    ("folding screen", 5.95),
    ("four-poster bed", 8.3),
    ("fur rug", 0.3),
    ("grandfather clock", 7.2),
    ("hat stand", 5.55),
    ("iron stove", 8.1),
    ("king bed", 3.),
    ("long table", 2.8),
    ("low table", 1.3),
    ("nightstand", 2.),
    ("open door", 10.8),
    ("open inner door", 8.8),
    ("pew", 3.7),
    ("plain chest", 2.85),
    ("rocking chair", 3.7),
    ("roll-top desk", 4.),
    ("round rug", 0.09),
    ("round table", 2.85),
    ("runner rug", 0.08),
    ("settle", 4.2),
    ("side chair", 3.5),
    ("sideboard", 3.),
    ("single bed", 3.),
    ("small hearth", 4.3),
    ("small round table", 2.7),
    ("spinning stool", 2.2),
    ("standing mirror", 6.2),
    ("stone fireplace", 14.),
    ("straw bed", 0.8),
    ("sword stand", 3.8),
    ("tall bookcase 1", 8.),
    ("tall bookcase 2", 8.),
    ("tall bookcase 3", 8.),
    ("three-legged stool", 1.78),
    ("throne", 10.3),
    ("trestle table", 2.85),
    ("umbrella stand", 3.7),
    ("wall mirror", 6.8),
    ("wall shelf", 5.35),
    ("wardrobe", 7.3),
    ("wash stand", 3.7),
    ("writing desk", 3.1),
];

#[test]
fn every_piece_of_furniture_builds_near_its_old_height() {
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
        .filter(|(name, high)| (heights[*name] - high).abs() > (high * 0.06).max(0.08))
        .map(|(name, high)| format!("{name}: {} for {high}", heights[*name]))
        .collect();
    assert!(off.is_empty(), "{off:#?}");
}
