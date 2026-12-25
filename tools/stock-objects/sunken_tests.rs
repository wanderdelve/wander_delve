use super::sunken::build;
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
fn every_sunken_object_builds_with_water_first_where_it_has_water() {
    let all = build();
    assert_eq!(all.len(), 23);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        assert!(m.tags.contains(&"sunken"), "{}", m.name);
        let water = m
            .pieces
            .iter()
            .any(|p| p.fields.get("surface") == Some(&serde_json::json!("water")));
        if water {
            assert_eq!(d["palette"][0]["name"], "water", "{}", m.name);
            assert_eq!(d["palette"][1]["color"], "#eef3f2", "{}", m.name);
        }
    }
}

#[test]
fn kelp_and_corals_grow_to_their_heights() {
    for (name, want) in [
        ("kelp strands 1", 4.),
        ("kelp strands 2", 8.),
        ("kelp strands 3", 14.),
        ("branching coral 1", 5.),
        ("branching coral 2", 9.),
    ] {
        let h = height(name);
        assert!((h - want).abs() < want * 0.2, "{name} is {h} ft");
    }
}

#[test]
fn the_whole_pillar_stands_14_ft_and_the_broken_one_half_that() {
    assert!(
        (height("barnacled pillar 1") - 14.).abs() < 1.,
        "{}",
        height("barnacled pillar 1")
    );
    assert!(height("barnacled pillar 2") < 8.);
}

#[test]
fn the_pools_widen_and_the_channel_repeats() {
    let wide = |name: &str| {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        m.pieces
            .iter()
            .filter(|p| p.fields.contains_key("patch"))
            .map(|p| p.size[0])
            .fold(0., f64::max)
    };
    assert!(wide("still pool 1") < wide("still pool 2"));
    assert!(wide("still pool 2") < wide("still pool 3"));
    assert!((wide("still pool 3") - 14.4).abs() < 1.);
    let channel = prepared("water channel");
    assert_eq!(channel["step"], serde_json::json!([8., 0., 0.]));
}
