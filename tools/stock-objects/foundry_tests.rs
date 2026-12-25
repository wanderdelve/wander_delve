use super::foundry::build;
use serde_json::{Map, Value, json};

fn prepared(name: &str) -> Map<String, Value> {
    let m = build().into_iter().find(|m| m.name == name).unwrap();
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

#[test]
fn every_foundry_object_builds_with_molten_first_where_it_has_molten_metal() {
    let all = build();
    assert_eq!(all.len(), 20);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        let molten = m
            .pieces
            .iter()
            .any(|p| p.fields.get("surface") == Some(&json!("lava")));
        if molten {
            assert_eq!(d["palette"][0]["name"], "molten", "{}", m.name);
            assert_eq!(d["palette"][1]["name"], "crust", "{}", m.name);
            assert!(
                d.contains_key("light"),
                "{} holds molten metal but doesn't shine",
                m.name
            );
            assert!(m.tags.contains(&"light"), "{}", m.name);
        }
    }
}

#[test]
fn the_furnace_and_gantry_stand_tall_and_the_gears_differ_in_size() {
    let height = |name: &str| prepared(name)["height"].as_f64().unwrap();
    for name in ["smelter furnace", "crucible on chains"] {
        let h = height(name);
        assert!((12. ..=30.).contains(&h), "{name} is {h} ft tall");
    }
    assert!(height("great gear 2") > height("great gear 1") + 3.);
}

#[test]
fn the_runs_repeat_and_the_walkway_is_a_floor() {
    for name in [
        "molten channel",
        "grate walkway",
        "steam pipes 1",
        "steam pipes 2",
    ] {
        let d = prepared(name);
        assert_eq!(d["step"], json!([8., 0., 0.]), "{name}");
        let pieces = d["pieces"].as_array().unwrap();
        assert!(pieces.iter().any(|p| p["repeat"] == "each"), "{name}");
    }
    let walk = prepared("grate walkway");
    assert!(!walk.contains_key("walkThrough"));
    assert_eq!(walk["blocksSight"], json!(false));
}
