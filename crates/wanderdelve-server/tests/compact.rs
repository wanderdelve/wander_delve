//! The compactor, on the package source fixture and on broken copies of it.

use std::path::{Path, PathBuf};
use std::process::Command;

use wanderdelve_server::compact::compact;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package")
}

/// The packages folder in `dir`, with the stock items the fixture's quest asks for.
fn packages(dir: &Path) -> PathBuf {
    let packages = dir.join("packages");
    if !packages.is_dir() {
        wanderdelve_source::release::build(&wanderdelve_source::testing::stock_folder().join("stock-items"))
            .unwrap()
            .write_to(&packages)
            .unwrap();
    }
    packages
}

/// A copy of the fixture in `dir`, to break.
fn copy(dir: &Path) -> PathBuf {
    fn walk(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            let (from, to) = (entry.path(), to.join(entry.file_name()));
            if from.is_dir() {
                walk(&from, &to);
            } else {
                std::fs::copy(&from, &to).unwrap();
            }
        }
    }
    let to = dir.join("package");
    walk(&fixture(), &to);
    to
}

#[test]
fn a_whole_package_compacts_into_its_release() {
    let dir = tempfile::tempdir().unwrap();
    let done = compact(&fixture(), &packages(dir.path()));
    assert_eq!(done.problems, Vec::<String>::new());
    let release = done.release.unwrap();
    assert_eq!(release.manifest.slug, "fixture");
    assert_eq!(
        release.hash,
        wanderdelve_source::release::build(&fixture()).unwrap().hash,
        "the same release as building it alone"
    );
}

#[test]
fn every_problem_loading_finds_is_reported_with_where_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    let quest = package.join("lands/verdant/records/quests/tbfetch1.json");
    let text = std::fs::read_to_string(&quest)
        .unwrap()
        .replace("\"name\"", "\"title\"");
    std::fs::write(&quest, text).unwrap();
    let pup = package.join("records/creatures/wolf-pup.json");
    let text = std::fs::read_to_string(&pup)
        .unwrap()
        .replace("[1, 2]", "\"high\"");
    std::fs::write(&pup, text).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    assert_eq!(done.problems.len(), 2, "{:#?}", done.problems);
    assert!(
        done.problems
            .iter()
            .any(|p| p == "skipping quest tbfetch1 in verdant's quests: it has no name"),
        "{:#?}",
        done.problems
    );
    assert!(
        done.problems.iter().any(|p| p.contains("wolf-pup")),
        "{:#?}",
        done.problems
    );
}

#[test]
fn what_a_record_names_that_isnt_there_is_reported_with_its_field() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    let quest = package.join("lands/verdant/records/quests/tbfetch1.json");
    let text = std::fs::read_to_string(&quest)
        .unwrap()
        .replace("elsa0001", "nobody01")
        .replace("stock-items:oat-cake", "stock/no-such-thing");
    std::fs::write(&quest, text).unwrap();
    let spawn = package.join("lands/verdant/records/spawns/elsa0001.json");
    let text = std::fs::read_to_string(&spawn)
        .unwrap()
        .replace("\"warden\"", "\"nobody\"");
    std::fs::write(&spawn, text).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    let at = "lands/verdant/records";
    for want in [
        format!("{at}/quests/tbfetch1.json: giver names placed-npc nobody01, which isn't there"),
        format!(
            "{at}/quests/tbfetch1.json: objectives[0].bring names item stock/no-such-thing, which isn't there"
        ),
        format!("{at}/spawns/elsa0001.json: npc names npc nobody, which isn't there"),
    ] {
        assert!(done.problems.contains(&want), "{want} in {:#?}", done.problems);
    }
}

#[test]
fn naming_a_package_it_doesnt_depend_on_is_reported() {
    use serde_json::json;
    use wanderdelve_source::{Dependency, Manifest, Package};
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let needs = |slug: &str| Dependency {
        slug: slug.into(),
        version: Some("0.1.0".parse().unwrap()),
        hash: None,
    };
    let release = |mut p: Package| {
        let src = dir.path().join("src").join(&p.manifest.slug);
        p.write(&src).unwrap();
        wanderdelve_source::release::build(&src)
            .unwrap()
            .write_to(&packages)
            .unwrap();
    };
    release(Package::new(Manifest::new("base", "Base")));
    let mut mid = Package::new(Manifest::new("mid", "Mid"));
    mid.manifest.dependencies.push(needs("base"));
    release(mid);
    let mut top = Package::new(Manifest::new("top", "Top"));
    top.manifest.dependencies.push(needs("mid"));
    let npc = json!({"id": "tam", "name": "Tam", "faction": "base:fact0001"});
    top.records
        .insert("npcs", "tam", npc.as_object().unwrap().clone())
        .unwrap();
    let path = dir.path().join("top");
    top.write(&path).unwrap();

    let done = compact(&path, &packages);
    assert!(done.release.is_none());
    let want = "records/npcs/tam.json names base:fact0001, from base, which top doesn't depend on";
    assert!(
        done.problems.iter().any(|p| p == want),
        "{want} in {:#?}",
        done.problems
    );
}

#[test]
fn a_land_package_s_records_are_checked_too_and_cant_change_another_package_s() {
    use serde_json::json;
    use wanderdelve_source::{Land, Manifest, Package};
    let dir = tempfile::tempdir().unwrap();
    let mut isles = Package::new(Manifest::new("isles", "Isles"));
    let mut main = Land::new("main").unwrap();
    let quest = json!({"id": "q1", "name": "Fetch", "objectives": [{"bring": "nope", "count": 1}]});
    main.records
        .insert("quests", "q1", quest.as_object().unwrap().clone())
        .unwrap();
    isles.lands.insert("main".into(), main);
    let path = dir.path().join("isles");
    isles.write(&path).unwrap();

    let change = json!({"$overrides": "stock-items:oat-cake", "name": "Oat Bun"});
    isles
        .records
        .insert("items", "bun", change.as_object().unwrap().clone())
        .unwrap();
    isles.write(&path).unwrap();
    let done = compact(&path, &packages(dir.path()));
    let changes = "records/items/bun.json changes \"stock-items:oat-cake\", but only a World's records can change another package's";
    assert!(
        done.problems.iter().any(|p| p == changes),
        "{changes} in {:#?}",
        done.problems
    );
    let want = "lands/main/records/quests/q1.json: objectives[0].bring names item nope, which isn't there";
    assert!(
        done.problems.iter().any(|p| p == want),
        "{want} in {:#?}",
        done.problems
    );
}

#[test]
fn a_world_no_one_can_play_for_want_of_a_land_or_a_class_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    std::fs::remove_dir_all(package.join("lands")).unwrap();
    std::fs::remove_dir_all(package.join("records/classes")).unwrap();
    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    for want in [
        "the World has no Land: it needs one of its own or from a package it needs",
        "the World has no class for its characters to take",
    ] {
        assert!(
            done.problems.iter().any(|p| p == want),
            "{want} in {:#?}",
            done.problems
        );
    }
}

#[test]
fn a_package_that_wont_read_says_where() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    std::fs::write(package.join("records/lore/the-sleeper.json"), "{ not json").unwrap();
    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    assert_eq!(done.problems.len(), 1);
    assert!(
        done.problems[0].starts_with("records/lore/the-sleeper.json"),
        "{:#?}",
        done.problems
    );
}

#[test]
fn placements_naming_objects_that_arent_there_are_reported_with_where_the_first_is() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    let chunk = package.join("lands/verdant/placements/0_0.jsonl");
    let text = std::fs::read_to_string(&chunk).unwrap();
    std::fs::write(&chunk, text.replacen("\"oak\"", "\"stock-objects:b0mt8cr7\"", 1)).unwrap();
    let lamp = package.join("lands/verdant/caves/old-mine.objects.jsonl");
    let text = std::fs::read_to_string(&lamp).unwrap();
    std::fs::write(&lamp, text.replace("\"lamp\"", "\"stock-objects:bcave019\"")).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    assert_eq!(done.problems.len(), 2, "{:#?}", done.problems);
    assert!(
        done.problems
            .iter()
            .any(|p| p.starts_with("lands/verdant/placements, at ")
                && p.ends_with(": stock-objects:b0mt8cr7 names no object here (1 placed)")),
        "{:#?}",
        done.problems
    );
    assert!(
        done.problems.iter().any(|p| p
            == "lands/verdant/caves/old-mine.objects.jsonl: stock-objects:bcave019 names no object here (1 placed)"),
        "{:#?}",
        done.problems
    );
}

#[test]
fn a_structure_wearing_a_theme_or_hull_that_isnt_there_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    std::fs::create_dir_all(package.join("records/structures")).unwrap();
    let ship = serde_json::json!({"id": "ship0001", "theme": "stone", "kind": "ship",
        "hull": {"shape": "stock-structures:punt", "scale": 1},
        "floors": [{"id": "deck", "y": 0, "height": 8, "theme": "stock-structures:deck",
            "walls": [{"openings": [{"kind": "window", "style": "roundArch"}]}]}]});
    std::fs::write(package.join("records/structures/ship0001.json"), ship.to_string()).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    let at = "records/structures/ship0001.json";
    for want in [
        format!("{at}: theme names asset:themes stone, which isn't there"),
        format!("{at}: hull.shape names asset:hulls stock-structures:punt, which isn't there"),
        format!("{at}: floors[0].theme names asset:themes stock-structures:deck, which isn't there"),
        format!(
            "{at}: floors[0].walls[0].openings[0].style names asset:openings roundArch, which isn't there"
        ),
    ] {
        assert!(done.problems.contains(&want), "{want} in {:#?}", done.problems);
    }
}

#[test]
fn biomes_naming_what_isnt_there_and_lands_listing_biomes_that_arent_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    let biomes = package.join("assets/biomes");
    std::fs::create_dir_all(&biomes).unwrap();
    std::fs::write(
        biomes.join("meadow.json"),
        r#"{"name": "meadow", "file": "meadow.biome.json"}"#,
    )
    .unwrap();
    let meadow = r#"{"subBiomes": [{"id": 1, "name": "stones", "groundAs": "crag"}],
        "scatters": [{"objects": ["stock-trees:trees/oak"], "spacing": 60}],
        "clutter": [{"kind": "stock-objects:clutter/heath", "per": 1}]}"#;
    std::fs::write(biomes.join("meadow.biome.json"), meadow).unwrap();
    let listed = r#"{"biomes": ["meadow", "fixture:nowhere", null]}"#;
    std::fs::write(package.join("lands/verdant/biomes.json"), listed).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert_eq!(
        done.problems,
        [
            "assets/biomes/meadow: a sub-biome borrows from fixture:crag, which no package has",
            "assets/biomes/meadow: a scatter places stock-trees:trees/oak, which no package has",
            "assets/biomes/meadow: clutter grows stock-objects:clutter/heath, which no package has",
            "lands/verdant/biomes.json: fixture:nowhere names no biome here",
        ]
    );
}

#[test]
fn a_cave_network_naming_a_cave_theme_that_isnt_there_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    let path = package.join("lands/verdant/records/cave-networks/old-mine.json");
    let mut network: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    network["theme"] = "stock-grounds:mined".into();
    std::fs::write(&path, network.to_string()).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert_eq!(
        done.problems,
        [
            "lands/verdant/records/cave-networks/old-mine.json: theme names asset:cave-themes stock-grounds:mined, which isn't there"
        ]
    );
}

#[test]
fn a_release_unpacks_into_a_source_that_compacts_to_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let release = wanderdelve_source::release::build(&fixture()).unwrap();
    let zip = release.write_to(dir.path()).unwrap();
    let out = dir.path().join("source");
    let unpack = |out: &Path| {
        Command::new(env!("CARGO_BIN_EXE_wanderdelve-server"))
            .arg("unpack")
            .args([&zip, out])
            .output()
            .unwrap()
    };
    let done = unpack(&out);
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    assert!(String::from_utf8_lossy(&done.stdout).contains("fixture 0.1.0's source"));
    let again = compact(&out, &packages(dir.path()));
    assert_eq!(again.problems, Vec::<String>::new());
    assert_eq!(again.release.unwrap().bytes, release.bytes);

    let refused = unpack(&out);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("isn't empty"));
}

/// A stock-sounds of a silent recording of each sound the packages under `stock` name, written to
/// `to`.
fn sounds_named(stock: &Path, to: &Path) -> PathBuf {
    fn names(dir: &Path, into: &mut std::collections::BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                names(&path, into);
            } else if path.extension().is_some_and(|e| e == "json") {
                let text = std::fs::read_to_string(&path).unwrap();
                for part in text.split("\"stock-sounds:").skip(1) {
                    into.insert(part[..part.find('"').unwrap()].to_string());
                }
            }
        }
    }
    let mut named = std::collections::BTreeSet::new();
    names(stock, &mut named);
    assert!(named.contains("whoosh"), "the stock packages name stock sounds");
    let mut manifest = wanderdelve_source::Manifest::new("stock-sounds", "Stock sounds");
    manifest.version = "0.1.1".parse().unwrap();
    let mut package = wanderdelve_source::Package::new(manifest);
    for (at, name) in named.into_iter().enumerate() {
        let serde_json::Value::Object(meta) = serde_json::json!({"sound": name}) else {
            unreachable!()
        };
        let asset = wanderdelve_source::assets::Asset {
            meta,
            file: format!("sound-{at}.mp3"),
            bytes: Vec::new(),
            written: None,
        };
        package
            .assets
            .insert("sounds", &format!("sound-{at}"), asset)
            .unwrap();
    }
    package.write(to).unwrap();
    to.to_path_buf()
}

#[test]
fn the_stock_packages_compact_with_nothing_wrong() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // What they depend on: the test set's sample of the objects, and the sounds they name.
    wanderdelve_source::release::build(&repo.join("testdata/packages/stock-objects"))
        .unwrap()
        .write_to(&packages)
        .unwrap();
    let sounds = sounds_named(&repo.join("stock"), &dir.path().join("stock-sounds"));
    wanderdelve_source::release::build(&sounds)
        .unwrap()
        .write_to(&packages)
        .unwrap();
    for slug in ["stock-items", "stock-creatures", "stock-system"] {
        let done = compact(&repo.join("stock").join(slug), &packages);
        assert_eq!(done.problems, Vec::<String>::new(), "{slug}");
        done.release.unwrap().write_to(&packages).unwrap();
    }
}

#[test]
fn a_package_naming_a_sound_it_hasnt_got_or_by_a_bare_name_not_its_own_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sounds = sounds_named(&repo.join("stock"), &dir.path().join("stock-sounds"));
    wanderdelve_source::release::build(&sounds)
        .unwrap()
        .write_to(&packages)
        .unwrap();
    let mut manifest = wanderdelve_source::Manifest::new("classy", "Classy");
    manifest.dependencies = vec![wanderdelve_source::manifest::Dependency {
        slug: "stock-sounds".into(),
        version: Some("0.1.1".parse().unwrap()),
        hash: None,
    }];
    let mut package = wanderdelve_source::Package::new(manifest);
    let serde_json::Value::Object(class) = serde_json::json!({
        "id": "swinger",
        "name": "Swinger",
        "abilities": [{
            "id": "swing",
            "name": "Swing",
            "sounds": [
                {"sound": "stock-sounds:whoosh", "when": "launch"},
                {"sound": "whoosh", "when": "impact"},
                {"sound": "stock-sounds:no-such-sound", "when": "impact"}
            ]
        }]
    }) else {
        unreachable!()
    };
    package.records.insert("classes", "swinger", class).unwrap();
    let src = dir.path().join("classy");
    package.write(&src).unwrap();

    let done = compact(&src, &packages);
    assert!(done.release.is_none());
    assert_eq!(
        done.problems,
        vec![
            "records/classes/swinger.json: abilities[0].sounds[1].sound names asset:sounds whoosh, which isn't there",
            "records/classes/swinger.json: abilities[0].sounds[2].sound names asset:sounds stock-sounds:no-such-sound, which isn't there",
        ]
    );
}

#[test]
fn a_package_that_isnt_a_world_or_a_land_has_everything_it_names_checked() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    std::fs::create_dir_all(&packages).unwrap();
    let mut package = wanderdelve_source::Package::new(wanderdelve_source::Manifest::new("loose", "Loose"));
    let record = |v: serde_json::Value| match v {
        serde_json::Value::Object(m) => m,
        _ => unreachable!(),
    };
    package
        .records
        .insert(
            "items",
            "pebble",
            record(serde_json::json!({"id": "pebble", "name": "Pebble"})),
        )
        .unwrap();
    package
        .records
        .insert(
            "loot-tables",
            "pocket",
            record(serde_json::json!({
                "id": "pocket",
                "name": "Pocket",
                "bands": [{"from": 1, "pools": [{"chance": 1, "items": ["pebble", "marble"]}]}]
            })),
        )
        .unwrap();
    package
        .records
        .insert(
            "kits",
            "pests",
            record(serde_json::json!({
                "id": "pests",
                "abilities": [{
                    "id": "nip",
                    "ability": {
                        "name": "Nip",
                        "target": "enemy",
                        "effects": [],
                        "sounds": [{"sound": "squeak", "when": "impact"}]
                    }
                }]
            })),
        )
        .unwrap();
    let src = dir.path().join("loose");
    package.write(&src).unwrap();

    let done = compact(&src, &packages);
    assert!(done.release.is_none());
    assert_eq!(
        done.problems,
        vec![
            "records/kits/pests.json: abilities[0].ability.sounds[0].sound names asset:sounds squeak, which isn't there",
            "records/loot-tables/pocket.json: bands[0].pools[0].items[1] names item marble, which isn't there",
        ],
        "its own pebble is there"
    );
}

/// A small World with a dungeon, its settings `settings` and `records` placed in it, compacted
/// among the stock packages: its problems.
fn dungeon_problems(
    settings: serde_json::Value,
    structures: &[(&str, &str)],
    objects: &[(&str, f64)],
) -> Vec<String> {
    use serde_json::json;
    use wanderdelve_source::{Chunk, Dungeon, Placement, testing};
    let map = |v: serde_json::Value| v.as_object().unwrap().clone();
    let dir = tempfile::tempdir().unwrap();
    let mut world = testing::bare();
    world.records.insert("structures", "shed", map(shed())).unwrap();
    let land = world.lands.get_mut("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let placed =
        |id: &str, of: &str| map(json!({"id": id, "structure": of, "at": [100, 10, 100], "turn": 0}));
    land.records
        .insert("placed-structures", "inn1", placed("inn1", "shed"))
        .unwrap();
    let mut cellar = Dungeon::new("cellar").unwrap();
    cellar.settings = map(settings);
    for (id, of) in structures {
        cellar
            .records
            .insert("placed-structures", id, placed(id, of))
            .unwrap();
    }
    for (kind, x) in objects {
        cellar.placements.add(Placement::new(kind, *x, 100.0)).unwrap();
    }
    world.dungeons.insert("cellar".into(), cellar);
    let (_kept, path, _) = testing::set_with(&mut world);
    let packages = dir.path().join("packages");
    for stock in testing::others() {
        wanderdelve_source::release::build(&stock)
            .unwrap()
            .write_to(&packages)
            .unwrap();
    }
    let mut problems = compact(&path, &packages).problems;
    problems.retain(|p| p.contains("cellar"));
    problems
}

/// A structure with a floor and no walls.
fn shed() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/structures.json");
    let file: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    file["structures"]["cottage"].clone()
}

#[test]
fn a_dungeon_with_nothing_wrong_compacts() {
    let settings = serde_json::json!({"name": "Cellar", "land": "main", "replaces": ["inn1"], "levels": [1, 2],
        "players": 1, "sight": 300, "ways": [{"id": "door", "kind": "portal",
        "inside": {"at": [110, 10, 110]}, "world": {"at": [110, 10, 130]}}]});
    let none: Vec<String> = Vec::new();
    assert_eq!(dungeon_problems(settings, &[("cell1", "shed")], &[]), none);
}

#[test]
fn whats_wrong_with_a_dungeon_is_reported_with_where_it_is() {
    let portal = |id: &str, land: &str, x: f64| {
        // One's inside is at a wall, and the other's has no width.
        let inside = match id {
            "c" => serde_json::json!({"at": [110, 10, 110], "width": 0}),
            _ => serde_json::json!({"at": [110, 10, 122]}),
        };
        serde_json::json!({"id": id, "kind": "portal", "inside": inside,
            "world": {"land": land, "at": [x, 10, 130]}})
    };
    let problems = dungeon_problems(
        serde_json::json!({"land": "main", "replaces": ["gone"], "levels": [0, 2], "players": 0, "sight": 0,
            "ways": [portal("a", "", 110.0), portal("a", "nowhere", 110.0), portal("c", "main", 90000.0)]}),
        &[("inn1", "shed"), ("cell1", "nothing")],
        &[("no-such-thing", 100.0), ("no-such-thing", 90000.0)],
    );
    let at = "dungeons/cellar/dungeon.json";
    for want in [
        format!("{at}: players has to be 1 or more"),
        format!("{at}: levels start at 1"),
        format!("{at}: sight has to be over 0 ft"),
        format!("{at}: two of its ways are a"),
        format!("{at}: portal c's end inside has to have a width and a height over 0 ft"),
        format!("{at}: portal a's end inside comes out into the dungeon's edge"),
        format!("{at}: portal a goes to Land nowhere, which isn't there"),
        format!("{at}: portal c goes to [90000, 130] in main, which has no ground there"),
        format!("{at}: replaces names placed structure gone, which isn't in main"),
        "dungeons/cellar/records/placed-structures/inn1.json: main has a placed structure of that id, which it doesn't replace".to_string(),
        "dungeons/cellar/records/placed-structures/cell1.json: structure names nothing, which isn't there".to_string(),
    ] {
        assert!(problems.contains(&want), "{want} in {problems:#?}");
    }
    let placed = |says: &str| {
        problems
            .iter()
            .filter(|p| p.starts_with("dungeons/cellar/placements: ") && p.contains(says))
            .count()
    };
    assert_eq!(placed("names no object here"), 1, "each kind once: {problems:#?}");
    assert_eq!(placed("is off its Land's ground"), 1, "{problems:#?}");
    let none = dungeon_problems(
        serde_json::json!({"land": "nowhere", "levels": [1, 2], "players": 1, "ways": []}),
        &[],
        &[],
    );
    for want in [
        format!("{at}: it has no way in"),
        format!("{at}: land names nowhere, which isn't there"),
    ] {
        assert!(none.contains(&want), "{want} in {none:#?}");
    }
}
