//! Tests of the commands for places' atmospheres.

use serde_json::json;

use crate::cli_tests::{delvedit, hills};

#[test]
fn places_atmospheres_are_set_shown_and_taken_away() {
    let dir = hills();
    let at = dir.path().to_str().unwrap();
    delvedit(&["land", "instanced", at, "Fen"]).unwrap();
    let run = |args: &[&str]| delvedit(&[args, &[at, "--land", "fen"]].concat());
    let murky = r##"{"light": "#405030", "fog": "#203018", "fogFt": [10, 90]}"##;
    let set = run(&["atmosphere", "set", "--set", murky]).unwrap();
    assert_eq!(set["fogFt"], json!([10.0, 90.0]));
    assert_eq!(run(&["atmosphere", "show"]).unwrap()["light"], json!("#405030"));
    let saved = wanderdelve_source::Package::read(dir.path()).unwrap();
    let instanced = &saved.lands["fen"].settings["instanced"];
    assert_eq!(
        instanced["atmosphere"]["fog"],
        json!("#203018"),
        "in its instanced settings"
    );

    let zone = delvedit(&[
        "zone", "add", at, "--land", "fen", "--name", "Mire", "--point", "0,0", "--point", "300,0",
        "--point", "300,300", "--point", "0,300",
    ])
    .unwrap();
    let place = format!("zone:{}", zone["zone"]["id"].as_str().unwrap());
    run(&[
        "atmosphere",
        "set",
        "--place",
        &place,
        "--set",
        r##"{"share": 0.8, "fog": "#304020"}"##,
    ])
    .unwrap();
    assert_eq!(
        run(&["atmosphere", "show", "--place", &place]).unwrap()["share"],
        json!(0.8)
    );
    run(&["atmosphere", "set", "--place", &place, "--set", "null"]).unwrap();
    assert_eq!(
        run(&["atmosphere", "show", "--place", &place]).unwrap(),
        json!(null)
    );

    let wrong = run(&["atmosphere", "set", "--set", r#"{"glow": 1}"#]).unwrap_err();
    assert!(wrong.to_string().contains("an atmosphere is"), "{wrong}");
    let nowhere = run(&["atmosphere", "show", "--place", "cave:nothing"]).unwrap_err();
    assert!(nowhere.to_string().contains("no cave network"), "{nowhere}");
    let no_world = run(&["atmosphere", "show", "--place", "world"]).unwrap_err();
    assert!(no_world.to_string().contains("isn't a World"), "{no_world}");
}
