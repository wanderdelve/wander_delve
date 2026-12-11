//! Kinds: the sizes of built objects, which the game server can't work out from their pieces. A
//! package's object definitions keep theirs, and a world in world files keeps its own in
//! objects/kinds.json, which /create and delvedit write as its objects change (client/src/world/
//! objects.js kindsText). The Go server's stock-kinds.json is kept for fixture tests.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, OnceLock};

use serde::Deserialize;

use crate::own::own_roll;
use crate::solids::{ObjectSolid, SolidRecipe};
use crate::things::Footprint;
use crate::{Error, Result};

/// What a copy's size is picked with, apart from what else is picked by where it stands.
const SIZE_SALT: u32 = 0x3c6ef372;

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
    /// The least and most each copy's size is times its placement's, picked by where it stands.
    pub size: Option<[f64; 2]>,
    /// The solid its recipe gives, worked out the first time it's asked for.
    #[serde(skip)]
    worked: OnceLock<Option<Arc<ObjectSolid>>>,
}

impl KindEntry {
    /// Whether you see through it: blocks_sight is false.
    pub fn seen(&self) -> bool {
        self.blocks_sight == Some(false)
    }

    /// How much bigger a copy standing at (x, z) is than its placement says: somewhere in its
    /// size range, picked by where it stands, or 1 for a kind without one.
    pub fn size_at(&self, x: f64, z: f64) -> f64 {
        self.size.map_or(1.0, |[least, most]| {
            least + (most - least) * own_roll(x, z, SIZE_SALT)
        })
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

/// The built-in objects' kinds, by type, such as "built:b001devo": the stock objects as fixture
/// tests stand them in world files (`world_files::use_kinds`). The game finds them in packages.
pub static STOCK_KINDS: LazyLock<Kinds> =
    LazyLock::new(|| read_kinds_file(include_bytes!("../../../data/stock/kinds.json")).expect("stock kinds"));

#[cfg(test)]
mod tests {
    use super::*;

    /// Every stock kind's solid comes out of its recipe, the way the client's does.
    #[test]
    fn stock_solids() {
        let set = wanderdelve_source::testing::fixture_set();
        let mut parts = 0;
        for slug in ["stock-objects", "stock-trees"] {
            let member = set.get(slug).unwrap();
            let assets =
                wanderdelve_source::assets::Assets::read_kinds(&member.folder, &["objects"]).unwrap();
            for (id, asset) in assets.of("objects") {
                let entry: KindEntry = serde_json::from_slice(&asset.bytes).unwrap();
                let Some(solid) = entry.solid() else {
                    continue;
                };
                assert!(solid.planes_finite(), "{id} has a plane that isn't a number");
                parts += solid.part_count();
            }
        }
        assert!(parts >= 1000, "only {parts} parts");
    }

    /// A kind's size range scales each copy by where it stands: its footprint, height and solid.
    #[test]
    fn a_kinds_size_range_scales_each_copy_by_where_it_stands() {
        use crate::testworld::{Object, fixture, ground_with, height_at_fixture, own_kind, place};
        let mut world = fixture();
        for (kind, size) in [("ranged", Some([2.0, 3.0])), ("steady", None)] {
            own_kind(
                &mut world,
                kind,
                serde_json::json!({"footprint": {"rect": [1.0, 1.0]}, "height": 2.0, "size": size}),
            );
        }
        let spots: Vec<(f64, f64)> = (0..6).map(|i| (400.0 + 7.3 * f64::from(i), 420.0)).collect();
        let objects: Vec<Object> = ["built:ranged", "built:steady"]
            .iter()
            .flat_map(|kind| {
                spots.iter().map(move |&(x, z)| Object {
                    kind: kind.to_string(),
                    x,
                    z: if *kind == "built:steady" { z + 20.0 } else { z },
                    y: Some(height_at_fixture(x, z)),
                    scale: 0.5,
                    ..Default::default()
                })
            })
            .collect();
        place(&mut world, &objects);
        let (_dir, ground) = ground_with(&mut world);
        let things = |kind: &str| -> Vec<(f64, f64)> {
            let mut out: Vec<(f64, f64)> = ground
                .things_between(420.0, 430.0, 60.0, -1000.0, 1000.0)
                .unwrap()
                .iter()
                .filter(|t| t.kind == kind)
                .map(|t| (t.scale, t.height))
                .collect();
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            out
        };
        let ranged = things("built:ranged");
        assert_eq!(ranged.len(), spots.len());
        for (scale, height) in &ranged {
            assert!((1.0..=1.5).contains(scale), "{scale}: 0.5 times 2 to 3");
            assert!((height - 2.0 * scale).abs() < 1e-9);
        }
        assert!(ranged.first() != ranged.last(), "copies differ");
        assert_eq!(things("built:ranged"), ranged, "steady from one read to the next");
        assert!(
            things("built:steady").iter().all(|(s, _)| *s == 0.5),
            "as placed without one"
        );
    }
}
