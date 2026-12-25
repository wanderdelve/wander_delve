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
    assert_eq!(all.len(), 46);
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

/// The small things, by name, and how tall each may stand at most, in feet.
const SMALL: [(&str, f64); 23] = [
    ("shells and sand drift 1", 0.6),
    ("shells and sand drift 2", 0.6),
    ("shells and sand drift 3", 0.6),
    ("puddle 1", 0.5),
    ("puddle 2", 0.5),
    ("puddle 3", 0.5),
    ("barnacled stones 1", 0.5),
    ("barnacled stones 2", 0.5),
    ("starfish and urchins 1", 0.5),
    ("starfish and urchins 2", 0.5),
    ("waterlogged planks 1", 0.6),
    ("waterlogged planks 2", 0.6),
    ("ceiling water drip 1", 0.01),
    ("ceiling water drip 2", 0.01),
    ("algae streak 1", 4.),
    ("algae streak 2", 7.),
    ("anemones 1", 1.5),
    ("anemones 2", 1.5),
    ("drowned lantern", 0.6),
    ("rusted chain in a puddle", 0.5),
    ("sea glass and coins", 0.5),
    ("crab-picked bones", 1.5),
    ("net scraps", 0.5),
];

#[test]
fn the_small_things_stay_small_and_low() {
    for (name, most) in SMALL {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        assert!(!m.tags.contains(&"built-in"), "{name}");
        assert_eq!(m.fields["walkThrough"], serde_json::json!(true), "{name}");
        let h = height(name);
        assert!(h <= most, "{name} is {h} ft tall");
    }
}

#[test]
fn coins_and_shells_are_hand_sized() {
    let m = build()
        .into_iter()
        .find(|m| m.name == "sea glass and coins")
        .unwrap();
    for p in &m.pieces[2..] {
        assert!(p.size.iter().all(|&v| v <= 0.25), "{:?}", p.size);
    }
}

#[test]
fn drips_hang_down_from_the_ceiling_to_their_floor() {
    for (name, fall) in [("ceiling water drip 1", 8.), ("ceiling water drip 2", 14.)] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        let low = m
            .pieces
            .iter()
            .map(|p| p.at[1] - p.size[1] / 2.)
            .fold(0., f64::min);
        assert!((low + fall).abs() < 1., "{name} reaches {low}");
        assert!(
            m.pieces.iter().all(|p| p.at[1] + p.size[1] / 2. <= 0.001),
            "{name}"
        );
    }
}

#[test]
fn wall_things_keep_their_backs_on_the_wall() {
    for name in ["shells and sand drift 3", "algae streak 1", "algae streak 2"] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        let back = m
            .pieces
            .iter()
            .map(|p| p.at[0] - p.size[0] / 2.)
            .fold(f64::MAX, f64::min);
        assert!(back.abs() < 0.05, "{name}'s back is at {back}");
    }
}

#[test]
fn the_drifts_lengthen_along_their_wall() {
    let long = |name: &str| {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        let z = |f: fn(f64, f64) -> f64, start| {
            m.pieces
                .iter()
                .map(|p| p.at[2] + p.size[2] / 2. * if start > 0. { 1. } else { -1. })
                .fold(start * -1e9, f)
        };
        z(f64::max, 1.) - z(f64::min, -1.)
    };
    for (name, want) in [
        ("shells and sand drift 1", 3.),
        ("shells and sand drift 2", 5.),
        ("shells and sand drift 3", 8.),
    ] {
        let l = long(name);
        assert!((l - want).abs() < want * 0.25, "{name} runs {l} ft");
    }
}
