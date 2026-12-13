use serde_json::json;
use wanderdelve_source::land::Land;
use wanderdelve_source::{Manifest, Package};

use crate::catalog::Catalog;
use crate::catalog_items_tests::fields;
use crate::catalog_origins::Offer;

/// A World with a Land holding an arrival, and a class.
fn world() -> (tempfile::TempDir, Catalog) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("vale", "Vale"));
    package
        .records
        .insert(
            "world",
            "settings",
            fields(json!({"name": "Vale", "origins": []})),
        )
        .unwrap();
    package
        .records
        .insert(
            "classes",
            "warden01",
            fields(json!({"id": "warden01", "name": "Warden"})),
        )
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.records
        .insert(
            "arrivals",
            "gate0001",
            fields(json!({"id": "gate0001", "at": [0, 0]})),
        )
        .unwrap();
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let c = Catalog::open(dir.path()).unwrap();
    (dir, c)
}

#[test]
fn origins_are_added_changed_offered_and_taken_away() {
    let (_dir, mut c) = world();
    let id = c.add_origin("Hillfolk").unwrap();
    assert!(c.add_origin(" ").is_err());
    let o = c
        .change_origin(&id, &fields(json!({"description": "Short and sure-footed."})))
        .unwrap();
    assert_eq!(
        (o["body"].as_str(), o["description"].as_str()),
        (Some("humanoid"), Some("Short and sure-footed."))
    );
    assert!(
        c.change_origin(&id, &fields(json!({"abilities": []})))
            .unwrap_err()
            .contains("isn't set here")
    );
    assert!(!c.origins()[0].offered);

    let offer = |classes: Option<Vec<&str>>, arrivals: Vec<&str>| Offer {
        origin: id.clone(),
        classes: classes.map(|c| c.into_iter().map(String::from).collect()),
        arrivals: arrivals.into_iter().map(String::from).collect(),
    };
    assert!(c.set_offer(&offer(None, vec![])).unwrap_err().contains("arrival"));
    assert!(
        c.set_offer(&offer(None, vec!["nowhere1"]))
            .unwrap_err()
            .contains("nowhere1")
    );
    assert!(
        c.set_offer(&offer(Some(vec!["rogue001"]), vec!["gate0001"]))
            .unwrap_err()
            .contains("rogue001")
    );
    c.set_offer(&offer(Some(vec!["warden01"]), vec!["gate0001"]))
        .unwrap();
    assert!(c.origins()[0].offered);
    assert!(c.withdraw_offer(&id).unwrap_err().contains("at least one"));
    assert!(c.remove_origin(&id, false).unwrap_err().contains("offers"));
    c.remove_origin(&id, true).unwrap();
    assert!(c.offers().is_empty() && c.origins().is_empty());
}

#[test]
fn offers_keep_the_order_character_making_shows() {
    let (_dir, mut c) = world();
    let a = c.add_origin("Ash").unwrap();
    let b = c.add_origin("Birch").unwrap();
    for o in [&a, &b] {
        let offer = Offer {
            origin: o.clone(),
            classes: None,
            arrivals: vec!["gate0001".into()],
        };
        c.set_offer(&offer).unwrap();
    }
    c.move_offer(&b, 0).unwrap();
    let order: Vec<String> = c.offers().into_iter().map(|o| o.origin).collect();
    assert_eq!(order, [b.clone(), a.clone()]);
    c.withdraw_offer(&b).unwrap();
    assert_eq!(c.offers().len(), 1);
}
