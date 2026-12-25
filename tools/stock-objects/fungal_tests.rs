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
    assert_eq!(all.len(), 44);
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

#[test]
fn scatter_lies_low_and_hand_things_stay_small() {
    for name in [
        "cap litter 1",
        "cap litter 2",
        "cap litter 3",
        "slime mould net 1",
        "harvested stumps 1",
        "mushroom shelf on a bone",
    ] {
        assert!(height(name) < 0.5, "{name}: {}", height(name));
    }
    for name in [
        "mouldy stones 1",
        "mouldy stones 2",
        "slime mould net 2",
        "harvested stumps 2",
        "mushrooms on a skull",
        "split puffball",
        "rotting boots",
        "forager's basket",
        "dripping cap",
    ] {
        assert!(height(name) < 1.5, "{name}: {}", height(name));
    }
    for k in 1..=3 {
        let d = prepared(&format!("cap litter {k}"));
        assert_eq!(d["walkThrough"], true);
        assert_eq!(d["lowBlocking"], true);
    }
}

#[test]
fn litter_clumps_grow_with_their_number() {
    let count = |name: &str| prepared(name)["pieces"].as_array().unwrap().len();
    assert!(count("cap litter 1") < count("cap litter 2"));
    assert!(count("cap litter 2") < count("cap litter 3"));
}

#[test]
fn ceiling_spores_hang_below_their_origin() {
    for k in 1..=2 {
        let m = build()
            .into_iter()
            .find(|m| m.name == format!("ceiling spores {k}"))
            .unwrap();
        for p in &m.pieces {
            assert!(p.at[1] + p.size[1] / 2. <= 0.11, "{}: {:?}", m.name, p.at);
        }
        assert!(m.pieces.iter().any(|p| p.at[1] < -1.5), "{}", m.name);
        assert!(m.tags.contains(&"ceiling"));
    }
}

#[test]
fn mycelium_threads_keep_their_back_to_the_wall() {
    for k in 1..=2 {
        let m = build()
            .into_iter()
            .find(|m| m.name == format!("mycelium threads {k}"))
            .unwrap();
        for p in &m.pieces {
            assert!(p.at[2] - p.size[2] / 2. >= -0.05, "{}: {:?}", m.name, p.at);
        }
        assert!(height(&m.name) > 2.5 * k as f64 / 1.5, "{}", height(&m.name));
    }
}

#[test]
fn the_dripping_puddle_shimmers_in_the_gills_colour() {
    let d = prepared("dripping cap");
    let pool = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["type"] == "flowingSurface")
        .unwrap();
    let at = pool["over"]["color"].as_u64().unwrap() as usize;
    assert_eq!(d["palette"][at]["color"], "#b8f4ea");
}
