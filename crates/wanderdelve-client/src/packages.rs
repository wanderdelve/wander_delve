//! The packages play draws from, such as stock-objects and stock-trees: each a folder in the data
//! folder's `packages/`, or in the folder `DELVE_PACKAGES` names. Their object definitions are read
//! once, the first time play needs them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use wanderdelve_render::objects::Catalogue;

/// Where the packages are: `DELVE_PACKAGES`, or else `installed`.
pub fn folder(installed: &Path) -> PathBuf {
    std::env::var_os("DELVE_PACKAGES").map_or_else(|| installed.to_path_buf(), PathBuf::from)
}

/// The object definitions in the packages in folder `dir`, read once and kept; none, with a
/// warning, where they can't be read.
pub fn catalogue(dir: &Path) -> Arc<Catalogue> {
    static KEPT: Mutex<Option<(PathBuf, Arc<Catalogue>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().expect("the catalogue's lock");
    if let Some((at, catalogue)) = kept.as_ref()
        && at == dir
    {
        return catalogue.clone();
    }
    let catalogue = Catalogue::read(&Catalogue::in_folder(dir)).unwrap_or_else(|e| {
        eprintln!("couldn't read the packages in {}: {e}", dir.display());
        Catalogue::default()
    });
    let catalogue = Arc::new(catalogue);
    *kept = Some((dir.to_path_buf(), catalogue.clone()));
    catalogue
}
