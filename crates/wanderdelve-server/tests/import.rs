//! `wanderdelve-server import-characters`, run as a player would run it.

use std::process::Command;

#[test]
fn imports_an_export_into_a_save_file() {
    let dir = tempfile::tempdir().unwrap();
    let export = dir.path().join("characters.jsonl");
    std::fs::write(
        &export,
        r#"{"id": 7, "personaId": 3, "name": "Ada", "level": 4, "position": {"continent": "main", "at": [1, 2, 3], "yaw": 0}}"#,
    )
    .unwrap();
    let saves = dir.path().join("saves.sqlite");
    let out = Command::new(env!("CARGO_BIN_EXE_wanderdelve-server"))
        .args([
            "import-characters",
            export.to_str().unwrap(),
            "--saves",
            saves.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("imported 1 characters"));
    let ada = wanderdelve_saves::Saves::open(&saves)
        .unwrap()
        .character_by_name("ada")
        .unwrap()
        .unwrap();
    assert_eq!(ada.level, 4);
}

#[test]
fn says_what_is_wrong_with_a_bad_export() {
    let dir = tempfile::tempdir().unwrap();
    let export = dir.path().join("characters.jsonl");
    std::fs::write(&export, "not json\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_wanderdelve-server"))
        .args([
            "import-characters",
            export.to_str().unwrap(),
            "--saves",
            dir.path().join("s").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("line 1"));
}
