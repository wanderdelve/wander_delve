//! Tests of the finds and note commands.

use crate::cli_tests::{delvedit, hills};
use serde_json::json;

#[test]
fn finds_count_secrets_and_keep_readables_when_switched_off() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    delvedit(&[
        "object",
        "place",
        f,
        "--kind",
        "stock-objects:book",
        "--at",
        "100,100",
    ])
    .unwrap();
    let change = |mode: &str, fields: &str| {
        delvedit(&[
            "finds", "change", f, "--at", "100,100", "--secret", mode, "--fields", fields,
        ])
    };
    assert!(change("counted", "{}").is_err());
    let object=change("counted",r#"{"text":"Open me","look":"page","loot":{"table":"old","refill":30,"items":[{"item":"other:gem","count":[2,4],"chance":0.5}]}}"#).unwrap();
    let list = || delvedit(&["finds", "list", f]).unwrap();
    assert_eq!(list()["counted"], 1);
    assert_eq!(
        object["settings"]["loot"],
        json!({"items":[{"item":"other:gem","count":[2,2]}],"refill":"never"})
    );
    let id = object["id"].as_str().unwrap();
    delvedit(&["finds", "change", f, "--id", id, "--secret", "uncounted"]).unwrap();
    assert!(
        delvedit(&[
            "finds",
            "change",
            f,
            "--id",
            id,
            "--fields",
            r#"{"loot":{"refill":10}}"#
        ])
        .is_err()
    );
    assert_eq!(list()["uncounted"], 1);
    change("off", "{}").unwrap();
    assert_eq!(list()["readable"], 1);
    assert_eq!(list()["uncounted"], 0);
}

#[test]
fn annotations_keep_other_fields_and_undo_with_the_land() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.add_zone("Vale", &[[0., 0.], [512., 0.], [512., 512.], [0., 512.]])
        .unwrap();
    e.save().unwrap();
    let zone = e.zones()[0].id.clone();
    let id = format!("zones/{zone}");
    let pending = delvedit(&["note", "list", f, "--pending", "--zone", &zone]).unwrap();
    assert_eq!(pending[0]["id"], id);
    let set = |s: &str| delvedit(&["note", "change", f, "--id", &id, "--fields", s]);
    set(r#"{"story":"See [[home]]","tags":["old"],"mood":"calm"}"#).unwrap();
    set(r#"{"mood":null,"tags":["new"]}"#).unwrap();
    assert!(set(r#"{"zone":true}"#).is_err());
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.change_note(&id, None).unwrap();
    e.end_stroke();
    assert!(e.annotations(None, false).unwrap().is_empty());
    e.undo();
    assert_eq!(
        e.annotations(None, false).unwrap()[0]["note"],
        json!({"story":"See [[home]]","tags":["new"]})
    );
    e.redo();
    e.save().unwrap();
    assert_eq!(delvedit(&["note", "list", f]).unwrap(), json!([]));
}
