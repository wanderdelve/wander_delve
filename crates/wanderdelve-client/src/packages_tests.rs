use std::path::Path;
use std::sync::Arc;

#[test]
fn the_packages_object_definitions_are_read_once_and_kept() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-render/testdata/objects");
    let first = crate::packages::catalogue(&crate::packages::set(&dir));
    assert_eq!(first.recipes.len(), 120, "each by its package and as built:");
    assert!(first.recipes.contains_key("built:bfarm001"));
    assert!(first.recipes.contains_key("stock-objects:bfarm001"));
    let owned = first.owned_by("stock-objects");
    assert!(
        owned.recipes.contains_key("bfarm001"),
        "a package's own by bare id"
    );
    assert!(!first.recipes.contains_key("bfarm001"));
    assert!(
        Arc::ptr_eq(&first, &crate::packages::catalogue(&crate::packages::set(&dir))),
        "kept"
    );
    let none = crate::packages::catalogue(&crate::packages::set(&dir.join("nowhere")));
    assert!(none.recipes.is_empty());
}

#[test]
fn a_worlds_own_objects_are_laid_over_the_packages() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-render/testdata/objects");
    let world = tempfile::tempdir().unwrap();
    std::fs::write(world.path().join("world.json"), "{}").unwrap();
    std::fs::create_dir(world.path().join("objects")).unwrap();
    let recipe = dir.join("stock-sample/assets/objects/bfarm001.object.json");
    std::fs::copy(&recipe, world.path().join("objects/mine0001.json")).unwrap();
    let files = wanderdelve_world::files::Files::open(world.path()).unwrap();
    assert!(Arc::ptr_eq(
        &crate::packages::catalogue_with(&crate::packages::set(&dir), None),
        &crate::packages::catalogue(&crate::packages::set(&dir))
    ));
    let both = crate::packages::catalogue_with(&crate::packages::set(&dir), Some(&files));
    assert_eq!(both.recipes.len(), 121);
    assert!(both.recipes.contains_key("built:mine0001"));
    std::fs::write(world.path().join("objects/broken01.json"), "{").unwrap();
    let files = wanderdelve_world::files::Files::open(world.path()).unwrap();
    assert_eq!(
        crate::packages::catalogue_with(&crate::packages::set(&dir), Some(&files))
            .recipes
            .len(),
        120,
        "the packages' alone"
    );
}

#[test]
fn a_package_worlds_play_draws_from_its_own_set_and_a_world_in_files_from_the_pool() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-render/testdata/objects");
    let pool = crate::packages::pool(&dir);
    assert!(Arc::ptr_eq(&pool, &crate::packages::pool(&dir)), "kept");
    assert!(Arc::ptr_eq(&crate::packages::of(None, &dir), &pool));

    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package");
    let set = Arc::new(wanderdelve_source::PackageSet::open(&[fixture]).unwrap());
    let slug = set.members()[0].slug().to_string();
    let source = wanderdelve_world::source::Source::package(set.clone(), &slug).unwrap();
    let theirs = crate::packages::of(Some(&source), &dir);
    assert!(
        Arc::ptr_eq(&theirs, &set),
        "exactly the World's set, not the pool"
    );
    let catalogue = crate::packages::catalogue(&theirs);
    assert!(
        catalogue.recipes.contains_key(&format!("{slug}:oak")),
        "its own objects"
    );
    assert!(
        !catalogue.recipes.contains_key("built:bfarm001"),
        "nothing of the pool's"
    );
}

#[test]
fn sounds_and_music_are_read_again_only_for_another_set() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-render/testdata/objects");
    let mut audio = crate::audio::Audio::silent();
    let pool = crate::packages::pool(&dir);
    crate::packages::hear_from(&mut audio, &pool);
    assert_eq!(audio.heard_from.len(), pool.len());
    audio.heard_from.push("marked".into());
    crate::packages::hear_from(&mut audio, &wanderdelve_source::PackageSet::default());
    assert!(audio.heard_from.is_empty(), "another set, read again");
}

#[test]
fn a_served_games_world_is_read_from_exactly_the_releases_it_runs() {
    use wanderdelve_protocol::status::{Package, Status};
    let dir = tempfile::tempdir().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wanderdelve-source/testdata/package");
    let release = wanderdelve_source::release::build(&fixture).unwrap();
    let served = Package {
        name: release.manifest.name.clone(),
        hash: release.hash.clone(),
        release: true,
        ..Default::default()
    };
    let status = Status {
        world: served.clone(),
        packages: vec![served],
        ..Default::default()
    };
    assert!(
        crate::packages::served(&status, dir.path()).is_none(),
        "not installed here"
    );

    wanderdelve_game::installed::Packages::new(dir.path())
        .install(&release.bytes, None)
        .unwrap();
    let source = crate::packages::served(&status, dir.path()).expect("installed");
    let wanderdelve_world::source::Source::Package(world) = &source else {
        panic!("a package World");
    };
    assert_eq!(world.slug, release.manifest.slug);
    assert_eq!(world.set.len(), 1);

    let zipped = Status {
        world: Package {
            release: false,
            ..status.world.clone()
        },
        ..status
    };
    assert!(
        crate::packages::served(&zipped, dir.path()).is_none(),
        "a world zip isn't a Game's"
    );
}
