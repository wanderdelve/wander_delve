//! Games made for tests, here and in the crates that use Games.

use std::path::{Path, PathBuf};

use serde_json::json;
use wanderdelve_formats::{Raw, Step};
use wanderdelve_source::manifest::{Dependency, Manifest, Version};
use wanderdelve_source::package::Package;
use wanderdelve_source::release::{self, hash_of_bytes};

/// Makes a Game called `name` in `root/games/<folder>`, of a small World release it installs in
/// `root/packages/`, with `cover` as its World's cover.png where there's one, and gives the World's
/// release.
pub fn small_game(root: &Path, folder: &str, name: &str, cover: Option<&[u8]>) -> PathBuf {
    use wanderdelve_source::{Manifest, Package};
    let mut package = Package::new(Manifest::new("small", "Small"));
    let serde_json::Value::Object(settings) = serde_json::json!({"name": "Small world"}) else {
        unreachable!()
    };
    package.records.insert("world", "settings", settings).unwrap();
    let src = root.join("src/small");
    package.write(&src).unwrap();
    if let Some(cover) = cover {
        std::fs::write(src.join("cover.png"), cover).unwrap();
    }
    let release = wanderdelve_source::release::build(&src).unwrap();
    let packages = crate::installed::Packages::new(crate::packages_dir(root));
    let world = packages.install(&release.bytes, None).unwrap();
    let game = crate::games_dir(root).join(folder);
    crate::Game::of_world(&game, name, &world, packages.dir())
        .unwrap()
        .write()
        .unwrap();
    world
}

/// Installs version `version` of the small World `small_game` makes Games of in `root/packages/`,
/// with `records` among its records, each a kind, an id and a JSON object, giving its release.
pub fn newer_small(root: &Path, version: &str, records: &[(&str, &str, serde_json::Value)]) -> PathBuf {
    use wanderdelve_source::{Manifest, Package};
    let mut manifest = Manifest::new("small", "Small");
    manifest.version = version.parse().unwrap();
    let mut package = Package::new(manifest);
    let settings = ("world", "settings", json!({"name": "Small world"}));
    for (kind, id, record) in std::iter::once(&settings).chain(records) {
        let record = record.as_object().expect("a record is a JSON object").clone();
        package.records.insert(kind, id, record).unwrap();
    }
    let src = root.join("src").join(format!("small-{version}"));
    package.write(&src).unwrap();
    let release = wanderdelve_source::release::build(&src).unwrap();
    crate::installed::Packages::new(crate::packages_dir(root))
        .install(&release.bytes, None)
        .unwrap()
}

/// Takes the installed release at `release` away, though releases are made read-only, so the Game
/// made from it misses it: its bytes, to supply again.
pub fn take_away(release: &Path) -> Vec<u8> {
    let bytes = std::fs::read(release).unwrap();
    let mut writable = std::fs::metadata(release).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(release, writable).unwrap();
    std::fs::remove_file(release).unwrap();
    bytes
}

/// A step from a made-up major 0 of the package format, which there's never been, that marks
/// what it upgrades, and then the app's own: for tests of upgrading, with a release made in this
/// app's format but said to be in major 0.
pub const STEPS: &[Step] = &[
    Step {
        from: 0,
        apply: |raw| {
            raw.manifest.insert("name".into(), json!("Upgraded"));
            Ok(())
        },
    },
    Step {
        from: 1,
        apply: wanderdelve_formats::STEPS[0].apply,
    },
    Step {
        from: 2,
        apply: wanderdelve_formats::STEPS[1].apply,
    },
    Step {
        from: 3,
        apply: wanderdelve_formats::STEPS[2].apply,
    },
];

/// A package `slug` at version 1.0 needing `needs`, a World if `world`, released in the made-up
/// major 0 into folder `packages`, with its source and first build in `dir`: where it went, and
/// its hash.
pub fn old_release(
    dir: &Path,
    packages: &Path,
    slug: &str,
    world: bool,
    needs: Vec<Dependency>,
) -> (PathBuf, String) {
    let mut manifest = Manifest::new(slug, slug);
    manifest.version = "1.0".parse().unwrap();
    manifest.dependencies = needs;
    let mut package = Package::new(manifest);
    let record = json!({"name": slug}).as_object().unwrap().clone();
    let kind = if world { "world" } else { "lore" };
    package.records.insert(kind, "settings", record).unwrap();
    let source = dir.join(format!("{slug}-source"));
    package.write(&source).unwrap();
    let built = release::build(&source).unwrap();
    let built_at = built.write_to(&dir.join("built")).unwrap();
    let mut raw = Raw::read(&built_at).unwrap();
    raw.format = Version { major: 0, minor: 0 };
    let bytes = raw.zip_as_is().unwrap();
    let hash = hash_of_bytes(&bytes);
    std::fs::create_dir_all(packages).unwrap();
    let path = packages.join(release::file_name(slug, version_1(), &hash));
    std::fs::write(&path, bytes).unwrap();
    (path, hash)
}

pub fn version_1() -> Version {
    "1.0".parse().unwrap()
}

pub fn needs(slug: &str, hash: Option<&str>) -> Dependency {
    Dependency {
        slug: slug.into(),
        version: hash.is_none().then(version_1),
        hash: hash.map(str::to_string),
    }
}

/// Makes a Game called `name` in `root/games/<folder>` of a World `small` in the made-up major 0,
/// installed in `root/packages/`, which `STEPS` upgrades: where its World's release went.
pub fn old_game(root: &Path, folder: &str, name: &str) -> PathBuf {
    let packages = crate::packages_dir(root);
    let (world, hash) = old_release(&root.join("src"), &packages, "small", true, vec![]);
    let game = crate::Game {
        folder: crate::games_dir(root).join(folder),
        file: crate::GameFile {
            format: wanderdelve_formats::GAME_FORMAT,
            name: name.into(),
            world: "small".into(),
            packages: vec![crate::Pin {
                slug: "small".into(),
                version: version_1(),
                hash,
            }],
        },
    };
    game.write().unwrap();
    world
}
