use serde_json::json;

use super::batch::{command_words, every_command};
use crate::cli_tests::{batch, delvedit, heights_at, hills};

#[test]
fn run_takes_every_command_but_itself() {
    let commands = every_command();
    assert!(commands.len() > 100, "{} commands", commands.len());
    for words in commands {
        let op = words.join(" ");
        if op == "run" {
            assert!(command_words(&op).is_none(), "run doesn't run itself");
            continue;
        }
        assert!(command_words(&op).is_some(), "run can't take {op:?}");
    }
    assert!(
        command_words("quest").is_none(),
        "quest needs a command of its own"
    );
    assert!(command_words("nothing here").is_none());
}

#[test]
fn run_mixes_ground_operations_with_other_commands_and_keeps_all_they_do() {
    let dir = hills();
    let said = batch(
        dir.path(),
        json!([
            {"op": "raise", "at": [800, 800], "radius": 80, "height": 20},
            {"op": "item add", "name": "Rope", "fields": {"itemLevel": 5}},
            {"op": "graveyard add", "name": "Hill Yard", "at": [700, 700]},
            {"op": "area add", "point": [[0, 0], [100, 0], [100, 100]], "notes": "camp"},
            {"op": "flatten", "at": [800, 800], "radius": 40, "to": 25},
            {"op": "check heights", "points": [[800, 800]]},
        ]),
    )
    .unwrap();
    let changed = said["changed"].as_array().unwrap();
    assert_eq!(changed.len(), 6, "{said}");
    assert_eq!(
        changed[5][0]["height"], 25.0,
        "the ground saved before it was read"
    );
    assert_eq!(heights_at(dir.path(), &["800,800"]), [json!(25.0)]);
    let at = dir.path().to_str().unwrap();
    let items = delvedit(&["get", at, "items"]).unwrap();
    assert_eq!(items.as_array().unwrap().len(), 1, "{items}");
    let yards = delvedit(&["graveyard", "list", at]).unwrap();
    assert_eq!(yards.as_array().unwrap().len(), 1, "{yards}");
    let areas = delvedit(&["area", "list", at]).unwrap();
    assert_eq!(areas.as_array().unwrap().len(), 1, "{areas}");
}

#[test]
fn run_says_which_command_failed_and_why() {
    let dir = hills();
    let refused = batch(
        dir.path(),
        json!([
            {"op": "graveyard add", "name": "Hill Yard", "at": [700, 700]},
            {"op": "graveyard add", "name": "Lost", "colour": "red"},
        ]),
    )
    .unwrap_err();
    let said = format!("{refused:#}");
    assert!(
        said.contains("operation 2") && said.contains("--colour"),
        "{said}"
    );
    let missing = batch(dir.path(), json!([{"op": "graveyard add", "name": "Lost"}])).unwrap_err();
    assert!(format!("{missing:#}").contains("--at"), "{missing:#}");
    let unknown = batch(dir.path(), json!([{"op": "nothing here"}])).unwrap_err();
    assert!(format!("{unknown:#}").contains("nothing here"), "{unknown:#}");
}

/// What a run of `ops` that stops partway told of what it did, and why it stopped.
fn stopped(dir: &std::path::Path, ops: serde_json::Value) -> (serde_json::Value, String) {
    let refused = batch(dir, ops).unwrap_err();
    let stopped = refused.downcast_ref::<super::Stopped>().expect("stopped partway");
    (serde_json::from_str(&stopped.done).unwrap(), stopped.why.clone())
}

#[test]
fn a_run_that_fails_at_a_command_tells_what_each_before_it_did() {
    let dir = hills();
    let was = heights_at(dir.path(), &["800,800"]);
    let (told, why) = stopped(
        dir.path(),
        json!([
            {"op": "graveyard add", "name": "Hill Yard", "at": [700, 700]},
            {"op": "raise", "at": [800, 800], "radius": 80, "height": 20},
            {"op": "graveyard add", "name": "Lost"},
        ]),
    );
    assert!(why.starts_with("operation 3:"), "{why}");
    let yards = delvedit(&["graveyard", "list", dir.path().to_str().unwrap()]).unwrap();
    assert_eq!(told["done"][0]["operation"], 1, "{told}");
    assert_eq!(told["done"][0]["changed"]["id"], yards[0]["id"], "{told}");
    assert_eq!(told["done"][1]["operation"], 2, "{told}");
    assert!(told.get("unsaved").is_none(), "{told}");
    assert_ne!(
        heights_at(dir.path(), &["800,800"]),
        was,
        "saved before the command"
    );
}

#[test]
fn a_run_that_fails_at_a_ground_operation_tells_which_went_unsaved_with_it() {
    let dir = hills();
    let was = heights_at(dir.path(), &["800,800"]);
    let (told, why) = stopped(
        dir.path(),
        json!([
            {"op": "graveyard add", "name": "Hill Yard", "at": [700, 700]},
            {"op": "raise", "at": [800, 800], "radius": 80, "height": 20},
            {"op": "ridge", "point": ["400,1000", "800,1000,1,2", "1200,1000"]},
        ]),
    );
    assert!(why.starts_with("operation 3:"), "{why}");
    assert_eq!(told["done"].as_array().unwrap().len(), 1, "{told}");
    assert_eq!(told["unsaved"][0]["operation"], 2, "{told}");
    assert_eq!(
        heights_at(dir.path(), &["800,800"]),
        was,
        "the raise wasn't saved"
    );
}

#[test]
fn a_command_named_as_a_ground_operation_is_that_command_unless_it_is_the_same() {
    for name in super::batch::SAME_AS_COMMANDS {
        assert!(super::ground::ground_op(name), "{name} is the ground's");
    }
    let tops = every_command()
        .into_iter()
        .filter(|w| w.len() == 1)
        .map(|w| w[0].clone());
    for name in tops {
        if !super::batch::SAME_AS_COMMANDS.contains(&name.as_str()) {
            assert!(!super::ground::ground_op(&name), "{name} runs as the command");
        }
    }
    let dir = hills();
    let refused = batch(dir.path(), json!([{"op": "fill", "at": [800, 800], "level": -2}])).unwrap_err();
    assert!(
        format!("{refused:#}").contains("fill takes no --at"),
        "fill is the biomes' fill: {refused:#}"
    );
}
