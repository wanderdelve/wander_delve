use super::volcanic::build;

#[test]
fn every_volcanic_object_builds_with_lava_first_where_it_has_lava() {
    let all = build();
    assert_eq!(all.len(), 22);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        let lava = m
            .pieces
            .iter()
            .any(|p| p.fields.get("surface") == Some(&serde_json::json!("lava")));
        if lava {
            assert_eq!(d["palette"][0]["name"], "lava", "{}", m.name);
            assert_eq!(d["palette"][1]["name"], "crust", "{}", m.name);
        }
    }
}

#[test]
fn pools_and_falls_grow_with_their_size() {
    let height = |name: &str| {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        let mut d = m.definition().unwrap();
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
        d["height"].as_f64().unwrap()
    };
    assert!(
        (height("lava fall 2") - 30.).abs() < 3.,
        "{}",
        height("lava fall 2")
    );
    assert!(
        (height("lava fall 1") - 12.).abs() < 2.,
        "{}",
        height("lava fall 1")
    );
}
