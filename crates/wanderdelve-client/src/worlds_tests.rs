use std::io::Write;
use std::path::{Path, PathBuf};

use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

use crate::worlds::{CharacterEntry, Worlds, ZipWorlds};

/// The fixture world zipped into `dir` as `<id>.zip`, with `extra` files added beside its own or
/// in place of them.
pub fn zip_world(dir: &Path, id: &str, extra: &[(&str, &[u8])]) -> PathBuf {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/world");
    let path = dir.join(format!("{id}.zip"));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    let mut stack = vec![fixture.clone()];
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = path
                .strip_prefix(&fixture)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if extra.iter().any(|(own, _)| *own == name) {
                continue;
            }
            zip.start_file(name, options).unwrap();
            zip.write_all(&std::fs::read(&path).unwrap()).unwrap();
        }
    }
    for (name, bytes) in extra {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
    path
}

/// A PNG two pixels square.
pub fn tiny_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([200, 150, 60, 255]))
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

#[test]
fn world_zips_list_by_name_with_their_covers() {
    let dir = tempfile::tempdir().unwrap();
    zip_world(dir.path(), "fixture", &[("cover.png", &tiny_png())]);
    std::fs::write(dir.path().join("broken.zip"), b"not a zip").unwrap();
    std::fs::write(dir.path().join("notes.txt"), b"not a world").unwrap();

    let worlds = ZipWorlds::new(dir.path());
    let list = worlds.list();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, "broken");
    assert!(list[0].problem.is_some());
    assert_eq!(list[1].id, "fixture");
    assert_eq!(list[1].name, "Fixture");
    assert_eq!(list[1].problem, None);
    assert_eq!(list[1].cover.as_deref(), Some(tiny_png().as_slice()));
}

#[test]
fn no_folder_means_no_worlds() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = ZipWorlds::new(dir.path().join("missing"));
    assert!(worlds.list().is_empty());
    assert!(worlds.where_they_go().contains("missing"));
}

#[test]
fn a_worlds_details_name_its_origins_and_classes() {
    let dir = tempfile::tempdir().unwrap();
    zip_world(dir.path(), "fixture", &[]);
    let details = ZipWorlds::new(dir.path()).details("fixture").unwrap();
    assert_eq!(details.origins.len(), 1);
    assert_eq!(details.origins[0].id, "stock/human");
    assert_eq!(details.origins[0].name, "Human");
    assert_eq!(details.origins[0].body, "humanoid");
    for class in &details.classes {
        assert!(details.origins[0].classes.contains(&class.id));
    }
}

#[test]
fn your_name_is_kept_beside_the_world() {
    let dir = tempfile::tempdir().unwrap();
    zip_world(dir.path(), "fixture", &[]);
    let worlds = ZipWorlds::new(dir.path());
    assert_eq!(worlds.player_name("fixture"), None);
    worlds.set_player_name("fixture", "  Nev ").unwrap();
    assert_eq!(worlds.player_name("fixture").as_deref(), Some("Nev"));
    assert!(dir.path().join("fixture.toml").exists());
    worlds.set_player_name("fixture", "").unwrap();
    assert_eq!(worlds.player_name("fixture"), None);
}

#[test]
fn your_characters_come_from_the_worlds_save_file() {
    let dir = tempfile::tempdir().unwrap();
    zip_world(dir.path(), "fixture", &[]);
    let worlds = ZipWorlds::new(dir.path());
    assert_eq!(worlds.characters("fixture", "Nev"), Ok(Vec::new()));

    let mut saves = Saves::open(worlds.saves("fixture")).unwrap();
    let knight = Character {
        id: 4,
        handle: "Nev".into(),
        class: Some("stock/knight".into()),
        specialization: Some("praesidium".into()),
        level: 24,
        ..Default::default()
    };
    saves.import_characters(&[knight]).unwrap();
    drop(saves);

    assert_eq!(
        worlds.characters("fixture", "nev"),
        Ok(vec![CharacterEntry {
            id: 4,
            class: Some("stock/knight".into()),
            specialization: Some("praesidium".into()),
            level: 24,
        }])
    );
    assert_eq!(worlds.characters("fixture", " "), Ok(Vec::new()));
}

#[test]
fn a_world_is_found_by_its_hash_as_a_server_gives_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = zip_world(dir.path(), "fixture", &[]);
    zip_world(dir.path(), "other", &[("extra.txt", b"more")]);
    let hash = wanderdelve_world::files::Files::open(&path)
        .unwrap()
        .hash()
        .unwrap();
    let worlds = ZipWorlds::new(dir.path());
    assert_eq!(worlds.by_hash(&hash).as_deref(), Some("fixture"));
    assert_eq!(worlds.by_hash("nothing"), None);

    // A world changed in place hashes again.
    zip_world(dir.path(), "fixture", &[("extra.txt", b"changed")]);
    assert_eq!(worlds.by_hash(&hash), None);
}

#[test]
fn world_package_folders_list_beside_the_zips() {
    use wanderdelve_source::{Kind, Manifest, Package};
    let dir = tempfile::tempdir().unwrap();
    zip_world(dir.path(), "fixture", &[]);
    let mut package = Package::new(Manifest::new("small", Kind::World, "Small"));
    let serde_json::Value::Object(settings) = serde_json::json!({"name": "Small world"}) else {
        unreachable!()
    };
    package.records.insert("world", "settings", settings).unwrap();
    package.write(&dir.path().join("small")).unwrap();
    std::fs::create_dir(dir.path().join("empty")).unwrap();
    let release = wanderdelve_source::release::build(&dir.path().join("small")).unwrap();
    std::fs::write(dir.path().join("released.zip"), &release.bytes).unwrap();

    let worlds = ZipWorlds::new(dir.path());
    assert!(worlds.has_any());
    let list = worlds.list();
    let names: Vec<(&str, &str)> = list.iter().map(|w| (w.id.as_str(), w.name.as_str())).collect();
    assert_eq!(
        names,
        [
            ("fixture", "Fixture"),
            ("released", "Small world"),
            ("small", "Small world")
        ],
        "a folder without a package isn't one"
    );
    assert!(list.iter().all(|w| w.problem.is_none()));
    let (path, saves) = worlds.files("small").unwrap();
    assert_eq!((path, saves), (dir.path().join("small"), worlds.saves("small")));
    assert_eq!(
        worlds.files("released").unwrap().0,
        dir.path().join("released.zip")
    );
    assert_eq!(
        worlds.details("released").unwrap(),
        worlds.details("small").unwrap()
    );
}

/// The release of a package `slug` of `kind`, built under `dir`: a small World, or an empty
/// package of another kind.
pub fn release_of(
    dir: &Path,
    slug: &str,
    kind: wanderdelve_source::Kind,
) -> wanderdelve_source::release::Release {
    use wanderdelve_source::{Manifest, Package};
    let mut package = Package::new(Manifest::new(slug, kind, slug));
    if kind == wanderdelve_source::Kind::World {
        let serde_json::Value::Object(settings) = serde_json::json!({"name": "Small world"}) else {
            unreachable!()
        };
        package.records.insert("world", "settings", settings).unwrap();
    }
    let src = dir.join("src").join(slug);
    package.write(&src).unwrap();
    wanderdelve_source::release::build(&src).unwrap()
}

#[test]
fn installed_world_releases_are_found_by_their_release_hash() {
    use wanderdelve_source::Kind;
    let dir = tempfile::tempdir().unwrap();
    let world = release_of(dir.path(), "small", Kind::World);
    let assets = release_of(dir.path(), "stock-bits", Kind::Assets);
    let worlds = ZipWorlds::new(dir.path().join("worlds")).with_packages(dir.path().join("packages"));
    assert!(!worlds.has_release(&world.hash));
    assert!(
        worlds.install_release(&world.bytes, &assets.hash).is_err(),
        "not what it said"
    );
    worlds.install_release(&world.bytes, &world.hash).unwrap();
    worlds.install_release(&assets.bytes, &assets.hash).unwrap();
    assert!(worlds.has_release(&world.hash) && worlds.has_release(&assets.hash));

    let id = worlds.by_hash(&world.hash).unwrap();
    assert_eq!(format!("{id}.zip"), world.file_name());
    assert_eq!(
        worlds.files(&id).unwrap().0,
        dir.path().join("packages").join(world.file_name())
    );
    assert!(worlds.details(&id).is_ok());
    assert_eq!(worlds.by_hash(&assets.hash), None, "only Worlds are worlds");
    assert!(worlds.list().is_empty(), "Play doesn't list them");
    assert!(
        ZipWorlds::new(dir.path().join("worlds"))
            .install_release(&world.bytes, &world.hash)
            .is_err()
    );
}

/// A Game called `name` in `root/games/<folder>`, of a World release installed in
/// `root/packages` with a cover.
pub fn game_in(root: &Path, folder: &str, name: &str) -> PathBuf {
    wanderdelve_game::testing::small_game(root, folder, name, Some(&tiny_png()))
}

/// Installs version 0.2.0 of the small World `game_in` makes Games of, in `root/packages/`.
pub fn newer_small(root: &Path) {
    use wanderdelve_source::{Kind, Manifest, Package};
    let mut manifest = Manifest::new("small", Kind::World, "Small");
    manifest.version = "0.2.0".parse().unwrap();
    let src = root.join("src/small-newer");
    Package::new(manifest).write(&src).unwrap();
    let release = wanderdelve_source::release::build(&src).unwrap();
    wanderdelve_game::installed::Packages::new(root.join("packages"))
        .install(&release.bytes, None)
        .unwrap();
}

#[test]
fn a_games_entry_says_when_a_newer_version_of_its_world_is_installed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let worlds = ZipWorlds::new(root.join("worlds"))
        .with_packages(root.join("packages"))
        .with_games(root.join("games"));
    game_in(root, "mine", "My game");
    assert_eq!(worlds.list()[0].newer, None);
    newer_small(root);
    assert_eq!(
        worlds.list()[0].newer,
        Some(crate::worlds::Newer {
            version: "0.2.0".into(),
            game: root.join("games/mine"),
        })
    );
}

#[test]
fn play_lists_the_games_in_place_of_the_world_zips() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("worlds")).unwrap();
    zip_world(&root.join("worlds"), "fixture", &[]);
    let worlds = ZipWorlds::new(root.join("worlds"))
        .with_packages(root.join("packages"))
        .with_games(root.join("games"));
    assert!(!worlds.has_any(), "a world zip isn't a Game");
    assert_eq!(worlds.where_they_go(), "Make a Game in Manage");

    let world = game_in(root, "mine", "My game");
    std::fs::create_dir_all(root.join("games/not-a-game")).unwrap();
    assert!(worlds.has_any());
    let list = worlds.list();
    assert_eq!(list.len(), 1);
    let entry = &list[0];
    assert_eq!(
        (entry.id.as_str(), entry.name.as_str()),
        ("games/mine", "My game")
    );
    assert_eq!(entry.cover.as_deref(), Some(tiny_png().as_slice()));
    assert_eq!(entry.problem, None);
    assert!(worlds.details("games/mine").is_ok());
    assert_eq!(
        worlds.files("games/mine").unwrap(),
        (root.join("games/mine"), root.join("games/mine/save.sqlite"))
    );
    worlds.set_player_name("games/mine", "Nev").unwrap();
    assert_eq!(worlds.player_name("games/mine").as_deref(), Some("Nev"));
    assert!(root.join("games/mine/you.toml").is_file());
    assert_eq!(
        worlds.files("games/../worlds/fixture").unwrap().0,
        root.join("worlds/games/../worlds/fixture.zip")
    );

    // A Game whose World isn't installed says so.
    let mut writable = std::fs::metadata(&world).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(&world, writable).unwrap();
    std::fs::remove_file(&world).unwrap();
    let list = worlds.list();
    assert!(list[0].problem.is_some());
    assert!(worlds.details("games/mine").is_err());
}
