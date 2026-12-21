//! The packages play draws from, such as stock-objects and stock-objects. A World's play draws from
//! exactly the releases its Game pins; what's drawn outside play draws from the pool, the newest
//! of each package in the data folder's `packages/` or the folder `DELVE_PACKAGES` names. What's
//! read from a set is read once, the first time play needs it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use wanderdelve_render::characters::cast::Kit;
use wanderdelve_render::objects::Catalogue;
use wanderdelve_source::PackageSet;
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

/// The pool's folder, and its set once it's read.
static POOL: Mutex<Option<(PathBuf, Arc<PackageSet>)>> = Mutex::new(None);

/// Has the pool read again when it's next asked for, as a package has been installed.
pub fn forget_pool() {
    *POOL.lock().expect("the pool's lock") = None;
}

/// The packages in folder `dir` as one set, the newest of each, read once and kept: what's drawn
/// from outside play, as a new character is.
pub fn pool(dir: &Path) -> Arc<PackageSet> {
    let mut kept = POOL.lock().expect("the pool's lock");
    if let Some((at, set)) = kept.as_ref()
        && at == dir
    {
        return set.clone();
    }
    let made = Arc::new(set(dir));
    *kept = Some((dir.to_path_buf(), made.clone()));
    made
}

/// The packages play of `source` draws from: its World's own set, exactly the releases its Game
/// pins, or else the pool in folder `dir`.
pub fn of(source: Option<&Source>, dir: &Path) -> Arc<PackageSet> {
    match source {
        Some(world) => world.set.clone(),
        None => pool(dir),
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

/// What's kept of each thing, by the set it was read from, the least recently used first.
type Kept<T> = Mutex<Vec<(Vec<PathBuf>, Arc<T>)>>;
static CATALOGUES: Kept<Catalogue> = Mutex::new(Vec::new());

/// Has the objects and images in the package in `folder` read again when they're next drawn, as
/// they've been changed there.
pub fn forget_objects(folder: &Path) {
    let has = |key: &[PathBuf]| key.iter().any(|at| at == folder);
    let mut kept = CATALOGUES.lock().expect("the packages' lock");
    kept.retain(|(key, _)| !has(key));
}

/// What `slot` keeps for set `set`, read from it by `read` the first time it's asked for; `T`'s
/// default, with a warning naming `what`, where it can't be read.
fn kept<T: Default, E: std::fmt::Display>(
    slot: &Kept<T>,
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
    kept(&CATALOGUES, set, "objects", Catalogue::read)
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

/// Reads what the world view needs first from set `set`, and keeps it, so entering a world
/// needn't wait while it's read: a phone takes seconds. For a thread of its own, before play.
pub fn read_ahead(set: &PackageSet) {
    catalogue(set);
    ground_textures(set);
    kit(set);
}

/// What characters are made from in set `set`, read once and kept; nothing, with a warning,
/// where they can't be read.
pub fn kit(set: &PackageSet) -> Arc<Kit> {
    static KEPT: Mutex<Vec<(Vec<PathBuf>, Arc<Kit>)>> = Mutex::new(Vec::new());
    kept(&KEPT, set, "characters", Kit::read)
}

/// Has `audio` play sounds and music from set `set`, as World `world` names them, listing them
/// again only when it's another set or World than the ones they're from. Whether they're ready:
/// they're listed on a thread of their own, as a phone takes most of a second, and till then
/// there's nothing to play.
pub fn hear_from(audio: &mut crate::audio::Audio, set: &PackageSet, world: Option<&str>) -> bool {
    let key = (key(set), world.map(str::to_string));
    if audio.heard_from == key {
        return true;
    }
    match &audio.listing {
        Some(listing) if listing.from == key => audio.take_listed(),
        _ => {
            let (tell, listed) = std::sync::mpsc::channel();
            let (set, world) = (set.clone(), world.map(str::to_string));
            std::thread::spawn(move || {
                let library = crate::sounds::Library::of(&set, world.as_deref());
                let _ = tell.send((library, crate::music_shelf::Shelf::of(&set)));
            });
            audio.listing = Some(crate::audio::Listing { from: key, listed });
            audio.library = Default::default();
            audio.scores = Default::default();
            false
        }
    }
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
