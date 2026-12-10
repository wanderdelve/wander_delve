//! The packages play draws from, such as stock-objects and stock-trees: each a folder in the data
//! folder's `packages/`, or in the folder `DELVE_PACKAGES` names. Their object definitions are read
//! once, the first time play needs them, and a world's own are laid over them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use wanderdelve_render::characters::cast::Kit;
use wanderdelve_render::objects::Catalogue;
use wanderdelve_source::PackageSet;
use wanderdelve_world::files::Files;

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

/// What `slot` keeps for folder `dir`, read from its packages by `read` the first time it's
/// asked for there; `T`'s default, with a warning naming `what`, where it can't be read.
fn kept<T: Default, E: std::fmt::Display>(
    slot: &Mutex<Option<(PathBuf, Arc<T>)>>,
    dir: &Path,
    what: &str,
    read: impl FnOnce(&PackageSet) -> Result<T, E>,
) -> Arc<T> {
    let mut kept = slot.lock().expect("the packages' lock");
    if let Some((at, value)) = kept.as_ref()
        && at == dir
    {
        return value.clone();
    }
    let value = Arc::new(read(&set(dir)).unwrap_or_else(|e| {
        tracing::warn!("couldn't read the {what} in {}: {e}", dir.display());
        T::default()
    }));
    *kept = Some((dir.to_path_buf(), value.clone()));
    value
}

/// The object definitions in the packages in folder `dir`, read once and kept; none, with a
/// warning, where they can't be read.
pub fn catalogue(dir: &Path) -> Arc<Catalogue> {
    static KEPT: Mutex<Option<(PathBuf, Arc<Catalogue>)>> = Mutex::new(None);
    kept(&KEPT, dir, "packages", Catalogue::read)
}

/// What characters are made from in the packages in folder `dir`, read once and kept; nothing,
/// with a warning, where they can't be read.
pub fn kit(dir: &Path) -> Arc<Kit> {
    static KEPT: Mutex<Option<(PathBuf, Arc<Kit>)>> = Mutex::new(None);
    kept(&KEPT, dir, "characters", Kit::read)
}

/// The object definitions in the packages in folder `dir`, with world `files`' own in place of
/// theirs; the packages' alone, with a warning, where the world's can't be read.
pub fn catalogue_with(dir: &Path, files: Option<&Files>) -> Arc<Catalogue> {
    let packages = catalogue(dir);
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
