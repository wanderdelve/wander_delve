use super::lands::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 91] = [
    ("adobe oven", 3.4),
    ("agave 1", 2.82),
    ("agave 2", 2.94),
    ("agave 3", 2.93),
    ("barrel cactus 1", 1.26),
    ("barrel cactus 2", 1.91),
    ("barrel cactus 3", 1.35),
    ("barrel cactus 4", 1.55),
    ("bog bubbles 1", 0.25),
    ("bog bubbles 2", 0.26),
    ("bog bubbles 3", 0.24),
    ("clay water jars 1", 2.92),
    ("clay water jars 2", 3.08),
    ("clay water jars 3", 2.93),
    ("cypress knees 1", 2.31),
    ("cypress knees 2", 2.85),
    ("cypress knees 3", 2.61),
    ("cypress knees 4", 2.88),
    ("dead bush 1", 2.77),
    ("dead bush 2", 2.68),
    ("dead bush 3", 2.94),
    ("dead bush 4", 2.71),
    ("dead bush 5", 2.7),
    ("desert skull", 1.44),
    ("frozen pond patch", 0.18),
    ("frozen statue", 8.4),
    ("giant lily", 1.5),
    ("half-buried pillar", 5.46),
    ("hanging moss 1", 10.94),
    ("hanging moss 2", 11.57),
    ("hanging moss 3", 11.49),
    ("hanging moss 4", 10.74),
    ("hide yurt", 10.0),
    ("ice chunks 1", 1.44),
    ("ice chunks 2", 1.32),
    ("ice chunks 3", 1.24),
    ("ice chunks 4", 1.53),
    ("ice fishing hole", 2.96),
    ("ice spikes 1", 10.86),
    ("ice spikes 2", 11.05),
    ("ice spikes 3", 7.2),
    ("ice spikes 4", 6.99),
    ("ice spikes 5", 7.22),
    ("icicles 1", 9.3),
    ("icicles 2", 9.3),
    ("icicles 3", 9.3),
    ("icicles 4", 9.3),
    ("oasis palm sapling", 8.37),
    ("prickly pear 1", 3.04),
    ("prickly pear 2", 2.91),
    ("prickly pear 3", 3.15),
    ("reed hut", 12.4),
    ("rotten stump 1", 2.44),
    ("rotten stump 2", 3.31),
    ("rotten stump 3", 2.23),
    ("rotten stump 4", 1.83),
    ("saguaro cactus 1", 11.49),
    ("saguaro cactus 2", 12.64),
    ("saguaro cactus 3", 11.12),
    ("saguaro cactus 4", 13.18),
    ("saguaro cactus 5", 10.84),
    ("sandstone hoodoo 1", 16.66),
    ("sandstone hoodoo 2", 10.3),
    ("sandstone hoodoo 3", 12.92),
    ("sandstone hoodoo 4", 15.67),
    ("sled", 1.25),
    ("snowdrift 1", 0.49),
    ("snowdrift 2", 0.93),
    ("snowdrift 3", 0.96),
    ("snowdrift 4", 0.82),
    ("snowdrift 5", 0.48),
    ("snowman", 6.65),
    ("snowy firs 1", 9.85),
    ("snowy firs 2", 10.7),
    ("snowy firs 3", 14.21),
    ("snowy firs 4", 12.49),
    ("snowy rocks 1", 1.92),
    ("snowy rocks 2", 2.72),
    ("snowy rocks 3", 1.93),
    ("snowy rocks 4", 1.91),
    ("sun-bleached wagon wheel", 0.35),
    ("sunken cart", 2.7),
    ("swamp lantern", 6.08),
    ("swamp mound 1", 0.87),
    ("swamp mound 2", 0.81),
    ("swamp mound 3", 0.73),
    ("swamp mound 4", 0.77),
    ("termite mound", 8.0),
    ("tumbleweed 1", 2.26),
    ("tumbleweed 2", 2.07),
    ("tumbleweed 3", 2.09),
];

#[test]
fn lands_keep_their_old_heights() {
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
