//! Tests of the commands for a Land's flows.

use serde_json::json;

use crate::cli_tests::{delvedit, hills};

#[test]
fn flows_are_added_worked_in_moved_and_removed() {
    let dir = hills();
    let f = dir.path().to_str().unwrap();
    let flow = |verb: &str, more: &[&str]| delvedit(&[&["flow", verb, f], more].concat());
    let keep = flow("add", &["--name", "Keep", "--at", "100,-20,100"]).unwrap();
    assert_eq!(
        keep,
        json!({"id": "keep", "name": "Keep", "at": [100.0, -20.0, 100.0]})
    );
    assert!(flow("add", &["--name", "Bad", "--at", "1"]).is_err());

    let graph = |more: &[&str]| delvedit(&[&["graph", "section", "add", f, "--flow", "keep"], more].concat());
    let floor = graph(&["--name", "Main floor"]).unwrap();
    assert_eq!(floor["flow"], "keep");
    let why = delvedit(&["graph", "show", f, "--flow", "nowhere"]).unwrap_err();
    assert!(why.to_string().contains("no flow nowhere"), "{why}");

    let moved = flow("move", &["--id", "keep", "--at", "50,-20,60"]).unwrap();
    assert_eq!(moved["at"], json!([50.0, -20.0, 60.0]));
    let renamed = flow("change", &["--id", "keep", "--name", "Lower Keep"]).unwrap();
    assert_eq!(renamed["name"], "Lower Keep");
    assert_eq!(flow("list", &[]).unwrap().as_array().unwrap().len(), 1);

    let why = flow("remove", &["--id", "keep"]).unwrap_err();
    assert!(why.to_string().contains("holds 1 records"), "{why}");
    delvedit(&[
        "graph",
        "section",
        "remove",
        f,
        "--flow",
        "keep",
        "--id",
        "main-floor",
    ])
    .unwrap();
    assert_eq!(
        flow("remove", &["--id", "keep"]).unwrap(),
        json!({"removed": "keep"})
    );
}
