use super::war::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 45] = [
    ("archery target", 5.01),
    ("barricade of crates", 5.4),
    ("blood banner", 15.2),
    ("bone throne", 7.85),
    ("burnt-out campfire", 0.43),
    ("campfire", 4.75),
    ("catapult", 6.98),
    ("cheval de frise", 3.8),
    ("dropped shields 1", 0.35),
    ("dropped shields 2", 0.35),
    ("dropped shields 3", 0.35),
    ("dropped shields 4", 0.35),
    ("dropped swords 1", 0.14),
    ("dropped swords 2", 0.14),
    ("dropped swords 3", 0.14),
    ("ground spikes 1", 2.48),
    ("ground spikes 2", 2.52),
    ("ground spikes 3", 2.46),
    ("lean-to", 5.55),
    ("log seat", 1.2),
    ("long pennant", 12.0),
    ("mantlet", 5.97),
    ("palisade", 10.6),
    ("palisade corner", 9.9),
    ("palisade gate", 12.1),
    ("palisade gateway", 15.6),
    ("palisade wall 1", 9.43),
    ("palisade wall 2", 8.22),
    ("palisade wall 3", 10.67),
    ("quiver stand", 4.5),
    ("ridge tent", 5.08),
    ("round command tent", 15.0),
    ("sandbags", 2.2),
    ("sheaf of arrows", 3.1),
    ("siege ladder", 21.37),
    ("siege ram", 9.03),
    ("skull totem", 11.85),
    ("small tent", 3.43),
    ("spear rack", 7.8),
    ("supply wagon", 5.3),
    ("training dummy", 6.3),
    ("war banner", 14.8),
    ("war drum", 2.48),
    ("washing line", 7.0),
    ("watch platform", 15.2),
];

#[test]
fn war_keep_their_old_heights() {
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
