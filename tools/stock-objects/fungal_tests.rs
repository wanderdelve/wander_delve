use super::fungal::build;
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
fn every_fungal_object_builds_with_tags() {
    let all = build();
    assert_eq!(all.len(), 22);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        if m.tags.contains(&"light") {
            assert_eq!(d["light"]["motion"], "steady", "{}", m.name);
        }
    }
}

#[test]
fn mushroom_trees_stand_at_their_heights() {
    for (name, tall) in [
        ("giant mushroom tree 1", 10.),
        ("giant mushroom tree 2", 18.),
        ("giant mushroom tree 3", 30.),
    ] {
        assert!((height(name) - tall).abs() < 1., "{name}: {}", height(name));
    }
}

#[test]
fn the_tree_cap_is_its_first_colour() {
    let d = prepared("giant mushroom tree 1");
    assert_eq!(d["palette"][0]["name"], "cap teal");
    assert_eq!(d["palette"][1]["name"], "bone");
}

#[test]
fn the_pillar_is_tall_and_the_mat_lies_flat() {
    assert!((height("fungal pillar") - 14.).abs() < 1.);
    assert!(height("mycelium mat 2") < 0.4, "{}", height("mycelium mat 2"));
    assert!((height("hanging tendrils 1") - 8.).abs() < 0.6);
}

#[test]
fn the_pool_shimmers_in_its_glow_colour() {
    let d = prepared("fungal pool");
    let pool = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["type"] == "flowingSurface")
        .unwrap();
    let at = pool["over"]["color"].as_u64().unwrap() as usize;
    assert_eq!(d["palette"][at]["color"], "#b8f4ea");
}
