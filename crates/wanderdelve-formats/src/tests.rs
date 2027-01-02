use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use wanderdelve_source::manifest::Version;
use wanderdelve_source::release::{self, Release};
use wanderdelve_source::{FORMAT, release_db};

use crate::steps::run;
use crate::{Cell, Error, Raw, Step, needs_upgrade, upgrade};

/// The fixture World's source, from the workspace's test packages.
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/packages/fixture-world")
}

/// The fixture World's release, written into `dir`: where it is, and the release.
fn released(dir: &Path) -> (PathBuf, Release) {
    let release = release::build(&fixture()).unwrap();
    let path = release.write_to(dir).unwrap();
    (path, release)
}

/// A zip of `files` at `dir/name`.
fn zip_at(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join(name);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (file, bytes) in files {
        zip.start_file(*file, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
    path
}

fn version(major: u32, minor: u32) -> Version {
    Version { major, minor }
}

#[test]
fn a_release_in_this_app_s_format_upgrades_to_itself_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let (path, release) = released(dir.path());
    let raw = Raw::read(&path).unwrap();
    assert_eq!(raw.format, FORMAT);
    assert!(raw.tables.contains_key("records"));
    assert!(!raw.files.contains_key(release_db::NAME));
    assert!(!raw.manifest.contains_key("format"));
    let again = upgrade(&path).unwrap();
    assert_eq!(again.hash, release.hash);
    assert_eq!(again.bytes, release.bytes);
}

#[test]
fn an_older_minor_comes_out_in_this_app_s() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let mut raw = Raw::read(&path).unwrap();
    raw.format = version(FORMAT.major, 0);
    run(&mut raw, &[], FORMAT).unwrap();
    assert_eq!(raw.format, FORMAT);
    assert!(!needs_upgrade(version(FORMAT.major, 0)));
    assert!(needs_upgrade(version(FORMAT.major - 1, 9)));
}

/// Adds `mark` to the manifest's `trail`, as a step changing something would.
fn mark(raw: &mut Raw, mark: &str) {
    let trail = raw.manifest.entry("trail").or_insert(json!([]));
    trail.as_array_mut().unwrap().push(json!(mark));
}

#[test]
fn steps_run_one_major_at_a_time_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let mut raw = Raw::read(&path).unwrap();
    raw.format = version(1, 4);
    let steps: [Step; 2] = [
        Step {
            from: 2,
            apply: |raw| {
                assert_eq!(raw.format, version(2, 0));
                mark(raw, "2 to 3");
                Ok(())
            },
        },
        Step {
            from: 1,
            apply: |raw| {
                assert_eq!(raw.format, version(1, 4));
                mark(raw, "1 to 2");
                Ok(())
            },
        },
    ];
    run(&mut raw, &steps, version(3, 2)).unwrap();
    assert_eq!(raw.format, version(3, 2));
    assert_eq!(raw.manifest["trail"], json!(["1 to 2", "2 to 3"]));
}

#[test]
fn format_1_s_old_dungeons_go_on_the_way_to_2() {
    let dir = tempfile::tempdir().unwrap();
    let (path, release) = released(dir.path());
    let mut raw = Raw::read(&path).unwrap();
    raw.format = version(1, 17);
    let table = |create: &str, columns: &[&str], row: &[&str]| crate::Table {
        create: create.to_string(),
        columns: columns.iter().map(|c| c.to_string()).collect(),
        rows: vec![row.iter().map(|c| Cell::Text(c.to_string())).collect()],
    };
    raw.tables.insert(
        "dungeons".into(),
        table(
            "CREATE TABLE dungeons (dungeon TEXT NOT NULL PRIMARY KEY, settings TEXT NOT NULL) WITHOUT ROWID",
            &["dungeon", "settings"],
            &["cellar", "{}"],
        ),
    );
    raw.tables.insert(
        "dungeon_records".into(),
        table(
            "CREATE TABLE dungeon_records (dungeon TEXT NOT NULL, kind TEXT NOT NULL, id TEXT NOT NULL, record TEXT NOT NULL, written TEXT, PRIMARY KEY (dungeon, kind, id)) WITHOUT ROWID",
            &["dungeon", "kind", "id", "record", "written"],
            &["cellar", "spawns", "s1", "{}", ""],
        ),
    );
    raw.files
        .insert("dungeons/cellar/placements/0_0.jsonl".into(), b"{}\n".to_vec());
    raw.manifest["holds"]["dungeons"] = json!(["cellar"]);
    run(&mut raw, crate::STEPS, FORMAT).unwrap();
    assert_eq!(raw.format, FORMAT);
    assert!(!raw.tables.contains_key("dungeons") && !raw.tables.contains_key("dungeon_records"));
    assert!(raw.files.keys().all(|f| !f.starts_with("dungeons/")));
    assert!(raw.manifest["holds"].get("dungeons").is_none());
    let written = raw.write().unwrap();
    assert_eq!(written.hash, release.hash, "the rest as it was");
}

#[test]
fn a_major_nothing_upgrades_or_a_newer_format_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let raw = Raw::read(&path).unwrap();
    let mut old = raw.clone();
    old.format = version(1, 0);
    let skips = [Step {
        from: 2,
        apply: |_| Ok(()),
    }];
    assert!(matches!(
        run(&mut old, &skips, version(3, 0)),
        Err(Error::NoStep("a package", 1))
    ));
    let failing = [Step {
        from: 1,
        apply: |_| Err("no such field".to_string()),
    }];
    let e = run(&mut old, &failing, version(2, 0)).unwrap_err();
    assert_eq!(e.to_string(), "upgrading a package from format 1: no such field");
    let mut newer = raw;
    newer.format = version(FORMAT.major, FORMAT.minor + 1);
    assert!(matches!(
        run(&mut newer, &[], FORMAT),
        Err(Error::Source(wanderdelve_source::Error::Newer(_)))
    ));
}

#[test]
fn what_a_step_changes_is_in_the_release_it_writes() {
    let dir = tempfile::tempdir().unwrap();
    let (path, release) = released(dir.path());
    let mut raw = Raw::read(&path).unwrap();
    // A step renames a field of every creature, as it might.
    let records = raw.tables.get_mut("records").unwrap();
    let record = records.columns.iter().position(|c| c == "record").unwrap();
    let kind = records.columns.iter().position(|c| c == "kind").unwrap();
    for row in &mut records.rows {
        if row[kind] != Cell::Text("creatures".into()) {
            continue;
        }
        let Cell::Text(json) = &row[record] else {
            panic!("a record is text")
        };
        let mut r: serde_json::Map<String, Value> = serde_json::from_str(json).unwrap();
        let name = r.remove("name").unwrap();
        r.insert("title".into(), name);
        row[record] = Cell::Text(Value::Object(r).to_string());
    }
    raw.files.insert("assets/notes/n1.txt".into(), b"a note".to_vec());
    let written = raw.write().unwrap();
    assert_ne!(written.hash, release.hash);
    assert_eq!(written.manifest.version, release.manifest.version);
    assert_eq!(written.manifest.format, FORMAT);
    let holds = written.manifest.holds.as_ref().unwrap();
    assert_eq!(holds.assets, ["notes", "objects"]);
    let out = written.write_to(&dir.path().join("out")).unwrap();
    let back = Raw::read(&out).unwrap();
    let texts: Vec<_> = back.tables["records"]
        .rows
        .iter()
        .filter(|row| row[kind] == Cell::Text("creatures".into()))
        .map(|row| row[record].clone())
        .collect();
    assert!(!texts.is_empty());
    for text in texts {
        let Cell::Text(json) = text else { panic!() };
        assert!(json.contains("\"title\"") && !json.contains("\"name\""), "{json}");
    }
}

#[test]
fn a_raw_release_writes_only_in_this_app_s_format() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let mut raw = Raw::read(&path).unwrap();
    raw.format = version(FORMAT.major + 1, 0);
    let e = raw.write().err().unwrap().to_string();
    assert!(e.contains("not this app's"), "{e}");
}

#[test]
fn what_isn_t_a_release_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let raw = Raw::read(&path).unwrap();
    let records = {
        let zip = wanderdelve_source::files::Folder::open(&path).unwrap();
        zip.read(release_db::NAME).unwrap().unwrap()
    };
    let refused = |path: &Path, says: &str| {
        let e = Raw::read(path).unwrap_err().to_string();
        assert!(e.contains(says), "{says}: {e}");
    };
    refused(&fixture(), "isn't a release zip");
    let manifest = |format: &str| {
        let mut m = raw.manifest.clone();
        m.insert("format".into(), serde_json::from_str(format).unwrap());
        Value::Object(m).to_string().into_bytes()
    };
    let current = manifest(&format!("\"{FORMAT}\""));
    refused(
        &zip_at(dir.path(), "a.zip", &[(release_db::NAME, &records)]),
        "has no package.json",
    );
    refused(
        &zip_at(dir.path(), "b.zip", &[("package.json", &current)]),
        "has no records.sqlite",
    );
    refused(
        &zip_at(
            dir.path(),
            "c.zip",
            &[("package.json", b"[]"), (release_db::NAME, &records)],
        ),
        "isn't a JSON object",
    );
    refused(
        &zip_at(
            dir.path(),
            "d.zip",
            &[("package.json", &manifest("true")), (release_db::NAME, &records)],
        ),
        "true isn't a format",
    );
    refused(
        &zip_at(
            dir.path(),
            "e.zip",
            &[("package.json", &manifest("\"x\"")), (release_db::NAME, &records)],
        ),
        "isn't a version",
    );
    let other_major = manifest(&format!("{}", FORMAT.major + 1));
    refused(
        &zip_at(
            dir.path(),
            "f.zip",
            &[("package.json", &other_major), (release_db::NAME, &records)],
        ),
        "is in format",
    );
    // A records file holding a view as well as its tables.
    let with_view = {
        let mut db = rusqlite::Connection::open_in_memory().unwrap();
        db.deserialize_read_exact(rusqlite::MAIN_DB, &records[..], records.len(), false)
            .unwrap();
        db.execute_batch("CREATE VIEW every AS SELECT * FROM records")
            .unwrap();
        db.serialize(rusqlite::MAIN_DB).unwrap().to_vec()
    };
    refused(
        &zip_at(
            dir.path(),
            "g.zip",
            &[("package.json", &current), (release_db::NAME, &with_view)],
        ),
        "holds a view",
    );
    let old_style = manifest(&format!("{}", FORMAT.major));
    let fine = zip_at(
        dir.path(),
        "h.zip",
        &[("package.json", &old_style), (release_db::NAME, &records)],
    );
    assert_eq!(Raw::read(&fine).unwrap().format, version(FORMAT.major, 0));
}

#[test]
fn a_peek_says_what_a_release_is_from_its_manifest_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (path, release) = released(dir.path());
    let peeked = crate::peek(&path).unwrap();
    assert_eq!(peeked.slug, release.manifest.slug);
    assert_eq!(peeked.version, release.manifest.version);
    assert_eq!(peeked.format, FORMAT);
    assert!(crate::peek(&fixture()).is_err());
    let records = wanderdelve_source::files::Folder::open(&path)
        .unwrap()
        .read(release_db::NAME)
        .unwrap()
        .unwrap();
    let bare = zip_at(dir.path(), "bare.zip", &[(release_db::NAME, &records)]);
    assert!(
        crate::peek(&bare)
            .unwrap_err()
            .to_string()
            .contains("has no package.json")
    );
    let unversioned = zip_at(
        dir.path(),
        "v.zip",
        &[
            ("package.json", br#"{"slug":"x","format":1}"#),
            (release_db::NAME, &records),
        ],
    );
    let e = crate::peek(&unversioned).unwrap_err().to_string();
    assert!(e.contains("has no version"), "{e}");
}

#[test]
fn an_upgrade_repins_what_it_s_told_to() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let raw = Raw::read(&path).unwrap();
    let deps = raw.manifest["dependencies"].as_array().unwrap().clone();
    let pinned = deps
        .iter()
        .find_map(|d| d.get("hash")?.as_str().map(str::to_string));
    let Some(old) = pinned else {
        // The fixture World pins nothing by hash: give it a pin to move.
        let mut raw = raw;
        let new_dep = json!({"slug": "stock-pinned", "hash": "a".repeat(64)});
        raw.manifest["dependencies"].as_array_mut().unwrap().push(new_dep);
        let pinned_path = raw.write().unwrap().write_to(&dir.path().join("pinned")).unwrap();
        let pins = [("a".repeat(64), "b".repeat(64))].into();
        let up = crate::upgrade_through(&pinned_path, &[], &pins).unwrap();
        let hashes: Vec<_> = up
            .manifest
            .dependencies
            .iter()
            .filter_map(|d| d.hash.clone())
            .collect();
        assert_eq!(hashes, ["b".repeat(64)]);
        return;
    };
    let pins = [(old, "b".repeat(64))].into();
    let up = crate::upgrade_through(&path, &[], &pins).unwrap();
    assert!(
        up.manifest
            .dependencies
            .iter()
            .any(|d| d.hash.as_deref() == Some(&"b".repeat(64)))
    );
}

#[test]
fn a_raw_release_zips_as_it_is_and_reads_back_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let mut raw = Raw::read(&path).unwrap();
    raw.format = version(0, 0);
    let old = dir.path().join("old.zip");
    std::fs::write(&old, raw.zip_as_is().unwrap()).unwrap();
    assert_eq!(Raw::read(&old).unwrap(), raw);
    assert_eq!(crate::peek(&old).unwrap().format, version(0, 0));
    assert!(upgrade(&old).is_err(), "nothing upgrades format 0");
    let steps: Vec<Step> = (0..FORMAT.major)
        .map(|from| Step {
            from,
            apply: |_| Ok(()),
        })
        .collect();
    let up = crate::upgrade_through(&old, &steps, &Default::default()).unwrap();
    assert_eq!(up.manifest.format, FORMAT);
}

#[test]
fn format_2_s_creatures_on_a_persons_skeleton_say_their_looks_on_the_way_to_3() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let mut raw = Raw::read(&path).unwrap();
    raw.format = version(2, 21);
    let body = |name: &str, v: serde_json::Value| {
        (
            format!("assets/bodies/{name}.body.json"),
            serde_json::to_vec(&v).unwrap(),
        )
    };
    for (path, bytes) in [
        body(
            "orc",
            json!({"skeleton": "humanoid", "look": {"eyeStyle": ["ring", "solid"]}}),
        ),
        body(
            "harpy",
            json!({"skeleton": "humanoid", "look": {"bust": [0.2, 0.4], "head": [0.0, 1.0]}}),
        ),
        body("whelp", json!({"skeleton": "humanoid", "look": {"young": true}})),
        body("humanoid", json!({"skeleton": "humanoid", "look": {}})),
        body("wolf", json!({"skeleton": "quadruped", "look": {}})),
    ] {
        raw.files.insert(path, bytes);
    }
    run(&mut raw, crate::STEPS, FORMAT).unwrap();
    let look = |name: &str| {
        let v: serde_json::Value =
            serde_json::from_slice(&raw.files[&format!("assets/bodies/{name}.body.json")]).unwrap();
        v["look"].clone()
    };
    let near =
        |v: &serde_json::Value, want: f64| assert!((v.as_f64().unwrap() - want).abs() < 1e-9, "{v} {want}");
    // Plain or ringed eyes glared, and a plain head was 0.84 of a person's.
    assert_eq!(look("orc")["eyeStyle"], json!(["glare", "solid"]));
    near(&look("orc")["head"], 0.5 - 0.16 / 0.24);
    assert!(look("orc").get("bodyType").is_none());
    // A bust made a woman, and each end of a head's range moves.
    assert_eq!(look("harpy")["bodyType"], "female");
    near(&look("harpy")["head"][0], 0.5 + (0.88 * 0.84 - 1.0) / 0.24);
    near(&look("harpy")["head"][1], 0.5 + (1.12 * 0.84 - 1.0) / 0.24);
    // A young head was twice a creature's, 1.68 of a plain one: a young head is a plain head
    // bigger, so its slider gives 0.68.
    near(&look("whelp")["head"], 0.5 + (0.68 - 1.0) / 0.24);
    // A person's and a beast's are as they were.
    assert_eq!(look("humanoid"), json!({}));
    assert_eq!(look("wolf"), json!({}));
}

#[test]
fn format_3_s_instanced_land_lists_its_size_and_its_switches_name_groups_on_the_way_to_4() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _) = released(dir.path());
    let mut raw = Raw::read(&path).unwrap();
    raw.format = version(3, 12);
    let text = |s: &str| Cell::Text(s.to_string());
    let settings = json!({"name": "Fen", "instanced": {"levels": [1, 3], "players": 1}});
    raw.tables
        .get_mut("lands")
        .unwrap()
        .rows
        .push(vec![text("fen"), text(&settings.to_string())]);
    let record = |kind: &str, id: &str, v: Value| {
        vec![
            text("fen"),
            text(kind),
            text(id),
            text(&v.to_string()),
            Cell::Null,
        ]
    };
    let rows = &mut raw.tables.get_mut("land_records").unwrap().rows;
    rows.extend([
        // The boss shares its group with its guard; the lieutenant is alone in its own; the imp
        // is in none.
        record("spawns", "boss", json!({"id": "boss", "at": [1, 2, 3], "group": "court"})),
        record("spawns", "guard", json!({"id": "guard", "at": [4, 5, 6], "group": "court"})),
        record("spawns", "lt", json!({"id": "lt", "at": [7, 8, 9], "group": "lts"})),
        record("spawns", "imp", json!({"id": "imp", "at": [0, 0, 0]})),
        record("groups", "court", json!({"id": "court", "name": "Court", "at": [2, 2, 2], "radius": 40, "flow": "f"})),
        record(
            "switches",
            "gate",
            json!({"when": {"and": [{"died": "boss"}, {"not": {"phase": {"unit": "lt", "phase": "burn"}}}]}, "fight": "imp"}),
        ),
        record("switches", "kept", json!({"when": {"groupDead": "court"}, "fight": "court"})),
    ]);
    let line = |v: Value| format!("{v}\n");
    raw.files.insert(
        "lands/fen/placements/0_0.jsonl".into(),
        [
            line(json!({"kind": "door", "at": [1, 1], "settings": {"present": {"during": "boss"}}})),
            line(json!({"kind": "rock", "at": [2, 2]})),
        ]
        .concat()
        .into_bytes(),
    );
    run(&mut raw, crate::STEPS, FORMAT).unwrap();

    let lands = &raw.tables["lands"].rows;
    let fen = lands.iter().find(|r| r[0] == text("fen")).unwrap();
    let Cell::Text(settings) = &fen[1] else { panic!() };
    let settings: Value = serde_json::from_str(settings).unwrap();
    assert_eq!(settings["instanced"], json!({"levels": [1, 3], "sizes": [1]}));

    let get = |kind: &str, id: &str| -> Value {
        let row = raw.tables["land_records"]
            .rows
            .iter()
            .find(|r| r[0] == text("fen") && r[1] == text(kind) && r[2] == text(id))
            .unwrap_or_else(|| panic!("{kind} {id}"));
        let Cell::Text(r) = &row[3] else { panic!() };
        serde_json::from_str(r).unwrap()
    };
    // The boss shared its group, so it has one of its own now, made from its old one.
    assert_eq!(get("spawns", "boss")["group"], "boss");
    assert_eq!(get("spawns", "guard")["group"], "court");
    let boss = get("groups", "boss");
    assert_eq!(
        (&boss["name"], &boss["flow"], &boss["radius"]),
        (&json!("boss"), &json!("f"), &json!(40))
    );
    // The lieutenant was alone, so its group stands for it as it is.
    assert_eq!(get("spawns", "lt")["group"], "lts");
    // The imp was in none, so it has a new one where it stands.
    assert_eq!(get("spawns", "imp")["group"], "imp");
    assert_eq!(get("groups", "imp")["at"], json!([0, 0, 0]));
    assert_eq!(
        get("switches", "gate"),
        json!({"when": {"and": [{"groupDead": "boss"}, {"not": {"phase": {"group": "lts", "phase": "burn"}}}]}, "fight": "imp"})
    );
    assert_eq!(
        get("switches", "kept"),
        json!({"when": {"groupDead": "court"}, "fight": "court"})
    );
    let placed = String::from_utf8(raw.files["lands/fen/placements/0_0.jsonl"].clone()).unwrap();
    let lines: Vec<Value> = placed.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines[0]["settings"]["present"]["during"], "boss");
    assert_eq!(
        placed.lines().nth(1).unwrap(),
        r#"{"kind":"rock","at":[2,2]}"#,
        "left as it was"
    );
    // The rows stay in the order of their key.
    let keys: Vec<_> = raw.tables["land_records"]
        .rows
        .iter()
        .map(|r| format!("{:?}", &r[..3]))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
}
