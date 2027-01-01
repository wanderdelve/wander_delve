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
    assert_eq!(all.len(), 44);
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

/// How tall it stands, leaving out its clouds of steam and embers.
fn solid_height(name: &str) -> f64 {
    let mut m = build().into_iter().find(|m| m.name == name).unwrap();
    m.pieces.retain(|p| p.kind != "cloud");
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d["height"].as_f64().unwrap()
}

const SCATTER: &[&str] = &[
    "slag splatter 1",
    "slag splatter 2",
    "slag splatter 3",
    "rivets and bolts 1",
    "rivets and bolts 2",
    "iron filings 1",
    "iron filings 2",
    "coal scatter 1",
    "coal scatter 2",
    "floor chain coil 1",
    "floor chain coil 2",
    "dropped hammer and tongs",
    "soot rag and gloves",
    "glowing slag lumps",
];

const WALL: &[&str] = &[
    "rusted plates 1",
    "rusted plates 2",
    "tongs and ladle on a hook",
    "valve and gauge on a wall",
    "dripping pipe",
];

#[test]
fn scatter_lies_low_and_is_walked_through() {
    for &name in SCATTER {
        let h = solid_height(name);
        assert!(h < 0.5, "{name} is {h} ft tall");
        let d = prepared(name);
        assert_eq!(d["walkThrough"], json!(true), "{name}");
        assert_eq!(d["lowBlocking"], json!(true), "{name}");
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        assert!(m.tags.contains(&"scatter"), "{name}");
        assert!(!m.tags.contains(&"built-in"), "{name}");
    }
}

#[test]
fn hand_things_stay_small() {
    for name in ["sooty quench bucket", "broken mould", "worker's lunch pail"] {
        let h = solid_height(name);
        assert!((0.3..1.5).contains(&h), "{name} is {h} ft tall");
    }
}

#[test]
fn wall_things_keep_in_front_of_their_wall() {
    for &name in WALL {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        assert!(m.tags.contains(&"wall"), "{name}");
        for p in &m.pieces {
            assert!(
                p.at[2] >= 0.,
                "{name} has a piece behind its wall at z {}",
                p.at[2]
            );
        }
        let nearest = m.pieces.iter().map(|p| p.at[2]).fold(f64::MAX, f64::min);
        assert!(nearest < 0.3, "{name} stands {nearest} ft off its wall");
    }
}

#[test]
fn the_slag_tips_stand_tall_and_wide_in_the_way() {
    for (name, wide) in [("slag tip 1", 22.), ("slag tip 2", 32.)] {
        let d = prepared(name);
        let h = solid_height(name);
        assert!((wide * 0.3..=wide * 0.45).contains(&h), "{name} is {h} ft tall");
        assert_ne!(
            d.get("walkThrough"),
            Some(&json!(true)),
            "{name} stands in the way"
        );
        assert!(d.contains_key("light"), "{name} glows");
    }
}

#[test]
fn the_slag_spreads_wider_and_the_chain_coils_differ() {
    let count = |name: &str| build().into_iter().find(|m| m.name == name).unwrap().pieces.len();
    assert!(count("slag splatter 3") > count("slag splatter 1") + 6);
    assert!(solid_height("floor chain coil 2") > solid_height("floor chain coil 1"));
    assert!(solid_height("glowing slag lumps") < 0.5);
    assert!(prepared("glowing slag lumps").contains_key("light"));
}
