//! A Game made from a World's release and what it needs, written, read and loaded.

use std::path::{Path, PathBuf};

use serde_json::json;
use wanderdelve_game::{Error, GAME_FILE, Game, GameFile};
use wanderdelve_source::land::Land;
use wanderdelve_source::manifest::{Dependency, Manifest};
use wanderdelve_source::package::Package;

/// Package `p`'s source written under `dir`, and its release in `dir/packages`.
fn release(dir: &Path, mut p: Package) -> PathBuf {
    let src = dir.join("src").join(&p.manifest.slug);
    p.write(&src).unwrap();
    wanderdelve_source::release::build(&src)
        .unwrap()
        .write_to(&dir.join("packages"))
        .unwrap()
}

/// A small World needing `stock-bits` 0.1 or a later 0.x, released with three versions of it,
/// one of them of the next major.
fn released(dir: &Path) -> PathBuf {
    for version in ["0.1", "0.2", "1.0"] {
        let mut m = Manifest::new("stock-bits", "Bits");
        m.version = version.parse().unwrap();
        release(dir, Package::new(m));
    }
    let mut m = Manifest::new("small", "Small");
    m.dependencies.push(Dependency {
        slug: "stock-bits".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    });
    let mut p = Package::new(m);
    let settings = json!({"name": "Small", "levelCap": 20})
        .as_object()
        .unwrap()
        .clone();
    p.records.insert("world", "settings", settings).unwrap();
    let mut land = Land::new("main").unwrap();
    land.settings = json!({"name": "Main"}).as_object().unwrap().clone();
    p.lands.insert("main".into(), land);
    release(dir, p)
}

#[test]
fn a_game_of_a_world_pins_it_and_the_newest_of_what_it_needs() {
    let dir = tempfile::tempdir().unwrap();
    let world = released(dir.path());
    let packages = dir.path().join("packages");
    let folder = dir.path().join("games/mine");
    let game = Game::of_world(&folder, "Mine", &world, &packages).unwrap();
    let pinned: Vec<String> = game
        .file
        .packages
        .iter()
        .map(|p| format!("{} {}", p.slug, p.version))
        .collect();
    assert_eq!(pinned, ["small 0.1", "stock-bits 0.2"]);
    assert_eq!(game.file.world, "small");
    assert!(game.file.packages.iter().all(|p| p.hash.len() == 64));

    game.write().unwrap();
    let text = std::fs::read_to_string(folder.join(GAME_FILE)).unwrap();
    assert!(
        text.contains("world = \"small\"") && text.contains("[[packages]]"),
        "{text}"
    );
    let back = Game::read(&folder).unwrap();
    assert_eq!(back, game);
    assert_eq!(back.save(), folder.join("save.sqlite"));
    assert_eq!(
        back.default_packages().canonicalize().unwrap(),
        packages.canonicalize().unwrap()
    );

    let world = back.load(&back.default_packages()).unwrap();
    assert_eq!((world.name.as_str(), world.level_cap), ("Small", 20));
}

#[test]
fn a_game_refuses_packages_that_arent_the_ones_it_was_made_with() {
    let dir = tempfile::tempdir().unwrap();
    let world = released(dir.path());
    let packages = dir.path().join("packages");
    let game = Game::of_world(&dir.path().join("games/mine"), "Mine", &world, &packages).unwrap();

    // Another build of the same version, under the old name.
    let bits = packages.join(game.file.packages[1].file_name());
    let mut bytes = std::fs::read(&bits).unwrap();
    bytes.extend_from_slice(b"\0");
    std::fs::write(&bits, bytes).unwrap();
    assert!(matches!(game.load(&packages), Err(Error::Changed(..))));

    std::fs::remove_file(&bits).unwrap();
    assert!(matches!(game.load(&packages), Err(Error::Missing(..))));

    let none = dir.path().join("empty");
    assert!(matches!(
        Game::of_world(&dir.path().join("games/b"), "B", &world, &none),
        Err(Error::Missing(..))
    ));
}

#[test]
fn a_game_of_packages_that_dont_fit_together_is_refused_saying_which() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let needs = |slug: &str, version: &str, hash: Option<String>| Dependency {
        slug: slug.into(),
        version: Some(version.parse().unwrap()),
        hash,
    };
    let bits = |version: &str| {
        let mut m = Manifest::new("stock-bits", "Bits");
        m.version = version.parse().unwrap();
        let zip = release(dir.path(), Package::new(m));
        wanderdelve_source::release::hash_of_bytes(&std::fs::read(zip).unwrap())
    };
    let (old, new) = (bits("0.1"), bits("0.2"));
    let mut land = Manifest::new("hills", "Hills");
    land.dependencies.push(needs("stock-bits", "0.2", None));
    release(dir.path(), Package::new(land));
    // Two Worlds of the Land, one pinned to the bits it needs and one to older ones.
    let world = |slug: &str, version: &str, hash: String| {
        let mut m = Manifest::new(slug, slug);
        m.dependencies.push(needs("hills", "0.1", None));
        m.dependencies.push(needs("stock-bits", version, Some(hash)));
        let mut p = Package::new(m);
        let settings = json!({"name": slug}).as_object().unwrap().clone();
        p.records.insert("world", "settings", settings).unwrap();
        release(dir.path(), p)
    };
    let folder = dir.path().join("games/mine");
    let err = Game::of_world(&folder, "Mine", &world("behind", "0.1", old), &packages).unwrap_err();
    assert!(matches!(err, Error::Unfit(_)));
    assert_eq!(
        err.to_string(),
        "these packages don't fit together: hills 0.1 needs stock-bits 0.2 or a later 0.x, \
         and the others need 0.1"
    );
    assert!(!folder.exists());
    let game = Game::of_world(&folder, "Mine", &world("level", "0.2", new), &packages).unwrap();
    assert!(game.load(&packages).is_ok());
}

/// A Land and its World both need stock-bits: whichever order the World lists them in, the newest
/// release that meets both is pinned, the World's pin wins where it gives one, and a pin the Land
/// can't use is refused.
#[test]
fn a_games_packages_dont_hang_on_the_order_its_world_lists_them() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let mut hashes = Vec::new();
    for version in ["0.3", "0.4", "0.5"] {
        let mut m = Manifest::new("stock-bits", "Bits");
        m.version = version.parse().unwrap();
        let zip = release(dir.path(), Package::new(m));
        hashes.push(wanderdelve_source::release::hash_of_bytes(
            &std::fs::read(zip).unwrap(),
        ));
    }
    let needs = |slug: &str, version: &str, hash: Option<&String>| Dependency {
        slug: slug.into(),
        version: Some(version.parse().unwrap()),
        hash: hash.cloned(),
    };
    let mut halls = Manifest::new("stock-halls", "Halls");
    halls.dependencies.push(needs("stock-bits", "0.4", None));
    release(dir.path(), Package::new(halls));
    let halls = needs("stock-halls", "0.1", None);
    let any = needs("stock-bits", "0.3", None);
    let exact = needs("stock-bits", "0.4", Some(&hashes[1]));
    let behind = needs("stock-bits", "0.3", Some(&hashes[0]));
    let refused = "stock-halls 0.1 needs stock-bits 0.4 or a later 0.x";
    for (list, want) in [
        (vec![any.clone(), halls.clone()], "0.5"),
        (vec![halls.clone(), any], "0.5"),
        (vec![halls.clone()], "0.5"),
        (vec![exact.clone(), halls.clone()], "0.4"),
        (vec![halls.clone(), exact], "0.4"),
        (vec![behind.clone(), halls.clone()], refused),
        (vec![halls, behind], refused),
    ] {
        let mut m = Manifest::new("small", "Small");
        m.dependencies = list;
        let mut p = Package::new(m);
        let settings = json!({"name": "Small"}).as_object().unwrap().clone();
        p.records.insert("world", "settings", settings).unwrap();
        let world = release(dir.path(), p);
        match Game::of_world(&dir.path().join("games/mine"), "Mine", &world, &packages) {
            Ok(game) => {
                let bits = game.file.packages.iter().find(|p| p.slug == "stock-bits");
                assert_eq!(bits.unwrap().version.to_string(), want);
                assert!(game.load(&packages).is_ok());
            }
            Err(e) => assert!(e.to_string().contains(want), "{e}, wanted {want}"),
        }
        std::fs::remove_dir_all(dir.path().join("src/small")).unwrap();
    }
}

/// A package other than a World that names the very release it needs isn't released.
#[test]
fn only_a_world_is_released_naming_the_very_release_it_needs() {
    let dir = tempfile::tempdir().unwrap();
    let mut m = Manifest::new("stock-halls", "Halls");
    m.dependencies.push(Dependency {
        slug: "stock-bits".into(),
        version: Some("0.1".parse().unwrap()),
        hash: Some("ab".repeat(32)),
    });
    let src = dir.path().join("halls");
    Package::new(m).write(&src).unwrap();
    let Err(err) = wanderdelve_source::release::build(&src) else {
        panic!("it was released");
    };
    assert!(err.to_string().contains("only a World does that"), "{err}");
}

#[test]
fn a_game_file_must_name_its_world_among_its_packages() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(GAME_FILE), "name = \"X\"\nworld = \"nowhere\"\n").unwrap();
    assert!(matches!(Game::read(dir.path()), Err(Error::Invalid(_))));
    std::fs::write(dir.path().join(GAME_FILE), "name = \"X\"\nworld = 3\n").unwrap();
    assert!(matches!(Game::read(dir.path()), Err(Error::Toml(..))));
    assert!(matches!(Game::read(&dir.path().join("none")), Err(Error::Io(..))));
}

#[test]
fn a_running_game_is_locked_till_it_stops() {
    let dir = tempfile::tempdir().unwrap();
    let game = Game {
        folder: dir.path().to_path_buf(),
        file: GameFile {
            format: 1,
            name: "Mine".into(),
            world: "small".into(),
            packages: Vec::new(),
        },
    };
    assert!(!game.is_running());
    let running = game.lock().unwrap();
    assert!(game.is_running());
    assert!(matches!(game.lock(), Err(Error::Running(_))));
    drop(running);
    assert!(!game.is_running());
}

#[test]
fn a_missing_package_is_supplied_only_by_its_own_release() {
    let dir = tempfile::tempdir().unwrap();
    let world = released(dir.path());
    let packages = dir.path().join("packages");
    let mut game = Game::of_world(&dir.path().join("games/mine"), "Mine", &world, &packages).unwrap();
    let bits = packages.join(game.file.packages[1].file_name());
    let bytes = std::fs::read(&bits).unwrap();
    std::fs::remove_file(&bits).unwrap();
    let installed: Vec<bool> = game
        .pins_installed(&packages)
        .into_iter()
        .map(|(_, have)| have)
        .collect();
    assert_eq!(installed, [true, false]);

    let store = wanderdelve_game::installed::Packages::new(&packages);
    let world_bytes = std::fs::read(&world).unwrap();
    let mut other = bytes.clone();
    other.push(0);
    assert!(matches!(game.supply(&store, &other), Err(Error::Invalid(_))));
    assert_eq!(game.supply(&store, &bytes).unwrap(), bits);
    assert!(game.pins_installed(&packages).iter().all(|(_, have)| *have));
    assert!(
        game.supply(&store, &world_bytes).is_ok(),
        "one it has already is fine"
    );
    assert!(game.load(&packages).is_ok());
}

#[test]
fn a_new_games_folder_is_named_for_it_and_never_taken() {
    let dir = tempfile::tempdir().unwrap();
    let games = dir.path();
    assert_eq!(
        wanderdelve_game::free_folder(games, "My  Game!"),
        games.join("my-game")
    );
    std::fs::create_dir(games.join("my-game")).unwrap();
    assert_eq!(
        wanderdelve_game::free_folder(games, "My game"),
        games.join("my-game-2")
    );
    assert_eq!(wanderdelve_game::free_folder(games, "../.."), games.join("game"));
}

#[test]
fn a_newer_version_of_a_games_world_is_found_to_upgrade_to() {
    let dir = tempfile::tempdir().unwrap();
    let world = released(dir.path());
    let packages = dir.path().join("packages");
    let game = Game::of_world(&dir.path().join("games/mine"), "Mine", &world, &packages).unwrap();
    assert!(game.newer_world(&packages).is_none());

    for version in ["0.2", "0.3"] {
        let mut m = Manifest::new("small", "Small");
        m.version = version.parse().unwrap();
        release(dir.path(), Package::new(m));
    }
    let newer = game.newer_world(&packages).unwrap();
    assert_eq!(newer.manifest.version.to_string(), "0.3");
}

#[test]
fn a_package_pinned_by_hash_but_missing_is_pinned_and_what_it_needs_pinned_once_supplied() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    release(dir.path(), Package::new(Manifest::new("stock-fonts", "Fonts")));
    let mut tunes = Manifest::new("stock-tunes", "Tunes");
    tunes.dependencies.push(Dependency {
        slug: "stock-fonts".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    });
    let tunes = release(dir.path(), Package::new(tunes));
    let tunes_bytes = std::fs::read(&tunes).unwrap();
    let tunes_hash = wanderdelve_source::release::hash_of_bytes(&tunes_bytes);
    std::fs::remove_file(&tunes).unwrap();

    let mut m = Manifest::new("small", "Small");
    m.dependencies.push(Dependency {
        slug: "stock-tunes".into(),
        version: Some("0.1".parse().unwrap()),
        hash: Some(tunes_hash.clone()),
    });
    let mut p = Package::new(m);
    let settings = json!({"name": "Small"}).as_object().unwrap().clone();
    p.records.insert("world", "settings", settings).unwrap();
    let world = release(dir.path(), p);

    let folder = dir.path().join("games/mine");
    let mut game = Game::of_world(&folder, "Mine", &world, &packages).unwrap();
    game.write().unwrap();
    let slugs = |g: &Game| g.file.packages.iter().map(|p| p.slug.clone()).collect::<Vec<_>>();
    assert_eq!(
        slugs(&game),
        ["small", "stock-tunes"],
        "what tunes needs isn't known yet"
    );
    assert_eq!(game.file.packages[1].hash, tunes_hash);
    assert!(game.load(&packages).is_err(), "tunes is missing");

    let store = wanderdelve_game::installed::Packages::new(&packages);
    game.supply(&store, &tunes_bytes).unwrap();
    assert_eq!(slugs(&game), ["small", "stock-fonts", "stock-tunes"]);
    assert_eq!(slugs(&Game::read(&folder).unwrap()), slugs(&game), "written");
    assert!(game.load(&packages).is_ok());

    let mut unpinned = Manifest::new("other", "Other");
    unpinned.dependencies.push(Dependency {
        slug: "stock-gone".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    });
    let mut p = Package::new(unpinned);
    let settings = json!({"name": "Other"}).as_object().unwrap().clone();
    p.records.insert("world", "settings", settings).unwrap();
    let other = release(dir.path(), p);
    assert!(
        matches!(
            Game::of_world(&dir.path().join("games/other"), "Other", &other, &packages),
            Err(Error::Missing(..))
        ),
        "one not pinned by hash has to be installed"
    );
}

#[test]
fn a_stopped_game_is_deleted_whole_and_a_running_one_or_another_folder_isnt() {
    let dir = tempfile::tempdir().unwrap();
    let world = released(dir.path());
    let (games, packages) = (dir.path().join("games"), dir.path().join("packages"));
    let make = |folder: &str, name: &str| {
        let game = Game::of_world(&games.join(folder), name, &world, &packages).unwrap();
        game.write().unwrap();
        std::fs::write(game.save(), "a save").unwrap();
        game
    };
    let (mine, other) = (make("mine", "Mine"), make("other", "Other"));

    let running = mine.lock().unwrap();
    let refused = wanderdelve_game::delete(&games, &mine.folder).unwrap_err();
    assert!(matches!(refused, Error::Running(name) if name == "Mine"));
    assert!(mine.save().is_file(), "a running Game's left as it is");
    drop(running);

    // Only a Game's own folder in games/ goes.
    for folder in [
        &games,
        &packages,
        &dir.path().to_path_buf(),
        &games.join("mine/.."),
        &games.join("none"),
    ] {
        assert!(wanderdelve_game::delete(&games, folder).is_err(), "{folder:?}");
    }

    // One left by a delete that was interrupted isn't listed, and is out of the way.
    let left = games.join(".mine.deleting");
    std::fs::create_dir_all(&left).unwrap();
    std::fs::write(left.join(GAME_FILE), "").unwrap();
    assert_eq!(
        wanderdelve_game::game_folders(&games),
        [mine.folder.clone(), other.folder.clone()]
    );
    wanderdelve_game::delete(&games, &mine.folder).unwrap();
    let held: Vec<_> = std::fs::read_dir(&games)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(held, std::slice::from_ref(&other.folder));
    assert!(other.save().is_file());

    // One that doesn't read goes too, and its World is free to delete once no Game is made of it.
    let installed = wanderdelve_game::installed::Packages::new(&packages);
    assert!(installed.delete(&world, &games).is_err());
    std::fs::write(other.folder.join(GAME_FILE), "nonsense").unwrap();
    wanderdelve_game::delete(&games, &other.folder).unwrap();
    assert!(!other.folder.exists());
    installed.delete(&world, &games).unwrap();
}

#[test]
fn a_game_upgrades_to_its_newest_world_and_the_newest_of_what_it_needs() {
    let dir = tempfile::tempdir().unwrap();
    let world = released(dir.path());
    let packages = dir.path().join("packages");
    let game = Game::of_world(&dir.path().join("games/mine"), "Mine", &world, &packages).unwrap();
    assert_eq!(
        game.upgrade(&packages).unwrap(),
        None,
        "it has the newest already"
    );

    let bits = |version: &str| {
        let mut m = Manifest::new("stock-bits", "Bits");
        m.version = version.parse().unwrap();
        release(dir.path(), Package::new(m))
    };
    bits("0.3");
    let moved = |game: &Game| -> Vec<String> {
        let up = game.upgrade(&packages).unwrap().unwrap();
        assert_eq!(
            (&up.game.folder, &up.game.file.name),
            (&game.folder, &game.file.name)
        );
        up.moved.iter().map(ToString::to_string).collect()
    };
    assert_eq!(moved(&game), ["stock-bits 0.2 to 0.3"], "its World's the same");

    // A newer World that needs something else.
    release(dir.path(), Package::new(Manifest::new("stock-tunes", "Tunes")));
    let newer = |version: &str, slug: &str, hash: Option<String>| {
        let mut m = Manifest::new("small", "Small");
        m.version = version.parse().unwrap();
        m.dependencies.push(Dependency {
            slug: slug.into(),
            version: Some("0.1".parse().unwrap()),
            hash,
        });
        let mut p = Package::new(m);
        let settings = json!({"name": "Small"}).as_object().unwrap().clone();
        p.records.insert("world", "settings", settings).unwrap();
        release(dir.path(), p)
    };
    newer("0.2", "stock-tunes", None);
    assert_eq!(
        moved(&game),
        [
            "small 0.1 to 0.2",
            "stock-bits 0.2, no longer needed",
            "stock-tunes 0.1, new"
        ]
    );
    // One that pins a release nobody has.
    newer("0.3", "stock-gone", Some("0".repeat(64)));
    assert!(matches!(game.upgrade(&packages), Err(Error::Missing(..))));
}
