use super::arcane::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 68] = [
    ("alembic rig", 3.56),
    ("arcane shards 1", 1.95),
    ("arcane shards 2", 2.06),
    ("arcane shards 3", 1.93),
    ("arcane shards 4", 1.95),
    ("astrolabe", 5.6),
    ("cell bars", 9.0),
    ("cell door", 8.0),
    ("drain pipe", 3.9),
    ("dungeon pillar", 13.0),
    ("elven lamp", 8.31),
    ("executioner's block", 4.99),
    ("floating crystal", 8.0),
    ("floating stones 1", 3.8),
    ("floating stones 2", 5.1),
    ("floating stones 3", 5.43),
    ("floating stones 4", 5.43),
    ("floor cage", 5.2),
    ("floor manacles", 0.2),
    ("gem piles 1", 0.67),
    ("gem piles 2", 0.7),
    ("gem piles 3", 0.75),
    ("gem piles 4", 0.71),
    ("golden idol", 2.15),
    ("grasping ward", 9.0),
    ("guillotine", 12.0),
    ("hanging cage", 12.0),
    ("iron maiden", 7.5),
    ("iron strongbox", 1.6),
    ("iron-bound door", 8.0),
    ("jailer's desk", 3.6),
    ("jewelled crown", 0.7),
    ("ley pylon", 15.6),
    ("mage's staff", 7.55),
    ("money sack", 1.7),
    ("open treasure chest", 3.9),
    ("orb on a stand", 4.45),
    ("planar rift", 11.27),
    ("portal arch", 15.4),
    ("pressure plate", 0.2),
    ("rune circle", 0.13),
    ("runestones 1", 4.54),
    ("runestones 2", 4.59),
    ("runestones 3", 3.89),
    ("runestones 4", 3.56),
    ("runestones 5", 4.73),
    ("scattered coins 1", 0.15),
    ("scattered coins 2", 0.15),
    ("scattered coins 3", 0.15),
    ("scattered coins 4", 0.15),
    ("sewer grate", 0.14),
    ("slop bucket", 1.55),
    ("spellbook on a stand", 3.6),
    ("spike pit cover", 2.0),
    ("straw pallet", 0.35),
    ("summoning circle", 0.8),
    ("torture rack", 3.7),
    ("treasure chest", 3.02),
    ("treasure heap 1", 1.36),
    ("treasure heap 2", 1.53),
    ("treasure heap 3", 1.35),
    ("treasure heap 4", 1.29),
    ("treasure heap 5", 1.28),
    ("treasure hoard", 2.2),
    ("wall lever", 6.0),
    ("wall sconce skull", 6.7),
    ("wall shackles", 6.2),
    ("wizard's table", 3.7),
];

#[test]
fn arcane_keep_their_old_heights() {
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
