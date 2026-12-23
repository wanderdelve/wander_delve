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
    let steps = [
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
    assert!(matches!(run(&mut old, &skips, version(3, 0)), Err(Error::NoStep(v)) if v == version(1, 0)));
    let failing = [Step {
        from: 1,
        apply: |_| Err("no such field".to_string()),
    }];
    let e = run(&mut old, &failing, version(2, 0)).unwrap_err();
    assert_eq!(e.to_string(), "upgrading from format 1.x: no such field");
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
        "has no format",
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
