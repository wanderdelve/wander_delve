//! Tests of the lore and achievement commands.

use crate::cli_tests::{delvedit, package};
use serde_json::json;

#[test]
fn lore_search_links_and_checks_a_readable_across_saves() {
    let dir = package(&["east"]);
    let at = dir.path().to_str().unwrap();
    for (id, fields) in [
        (
            "sea",
            r#"{"name":"Sea","tags":["Blue"],"text":"[[salt]] and [[lost]]"}"#,
        ),
        ("salt", r#"{"name":"Salt","text":"Sea"}"#),
        ("past", r#"{"name":"Past sea","status":"dropped"}"#),
    ] {
        delvedit(&["lore", "add", at, "--id", id, "--fields", fields]).unwrap();
    }
    let hits = delvedit(&["lore", "search", at, "sea"]).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 2);
    assert_eq!(hits[0]["id"], "sea");
    assert_eq!(hits[0]["score"], 16);
    assert_eq!(
        delvedit(&["lore", "search", at, "se", "bl", "--tag", "BLUE"])
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let show = |id: &str| delvedit(&["lore", "show", at, "--id", id]).unwrap();
    assert_eq!(show("sea")["missing"], json!(["lost"]));
    assert_eq!(show("salt")["backlinks"][0]["lore"], "sea");
    let add = delvedit(&["item", "add", at, "--name", "Journal"]).unwrap();
    let id = add["id"].as_str().unwrap();
    delvedit(&[
        "item",
        "change",
        at,
        "--id",
        id,
        "--fields",
        r#"{"text":"The sea","look":"page","inLibrary":true}"#,
    ])
    .unwrap();
    let link = [
        "lore", "link", at, "--kind", "items", "--id", id, "--entry", "sea",
    ];
    delvedit(&link).unwrap();
    assert_eq!(show("sea")["shown"][0]["recheck"], false);
    delvedit(&[
        "lore",
        "change",
        at,
        "--id",
        "sea",
        "--fields",
        r#"{"summary":"Salt water"}"#,
    ])
    .unwrap();
    delvedit(&link).unwrap();
    assert_eq!(show("sea")["shown"][0]["recheck"], true);
    delvedit(&[link.as_slice(), &["--check"]].concat()).unwrap();
    assert_eq!(show("sea")["shown"][0]["recheck"], false);
    assert!(delvedit(&["lore", "remove", at, "--id", "sea"]).is_err());
    assert!(
        delvedit(&[
            "lore",
            "change",
            at,
            "--id",
            "sea",
            "--fields",
            r#"{"type":"new"}"#
        ])
        .is_err()
    );
}

#[test]
fn achievement_commands_keep_order_and_replace_a_criterion() {
    let dir = package(&[]);
    let at = dir.path().to_str().unwrap();
    let mut c = crate::catalog::Catalog::open(dir.path()).unwrap();
    c.set_record(
        "world",
        "settings",
        Some(crate::testing::fields(json!({"name":"Hills","levelCap":20}))),
    )
    .unwrap();
    c.save().unwrap();
    let added = delvedit(&[
        "achievement",
        "add",
        at,
        "--fields",
        r#"{"name":"Rich","text":"Earn copper","category":"Loot","coin":{"count":7}}"#,
    ])
    .unwrap();
    let id = added["id"].as_str().unwrap();
    assert_eq!(id.len(), 8);
    let change = |fields: &str| delvedit(&["achievement", "change", at, "--id", id, "--fields", fields]);
    assert!(change(r#"{"coin":{"count":0}}"#).is_err());
    let changed = change(r#"{"level":{"level":21}}"#).unwrap();
    assert!(changed.get("coin").is_none());
    let problems = || delvedit(&["achievement", "list", at, "--problems"]).unwrap();
    assert!(problems()[0]["text"].as_str().unwrap().contains("level cap"));
    change(&json!({"achievements":[id]}).to_string()).unwrap();
    assert!(problems()[0]["text"].as_str().unwrap().contains("itself"));
    change(r#"{"level":{"level":21}}"#).unwrap();
    delvedit(&["achievement", "stock", at, "--id", "stock/*"]).unwrap();
    delvedit(&["achievement", "mail-from", at, "--name", " Archivist "]).unwrap();
    let file = crate::catalog::Catalog::open(dir.path())
        .unwrap()
        .achievement_file()
        .unwrap();
    assert_eq!(file["achievements"][0]["level"]["level"], 21);
    assert_eq!(file["off"], json!(["stock/*"]));
    assert_eq!(file["mailFrom"], "Archivist");
    delvedit(&["achievement", "stock", at, "--id", "stock/*", "--on"]).unwrap();
    delvedit(&["achievement", "mail-from", at]).unwrap();
    delvedit(&["achievement", "remove", at, "--id", id]).unwrap();
    assert!(!dir.path().join("records/world/achievements.json").exists());
}

#[test]
fn one_stock_achievement_of_a_template_thats_off_is_put_back_on() {
    let dir = package(&["east"]);
    let at = dir.path().to_str().unwrap();
    let settings = crate::testing::fields(json!({"name": "Hills", "levelCap": 20}));
    let mut c = crate::catalog::Catalog::open(dir.path()).unwrap();
    c.set_record("world", "settings", Some(settings)).unwrap();
    c.save().unwrap();
    let off = || delvedit(&["achievement", "list", at]).unwrap()["off"].to_string();
    delvedit(&["achievement", "stock", at, "--id", "stock/coin"]).unwrap();
    assert!(off().contains("stock/coin/10000"), "{}", off());
    let on = ["achievement", "stock", at, "--id", "stock/coin/10000", "--on"];
    delvedit(&on).unwrap();
    assert!(
        !off().contains("stock/coin/10000\"") && off().contains("stock/coin/"),
        "{}",
        off()
    );
}
