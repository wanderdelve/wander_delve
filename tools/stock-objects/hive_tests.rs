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
    assert_eq!(all.len(), 20);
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
