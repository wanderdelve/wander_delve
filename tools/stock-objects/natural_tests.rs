use super::natural::build;
use std::collections::BTreeMap;

#[test]
fn every_formation_builds_at_its_old_height() {
    let heights: BTreeMap<String, f64> = build()
        .into_iter()
        .map(|m| {
            let mut d = m.definition().unwrap();
            wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
            (m.name, d["height"].as_f64().unwrap())
        })
        .collect();
    assert_eq!(heights.len(), 17);
    let old = [
        ("cave column", 30.),
        ("flowstone", 3.3),
        ("stalactites", 8.6),
        ("stalactites 3", 10.4),
        ("stalagmites", 8.),
        ("stalagmites 2", 8.72),
        ("stalagmites 5", 5.69),
    ];
    for (name, high) in old {
        assert!((heights[name] - high).abs() < 0.02, "{name}: {}", heights[name]);
    }
    assert!((heights["hanging roots"] - 7.4).abs() < 0.1);
}
