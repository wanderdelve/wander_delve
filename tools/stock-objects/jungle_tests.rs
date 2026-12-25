use super::jungle::build;
use serde_json::{Map, Value};

fn prepared(name: &str) -> Map<String, Value> {
    let m = build().into_iter().find(|m| m.name == name).unwrap();
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

fn height(name: &str) -> f64 {
    prepared(name)["height"].as_f64().unwrap()
}

#[test]
fn every_jungle_object_builds_with_tags() {
    let all = build();
    assert_eq!(all.len(), 19);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        assert!(m.tags.contains(&"jungle"), "{}", m.name);
    }
}

#[test]
fn tall_things_stand_at_their_heights() {
    for (name, tall, near) in [
        ("stepped altar", 8., 1.),
        ("carved face pillar 1", 12., 0.5),
        ("serpent statue", 9., 1.),
        ("root arch", 13., 1.5),
        ("carved stela 1", 9., 0.5),
        ("giant flower 1", 5., 0.8),
        ("snapping plant", 6., 1.),
        ("vine curtain 1", 10., 1.),
        ("vine curtain 2", 14., 1.),
        ("vine curtain 3", 20., 1.),
    ] {
        assert!((height(name) - tall).abs() < near, "{name}: {}", height(name));
    }
}

#[test]
fn the_cracked_pillar_and_fallen_stela_are_lower_than_the_whole_ones() {
    assert!(height("carved face pillar 2") < height("carved face pillar 1") - 1.);
    assert!(height("carved stela 2") < 3.5, "{}", height("carved stela 2"));
}

#[test]
fn the_rail_and_bridge_repeat_with_an_end_piece() {
    for (name, step) in [("serpent rail", 6.), ("rope bridge", 8.)] {
        let d = prepared(name);
        assert_eq!(d["step"][0].as_f64(), Some(step), "{name}");
        let pieces = d["pieces"].as_array().unwrap();
        assert!(pieces.iter().any(|p| p["repeat"] == "each"), "{name}");
        assert!(pieces.iter().any(|p| p["repeat"] == "end"), "{name}");
    }
}

#[test]
fn the_way_under_the_root_arch_is_open() {
    let d = prepared("root arch");
    let text = d["footprint"].to_string();
    assert!(!d["footprint"].is_null(), "{text}");
    let outlines = d["footprint"]["outlines"].as_array().expect(&text);
    for ring in outlines {
        let xs: Vec<f64> = ring
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[0].as_f64().unwrap())
            .collect();
        let (lo, hi) = xs
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        assert!(
            hi < -2.5 || lo > 2.5,
            "an outline crosses the middle: {lo} to {hi}"
        );
    }
}

#[test]
fn the_vine_curtain_is_walked_and_seen_through() {
    let d = prepared("vine curtain 2");
    assert_eq!(d["walkThrough"], true);
    assert_eq!(d["blocksSight"], false);
}
