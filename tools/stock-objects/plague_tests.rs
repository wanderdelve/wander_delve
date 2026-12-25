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
    assert_eq!(all.len(), 38);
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

fn height(name: &str) -> f64 {
    prepared(name)["height"].as_f64().unwrap()
}

fn made(name: &str) -> crate::kit::Made {
    build().into_iter().find(|m| m.name == name).unwrap()
}

#[test]
fn small_dressing_keeps_built_in_off() {
    let small: Vec<_> = build().into_iter().skip(18).collect();
    assert_eq!(small.len(), 20);
    for m in small {
        assert!(!m.tags.contains(&"built-in"), "{}", m.name);
    }
}

#[test]
fn scatter_lies_low_and_walks_through() {
    let scatter: Vec<_> = build()
        .into_iter()
        .filter(|m| m.tags.contains(&"scatter"))
        .collect();
    assert_eq!(scatter.len(), 6);
    for m in scatter {
        let d = prepared(&m.name);
        let h = d["height"].as_f64().unwrap();
        assert!(h < 0.5, "{} stands {h} ft", m.name);
        assert_eq!(d["walkThrough"], true, "{}", m.name);
        assert_eq!(d["lowBlocking"], true, "{}", m.name);
    }
}

#[test]
fn hand_things_are_hand_sized() {
    for name in [
        "sealed jars 1",
        "sealed jars 2",
        "tray of bone saws",
        "ledger and quill",
        "mortar and pestle",
        "grave-dirt shovel",
    ] {
        let h = height(name);
        assert!(h < 1.5, "{name} stands {h} ft");
    }
    let mask = height("beaked mask on a stand");
    assert!(mask > 1.5 && mask < 2.5, "{mask}");
    let bucket = height("bucket of offal");
    assert!(bucket > 1. && bucket < 2.2, "{bucket}");
}

#[test]
fn a_vial_is_four_inches_and_a_rat_eight() {
    let vials = made("spilled vials 1");
    let standing = &vials.pieces[0];
    assert!((standing.size[1] - 0.33).abs() < 0.05, "{:?}", standing.size);
    let rats = made("dead rats 1");
    let body = rats
        .pieces
        .iter()
        .find(|p| p.kind == "sphere" && p.size[0] > 0.3)
        .unwrap();
    assert!((0.5..0.8).contains(&body.size[0]), "{:?}", body.size);
}

#[test]
fn slime_drips_hang_down_from_their_origin() {
    for k in 1..=2 {
        let m = made(&format!("slime drips {k}"));
        let top = m
            .pieces
            .iter()
            .map(|p| p.at[1] + p.size[1] / 2.)
            .fold(f64::MIN, f64::max);
        let low = m
            .pieces
            .iter()
            .map(|p| p.at[1] - p.size[1] / 2.)
            .fold(f64::MAX, f64::min);
        assert!(top <= 0.01, "drips {k} reach {top} above the ceiling");
        assert!(low < -7., "drips {k} fall only to {low}");
    }
}

#[test]
fn wall_things_keep_behind_x_zero() {
    for name in ["stained apron on a hook", "boarded window"] {
        for p in &made(name).pieces {
            assert!(p.at[0] - p.size[0] / 2. > -0.05, "{name} pokes through x = 0");
        }
    }
    assert!(height("boarded window") > 6.5);
}

#[test]
fn the_bigger_variants_hold_more() {
    for set in [
        "spilled vials",
        "dead rats",
        "slime drips",
        "fly swarm",
        "sealed jars",
    ] {
        let n = |k: usize| made(&format!("{set} {k}")).pieces.len();
        assert!(n(1) < n(2), "{set}");
    }
}
