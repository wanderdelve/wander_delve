use super::volcanic::build;

#[test]
fn every_volcanic_object_builds_with_lava_first_where_it_has_lava() {
    let all = build();
    assert_eq!(all.len(), 45);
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

fn prepared(name: &str) -> serde_json::Map<String, serde_json::Value> {
    let m = build()
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no {name}"));
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

#[test]
fn scatter_lies_low_and_hand_things_are_hand_sized() {
    for k in 1..=3 {
        for set in ["pumice scatter", "obsidian shards"] {
            let h = prepared(&format!("{set} {k}"))["height"].as_f64().unwrap();
            assert!(h < 0.5, "{set} {k} is {h} ft tall");
        }
    }
    for name in [
        "sulfur crust 1",
        "sulfur crust 2",
        "brimstone lumps 1",
        "ropy lava 1",
    ] {
        let h = prepared(name)["height"].as_f64().unwrap();
        assert!(h < 0.5, "{name} is {h} ft tall");
    }
    for name in ["melted helm", "charred hand bones", "scorched pick"] {
        let h = prepared(name)["height"].as_f64().unwrap();
        assert!(h < 1.5 && h > 0.2, "{name} is {h} ft tall");
    }
}

#[test]
fn scatter_clumps_hold_six_to_twenty_bits() {
    for k in 1..=3 {
        for set in ["pumice scatter", "obsidian shards"] {
            let n = build()
                .into_iter()
                .find(|m| m.name == format!("{set} {k}"))
                .unwrap()
                .pieces
                .len();
            assert!((6..=20).contains(&n), "{set} {k} has {n} bits");
        }
    }
}

#[test]
fn ash_drifts_keep_behind_the_wall_clear() {
    for name in ["ash drift 1", "ash drift 2"] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        for p in &m.pieces {
            assert!(p.at[0] >= 0., "{name} has a piece behind its wall");
        }
        let h = prepared(name)["height"].as_f64().unwrap();
        assert!(h < 1.5 || name.ends_with('2'), "{name} is {h} ft tall");
    }
}

#[test]
fn ceiling_drips_hang_down_from_their_origin() {
    for name in ["ceiling lava drip 1", "ceiling lava drip 2"] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        let top = m
            .pieces
            .iter()
            .map(|p| p.at[1] + p.size[1] / 2.)
            .fold(f64::MIN, f64::max);
        let low = m.pieces.iter().map(|p| p.at[1]).fold(f64::MAX, f64::min);
        assert!(top < 0.1, "{name} reaches {top} ft above its origin");
        assert!(low < -1., "{name} hangs only to {low} ft");
    }
}
