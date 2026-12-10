//! The packages play draws from, such as stock-objects and stock-trees. A package World's play
//! draws from exactly the releases its Game pins; a world in world files draws from the pool, the
//! newest of each package in the data folder's `packages/` or the folder `DELVE_PACKAGES` names.
//! What's read from a set is read once, the first time play needs it, and a world's own objects
//! are laid over the packages'.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use wanderdelve_render::characters::cast::Kit;
use wanderdelve_render::objects::Catalogue;
use wanderdelve_source::PackageSet;
use wanderdelve_world::files::Files;
use wanderdelve_world::source::Source;

/// Where the packages are: `DELVE_PACKAGES`, or else `installed`.
pub fn folder(installed: &Path) -> PathBuf {
    std::env::var_os("DELVE_PACKAGES").map_or_else(|| installed.to_path_buf(), PathBuf::from)
}

/// The packages in folder `dir` as a set, their manifests read and checked; none, with a warning,
/// where they don't read or go together.
pub fn set(dir: &Path) -> PackageSet {
    PackageSet::in_folder(dir).unwrap_or_else(|e| {
        tracing::warn!("the packages in {} don't go together: {e}", dir.display());
        PackageSet::default()
    })
}

/// The packages in folder `dir` as one set, the newest of each, read once and kept: what's drawn
/// from where play has no set of its own, as a world in world files hasn't. Its biomes are those
/// world files store.
pub fn pool(dir: &Path) -> Arc<PackageSet> {
    static KEPT: Mutex<Option<(PathBuf, Arc<PackageSet>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().expect("the pool's lock");
    if let Some((at, set)) = kept.as_ref()
        && at == dir
    {
        return set.clone();
    }
    let made = Arc::new(set(dir));
    wanderdelve_ground::biome_assets::use_for_world_files(&made);
    *kept = Some((dir.to_path_buf(), made.clone()));
    made
}

/// The packages play of `source` draws from: a package World's own set, exactly the releases its
/// Game pins, or else the pool in folder `dir`.
pub fn of(source: Option<&Source>, dir: &Path) -> Arc<PackageSet> {
    match source {
        Some(Source::Package(world)) => world.set.clone(),
        _ => pool(dir),
    }
}

/// What a set is known by: its packages' folders, in order.
fn key(set: &PackageSet) -> Vec<PathBuf> {
    set.members()
        .iter()
        .map(|m| m.folder.root().to_path_buf())
        .collect()
}

/// How many sets' worth `kept` holds of each thing, the least recently used going first.
const KEPT_SETS: usize = 4;

/// What `slot` keeps for set `set`, read from it by `read` the first time it's asked for; `T`'s
/// default, with a warning naming `what`, where it can't be read.
fn kept<T: Default, E: std::fmt::Display>(
    slot: &Mutex<Vec<(Vec<PathBuf>, Arc<T>)>>,
    set: &PackageSet,
    what: &str,
    read: impl FnOnce(&PackageSet) -> Result<T, E>,
) -> Arc<T> {
    let key = key(set);
    let mut kept = slot.lock().expect("the packages' lock");
    if let Some(at) = kept.iter().position(|(k, _)| *k == key) {
        let hit = kept.remove(at);
        let value = hit.1.clone();
        kept.push(hit);
        return value;
    }
    let value = Arc::new(read(set).unwrap_or_else(|e| {
        tracing::warn!("couldn't read the {what} in the packages: {e}");
        T::default()
    }));
    if kept.len() == KEPT_SETS {
        kept.remove(0);
    }
    kept.push((key, value.clone()));
    value
}

/// The object definitions in set `set`, read once and kept; none, with a warning, where they
/// can't be read.
pub fn catalogue(set: &PackageSet) -> Arc<Catalogue> {
    static KEPT: Mutex<Vec<(Vec<PathBuf>, Arc<Catalogue>)>> = Mutex::new(Vec::new());
    kept(&KEPT, set, "objects", Catalogue::read)
}

/// Ground paint's textures in set `set`, read once and kept; none, with a warning, where they
/// can't be read.
pub fn ground_textures(set: &PackageSet) -> Arc<wanderdelve_render::ground::textures::GroundTextures> {
    static KEPT: Mutex<
        Vec<(
            Vec<PathBuf>,
            Arc<wanderdelve_render::ground::textures::GroundTextures>,
        )>,
    > = Mutex::new(Vec::new());
    kept(
        &KEPT,
        set,
        "ground textures",
        wanderdelve_render::ground::textures::GroundTextures::read,
    )
}

/// What characters are made from in set `set`, read once and kept; nothing, with a warning,
/// where they can't be read.
pub fn kit(set: &PackageSet) -> Arc<Kit> {
    static KEPT: Mutex<Vec<(Vec<PathBuf>, Arc<Kit>)>> = Mutex::new(Vec::new());
    kept(&KEPT, set, "characters", Kit::read)
}

/// The object definitions in set `set`, with world `files`' own in place of theirs; the
/// packages' alone, with a warning, where the world's can't be read.
pub fn catalogue_with(set: &PackageSet, files: Option<&Files>) -> Arc<Catalogue> {
    let packages = catalogue(set);
    let Some(files) = files else {
        return packages;
    };
    match packages.with_world(files) {
        Ok(both) => Arc::new(both),
        Err(e) => {
            tracing::warn!("couldn't read the world's own objects: {e}");
            packages
        }
    }
}

/// Has `audio` play sounds and music from set `set`, reading them again only when it's another
/// set than the one they're from.
pub fn hear_from(audio: &mut crate::audio::Audio, set: &PackageSet) {
    let key = key(set);
    if audio.heard_from == key {
        return;
    }
    audio.library = crate::sounds::Library::of(set);
    audio.scores = crate::music_shelf::Shelf::of(set);
    tracing::info!(
        sounds = audio.library.len(),
        scores = audio.scores.len(),
        packages = key.len(),
        "sounds and music"
    );
    audio.heard_from = key;
}

/// The World a server runs as a Game, read from its releases installed in `installed`: exactly
/// the packages the server says it runs, as a set. None where it isn't a Game's, or isn't
/// installed whole here.
pub fn served(status: &wanderdelve_protocol::status::Status, installed: &Path) -> Option<Source> {
    if !status.world.release {
        return None;
    }
    let installed = wanderdelve_game::installed::Packages::new(installed);
    let paths: Option<Vec<PathBuf>> = status
        .packages
        .iter()
        .map(|p| installed.by_hash(&p.hash).map(|i| i.path))
        .collect();
    let world = installed.by_hash(&status.world.hash)?.manifest.slug;
    let read = PackageSet::open(&paths?).and_then(|set| Source::package(Arc::new(set), &world));
    read.inspect_err(|e| tracing::warn!("couldn't read the packages {} runs: {e}", status.name))
        .ok()
}
