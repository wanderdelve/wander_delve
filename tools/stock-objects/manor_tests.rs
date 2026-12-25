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
    assert_eq!(all.len(), 20);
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
