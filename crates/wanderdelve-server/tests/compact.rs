//! The compactor, on the package source fixture and on broken copies of it.

use std::path::{Path, PathBuf};
use std::process::Command;
use wanderdelve_source::placements::{read_lines, write_lines};

use wanderdelve_server::compact::compact;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package")
}

/// The packages folder in `dir`, with the stock gameplay records the fixture's quest asks for, and
/// the test set's samples of what they build on.
fn packages(dir: &Path) -> PathBuf {
    let packages = dir.join("packages");
    if !packages.is_dir() {
        let test_set = wanderdelve_source::testing::folder();
        for source in [
            wanderdelve_source::testing::stock_folder().join("stock-gameplay"),
            test_set.join("stock-audio"),
            test_set.join("stock-objects"),
        ] {
            wanderdelve_source::release::build(&source)
                .unwrap()
                .write_to(&packages)
                .unwrap();
        }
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
fn a_release_among_the_packages_that_doesnt_read_is_skipped_not_a_problem() {
    let dir = tempfile::tempdir().unwrap();
    let packages = packages(dir.path());
    std::fs::write(packages.join("old-0.1.2-0d365b7a.zip"), b"an older format").unwrap();
    let done = compact(&fixture(), &packages);
    assert_eq!(done.problems, Vec::<String>::new());
    assert!(done.release.is_some());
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
        .replace("stock-gameplay:oat-cake", "stock/no-such-thing");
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
        version: Some("0.1".parse().unwrap()),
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

    let change = json!({"$overrides": "stock-gameplay:oat-cake", "name": "Oat Bun"});
    isles
        .records
        .insert("items", "bun", change.as_object().unwrap().clone())
        .unwrap();
    isles.write(&path).unwrap();
    let done = compact(&path, &packages(dir.path()));
    let changes = "records/items/bun.json changes \"stock-gameplay:oat-cake\", but only a World's records can change another package's";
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
    std::fs::write(&chunk, text.replacen("\"oak\"", "\"stock-gone:b0mt8cr7\"", 1)).unwrap();
    let lamp = package.join("lands/verdant/caves/old-mine.objects.jsonl");
    let text = std::fs::read_to_string(&lamp).unwrap();
    std::fs::write(&lamp, text.replace("\"lamp\"", "\"stock-gone:bcave019\"")).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    assert_eq!(done.problems.len(), 2, "{:#?}", done.problems);
    assert!(
        done.problems
            .iter()
            .any(|p| p.starts_with("lands/verdant/placements, at ")
                && p.ends_with(": stock-gone:b0mt8cr7 names no object here (1 placed)")),
        "{:#?}",
        done.problems
    );
    assert!(
        done.problems.iter().any(|p| p
            == "lands/verdant/caves/old-mine.objects.jsonl: stock-gone:bcave019 names no object here (1 placed)"),
        "{:#?}",
        done.problems
    );
}

#[test]
fn an_object_there_for_a_flag_that_isnt_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    let lamp = package.join("lands/verdant/caves/old-mine.objects.jsonl");
    let mut placed = read_lines(&std::fs::read(&lamp).unwrap(), "the lamp").unwrap();
    for (n, present) in [
        serde_json::json!({"if": ["cellar"]}),
        serde_json::json!({"unless": ["attic"]}),
        serde_json::json!({}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut p = placed[0].clone();
        p.id = Some(format!("objlamp{n}"));
        p.settings = serde_json::json!({ "present": present }).as_object().cloned();
        placed.push(p);
    }
    std::fs::write(&lamp, write_lines(&placed)).unwrap();
    std::fs::create_dir_all(package.join("records/flags")).unwrap();
    std::fs::write(
        package.join("records/flags/cellar.json"),
        r#"{"id": "cellar", "name": "The cellar"}"#,
    )
    .unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert_eq!(done.problems.len(), 2, "{:#?}", done.problems);
    for (ends, why) in [
        (
            "its present names flag attic, which isn't there",
            "an unknown flag",
        ),
        ("its present names no flag, switch or fight", "nothing said"),
    ] {
        let said = done
            .problems
            .iter()
            .any(|p| p.starts_with("lands/verdant/caves/old-mine.objects.jsonl") && p.ends_with(ends));
        assert!(said, "{why}: {:#?}", done.problems);
    }
}

#[test]
fn a_structure_wearing_a_theme_or_hull_that_isnt_there_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    std::fs::create_dir_all(package.join("records/structures")).unwrap();
    let ship = serde_json::json!({"id": "ship0001", "theme": "stone", "kind": "ship",
        "hull": {"shape": "stock-gone:punt", "scale": 1},
        "floors": [{"id": "deck", "y": 0, "height": 8, "theme": "stock-gone:deck",
            "walls": [{"openings": [{"kind": "window", "style": "roundArch"}]}]}]});
    std::fs::write(package.join("records/structures/ship0001.json"), ship.to_string()).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    let at = "records/structures/ship0001.json";
    for want in [
        format!("{at}: theme names asset:themes stone, which isn't there"),
        format!("{at}: hull.shape names asset:hulls stock-gone:punt, which isn't there"),
        format!("{at}: floors[0].theme names asset:themes stock-gone:deck, which isn't there"),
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
        "scatters": [{"objects": ["stock-objects:trees/oak"], "spacing": 60}],
        "clutter": [{"kind": "stock-objects:clutter/heath", "per": 1}]}"#;
    std::fs::write(biomes.join("meadow.biome.json"), meadow).unwrap();
    let listed = r#"{"biomes": ["meadow", "fixture:nowhere", null]}"#;
    std::fs::write(package.join("lands/verdant/biomes.json"), listed).unwrap();

    let done = compact(&package, &packages(dir.path()));
    assert_eq!(
        done.problems,
        [
            "assets/biomes/meadow: a sub-biome borrows from fixture:crag, which no package has",
            "assets/biomes/meadow: a scatter places stock-objects:trees/oak, which no package has",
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
    assert!(String::from_utf8_lossy(&done.stdout).contains("fixture 0.1's source"));
    let again = compact(&out, &packages(dir.path()));
    assert_eq!(again.problems, Vec::<String>::new());
    assert_eq!(again.release.unwrap().bytes, release.bytes);

    let refused = unpack(&out);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("isn't empty"));
}

/// A stock-audio of a silent recording of each sound the packages under `stock` name, written to
/// `to`.
fn sounds_named(stock: &Path, to: &Path) -> PathBuf {
    fn names(dir: &Path, into: &mut std::collections::BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                names(&path, into);
            } else if path.extension().is_some_and(|e| e == "json") {
                let text = std::fs::read_to_string(&path).unwrap();
                for part in text.split("\"stock-audio:").skip(1) {
                    into.insert(part[..part.find('"').unwrap()].to_string());
                }
            }
        }
    }
    let mut named = std::collections::BTreeSet::new();
    names(stock, &mut named);
    assert!(named.contains("whoosh"), "the stock packages name stock sounds");
    let mut manifest = wanderdelve_source::Manifest::new("stock-audio", "Stock audio");
    manifest.version = "1.0".parse().unwrap();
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
    let sounds = sounds_named(&repo.join("stock"), &dir.path().join("stock-audio"));
    wanderdelve_source::release::build(&sounds)
        .unwrap()
        .write_to(&packages)
        .unwrap();
    let done = compact(&repo.join("stock/stock-gameplay"), &packages);
    assert_eq!(done.problems, Vec::<String>::new());
    done.release.unwrap().write_to(&packages).unwrap();
}

#[test]
fn a_package_naming_a_sound_it_hasnt_got_or_by_a_bare_name_not_its_own_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sounds = sounds_named(&repo.join("stock"), &dir.path().join("stock-audio"));
    wanderdelve_source::release::build(&sounds)
        .unwrap()
        .write_to(&packages)
        .unwrap();
    let mut manifest = wanderdelve_source::Manifest::new("classy", "Classy");
    manifest.dependencies = vec![wanderdelve_source::manifest::Dependency {
        slug: "stock-audio".into(),
        version: Some("1.0".parse().unwrap()),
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
                {"sound": "stock-audio:whoosh", "when": "launch"},
                {"sound": "whoosh", "when": "impact"},
                {"sound": "stock-audio:no-such-sound", "when": "impact"}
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
            "records/classes/swinger.json: abilities[0].sounds[2].sound names asset:sounds stock-audio:no-such-sound, which isn't there",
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

/// A small World with an instanced Land, cellar, on flat ground and bounded by its one chunk, its
/// dungeon settings `settings`, and on main and in it the portal ends and Linkstones `ends`, and in
/// it `structures`, compacted among the stock packages: its problems.
fn dungeon_problems(
    settings: serde_json::Value,
    ends: [serde_json::Value; 2],
    structures: &[(&str, &str)],
) -> Vec<String> {
    dungeon_problems_joined(settings, ends, structures, None)
}

/// As `dungeon_problems`, with the World's `joins`, if it has any.
fn dungeon_problems_joined(
    settings: serde_json::Value,
    [outside, inside]: [serde_json::Value; 2],
    structures: &[(&str, &str)],
    joins: Option<serde_json::Value>,
) -> Vec<String> {
    use serde_json::json;
    use wanderdelve_source::{Chunk, land::Land, testing};
    let map = |v: serde_json::Value| v.as_object().unwrap().clone();
    let dir = tempfile::tempdir().unwrap();
    let mut world = testing::bare();
    if let Some(joins) = joins {
        let mut kept = world.records.get("world", "settings").unwrap().clone();
        kept.insert("joins".into(), joins);
        world.records.insert("world", "settings", kept).unwrap();
    }
    world.records.insert("structures", "shed", map(shed())).unwrap();
    let land = world.lands.get_mut("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let placed =
        |id: &str, of: &str| map(json!({"id": id, "structure": of, "at": [100, 10, 100], "turn": 0}));
    land.records
        .insert("placed-structures", "inn1", placed("inn1", "shed"))
        .unwrap();
    let mut cellar = Land::new("cellar").unwrap();
    let mut instanced = map(settings);
    if let Some(name) = instanced.remove("name") {
        cellar.settings.insert("name".into(), name);
    }
    instanced.insert(
        "boundary".into(),
        json!([[0, 0], [4096, 0], [4096, 4096], [0, 4096]]),
    );
    cellar.settings.insert("instanced".into(), instanced.into());
    cellar.ground.insert(0, 0, Chunk::flat(40));
    for (records, ends) in [(&mut land.records, outside), (&mut cellar.records, inside)] {
        for end in ends.as_array().unwrap() {
            let id = end["id"].as_str().unwrap().to_string();
            // What has links is a Linkstone.
            let kind = match end.get("links") {
                Some(_) => "linkstones",
                None => "portals",
            };
            records.insert(kind, &id, map(end.clone())).unwrap();
        }
    }
    for (id, of) in structures {
        cellar
            .records
            .insert("placed-structures", id, placed(id, of))
            .unwrap();
    }
    world.lands.insert("cellar".into(), cellar);
    let (_kept, path, _) = testing::set_with(&mut world);
    let packages = dir.path().join("packages");
    for stock in testing::others() {
        wanderdelve_source::release::build(&stock)
            .unwrap()
            .write_to(&packages)
            .unwrap();
    }
    let mut problems = compact(&path, &packages).problems;
    problems.retain(|p| {
        ["cellar", "portals", "linkstones", "joins"]
            .iter()
            .any(|of| p.contains(of))
    });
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
    let settings = serde_json::json!({"name": "Cellar", "levels": [1, 2],
        "sizes": [1], "sight": 300});
    let end = |z: f64| serde_json::json!([{"id": "a", "name": "door", "at": [110, 10, z]}]);
    let ends = [end(130.0), end(110.0)];
    let none: Vec<String> = Vec::new();
    assert_eq!(dungeon_problems(settings, ends, &[("cell1", "shed")]), none);
}

#[test]
fn whats_wrong_with_a_dungeon_is_reported_with_where_it_is() {
    let end = |id: &str, name: &str, at: [f64; 3]| serde_json::json!({"id": id, "name": name, "at": at});
    let mut flat = end("flat", "flat", [110.0, 10.0, 110.0]);
    flat["width"] = 0.into();
    let (out, inside) = ([110.0, 10.0, 130.0], [110.0, 10.0, 110.0]);
    let problems = dungeon_problems(
        serde_json::json!({"levels": [0, 2], "sizes": [0], "sight": 0}),
        [
            serde_json::json!([
                end("alone", "alone", out),
                end("far", "far", [90000.0, 10.0, 130.0]),
                end("flat", "flat", out),
                end("t1", "twins", out),
                end("t2", "twins", out)
            ]),
            serde_json::json!([
                flat,
                end("far", "far", [90000.0, 10.0, 110.0]),
                end("c1", "crowd", inside),
                end("c2", "crowd", inside),
                end("c3", "crowd", inside),
                end("d1", "pair", inside),
                end("d2", "pair", inside)
            ]),
        ],
        &[("cell0", "shed")],
    );
    let at = "lands/cellar/land.json";
    let inner = "lands/cellar/records/portals";
    for want in [
        format!("{at}: each size has to be 1 or more"),
        format!("{at}: levels start at 1"),
        format!("{at}: sight has to be over 0 ft"),
        "lands/main/records/portals/alone.json: no other end is named alone, so it goes nowhere".into(),
        "lands/main/records/portals/far.json: it comes out where there's no ground".into(),
        "lands/main/records/portals/t1.json: both ends named twins are on Lands, and a portal goes \
            between a Land and a dungeon"
            .into(),
        format!("{inner}/flat.json: it has to have a width and a height over 0 ft"),
        format!("{inner}/far.json: it comes out where there's no ground"),
        format!("{inner}/c3.json: 3 ends are named crowd, and a portal has two"),
        format!(
            "{inner}/d1.json: both ends named pair are in dungeons, and a portal goes between a Land and \
            a dungeon"
        ),
    ] {
        assert!(problems.contains(&want), "{want} in {problems:#?}");
    }
    let none = dungeon_problems(
        serde_json::json!({"levels": [1, 2], "sizes": [1]}),
        [serde_json::json!([]), serde_json::json!([])],
        &[],
    );
    assert_eq!(none, [format!("{at}: it has no way in")]);
}

#[test]
fn a_dungeon_reached_by_a_linkstone_compacts_and_stones_that_go_nowhere_are_reported() {
    use serde_json::json;
    let settings = json!({"name": "Cellar", "levels": [1, 2], "sizes": [1]});
    let stone = |id: &str, name: &str, links: &[&str]| json!({"id": id, "name": name, "at": [110, 10, 110], "links": links});
    let problems = |out: serde_json::Value, inside: serde_json::Value| {
        dungeon_problems(settings.clone(), [out, inside], &[("cell1", "shed")])
    };
    let none: Vec<String> = Vec::new();
    assert_eq!(
        problems(
            json!([stone("a", "town", &["deep"])]),
            json!([stone("b", "deep", &[])])
        ),
        none,
        "either can say so"
    );
    let found = problems(
        json!([stone("a", "town", &["gone"]), stone("b", "town", &["gone"])]),
        json!([stone("c", "deep", &[])]),
    );
    for want in [
        "lands/cellar/land.json: it has no way in",
        "lands/cellar/records/linkstones/c.json: it isn't connected to another, so it goes nowhere",
        "lands/main/records/linkstones/a.json: another Linkstone is named town",
        "lands/main/records/linkstones/b.json: it's connected to gone, and no Linkstone is named that",
    ] {
        assert!(found.iter().any(|p| p == want), "{want} in {found:#?}");
    }
}

#[test]
fn open_ends_and_stones_with_nothing_joined_compact_and_are_a_dungeons_way_in() {
    use serde_json::json;
    let settings = json!({"name": "Cellar", "levels": [1, 2], "sizes": [1]});
    let problems = |inside: serde_json::Value| {
        dungeon_problems(settings.clone(), [json!([]), inside], &[("cell1", "shed")])
    };
    let none: Vec<String> = Vec::new();
    let gate = json!({"id": "g", "name": "gate", "at": [110, 10, 110], "open": true});
    let stone = json!({"id": "s", "name": "deep", "at": [110, 10, 110], "links": [], "open": true});
    assert_eq!(problems(json!([gate])), none, "an open end");
    assert_eq!(problems(json!([stone])), none, "an open stone");
    let mut shut = gate.clone();
    shut["open"] = false.into();
    let found = problems(json!([shut]));
    let alone = "lands/cellar/records/portals/g.json: no other end is named gate, so it goes nowhere";
    assert!(found.iter().any(|p| p == alone), "{found:#?}");
}

#[test]
fn a_worlds_joins_make_portals_of_open_ends_and_what_cant_be_joined_is_reported() {
    use serde_json::json;
    let settings = json!({"name": "Cellar", "levels": [1, 2], "sizes": [1]});
    let problems = |joins: serde_json::Value| {
        let ends = [
            json!([{"id": "d", "name": "cave", "at": [110, 10, 130], "open": true}]),
            json!([{"id": "g", "name": "gate", "at": [110, 10, 110], "open": true}]),
        ];
        dungeon_problems_joined(settings.clone(), ends, &[("cell1", "shed")], Some(joins))
    };
    assert_eq!(problems(json!([["cave", "gate"]])), Vec::<String>::new());
    let found = problems(json!([["cave", "nowhere"]]));
    let want = "records/world/settings.json: joins[0]: no portal end or Linkstone is named nowhere";
    assert!(found.iter().any(|p| p == want), "{found:#?}");
    let to_stone = dungeon_problems_joined(
        settings.clone(),
        [
            json!([{"id": "d", "name": "cave", "at": [110, 10, 130], "open": true}]),
            json!([{"id": "s", "name": "hall", "at": [110, 10, 110], "links": [], "open": true}]),
        ],
        &[("cell1", "shed")],
        Some(json!([["cave", "hall"]])),
    );
    assert_eq!(to_stone, Vec::<String>::new(), "a portal end joined to a stone");
}

#[test]
fn a_package_naming_an_icon_no_package_has_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let record = |v: serde_json::Value| match v {
        serde_json::Value::Object(m) => m,
        _ => unreachable!(),
    };
    let icon = |name: &str| {
        let meta = record(serde_json::json!({"author": "Someone"}));
        wanderdelve_source::assets::Asset::new(meta, &format!("{name}.svg"), b"<svg/>".to_vec())
    };
    let mut icons = wanderdelve_source::Package::new(wanderdelve_source::Manifest::new("icons", "Icons"));
    icons.assets.insert("icons", "boots", icon("boots")).unwrap();
    let icons_src = dir.path().join("icons");
    icons.write(&icons_src).unwrap();
    wanderdelve_source::release::build(&icons_src)
        .unwrap()
        .write_to(&packages)
        .unwrap();
    let mut manifest = wanderdelve_source::Manifest::new("kit", "Kit");
    manifest.dependencies = vec![wanderdelve_source::manifest::Dependency {
        slug: "icons".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    }];
    let mut package = wanderdelve_source::Package::new(manifest);
    package.assets.insert("icons", "pebble", icon("pebble")).unwrap();
    for (kind, id, named) in [
        ("items", "boots", "boots"),
        ("items", "pebble", "pebble"),
        ("items", "shoe", "icons:boots"),
        ("items", "gem", "gem"),
        ("items", "rock", "icons:pebble"),
        ("item-templates", "ring", "ring"),
    ] {
        let named = record(serde_json::json!({"id": id, "name": id, "icon": named}));
        package.records.insert(kind, id, named).unwrap();
    }
    let class = serde_json::json!({"id": "seer", "name": "Seer",
        "abilities": [{"id": "look", "name": "Look", "icon": "boots"}, {"id": "glare", "name": "Glare", "icon": "eye"}],
        "statuses": [{"id": "seen", "name": "Seen", "icon": "glow"}]});
    package.records.insert("classes", "seer", record(class)).unwrap();
    let kit =
        serde_json::json!({"id": "beasts", "abilities": [{"id": "maul", "name": "Maul", "icon": "paw"}]});
    package.records.insert("kits", "beasts", record(kit)).unwrap();
    let src = dir.path().join("kit");
    package.write(&src).unwrap();

    let done = compact(&src, &packages);
    assert!(done.release.is_none());
    let icons: Vec<&String> = done
        .problems
        .iter()
        .filter(|p| p.contains("isn't in any package here"))
        .collect();
    assert_eq!(
        icons,
        vec![
            "records/classes/seer.json: ability glare's icon eye isn't in any package here",
            "records/classes/seer.json: status seen's icon glow isn't in any package here",
            "records/item-templates/ring.json: icon ring isn't in any package here",
            "records/items/gem.json: icon gem isn't in any package here",
            "records/items/rock.json: icon icons:pebble isn't in any package here",
            "records/kits/beasts.json: ability maul's icon paw isn't in any package here",
        ],
        "its own pebble and the icons package's boots are there"
    );
}

#[test]
fn a_dependency_naming_one_releases_version_by_anothers_hash_is_reported() {
    use wanderdelve_source::{Dependency, Manifest, Package};
    let dir = tempfile::tempdir().unwrap();
    let packages = dir.path().join("packages");
    let base = dir.path().join("src/base");
    Package::new(Manifest::new("base", "Base")).write(&base).unwrap();
    let built = wanderdelve_source::release::build(&base).unwrap();
    let hash = built.hash.clone();
    built.write_to(&packages).unwrap();
    let mut top = Package::new(Manifest::new("top", "Top"));
    top.manifest.dependencies.push(Dependency {
        slug: "base".into(),
        version: Some("0.2".parse().unwrap()),
        hash: Some(hash.clone()),
    });
    // Only a World names the very release it needs.
    let world = serde_json::json!({"id": "top", "name": "Top"});
    top.records
        .insert(
            wanderdelve_source::manifest::WORLD,
            "top",
            world.as_object().unwrap().clone(),
        )
        .unwrap();
    let path = dir.path().join("top");
    top.write(&path).unwrap();
    let done = compact(&path, &packages);
    let want = format!(
        "package.json: it needs base 0.2 by the hash of base 0.1 ({})",
        &hash[..8]
    );
    assert!(done.problems.contains(&want), "{want} in {:#?}", done.problems);
    assert!(done.release.is_none());
}

/// A small World with an instanced Land, `fen`, its `instanced` settings `instanced` and each of
/// `records` (kind and id) in it, compacted among the stock packages: its problems. Each of `ends`
/// is a portal's two ends, on the World's Land and in the fen, their name and where they stand.
fn instanced_problems(
    instanced: serde_json::Value,
    records: &[(&str, &str)],
    ends: &[(&str, [f64; 3], [f64; 3])],
) -> Vec<String> {
    instanced_problems_with(instanced, records, ends, &[])
}

/// instanced_problems, with `spawns` placed in the fen too.
fn instanced_problems_with(
    instanced: serde_json::Value,
    records: &[(&str, &str)],
    ends: &[(&str, [f64; 3], [f64; 3])],
    spawns: &[serde_json::Value],
) -> Vec<String> {
    use serde_json::json;
    use wanderdelve_source::{Chunk, land::Land, testing};
    let dir = tempfile::tempdir().unwrap();
    let mut world = testing::bare();
    let mut fen = Land::new("fen").unwrap();
    fen.settings = json!({"name": "The Fen", "instanced": instanced})
        .as_object()
        .unwrap()
        .clone();
    fen.ground.insert(0, 0, Chunk::flat(40));
    for (kind, id) in records {
        let record = json!({"id": id, "name": id, "at": [10, 10]});
        fen.records
            .insert(kind, id, record.as_object().unwrap().clone())
            .unwrap();
    }
    for spawn in spawns {
        let id = spawn["id"].as_str().unwrap();
        fen.records
            .insert("spawns", id, spawn.as_object().unwrap().clone())
            .unwrap();
    }
    let main = world.lands.get_mut("main").unwrap();
    main.ground.insert(0, 0, Chunk::flat(40));
    for (name, outside, inside) in ends {
        let end = |at: &[f64; 3]| {
            json!({"id": name, "name": name, "at": at})
                .as_object()
                .unwrap()
                .clone()
        };
        main.records.insert("portals", name, end(outside)).unwrap();
        fen.records.insert("portals", name, end(inside)).unwrap();
    }
    world.lands.insert("fen".into(), fen);
    let (_kept, path, _) = testing::set_with(&mut world);
    let packages = dir.path().join("packages");
    for stock in testing::others() {
        wanderdelve_source::release::build(&stock)
            .unwrap()
            .write_to(&packages)
            .unwrap();
    }
    let mut problems = compact(&path, &packages).problems;
    problems.retain(|p| p.contains("lands/fen"));
    problems
}

#[test]
fn an_instanced_land_with_nothing_wrong_compacts() {
    let instanced = serde_json::json!({"levels": [18, 20], "sizes": [1], "sight": 900,
        "boundary": [[0, 0], [400, 0], [400, 400], [0, 400]]});
    let ends = [("gate", [110.0, 10.0, 130.0], [110.0, 10.0, 110.0])];
    assert_eq!(instanced_problems(instanced, &[], &ends), Vec::<String>::new());
}

#[test]
fn a_unit_in_a_size_its_dungeon_doesnt_come_in_is_reported() {
    let instanced = serde_json::json!({"levels": [1, 2], "sizes": [1, 3],
        "boundary": [[0, 0], [400, 0], [400, 400], [0, 400]]});
    let ends = [("gate", [110.0, 10.0, 130.0], [110.0, 10.0, 110.0])];
    let goblin = |id: &str, size: i64| serde_json::json!({"id": id, "creature": "stock-gameplay:goblin", "at": [100, 10, 100], "levels": 1, "size": size});
    assert_eq!(
        instanced_problems_with(instanced, &[], &ends, &[goblin("a", 3), goblin("b", 5)]),
        ["lands/fen/records/spawns/b.json: it's in size 5, which the dungeon doesn't come in (1, 3)"]
    );
}

#[test]
fn whats_wrong_with_an_instanced_land_is_reported_with_where_it_is() {
    let instanced = serde_json::json!({"levels": [0, 2], "sizes": [0], "sight": 0, "respawn": 0});
    let records = [
        ("arrivals", "a1"),
        ("graveyards", "g1"),
        ("zones", "z1"),
        ("hubs", "h1"),
    ];
    assert_eq!(
        instanced_problems(instanced, &records, &[]),
        [
            "lands/fen/land.json: each size has to be 1 or more",
            "lands/fen/land.json: levels start at 1",
            "lands/fen/land.json: sight has to be over 0 ft",
            "lands/fen/land.json: respawn has to be over 0 seconds",
            "lands/fen/land.json: it has no way in",
            "lands/fen/land.json: it has no boundary",
            "lands/fen/records/arrivals/a1.json: an instanced Land has no arrivals",
            "lands/fen/records/graveyards/g1.json: an instanced Land has no graveyards",
            "lands/fen/records/zones/z1.json: an instanced Land has no zones",
            "lands/fen/records/hubs/h1.json: an instanced Land has no hubs",
        ]
    );
    let ends = [("gate", [110.0, 10.0, 130.0], [110.0, 10.0, 110.0])];
    let short = serde_json::json!({"levels": [1, 2], "sizes": [1], "boundary": [[0, 0], [9, 9]]});
    assert_eq!(
        instanced_problems(short, &[], &ends),
        ["lands/fen/land.json: its boundary needs 3 points or more"]
    );
    let unread = instanced_problems(serde_json::json!({"levels": [1, 2]}), &[], &[]);
    assert_eq!(unread.len(), 1, "{unread:?}");
    assert!(
        unread[0]
            .starts_with("lands/fen/land.json: its instanced settings don't read: missing field `sizes`"),
        "{unread:?}"
    );
    assert_eq!(
        instanced_problems(serde_json::json!(true), &[], &[]),
        ["lands/fen/land.json: instanced has to be an object"]
    );
}

#[test]
fn an_instanced_lands_portal_end_needs_ground_or_a_floor_and_is_reported_in_its_lands_folder() {
    let instanced = serde_json::json!({"levels": [1, 2], "sizes": [1],
        "boundary": [[0, 0], [400, 0], [400, 400], [0, 400]]});
    let ends = [
        ("gate", [110.0, 10.0, 130.0], [110.0, 10.0, 110.0]),
        ("far", [120.0, 10.0, 130.0], [90000.0, 10.0, 110.0]),
    ];
    assert_eq!(
        instanced_problems(instanced, &[], &ends),
        ["lands/fen/records/portals/far.json: it comes out where there's no ground"]
    );
}

#[test]
fn a_body_naming_a_model_preset_or_option_its_models_dont_offer_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    let wolf = wanderdelve_models::gltf::Model {
        extras: serde_json::json!({"options": [], "presets": {"wolf": {"look": {"tail": "bushy"}}}}),
        ..Default::default()
    };
    std::fs::create_dir_all(package.join("assets/models")).unwrap();
    std::fs::write(
        package.join("assets/models/wolf.glb"),
        wanderdelve_models::gltf::write(&wolf),
    )
    .unwrap();
    let meta = |name: &str, file: String| serde_json::json!({"name": name, "file": file}).to_string();
    std::fs::write(
        package.join("assets/models/wolf.json"),
        meta("wolf", "wolf.glb".into()),
    )
    .unwrap();
    std::fs::create_dir_all(package.join("assets/bodies")).unwrap();
    let body = |name: &str, v: serde_json::Value| {
        let at = package.join("assets/bodies");
        std::fs::write(at.join(format!("{name}.body.json")), v.to_string()).unwrap();
        std::fs::write(
            at.join(format!("{name}.json")),
            meta(name, format!("{name}.body.json")),
        )
        .unwrap();
    };
    body(
        "grey",
        serde_json::json!({"skeleton": "canine", "model": "wolf", "preset": "wolf"}),
    );
    body(
        "fox",
        serde_json::json!({"skeleton": "canine", "model": "wolf", "preset": "fox"}),
    );
    body(
        "thin",
        serde_json::json!({"skeleton": "canine", "model": "wolf", "preset": "wolf", "look": {"tail": "thin"}}),
    );
    body("gone", serde_json::json!({"skeleton": "canine", "model": "gone"}));

    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    let mut bodies: Vec<&String> = done
        .problems
        .iter()
        .filter(|p| p.starts_with("bodies/"))
        .collect();
    bodies.sort();
    assert_eq!(
        bodies,
        [
            "bodies/fox: no model it's drawn from has the preset fox",
            "bodies/gone: no package it's played among has the model gone",
            "bodies/thin: wolf doesn't offer tail=thin",
        ]
    );
}

#[test]
fn a_packages_colorations_that_cant_join_their_body_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let package = copy(dir.path());
    std::fs::create_dir_all(package.join("assets/bodies")).unwrap();
    std::fs::write(
        package.join("assets/bodies/newt.body.json"),
        serde_json::json!({"skeleton": "lizard", "patterns": {"standard": {"areas": {}}},
            "colorations": [{"name": "green", "pattern": "standard", "colors": {}}]})
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        package.join("assets/bodies/newt.json"),
        serde_json::json!({"name": "newt", "file": "newt.body.json"}).to_string(),
    )
    .unwrap();
    std::fs::create_dir_all(package.join("records/colorations")).unwrap();
    let record = |name: &str, v: serde_json::Value| {
        std::fs::write(
            package.join(format!("records/colorations/{name}.json")),
            v.to_string(),
        )
        .unwrap();
    };
    record(
        "newt",
        serde_json::json!({"colorations": [
            {"name": "ash", "pattern": "standard", "colors": {}},
            {"name": "green", "pattern": "standard", "colors": {}},
            {"name": "lost", "pattern": "nowhere", "colors": {}}
        ]}),
    );
    record("dodo", serde_json::json!({"colorations": []}));

    let done = compact(&package, &packages(dir.path()));
    assert!(done.release.is_none());
    let mut found: Vec<&String> = done
        .problems
        .iter()
        .filter(|p| p.starts_with("records/colorations/"))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "records/colorations/dodo.json: no package it's played among has the body dodo",
            "records/colorations/newt.json: coloration green: the body has one of that name",
            "records/colorations/newt.json: coloration lost: the body has no pattern nowhere",
        ]
    );
}
