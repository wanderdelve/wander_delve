//! A fixture release for each format there's been, in `testdata/formats/`, named for its format:
//! `<major>.<minor>.zip`. Each is kept as it was made, for good, and upgraded here all the way to
//! this app's format.
//!
//! A new format gets its fixture from `cargo test -p wanderdelve-formats --test fixtures --
//! --ignored`, which writes this format's if there isn't one: the source package in
//! `crates/wanderdelve-source/testdata/package`, released.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use wanderdelve_source::FORMAT;
use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::{Manifest, Version};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/formats")
}

/// Every fixture, with the format it's named for, in order.
fn each() -> Vec<(Version, PathBuf)> {
    let mut found: Vec<(Version, PathBuf)> = std::fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "zip"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_str().unwrap();
            let format = name
                .parse()
                .unwrap_or_else(|e| panic!("{} isn't named for a format: {e}", p.display()));
            (format, p)
        })
        .collect();
    found.sort();
    found
}

#[test]
fn every_major_there_s_been_has_a_fixture() {
    let majors: BTreeSet<u32> = each().iter().map(|(f, _)| f.major).collect();
    let want: BTreeSet<u32> = (1..=FORMAT.major).collect();
    assert_eq!(
        majors, want,
        "testdata/formats needs a fixture for each major up to this app's {FORMAT}: see tests/fixtures.rs"
    );
    assert!(
        each().iter().all(|(f, _)| *f <= FORMAT),
        "a fixture is newer than this app"
    );
}

#[test]
fn every_fixture_upgrades_to_this_app_s_format_and_reads() {
    let dir = tempfile::tempdir().unwrap();
    for (format, path) in each() {
        let raw = wanderdelve_formats::Raw::read(&path).unwrap();
        assert_eq!(raw.format, format, "{}", path.display());
        let release =
            wanderdelve_formats::upgrade(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(release.manifest.format, FORMAT);
        let out = release.write_to(&dir.path().join(format.to_string())).unwrap();
        let zip = Folder::open(&out).unwrap();
        let manifest = Manifest::read(&zip).unwrap();
        assert_eq!(manifest.slug, release.manifest.slug);
        let contents = zip.release_contents().unwrap().unwrap().contents();
        assert!(contents.records.kinds().count() > 0, "{}", path.display());
        assert!(!contents.lands.is_empty(), "{}", path.display());
        // Upgraded again, it's the same.
        let again = wanderdelve_formats::upgrade(&out).unwrap();
        assert_eq!(again.hash, release.hash, "{}", path.display());
    }
}

#[test]
#[ignore = "writes this format's fixture, when it has none"]
fn make_this_format_s_fixture() {
    let path = fixtures().join(format!("{FORMAT}.zip"));
    if path.exists() {
        return;
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package");
    let release = wanderdelve_source::release::build(&source).unwrap();
    std::fs::create_dir_all(fixtures()).unwrap();
    std::fs::write(&path, &release.bytes).unwrap();
}
