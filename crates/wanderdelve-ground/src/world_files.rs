//! What a world in old-format world files finds among the installed packages, since it has no set
//! of its own: the biomes its grounds store (`biome_assets`), the objects its placements name
//! `built:<id>`, the themes, opening styles and hull shapes its structures name, and the cave
//! themes its networks name, each the first package's of that id. A program reading world files says where the packages are once, as it
//! starts.

use std::sync::{Arc, RwLock};

use wanderdelve_source::PackageSet;

use crate::kinds::{KindEntry, Kinds};
use crate::structures::StructureLooks;

/// Where world files' objects come from, once a program says.
#[derive(Clone)]
enum Objects {
    Packages(Arc<PackageSet>),
    Kinds(Arc<Kinds>),
}

static OBJECTS: RwLock<Option<Objects>> = RwLock::new(None);

static LOOKS: RwLock<Option<&'static StructureLooks>> = RwLock::new(None);

/// From here on, worlds in world files find their biomes and objects among `set`'s packages.
pub fn use_packages(set: &PackageSet) {
    crate::biome_assets::use_for_world_files(set);
    *OBJECTS.write().unwrap_or_else(|e| e.into_inner()) = Some(Objects::Packages(Arc::new(set.clone())));
    use_looks(StructureLooks::installed(set));
}

/// The installed packages world files find what they name among, None before a program has said.
pub(crate) fn packages() -> Option<Arc<PackageSet>> {
    match OBJECTS.read().unwrap_or_else(|e| e.into_inner()).clone() {
        Some(Objects::Packages(set)) => Some(set),
        _ => None,
    }
}

/// From here on, worlds in world files' structures wear `looks`, as fixture tests give the stock
/// data files' (`StructureLooks::of_files`).
pub fn use_looks(looks: &'static StructureLooks) {
    *LOOKS.write().unwrap_or_else(|e| e.into_inner()) = Some(looks);
}

/// The looks world files' structures wear: none before a program has said where they are.
pub(crate) fn looks() -> Option<&'static StructureLooks> {
    let looks = *LOOKS.read().unwrap_or_else(|e| e.into_inner());
    // The crate's own fixture tests stand the stock structures in world files.
    if cfg!(test) && looks.is_none() {
        return Some(stock_looks());
    }
    looks
}

/// The stock data files' looks, as fixture tests have them.
pub fn stock_looks() -> &'static StructureLooks {
    StructureLooks::of_files(
        include_str!("../../../data/stock/themes.json"),
        include_str!("../../../data/stock/hulls.json"),
    )
}

/// From here on, worlds in world files find their objects' sizes in `kinds`, by kind, as fixture
/// tests give the built-in ones (`STOCK_KINDS`).
pub fn use_kinds(kinds: &Kinds) {
    *OBJECTS.write().unwrap_or_else(|e| e.into_inner()) = Some(Objects::Kinds(Arc::new(kinds.clone())));
}

/// Object kind `kind`'s size for a world in world files, as `built:<id>` names it: the first
/// package's object of that id, or the kinds given. None for another kind, or before a program
/// has said where they are.
pub(crate) fn object(kind: &str) -> crate::Result<Option<Arc<KindEntry>>> {
    let mut objects = OBJECTS.read().unwrap_or_else(|e| e.into_inner()).clone();
    // The crate's own fixture tests stand the built-in objects in world files.
    if cfg!(test) && objects.is_none() {
        objects = Some(Objects::Kinds(Arc::new(crate::kinds::STOCK_KINDS.clone())));
    }
    match objects {
        None => Ok(None),
        Some(Objects::Kinds(kinds)) => Ok(kinds.get(kind).cloned()),
        Some(Objects::Packages(set)) => {
            let Some(id) = kind.strip_prefix("built:") else {
                return Ok(None);
            };
            for member in set.members() {
                if let Some(asset) = wanderdelve_source::assets::read_one(&member.folder, "objects", id)? {
                    let entry: KindEntry = serde_json::from_slice(&asset.bytes)
                        .map_err(|e| crate::Error::new(format!("object {}:{id}: {e}", member.slug())))?;
                    return Ok(Some(Arc::new(entry)));
                }
            }
            Ok(None)
        }
    }
}
