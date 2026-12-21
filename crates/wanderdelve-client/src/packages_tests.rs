use std::path::Path;
use std::sync::Arc;

use wanderdelve_source::PackageSet;
use wanderdelve_source::testing;

/// The test package set's packages, without its Worlds.
fn assets() -> PackageSet {
    PackageSet::open(&testing::others()).unwrap()
}

/// How many recipes the test package set's packages other than its Worlds have: each object by its package.
const RECIPES: usize = 186;
/// How many the game has itself: Linkstones' holders and their chain.
const HOLDERS: usize = wanderdelve_world::linkstones::Holder::ALL.len() + 1;

#[test]
fn the_packages_object_definitions_are_read_once_and_kept() {
    let first = crate::packages::catalogue(&assets());
    assert_eq!(first.recipes.len(), RECIPES + HOLDERS, "each by its package");
    assert!(first.recipes.contains_key("stock-objects:bfarm001"));
    let owned = first.owned_by("stock-objects");
    assert!(
        owned.recipes.contains_key("bfarm001"),
        "a package's own by bare id"
    );
    assert!(!first.recipes.contains_key("bfarm001"));
    assert!(
        Arc::ptr_eq(&first, &crate::packages::catalogue(&assets())),
        "kept"
    );
    let none = crate::packages::catalogue(&crate::packages::set(&testing::folder().join("nowhere")));
    assert_eq!(none.recipes.len(), HOLDERS, "only the game's own");
}

/// Empty packages in `dir` standing in for the stock audio and objects the stock gameplay records
/// build on, so a set of them holds nothing else.
fn stand_ins(dir: &Path) -> Vec<std::path::PathBuf> {
    ["stock-audio", "stock-objects"]
        .into_iter()
        .map(|slug| {
            let mut manifest = wanderdelve_source::Manifest::new(slug, slug);
            manifest.version = "1.0".parse().unwrap();
            let at = dir.join(slug);
            wanderdelve_source::Package::new(manifest).write(&at).unwrap();
            at
        })
        .collect()
}

#[test]
fn a_package_worlds_play_draws_from_exactly_its_own_set() {
    let dir = testing::folder();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package");
    let items = wanderdelve_source::testing::stock_folder().join("stock-gameplay");
    let empty = tempfile::tempdir().unwrap();
    let mut paths = vec![fixture, items];
    paths.extend(stand_ins(empty.path()));
    let set = Arc::new(wanderdelve_source::PackageSet::open(&paths).unwrap());
    let slug = set.members()[0].slug().to_string();
    let source = wanderdelve_world::source::Source::package(set.clone(), &slug).unwrap();
    let theirs = crate::packages::of(Some(&source), &dir);
    assert!(
        Arc::ptr_eq(&theirs, &set),
        "exactly the World's set, not the folder's"
    );
    let catalogue = crate::packages::catalogue(&theirs);
    assert!(
        catalogue.recipes.contains_key(&format!("{slug}:oak")),
        "its own objects"
    );
    assert!(
        !catalogue.recipes.contains_key("stock-objects:bfarm001"),
        "nothing of the folder's"
    );
}

/// Has `audio` hear from `set` and World `world`, waiting till they're listed.
fn heard_from(audio: &mut crate::audio::Audio, set: &PackageSet, world: Option<&str>) {
    let began = std::time::Instant::now();
    while !crate::packages::hear_from(audio, set, world) {
        assert!(began.elapsed() < crate::testing::WAIT, "listed in time");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn sounds_and_music_are_read_again_only_for_another_set() {
    let mut audio = crate::audio::Audio::silent();
    let set = testing::fixture_set();
    assert!(
        !crate::packages::hear_from(&mut audio, &set, None),
        "listed on a thread"
    );
    heard_from(&mut audio, &set, None);
    assert_eq!(audio.heard_from.0.len(), set.len());
    audio.heard_from.0.push("marked".into());
    heard_from(&mut audio, &wanderdelve_source::PackageSet::default(), None);
    assert!(audio.heard_from.0.is_empty(), "another set, read again");
    heard_from(&mut audio, &wanderdelve_source::PackageSet::default(), Some("w"));
    assert_eq!(
        audio.heard_from.1.as_deref(),
        Some("w"),
        "another World, read again"
    );
}

#[test]
fn a_served_games_world_is_read_from_exactly_the_releases_it_runs() {
    use wanderdelve_protocol::status::{Package, Status};
    let dir = tempfile::tempdir().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package");
    let release = wanderdelve_source::release::build(&fixture).unwrap();
    let items = wanderdelve_source::release::build(
        &wanderdelve_source::testing::stock_folder().join("stock-gameplay"),
    )
    .unwrap();
    let as_served = |release: &wanderdelve_source::release::Release| Package {
        name: release.manifest.name.clone(),
        hash: release.hash.clone(),
        release: true,
        ..Default::default()
    };
    let served = as_served(&release);
    let status = Status {
        world: served.clone(),
        packages: vec![served, as_served(&items)],
        ..Default::default()
    };
    assert!(
        crate::packages::served(&status, dir.path()).is_none(),
        "not installed here"
    );

    let installed = wanderdelve_game::installed::Packages::new(dir.path());
    installed.install(&items.bytes, None).unwrap();
    installed.install(&release.bytes, None).unwrap();
    let empty = tempfile::tempdir().unwrap();
    let mut served = vec![];
    for stand_in in stand_ins(empty.path()) {
        let made = wanderdelve_source::release::build(&stand_in).unwrap();
        installed.install(&made.bytes, None).unwrap();
        served.push(as_served(&made));
    }
    let status = Status {
        packages: [status.packages, served].concat(),
        ..status
    };
    let source = crate::packages::served(&status, dir.path()).expect("installed");
    let world = &source;
    assert_eq!(world.slug, release.manifest.slug);
    assert_eq!(world.set.len(), 4);

    let zipped = Status {
        world: Package {
            release: false,
            ..status.world.clone()
        },
        ..status
    };
    assert!(
        crate::packages::served(&zipped, dir.path()).is_none(),
        "a World served from its folder isn't a Game's"
    );
}

#[test]
fn reading_ahead_keeps_what_the_world_view_reads_first() {
    let set = assets();
    crate::packages::read_ahead(&set);
    let kit = crate::packages::kit(&set);
    assert!(Arc::ptr_eq(&kit, &crate::packages::kit(&set)), "kept");
    let ground = crate::packages::ground_textures(&set);
    assert!(
        Arc::ptr_eq(&ground, &crate::packages::ground_textures(&set)),
        "kept"
    );
}
