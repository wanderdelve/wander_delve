//! Kinds: the sizes of built objects, which the game server can't work out from their pieces. The
//! built-in ones are in the Go server's stock-kinds.json, which script/stock-kinds.mjs writes, and a
//! world keeps its own in objects/kinds.json, which /create and delvedit write as its objects change
//! (client/src/world/objects.js kindsText).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, OnceLock};

use serde::Deserialize;

use crate::solids::{ObjectSolid, SolidRecipe};
use crate::things::Footprint;
use crate::{Error, Result};

/// Where a world keeps its own objects' sizes.
pub const KINDS_PATH: &str = "objects/kinds.json";

/// A kind's footprint and height at scale 1, blocks_sight false for one you see through, and its
/// solid's recipe, None in an older kinds file.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KindEntry {
    #[serde(default)]
    pub footprint: Footprint,
    #[serde(default)]
    pub height: f64,
    pub blocks_sight: Option<bool>,
    pub solid: Option<SolidRecipe>,
    /// The solid its recipe gives, worked out the first time it's asked for.
    #[serde(skip)]
    worked: OnceLock<Option<Arc<ObjectSolid>>>,
}

impl KindEntry {
    /// Whether you see through it: blocks_sight is false.
    pub fn seen(&self) -> bool {
        self.blocks_sight == Some(false)
    }

    /// The solid its recipe gives, None for one without.
    pub fn solid(&self) -> Option<Arc<ObjectSolid>> {
        self.worked
            .get_or_init(|| self.solid.as_ref().map(|r| Arc::new(ObjectSolid::from_recipe(r))))
            .clone()
    }
}

pub type Kinds = HashMap<String, Arc<KindEntry>>;

/// Reads a kinds file's kinds, by type.
pub fn read_kinds_file(data: &[u8]) -> Result<Kinds> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        kinds: HashMap<String, KindEntry>,
    }
    let file: File = serde_json::from_slice(data).map_err(|e| Error::new(format!("a kinds file: {e}")))?;
    Ok(file.kinds.into_iter().map(|(k, v)| (k, Arc::new(v))).collect())
}

/// The built-in objects' kinds, by type, such as "built:b001devo".
pub static STOCK_KINDS: LazyLock<Kinds> =
    LazyLock::new(|| read_kinds_file(include_bytes!("../../../data/stock/kinds.json")).expect("stock kinds"));

#[cfg(test)]
mod tests {
    use super::*;

    /// Every stock kind's solid comes out of its recipe, the way the client's does.
    #[test]
    fn stock_solids() {
        let mut parts = 0;
        for (kind, entry) in STOCK_KINDS.iter() {
            let solid = entry.solid().unwrap_or_else(|| panic!("{kind} has no solid"));
            assert!(solid.planes_finite(), "{kind} has a plane that isn't a number");
            parts += solid.part_count();
        }
        assert!(parts >= 10000, "only {parts} parts");
    }
}
