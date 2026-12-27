use super::fen::build;
use serde_json::{Map, Value, json};

fn prepared(name: &str) -> Map<String, Value> {
    let m = build()
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no {name}"));
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

fn height(name: &str) -> f64 {
    prepared(name)["height"].as_f64().unwrap()
}

#[test]
fn every_fen_object_builds_with_tags_and_water_first_where_it_has_water() {
    let all = build();
    assert_eq!(all.len(), 98);
    let mut names = std::collections::HashSet::new();
    for m in &all {
        assert!(names.insert(m.name.clone()), "{} is made twice", m.name);
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        assert!(m.tags.contains(&"fen"), "{} isn't tagged fen", m.name);
        let water = m
            .pieces
            .iter()
            .any(|p| p.fields.get("surface") == Some(&json!("water")));
        if water {
            assert_eq!(
                d["palette"][1]["color"], "#8a9a50",
                "{}: scum isn't second",
                m.name
            );
        }
        let lit = m.fields.contains_key("light");
        assert_eq!(
            lit,
            m.tags.contains(&"light"),
            "{}: light and its tag disagree",
            m.name
        );
    }
}

#[test]
fn reed_beds_stand_six_to_ten_feet_and_grow_with_their_number() {
    let tall: Vec<f64> = (1..=4).map(|k| height(&format!("reed bed {k}"))).collect();
    assert!(tall[0] > 5. && tall[0] < 8., "{tall:?}");
    assert!(tall[3] > 9. && tall[3] < 13., "{tall:?}");
    assert!(tall[3] > tall[0], "{tall:?}");
}

#[test]
fn stilt_huts_stand_about_twelve_feet_with_ladders() {
    for k in 1..=2 {
        let d = prepared(&format!("stilt hut {k}"));
        let h = d["height"].as_f64().unwrap();
        assert!((11. ..15.).contains(&h), "stilt hut {k} is {h} ft tall");
        assert!(d.contains_key("ladder"), "stilt hut {k} has no ladder");
    }
    for k in 1..=2 {
        assert!(prepared(&format!("stilt platform {k}")).contains_key("ladder"));
    }
}

#[test]
fn causeways_weirs_and_fences_repeat() {
    for name in [
        "causeway",
        "log causeway",
        "duckboards",
        "fishing weir",
        "reed fence",
        "stepping stones",
    ] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        assert!(m.fields.contains_key("step"), "{name} doesn't repeat");
        assert!(
            m.pieces
                .iter()
                .any(|p| p.fields.get("repeat") == Some(&json!("each"))),
            "{name} has nothing put once a segment"
        );
    }
}

#[test]
fn hanging_things_hang_below_their_origin() {
    for name in ["bone chimes", "fish string", "hanging gourds"] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        let top = m
            .pieces
            .iter()
            .map(|p| p.at[1] + p.size[1] / 2.)
            .fold(f64::MIN, f64::max);
        let low = m.pieces.iter().map(|p| p.at[1]).fold(f64::MAX, f64::min);
        assert!(top < 0.1, "{name} reaches {top} ft above its origin");
        assert!(low < -1.5, "{name} hangs only to {low} ft");
    }
}

#[test]
fn edge_strips_keep_behind_their_wall_clear() {
    for name in [
        "reed wrack 1",
        "reed wrack 2",
        "painted marks 1",
        "painted marks 2",
    ] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        for p in &m.pieces {
            assert!(
                p.at[0] - p.size[0] / 2. >= -0.01,
                "{name} has a piece behind its wall"
            );
        }
    }
}

#[test]
fn scatter_lies_low() {
    for name in [
        "bones in mud 1",
        "bones in mud 2",
        "bones in mud 3",
        "dead fish 1",
        "scum 1",
        "scum 2",
        "shed scales",
        "hydra teeth",
        "lizard eggs",
        "reed mats 2",
        "shell pile 1",
        "reed wrack 1",
    ] {
        let h = height(name);
        assert!(h < 0.75, "{name} is {h} ft tall");
    }
}

#[test]
fn the_hydras_things_are_giant() {
    assert!(height("hydra bones 1") > 6., "the ribcage is too low");
    let m = build().into_iter().find(|m| m.name == "hydra wallow").unwrap();
    let w = m.pieces.iter().map(|p| p.size[0]).fold(0., f64::max);
    assert!(w >= 18., "the wallow is {w} ft across");
    assert!(height("trophy pole 2") > height("trophy pole 1"));
}
