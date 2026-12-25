use super::hive::build;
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
fn every_hive_object_builds_with_tags() {
    let all = build();
    assert_eq!(all.len(), 40);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        assert!(m.tags.contains(&"hive"), "{}", m.name);
    }
}

#[test]
fn mounds_pillars_and_the_arch_stand_their_heights() {
    assert!(
        (height("hive mound 1") - 6.).abs() < 1.,
        "{}",
        height("hive mound 1")
    );
    assert!(
        (height("hive mound 2") - 12.).abs() < 1.5,
        "{}",
        height("hive mound 2")
    );
    for k in 1..=3 {
        let h = height(&format!("resin pillar {k}"));
        assert!((h - 14.).abs() < 1., "pillar {k}: {h}");
    }
    let arch = height("chitin rib arch");
    assert!((arch - 14.5).abs() < 1., "{arch}");
}

#[test]
fn a_hung_victim_tops_out_about_nine_feet_and_a_floor_one_lies_low() {
    let hung = height("cocooned victim 1");
    assert!((hung - 9.).abs() < 0.6, "{hung}");
    assert!(height("cocooned victim 2") < 2.5);
}

#[test]
fn bigger_clutches_have_more_pods_and_a_huge_husk_dwarfs_a_small_one() {
    let pods = |k: usize| {
        build()
            .into_iter()
            .find(|m| m.name == format!("egg pods {k}"))
            .unwrap()
            .pieces
            .len()
    };
    assert!(pods(1) < pods(2) && pods(2) < pods(3));
    assert!(height("husk 2") > height("husk 1") * 2.);
}

#[test]
fn the_web_bridge_repeats_every_eight_feet() {
    let d = prepared("web bridge");
    assert_eq!(d["step"], serde_json::json!([8.0, 0.0, 0.0]));
    let m = build().into_iter().find(|m| m.name == "web bridge").unwrap();
    assert!(m.pieces.iter().all(|p| p.fields.get("repeat").is_some()));
}

#[test]
fn ichor_pools_glow_steady() {
    for k in 1..=2 {
        let d = prepared(&format!("ichor pool {k}"));
        assert_eq!(d["light"]["motion"], "steady");
        assert_eq!(d["palette"][0]["name"], "ichor");
    }
}

fn small_names() -> Vec<String> {
    build().into_iter().skip(20).map(|m| m.name).collect()
}

#[test]
fn small_dressing_keeps_built_in_off() {
    for m in build().into_iter().skip(20) {
        assert!(!m.tags.contains(&"built-in"), "{}", m.name);
    }
}

#[test]
fn scatter_lies_low_and_walks_through() {
    for m in build().into_iter().filter(|m| m.tags.contains(&"scatter")) {
        let d = prepared(&m.name);
        let h = d["height"].as_f64().unwrap();
        assert!(h < 0.5, "{} stands {h} ft", m.name);
        assert_eq!(d["walkThrough"], true, "{}", m.name);
        assert_eq!(d["lowBlocking"], true, "{}", m.name);
    }
    assert!(small_names().len() == 20);
}

#[test]
fn the_mandible_lies_low_and_the_armour_is_knee_high() {
    assert!(height("fallen mandible") < 0.5);
    let armour = height("resin-glued armour");
    assert!(armour > 0.5 && armour < 1.5, "{armour}");
}

#[test]
fn ceiling_drips_hang_down_from_their_origin() {
    for k in 1..=2 {
        let m = build()
            .into_iter()
            .find(|m| m.name == format!("ceiling resin drips {k}"))
            .unwrap();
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
        assert!(low < -1., "drips {k} hang only to {low}");
    }
}

#[test]
fn corner_webs_keep_behind_their_two_walls() {
    for k in 1..=2 {
        let m = build()
            .into_iter()
            .find(|m| m.name == format!("corner web strands {k}"))
            .unwrap();
        for p in &m.pieces {
            assert!(p.at[0] - p.size[0] / 2. > -0.05, "{} pokes through x = 0", m.name);
            assert!(p.at[2] - p.size[2] / 2. > -0.05, "{} pokes through z = 0", m.name);
        }
    }
    assert!(height("corner web strands 2") > height("corner web strands 1") * 2.);
}

#[test]
fn chitin_shard_clumps_grow_and_a_grub_is_about_a_foot() {
    let count = |k: usize| {
        build()
            .into_iter()
            .find(|m| m.name == format!("chitin shards {k}"))
            .unwrap()
            .pieces
            .len()
    };
    assert!(count(1) < count(2) && count(2) < count(3));
    let grub = build().into_iter().find(|m| m.name == "grubs 1").unwrap();
    let body = &grub.pieces[0];
    let long = body.size[0].max(body.size[2]);
    assert!((0.6..1.4).contains(&long), "{long}");
}
