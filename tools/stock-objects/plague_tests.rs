use super::plague::build;
use serde_json::{Map, Value, json};

fn prepared(name: &str) -> Map<String, Value> {
    let m = build().into_iter().find(|m| m.name == name).unwrap();
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

#[test]
fn every_plague_object_builds_with_slime_first_where_it_has_slime() {
    let all = build();
    assert_eq!(all.len(), 18);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        let slime = m
            .pieces
            .iter()
            .any(|p| p.fields.get("surface") == Some(&json!("slime")));
        if slime {
            assert_eq!(d["palette"][0]["name"], "slime", "{}", m.name);
            assert_eq!(d["palette"][1]["name"], "grime", "{}", m.name);
        }
        if m.tags.contains(&"light") {
            assert!(d.contains_key("light"), "{} has no light", m.name);
        }
    }
}

#[test]
fn slime_pools_grow_with_their_size() {
    let wide = |name: &str| {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        m.pieces
            .iter()
            .map(|p| p.at[0].abs() + p.size[0] / 2.)
            .fold(0., f64::max)
    };
    assert!(wide("slime pool 1") < wide("slime pool 2"));
    assert!(wide("slime pool 2") < wide("slime pool 3"));
}

#[test]
fn the_bone_cage_hangs_from_about_ten_feet() {
    let h = prepared("bone cage")["height"].as_f64().unwrap();
    assert!((h - 10.).abs() < 0.6, "{h}");
}

#[test]
fn burial_niches_repeat_every_six_feet() {
    let d = prepared("burial niches");
    assert_eq!(d["step"], json!([0., 0., 6.]));
}
