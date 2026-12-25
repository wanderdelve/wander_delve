use super::manor::build;
use serde_json::{Map, Value};

fn prepared(name: &str) -> Map<String, Value> {
    let m = build().into_iter().find(|m| m.name == name).unwrap();
    let mut d = m.definition().unwrap();
    wanderdelve_edit::catalog_objects::prepare_object(&mut d, None).unwrap();
    d
}

#[test]
fn every_manor_object_builds_with_tags() {
    let all = build();
    assert_eq!(all.len(), 40);
    for m in &all {
        let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
        wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
            .unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(!m.tags.is_empty(), "{} has no tags", m.name);
        if m.tags.contains(&"light") {
            assert!(d.contains_key("light"), "{} has no light", m.name);
        }
    }
}

#[test]
fn tall_things_stand_their_height() {
    let height = |name: &str| prepared(name)["height"].as_f64().unwrap();
    let armour = height("suit of armour 2");
    assert!((6.5..8.5).contains(&armour), "{armour}");
    assert!(
        height("suit of armour 1") > armour + 1.,
        "its halberd stands over it"
    );
    let organ = height("pipe organ");
    assert!((13.5..15.).contains(&organ), "{organ}");
    let newel = height("grand staircase newel");
    assert!((5.5..7.).contains(&newel), "{newel}");
}

#[test]
fn fallen_things_lie_low() {
    let height = |name: &str| prepared(name)["height"].as_f64().unwrap();
    assert!(height("toppled bookcase") < 2., "{}", height("toppled bookcase"));
    assert!(height("overturned chair") < 2.5, "{}", height("overturned chair"));
    assert!(
        height("fallen chandelier") < 2.,
        "{}",
        height("fallen chandelier")
    );
}

#[test]
fn cold_candelabras_burn_blue_and_green() {
    let colours: Vec<_> = (1..=2)
        .map(|k| {
            prepared(&format!("cold candelabra {k}"))["light"]["color"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_ne!(colours[0], colours[1]);
    assert_eq!(prepared("cold candelabra 1")["light"]["motion"], "flicker");
}

fn height(name: &str) -> f64 {
    prepared(name)["height"].as_f64().unwrap()
}

fn small() -> Vec<crate::kit::Made> {
    build().into_iter().skip(20).collect()
}

fn named(name: &str) -> crate::kit::Made {
    build().into_iter().find(|m| m.name == name).unwrap()
}

/// The lowest and highest any piece reaches, in feet.
fn reach(name: &str) -> (f64, f64) {
    let m = named(name);
    let low = m
        .pieces
        .iter()
        .map(|p| p.at[1] - p.size[1] / 2.)
        .fold(f64::MAX, f64::min);
    let top = m
        .pieces
        .iter()
        .map(|p| p.at[1] + p.size[1] / 2.)
        .fold(f64::MIN, f64::max);
    (low, top)
}

#[test]
fn small_dressing_doubles_the_collection_and_keeps_built_in_off() {
    let small = small();
    assert_eq!(small.len(), 20);
    for m in &small {
        assert!(!m.tags.contains(&"built-in"), "{}", m.name);
        assert!(m.pieces.len() <= 32, "{}", m.name);
    }
}

#[test]
fn scatter_lies_low_and_walks_through() {
    let scatter: Vec<_> = small()
        .into_iter()
        .filter(|m| m.tags.contains(&"scatter"))
        .collect();
    assert!(scatter.len() >= 6);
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
        "dead flowers in a vase 1",
        "dead flowers in a vase 2",
        "toppled candlesticks 1",
        "toppled candlesticks 2",
        "dusty tea set",
        "music box",
        "cracked doll",
        "letter bundle",
        "stopped mantel clock",
    ] {
        let top = height(name);
        assert!(top < 1.5, "{name} stands {top} ft");
    }
    let clock = height("stopped mantel clock");
    assert!(clock > 1.2, "{clock}");
    let standing = height("dead flowers in a vase 1");
    let fallen = height("dead flowers in a vase 2");
    assert!(standing > fallen * 2., "{standing} {fallen}");
}

#[test]
fn the_ceiling_cobweb_hangs_and_both_keep_behind_their_walls() {
    let (low, top) = reach("corner cobwebs 1");
    assert!(top <= 0.01, "it reaches {top} above the ceiling");
    assert!(low < -1.2, "it hangs only to {low}");
    let (low, top) = reach("corner cobwebs 2");
    assert!(low > -0.15 && top < 1.5, "{low} {top}");
    for k in 1..=2 {
        for p in &named(&format!("corner cobwebs {k}")).pieces {
            assert!(p.at[0] - p.size[0] / 2. > -0.05, "web {k} pokes through x = 0");
            assert!(p.at[2] - p.size[2] / 2. > -0.05, "web {k} pokes through z = 0");
        }
    }
}

#[test]
fn the_wreath_hangs_high_on_its_wall_and_drops_leaves() {
    let m = named("wilted wreath");
    for p in &m.pieces {
        assert!(p.at[0] - p.size[0] / 2. > -0.05, "the wreath pokes through x = 0");
    }
    let (low, top) = reach("wilted wreath");
    assert!(low < 0.1, "no leaves fell");
    assert!((5.5..6.5).contains(&top), "{top}");
}

#[test]
fn scatter_clumps_vary_and_cards_are_many() {
    let count = |name: &str| named(name).pieces.len();
    assert!(count("mirror shards 2") > count("mirror shards 1") + 4);
    assert!(count("scattered playing cards") >= 20);
    assert!(count("broken china") >= 16);
}
