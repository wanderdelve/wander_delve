use super::lair::build;
use serde_json::{Map, Value};

fn prepared(name: &str) -> Map<String, Value> {
    let m = build().into_iter().find(|m| m.name == name).unwrap();
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

/// How wide and deep its pieces spread, leaving out the marks staining the ground round it.
fn footprint(name: &str) -> [f64; 2] {
    let m = build().into_iter().find(|m| m.name == name).unwrap();
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in m.pieces.iter().filter(|p| !p.fields.contains_key("mark")) {
        for (i, a) in [0, 2].into_iter().enumerate() {
            lo[i] = lo[i].min(p.at[a] - p.size[a] / 2.);
            hi[i] = hi[i].max(p.at[a] + p.size[a] / 2.);
        }
    }
    [hi[0] - lo[0], hi[1] - lo[1]]
}

#[test]
fn every_lair_object_builds_with_tags() {
    let all = build();
    assert_eq!(all.len(), 39);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(m.tags.contains(&"lair"), "{}", m.name);
    }
}

#[test]
fn eggs_and_scales_take_the_dragon_colours_first() {
    for name in ["egg clutch 1", "egg clutch 3", "shed scales 2"] {
        let d = prepared(name);
        assert_eq!(d["palette"][0]["name"], "scale", "{name}");
        assert_eq!(d["palette"][1]["name"], "scale light", "{name}");
    }
}

#[test]
fn the_dragon_skeleton_is_about_forty_feet_long() {
    let [long, _] = footprint("dragon skeleton");
    assert!((38. ..48.).contains(&long), "{long}");
}

#[test]
fn nests_and_spills_spread_as_wide_as_they_say() {
    for (name, d) in [
        ("stone nest 1", 12.),
        ("stone nest 2", 20.),
        ("hoard spill 1", 6.),
        ("hoard spill 3", 16.),
    ] {
        let [w, _] = footprint(name);
        assert!((w - d).abs() < d * 0.25, "{name} is {w} across");
    }
}

#[test]
fn the_clutches_hold_three_five_and_eight_eggs() {
    for (k, n) in [(1, 3), (2, 5), (3, 7)] {
        let m = build()
            .into_iter()
            .find(|m| m.name == format!("egg clutch {k}"))
            .unwrap();
        let whole = m
            .pieces
            .iter()
            .filter(|p| p.kind == "sphere" && p.paint == crate::kit::Paint::Scale)
            .count();
        assert_eq!(whole, n, "egg clutch {k}");
    }
}

#[test]
fn the_wall_gouges_cut_its_front_face() {
    let m = build()
        .into_iter()
        .find(|m| m.name == "claw-raked rock 2")
        .unwrap();
    assert_eq!(m.pieces.iter().filter(|p| p.cut).count(), 4);
    assert!(m.pieces.iter().all(|p| p.at[0] - p.size[0] / 2. >= -0.5));
}

fn height(name: &str) -> f64 {
    prepared(name)["height"].as_f64().unwrap()
}

#[test]
fn scatter_lies_low_and_hand_things_are_hand_sized() {
    for name in [
        "scattered coins 1",
        "scattered coins 2",
        "scattered coins 3",
        "loose gems 1",
        "loose gems 2",
        "gnawed bones 1",
        "gnawed bones 2",
        "broken spear tips 1",
        "broken spear tips 2",
        "jewellery scatter 1",
        "jewellery scatter 2",
        "egg shell bits 1",
        "egg shell bits 2",
        "shed claw",
        "broken fang",
        "half-melted sword",
    ] {
        let h = height(name);
        assert!(h < 0.5, "{name} is {h} ft tall");
    }
    for name in ["spilled adventurer's pack", "dented helm"] {
        let h = height(name);
        assert!(h > 0.2 && h < 1.5, "{name} is {h} ft tall");
    }
}

#[test]
fn coins_and_gems_are_small_and_lie_in_clumps() {
    for name in [
        "scattered coins 1",
        "scattered coins 2",
        "scattered coins 3",
        "loose gems 1",
        "loose gems 2",
    ] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        let n = m.pieces.len();
        assert!((6..=20).contains(&n), "{name} has {n} bits");
        for p in &m.pieces {
            assert!(p.size[0] < 0.5, "{name} has a bit {} across", p.size[0]);
        }
    }
    let [w1, _] = footprint("scattered coins 1");
    let [w3, _] = footprint("scattered coins 3");
    assert!(w3 > w1 * 1.5, "{w1} then {w3}");
}

#[test]
fn shell_bits_take_the_dragon_colours_first() {
    for name in ["egg shell bits 1", "egg shell bits 2"] {
        let d = prepared(name);
        assert_eq!(d["palette"][0]["name"], "scale", "{name}");
    }
}

#[test]
fn the_burning_things_give_a_flickering_light() {
    for name in ["smouldering bedding", "scorch puddle"] {
        let m = build().into_iter().find(|m| m.name == name).unwrap();
        assert_eq!(m.fields["light"]["motion"], "flicker", "{name}");
        assert!(m.tags.contains(&"light"), "{name}");
    }
}
