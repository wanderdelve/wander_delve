use std::path::Path;

use serde_json::{Value, json};
use wanderdelve_source::{Manifest, Package};

use crate::catalog::Catalog;
use crate::catalog_classes::class_problems;
use crate::testing::fields;

fn package() -> (tempfile::TempDir, Catalog) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("vale", "Vale"))
        .write(dir.path())
        .unwrap();
    let c = Catalog::open(dir.path()).unwrap();
    (dir, c)
}

#[test]
fn the_stock_classes_read_with_no_problems() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stock/stock-gameplay");
    let mut c = Catalog::open(&folder).unwrap();
    // Among its packages, so an icon its classes name that no package has is a problem too.
    let installed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/packages");
    c.read_among(&[installed]).unwrap();
    let rows = c.classes();
    assert!(rows.len() >= 4);
    for row in rows {
        assert_eq!(
            c.check_class(&row.id).unwrap(),
            Vec::<String>::new(),
            "{}",
            row.id
        );
    }
}

#[test]
fn a_class_s_parts_are_added_and_taken_away_with_what_names_them() {
    let (_dir, mut c) = package();
    let id = c.add_class("Warden").unwrap();
    let mana = c.add_part(&id, "resources", Some("mana")).unwrap();
    assert_eq!(mana, "mana");
    assert_eq!(c.add_part(&id, "resources", Some("mana")).unwrap(), "mana2");
    let strike = c.add_part(&id, "abilities", None).unwrap();
    let mut ability = c.class(&id).unwrap()["abilities"][0].clone();
    ability["cost"] = json!([{"resource": mana, "amount": 10}]);
    c.put_part(&id, "abilities", &ability).unwrap();
    assert!(c.check_class(&id).unwrap().is_empty(), "{:?}", c.check_class(&id));
    assert!(
        c.remove_part(&id, "resources", &mana, false)
            .unwrap_err()
            .contains("names it")
    );
    c.remove_part(&id, "abilities", &strike, false).unwrap();
    c.remove_part(&id, "resources", &mana, false).unwrap();

    let spec = c.add_part(&id, "specializations", None).unwrap();
    let talent = c.add_talent(&id, 15).unwrap();
    let mut t = c.class(&id).unwrap()["talents"]["15"][0].clone();
    t["grants"] = json!([{"spec": spec}]);
    c.put_talent(&id, 15, &t).unwrap();
    assert!(c.put_talent(&id, 17, &t).is_err());
    c.remove_part(&id, "specializations", &spec, false).unwrap();
    assert_eq!(
        c.class(&id).unwrap()["talents"]["15"][0]["grants"],
        json!([{}]),
        "back to every specialization"
    );
    c.remove_talent(&id, &talent).unwrap();
    assert!(
        c.class(&id)
            .unwrap()
            .get("talents")
            .unwrap()
            .as_object()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_class_holds_what_it_starts_with() {
    let (_dir, mut c) = package();
    let id = c.add_class("Warden").unwrap();
    let made = c
        .change_class(
            &id,
            &fields(json!({"weapons": ["sword", "axe"], "offhands": ["shield"]})),
        )
        .unwrap();
    assert_eq!(
        made["startingGear"],
        json!({"weapon": "sword", "offhand": "shield"})
    );
    let made = c
        .change_class(&id, &fields(json!({"weapons": ["axe"], "offhands": null})))
        .unwrap();
    assert_eq!(made["startingGear"], json!({"weapon": "axe"}));
    assert!(c.change_class(&id, &fields(json!({"abilities": []}))).is_err());
    assert!(c.change_class(&id, &fields(json!({"name": ""}))).is_err());
}

#[test]
fn a_class_and_its_specializations_set_and_clear_both_level_curves() {
    let (_dir, mut c) = package();
    let id = c.add_class("Warden").unwrap();
    let curves = json!({"levelCurve": [[1, 1], [60, 2]], "healCurve": [[1, 1], [60, 0.5]]});
    let made = c.change_class(&id, &fields(curves.clone())).unwrap();
    assert_eq!(
        (&made["levelCurve"], &made["healCurve"]),
        (&curves["levelCurve"], &curves["healCurve"])
    );
    let made = c.change_class(&id, &fields(json!({"healCurve": null}))).unwrap();
    assert!(!made.contains_key("healCurve") && made.contains_key("levelCurve"));
    let spec = json!({"id": "wall", "name": "Wall", "levelCurve": [[1, 2]], "healCurve": [[1, 3]]});
    c.put_part(&id, "specializations", &spec).unwrap();
    let class: wanderdelve_rules::combat::Class =
        serde_json::from_value(Value::Object(c.class(&id).unwrap())).unwrap();
    assert_eq!(
        class.scale_for(&Default::default(), "wall", None, 1, true),
        3.0,
        "the spec's heal curve, over the class's level curve"
    );
}

#[test]
fn talent_tiers_offer_enough_to_every_specialization() {
    let talent = |id: &str, spec: Option<&str>| match spec {
        Some(s) => json!({"id": id, "name": id, "grants": [{"spec": s}]}),
        None => json!({"id": id, "name": id, "grants": [{}]}),
    };
    let class = |tier: Vec<Value>| json!({"id": "c", "name": "C", "specializations": [{"id": "a", "name": "A"}, {"id": "b", "name": "B"}], "talents": {"15": tier}});
    let fine = class(vec![talent("x", None), talent("y", None), talent("z", Some("a"))]);
    assert!(class_problems(&fine).is_empty(), "{:?}", class_problems(&fine));
    let thin = class(vec![
        talent("x", None),
        talent("y", Some("a")),
        talent("z", Some("a")),
    ]);
    assert!(
        class_problems(&thin)
            .iter()
            .any(|p| p.contains("offers only 1 to the b specialization"))
    );
    let off = json!({"id": "c", "name": "C", "talents": {"16": [talent("x", None)]}});
    assert!(
        class_problems(&off)
            .iter()
            .any(|p| p.contains("aren't in a tier"))
    );
}

#[test]
fn a_class_is_simulated_against_the_base_line() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ask = crate::class_sim::SimAsk {
        class: "adventur".into(),
        level: 5,
        runs: 4,
        ..Default::default()
    };
    let packages = [repo.join("stock"), repo.join("testdata/packages")];
    let world = repo.join("crates/wanderdelve-sim/testdata/world");
    let report = crate::class_sim::simulate(&world, &packages, &ask).unwrap();
    assert!(!report.creature.is_empty() && report.judged);
    assert_eq!(report.summary.runs, 4);
    assert!(report.time_to_kill.low < report.time_to_kill.high);
    let none = crate::class_sim::SimAsk {
        class: "nobody".into(),
        ..ask
    };
    assert!(
        crate::class_sim::simulate(&world, &packages, &none)
            .unwrap_err()
            .contains("no class")
    );
}

#[test]
fn a_class_naming_an_icon_no_package_has_has_a_problem_once_read_among_its_packages() {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("vale", "Vale"));
    let Value::Object(meta) = json!({"author": "Someone"}) else {
        unreachable!()
    };
    let svg = wanderdelve_source::assets::Asset::new(meta, "boots.svg", b"<svg/>".to_vec());
    package.assets.insert("icons", "boots", svg).unwrap();
    package.write(dir.path()).unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    let id = c.add_class("Seer").unwrap();
    let look = json!({"id": "look", "name": "Look", "icon": "boots"});
    let glare = json!({"id": "glare", "name": "Glare", "icon": "eye"});
    c.put_part(&id, "abilities", &look).unwrap();
    c.put_part(&id, "abilities", &glare).unwrap();
    assert!(
        c.check_class(&id).unwrap().iter().all(|p| !p.contains("icon")),
        "unread, it can't tell"
    );
    c.read_among(&[]).unwrap();
    let problems = c.check_class(&id).unwrap();
    let icons: Vec<&String> = problems.iter().filter(|p| p.contains("icon")).collect();
    assert_eq!(icons, vec!["Ability glare's icon eye isn't in any package here."]);
    assert!(c.classes()[0].problems >= 1);
}
