use super::mines::build;
use std::collections::BTreeMap;

#[test]
fn every_fitting_builds_at_its_old_height() {
    let heights: BTreeMap<String, f64> = build()
        .into_iter()
        .map(|m| {
            let mut d = m.definition().unwrap();
            wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
            (m.name, d["height"].as_f64().unwrap())
        })
        .collect();
    assert_eq!(heights.len(), 10);
    let old = [
        ("mine cart", 3.9),
        ("mine rails", 0.6),
        ("mine timbering", 9.9),
        ("pickaxe", 0.3),
        ("ore lumps", 1.4),
        ("mine lantern", 7.),
        ("crate stack", 3.8),
        ("spoil heap", 3.1),
        ("shovel and pick", 4.32),
        ("timber prop", 8.6),
    ];
    for (name, high) in old {
        assert!((heights[name] - high).abs() < 0.15, "{name}: {}", heights[name]);
    }
}
