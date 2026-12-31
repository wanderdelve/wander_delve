use super::waterfalls::{SECTION_FT, STEPS, VARIANTS, WIDE_FT, build};
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 49] = [
    ("cascade fall 12 ft", 12.3),
    ("cascade fall 30 ft", 30.3),
    ("cascade fall 80 ft", 80.3),
    ("curtain fall 12 ft", 12.0),
    ("curtain fall 30 ft", 30.0),
    ("curtain fall 80 ft", 80.0),
    ("fall lip 1", 3.47),
    ("fall lip 2", 3.61),
    ("fall lip 3", 3.6),
    ("fall mist 1", 18.0),
    ("fall mist 2", 36.0),
    ("fall mist 3", 54.0),
    ("fan fall 12 ft", 13.6),
    ("fan fall 30 ft", 31.6),
    ("fan fall 80 ft", 81.6),
    ("outflow fall 12 ft", 15.3),
    ("outflow fall 30 ft", 34.95),
    ("outflow fall 80 ft", 91.0),
    ("plunge fall 12 ft", 12.0),
    ("plunge fall 30 ft", 30.0),
    ("plunge fall 80 ft", 82.7),
    ("punchbowl fall 12 ft", 14.12),
    ("punchbowl fall 30 ft", 32.62),
    ("punchbowl fall 80 ft", 84.5),
    ("rapids 1", 1.75),
    ("rapids 2", 1.75),
    ("rapids 3", 2.42),
    ("rapids 4", 2.58),
    ("segmented fall 12 ft", 13.02),
    ("segmented fall 30 ft", 31.02),
    ("segmented fall 80 ft", 81.02),
    ("sheet fall 12 ft", 13.44),
    ("sheet fall 30 ft", 31.44),
    ("sheet fall 80 ft", 81.44),
    ("splash pool 1", 12.8),
    ("splash pool 2", 20.8),
    ("splash pool 3", 28.8),
    ("standing waves 1", 0.75),
    ("standing waves 2", 0.75),
    ("standing waves 3", 0.75),
    ("tiered fall 12 ft", 12.0),
    ("tiered fall 30 ft", 30.0),
    ("tiered fall 80 ft", 80.05),
    ("trickle fall 12 ft", 13.21),
    ("trickle fall 30 ft", 31.21),
    ("trickle fall 80 ft", 81.21),
    ("white water 1", 0.45),
    ("white water 2", 0.45),
    ("white water 3", 0.45),
];

#[test]
fn waterfalls_keep_their_old_heights() {
    let heights: BTreeMap<String, f64> = build()
        .into_iter()
        .map(|m| {
            let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
            wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
                .unwrap_or_else(|e| panic!("{}: {e}", m.name));
            (m.name, d["height"].as_f64().unwrap())
        })
        .collect();
    assert_eq!(heights.len(), OLD.len() + 2 * STEPS.len() * VARIANTS);
    let off: Vec<String> = OLD
        .iter()
        .filter(|(name, high)| (heights[*name] - high).abs() > (high * 0.12).max(0.1))
        .map(|(name, high)| format!("{name}: {} for {high}", heights[*name]))
        .collect();
    assert!(off.is_empty(), "{off:#?}");
}

#[test]
fn step_cascades_stand_their_drop_high_and_repeat_across_a_river() {
    let all = STEPS.iter().flat_map(|&h| (1..=VARIANTS).map(move |k| (h, k)));
    let all = all.flat_map(|(h, k)| [("", SECTION_FT, h, k), ("wide ", WIDE_FT, h, k)]);
    for (wide, across, h, k) in all {
        let name = format!("{wide}step cascade {h} ft {k}");
        let m = build().into_iter().find(|m| m.name == name).expect(&name);
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let high = d["height"].as_f64().unwrap();
        let drop = f64::from(h);
        assert!(high >= drop && high < drop + 1.2, "{name} is {high} ft high");
        assert_eq!(d["step"], serde_json::json!([across, 0.0, 0.0]), "{name}");
        assert_eq!(d["walkThrough"], serde_json::json!(true), "{name}");
        let pieces = d["pieces"].as_array().unwrap();
        assert!(
            pieces.iter().all(|p| p["repeat"] == "each"),
            "{name} has a piece that doesn't repeat"
        );
        assert!(
            m.tags.contains(&"waterfall") && m.tags.contains(&"step"),
            "{name}"
        );
    }
}
