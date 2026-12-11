//! A world's content read the same from world files and from a World package.

use std::path::Path;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::{Kind, Manifest, Package, PackageSet};

use crate::files::Files;
use crate::source::Source;

fn write(root: &Path, path: &str, text: &str) {
    let at = root.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// A small world in world files.
fn files() -> (tempfile::TempDir, Source) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "world.json",
        r#"{"version": 2, "name": "Small", "levelCap": 20, "continents": [{"key": "main", "name": "Main"}]}"#,
    );
    write(
        root,
        "creatures/gobl0001.json",
        r#"{"id": "gobl0001", "name": "Goblin"}"#,
    );
    write(root, "creatures/stock/wolf.json", r#"{"name": "Wolf"}"#);
    write(
        root,
        "items/mine.json",
        r#"{"items": [{"id": "ring", "name": "Ring"}, {"name": "no id"}]}"#,
    );
    write(root, "models.json", r#"{"bodies": {"tyrant": {"reach": 6}}}"#);
    write(
        root,
        "factions.json",
        r#"[{"id": "fact0002", "name": "B"}, {"id": "fact0001", "name": "A"}]"#,
    );
    write(root, "lore/a.md", "lore");
    write(root, "music/vale/score.json", "score");
    write(root, "music/vale/a.mid", "piece");
    write(
        root,
        "places/continents/main/quests.json",
        r#"{"version": 1, "quests": [{"id": "q2"}, {"id": "q1"}]}"#,
    );
    write(
        root,
        "places/continents/main/layout.json",
        r#"{"version": 2, "zones": [{"id": "z1"}], "locations": [{"id": "l1"}]}"#,
    );
    write(
        root,
        "places/continents/main/caves/layout.json",
        r#"{"version": 3, "networks": [{"slug": "mine"}]}"#,
    );
    let source = Source::from(Files::open(root).unwrap());
    (dir, source)
}

/// The same world as a package.
fn package() -> (tempfile::TempDir, Source) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("small");
    let mut p = Package::new(Manifest::new("small", Kind::World, "Small"));
    let put = |r: &mut wanderdelve_source::Records, kind: &str, id: &str, v: Value| {
        r.insert(kind, id, map(v)).unwrap()
    };
    put(
        &mut p.records,
        "world",
        "settings",
        json!({"name": "Small", "levelCap": 20}),
    );
    put(
        &mut p.records,
        "creatures",
        "gobl0001",
        json!({"id": "gobl0001", "name": "Goblin"}),
    );
    put(&mut p.records, "creatures", "stock/wolf", json!({"name": "Wolf"}));
    put(
        &mut p.records,
        "items",
        "mine/ring",
        json!({"id": "ring", "name": "Ring"}),
    );
    put(&mut p.records, "bodies", "tyrant", json!({"reach": 6}));
    put(
        &mut p.records,
        "factions",
        "fact0001",
        json!({"id": "fact0001", "name": "A"}),
    );
    put(
        &mut p.records,
        "factions",
        "fact0002",
        json!({"id": "fact0002", "name": "B"}),
    );
    let mut land = Land::new("main").unwrap();
    land.settings = map(json!({"name": "Main"}));
    put(&mut land.records, "quests", "q1", json!({"id": "q1"}));
    put(&mut land.records, "quests", "q2", json!({"id": "q2"}));
    put(&mut land.records, "zones", "z1", json!({"id": "z1"}));
    put(&mut land.records, "locations", "l1", json!({"id": "l1"}));
    put(
        &mut land.records,
        "cave-networks",
        "mine",
        json!({"slug": "mine"}),
    );
    p.lands.insert("main".into(), land);
    p.write(&path).unwrap();
    write(&path, "assets/lore/a.md", "lore");
    write(&path, "assets/scores/vale.json", r#"{"file": "vale.score.json"}"#);
    write(&path, "assets/scores/vale.score.json", "score");
    write(&path, "assets/scores/vale/a.mid", "piece");
    write(&path, "assets/scores/vale/a.json", r#"{"file": "a.mid"}"#);
    write(&path, "assets/lore/a.json", r#"{"file": "a.md"}"#);
    let set = Arc::new(PackageSet::open(&[path]).unwrap());
    let source = Source::package(set, "small").unwrap();
    (dir, source)
}

#[test]
fn a_package_world_answers_in_records_in_order_of_id() {
    let (_dir, package) = package();
    let ids = |records: Vec<(String, Value)>| records.into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    assert_eq!(ids(package.records("creatures")), ["gobl0001", "stock/wolf"]);
    assert_eq!(ids(package.records("factions")), ["fact0001", "fact0002"]);
    assert_eq!(ids(package.land_records("main", "quests")), ["q1", "q2"]);
    assert!(package.records("classes").is_empty());
    assert!(package.land_records("main", "roads").is_empty());
    assert!(package.land_records("elsewhere", "quests").is_empty());
    assert_eq!(
        package.settings().unwrap().unwrap(),
        json!({"name": "Small", "levelCap": 20, "version": 2, "continents": [{"key": "main", "name": "Main"}]})
    );
    assert_eq!(package.asset("lore/a.md").as_deref(), Some(&b"lore"[..]));
    assert!(package.files().is_none());
}

#[test]
fn a_world_reads_the_same_from_files_and_from_a_package() {
    let ((_a, files), (_b, package)) = (files(), package());
    for kind in ["creatures", "items", "bodies", "factions", "classes"] {
        assert_eq!(files.records(kind), package.records(kind), "{kind}");
    }
    for kind in ["quests", "zones", "locations", "cave-networks", "roads"] {
        assert_eq!(
            files.land_records("main", kind),
            package.land_records("main", kind),
            "{kind}"
        );
    }
    let ids: Vec<_> = files.records("creatures").into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["gobl0001", "stock/wolf"]);
    assert_eq!(
        files.records("items").len(),
        1,
        "an item without an id is left out"
    );
    let settings = |s: &Source| s.settings().unwrap().unwrap();
    assert_eq!(settings(&files), settings(&package));
    assert_eq!(files.asset("lore/a.md"), package.asset("lore/a.md"));
    assert!(files.files().is_some() && package.files().is_none());
    assert!(package.land_records("elsewhere", "quests").is_empty());
}

#[test]
fn a_package_that_isnt_in_the_set_is_refused() {
    let (_dir, _) = package();
    let set = Arc::new(PackageSet::default());
    assert!(Source::package(set, "small").is_err());
}

#[test]
fn a_world_opens_from_a_package_folder() {
    let (dir, _) = package();
    let world = crate::World::open(&dir.path().join("small")).unwrap();
    assert_eq!((world.name.as_str(), world.level_cap), ("Small", 20));
    assert!(world.source.files().is_none(), "read from the package");
    assert_eq!(
        world
            .continents
            .iter()
            .map(|c| c.key.as_str())
            .collect::<Vec<_>>(),
        ["main"]
    );
}

/// Reads a world's own score `vale`, its one piece a.mid, from `source`.
fn reads_its_own_score(source: &Source) {
    let (score, dir) = source.score("vale").unwrap();
    let piece = |f: &str| source.asset(&format!("{dir}/{f}"));
    assert_eq!(
        (score.as_slice(), piece("a.mid").unwrap().as_slice()),
        (&b"score"[..], &b"piece"[..])
    );
    assert!(piece("b.mid").is_none());
    assert!(source.score("elsewhere").is_none());
}

#[test]
fn a_worlds_own_score_reads_from_its_package() {
    reads_its_own_score(&package().1);
}

#[test]
fn a_worlds_own_score_reads_from_world_files() {
    reads_its_own_score(&files().1);
}

#[test]
fn a_world_opens_from_a_release_zip_as_from_its_package() {
    let (dir, folder) = package();
    let release = wanderdelve_source::release::build(&dir.path().join("small")).unwrap();
    let path = dir.path().join(release.file_name());
    std::fs::write(&path, &release.bytes).unwrap();
    let world = crate::World::open(&path).unwrap();
    assert_eq!((world.name.as_str(), world.level_cap), ("Small", 20));
    let zipped = &world.source;
    for kind in ["creatures", "items", "bodies", "factions"] {
        assert_eq!(zipped.records(kind), folder.records(kind), "{kind}");
    }
    assert_eq!(
        zipped.land_records("main", "quests"),
        folder.land_records("main", "quests")
    );
    assert_eq!(zipped.settings().unwrap(), folder.settings().unwrap());
    assert_eq!(zipped.asset("lore/a.md").as_deref(), Some(&b"lore"[..]));
    let (score, dir) = zipped.score("vale").unwrap();
    assert_eq!(
        (
            score.as_slice(),
            zipped.asset(&format!("{dir}/a.mid")).unwrap().as_slice()
        ),
        (&b"score"[..], &b"piece"[..])
    );
    assert!(
        world.files.hash().is_ok(),
        "the server hands it out and hashes it as it does a world's files"
    );
}

#[test]
fn a_world_package_opens_among_the_packages_it_depends_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = Manifest::new("small", Kind::World, "Small");
    manifest
        .dependencies
        .push(wanderdelve_source::manifest::Dependency {
            slug: "stock-things".into(),
            version: Some("0.1.0".parse().unwrap()),
            hash: None,
        });
    let mut world = Package::new(manifest);
    world
        .records
        .insert("world", "settings", map(json!({"name": "Small"})))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.settings = map(json!({"name": "Main"}));
    world.lands.insert("main".into(), land);
    world.write(&dir.path().join("small")).unwrap();
    let packages = dir.path().join("packages");
    Package::new(Manifest::new("stock-things", Kind::Assets, "Things"))
        .write(&packages.join("stock-things"))
        .unwrap();
    // A copy of the World among them is passed over for the one asked for.
    Package::new(Manifest::new("small", Kind::World, "Old small"))
        .write(&packages.join("small"))
        .unwrap();

    let path = dir.path().join("small");
    assert!(
        crate::World::open(&path).is_err(),
        "alone, it hasn't got what it needs"
    );
    let opened = crate::World::open_among(&path, &packages).unwrap();
    assert_eq!(opened.name, "Small");
    let Source::Package(p) = opened.source.as_ref() else {
        panic!("a package World");
    };
    assert!(p.set.get("stock-things").is_some());
}
