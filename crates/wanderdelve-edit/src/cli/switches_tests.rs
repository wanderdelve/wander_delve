//! Tests of the commands for an instanced Land's switches.

use serde_json::json;

use crate::cli_tests::{delvedit, hills};

#[test]
fn an_instanced_land_s_switches_are_added_changed_listed_and_taken_away() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    delvedit(&["land", "instanced", at, "Fen"]).unwrap();
    let run = |args: &[&str]| delvedit(&[args, &[at, "--land", "fen"]].concat());
    let added = run(&[
        "switch",
        "add",
        "--name",
        "Gate up",
        "--when",
        r#"{"entered": [[0,0],[40,0],[0,40]]}"#,
    ]);
    let s = added.unwrap();
    assert_eq!(s["id"], json!("gate-up"));
    assert_eq!(
        s["when"],
        json!({"entered": [[0.0, 0.0], [40.0, 0.0], [0.0, 40.0]]})
    );
    let both = r#"{"and": [{"switch": "gate-up"}, {"not": {"entered": [[0,0],[1,0],[0,1]]}}]}"#;
    let changed = run(&["switch", "change", "--id", "gate-up", "--when", both]).unwrap();
    assert_eq!(changed["when"]["and"][0], json!({"switch": "gate-up"}));
    let wrong = run(&["switch", "add", "--when", r#"{"lit": "brazier"}"#]).unwrap_err();
    assert!(wrong.to_string().contains("give a condition as JSON"), "{wrong}");
    assert_eq!(run(&["switch", "list"]).unwrap().as_array().unwrap().len(), 1);
    run(&["switch", "remove", "--id", "gate-up"]).unwrap();
    assert_eq!(run(&["switch", "list"]).unwrap(), json!([]));
}
