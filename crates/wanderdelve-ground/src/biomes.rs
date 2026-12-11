//! Biomes, as a table the ground hands out: each biome's definition (`schema/biomes.schema.json`),
//! and its terrains, its own ground named as the biome and one per sub-biome,
//! "<biome>/<sub-biome>". Cells store a terrain as a code, the biome's number times
//! BIOME_TERRAINS plus its sub-biome; the ground gives drawing each cell's place among the table's
//! terrains instead. And water types (client/src/v2/water.js).

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Deserialize;

/// The most terrains a biome has, as cells keep them.
pub const BIOME_TERRAINS: usize = 16;

pub const WATER_TYPES: [&str; 5] = ["sea", "lake", "pond", "swamp", "river"];
pub const SEA_TYPE: u8 = 0;

/// A biome: its name and tags, its sub-biomes, how its water looks, and its whole definition, which
/// drawing reads its looks and clutter from.
#[derive(Debug, Clone)]
pub struct Biome {
    pub name: String,
    /// What cells store it by.
    pub number: usize,
    pub tags: Vec<String>,
    pub sub_biomes: Vec<SubBiome>,
    /// How its water looks over its water type's, or None where it's the type's own.
    pub water: Option<BiomeWater>,
    pub definition: serde_json::Value,
}

/// How a biome's water looks, over how its type does: only its look, so a character wades
/// through frozen water or lava as through any other.
#[derive(Deserialize, Debug, Clone, Default, PartialEq)]
pub struct BiomeWater {
    /// `#rrggbb`.
    pub color: Option<String>,
    pub opacity: Option<f32>,
    /// How far its ripples and foam are stilled, 1 for frozen flat.
    pub still: Option<f32>,
    /// A colour it gives off, `#rrggbb`.
    pub emissive: Option<String>,
    /// Drawn as molten rock.
    #[serde(default)]
    pub lava: bool,
}

#[derive(Deserialize, Debug, Clone)]
pub struct SubBiome {
    pub id: usize,
    pub name: String,
}

/// The parts of a definition the ground reads.
#[derive(Deserialize)]
struct Definition {
    name: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(rename = "subBiomes", default)]
    sub_biomes: Vec<SubBiome>,
    #[serde(default)]
    water: Option<BiomeWater>,
}

/// One terrain: the biome it's part of, by its place in the table, and its place in the biome's,
/// 0 for the biome's own ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Terrain {
    pub biome: usize,
    pub sub: usize,
}

/// A table of biomes and their terrains.
#[derive(Debug, Clone, Default)]
pub struct Biomes {
    pub biomes: Vec<Biome>,
    /// Every terrain, each biome's in turn.
    pub terrains: Vec<Terrain>,
    /// Each biome's first terrain's place in terrains.
    pub first: Vec<usize>,
    /// Each terrain's place, by its code.
    by_code: HashMap<u16, u16>,
    derived: Derived,
}

/// What's been worked out from a table, by name.
#[derive(Clone, Default)]
struct Derived(Arc<Mutex<HashMap<&'static str, Arc<dyn Any + Send + Sync>>>>);

impl std::fmt::Debug for Derived {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Derived")
    }
}

impl Biomes {
    /// The table of `definitions`, each with the number cells store it by.
    pub fn of(definitions: Vec<(usize, serde_json::Value)>) -> Result<Biomes, String> {
        let mut out = Biomes::default();
        for (number, definition) in definitions {
            let d: Definition =
                serde_json::from_value(definition.clone()).map_err(|e| format!("a biome: {e}"))?;
            let b = out.biomes.len();
            out.first.push(out.terrains.len());
            for sub in 0..=d.sub_biomes.len() {
                let code = u16::try_from(number * BIOME_TERRAINS + sub).ok();
                if let Some(code) = code {
                    out.by_code.insert(code, out.terrains.len() as u16);
                }
                out.terrains.push(Terrain { biome: b, sub });
            }
            out.biomes.push(Biome {
                name: d.name,
                number,
                tags: d.tags,
                sub_biomes: d.sub_biomes,
                water: d.water,
                definition,
            });
        }
        Ok(out)
    }

    /// What `make` works out from the table, kept under `name` the first time it's asked for.
    pub fn derived<T: Any + Send + Sync>(
        &self,
        name: &'static str,
        make: impl FnOnce(&Biomes) -> T,
    ) -> Arc<T> {
        let mut kept = self.derived.0.lock().expect("a biome table's derived data");
        if let Some(found) = kept.get(name).and_then(|d| d.clone().downcast::<T>().ok()) {
            return found;
        }
        let made = Arc::new(make(self));
        kept.insert(name, made.clone());
        made
    }

    /// The stock biomes, in the order the fixture World's Land lists them, from the stock-biomes
    /// package's copy in testdata: for tests, where the source tree is.
    #[cfg(any(test, feature = "testing"))]
    pub fn stock() -> Arc<Biomes> {
        STOCK.clone()
    }

    /// The place among the terrains of the terrain cells store as `code`: plains, the first, for
    /// one the table hasn't, or its biome's own ground for a sub-biome it hasn't.
    pub fn place(&self, code: u16) -> u16 {
        if let Some(&t) = self.by_code.get(&code) {
            return t;
        }
        let own = code - code % BIOME_TERRAINS as u16;
        self.by_code.get(&own).copied().unwrap_or(0)
    }

    /// The biome a terrain is part of, by its place.
    pub fn biome(&self, terrain: u16) -> Option<&Biome> {
        let t = self.terrains.get(usize::from(terrain))?;
        self.biomes.get(t.biome)
    }

    /// A terrain's name, or "" for one that isn't.
    pub fn name(&self, terrain: u16) -> String {
        let Some(t) = self.terrains.get(usize::from(terrain)) else {
            return String::new();
        };
        let biome = &self.biomes[t.biome];
        match t.sub.checked_sub(1).and_then(|s| biome.sub_biomes.get(s)) {
            Some(sub) => format!("{}/{}", biome.name, sub.name),
            None => biome.name.clone(),
        }
    }

    /// The tags of the biome a terrain is part of; a sub-biome has its biome's.
    pub fn tags(&self, terrain: u16) -> &[String] {
        self.biome(terrain).map_or(&[], |b| &b.tags)
    }

    /// How water looks in the biome a terrain is part of, where it's not its type's own look.
    pub fn water(&self, terrain: u16) -> Option<&BiomeWater> {
        self.biome(terrain)?.water.as_ref()
    }
}

#[cfg(any(test, feature = "testing"))]
static STOCK: std::sync::LazyLock<Arc<Biomes>> = std::sync::LazyLock::new(|| {
    use wanderdelve_source::assets::Assets;
    use wanderdelve_source::files::Folder;
    let packages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/packages");
    let folder = Folder::open(&packages.join("stock-biomes")).expect("the stock-biomes test copy");
    let assets = Assets::read_kinds(&folder, &[crate::biome_assets::KIND]).expect("its biomes");
    let all = crate::biome_assets::package_biomes("stock-biomes", &assets).expect("its biomes read");
    #[derive(Deserialize)]
    struct Listed {
        biomes: Vec<Option<String>>,
    }
    let listed = std::fs::read(packages.join("fixture-world/lands/main/biomes.json")).expect("its list");
    let listed: Listed = serde_json::from_slice(&listed).expect("its list reads");
    Arc::new(crate::biome_assets::palette_biomes(&listed.biomes, "stock-biomes", &all).0)
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tags_and_water_come_from_the_table() {
        let b = Biomes::stock();
        let (dunes, forest, volcanic) = (b.first[30] as u16, b.first[1] as u16, b.first[26] as u16);
        assert_eq!(b.name(dunes + 1), "dunes/rock");
        assert_eq!(b.tags(forest + 1), ["forest"]);
        assert_eq!(b.water(0), None);
        let lava = b.water(volcanic + 1).unwrap();
        assert!(lava.lava && lava.color.as_deref() == Some("#c8440c"));
        assert_eq!(b.name(9999), "");
    }

    #[test]
    fn a_code_finds_its_terrain_or_falls_back_to_its_biome_then_plains() {
        let b = Biomes::stock();
        assert_eq!(b.place(30 * 16 + 1), b.first[30] as u16 + 1);
        assert_eq!(b.place(30 * 16 + 15), b.first[30] as u16, "a sub-biome it hasn't");
        assert_eq!(b.place(2000 * 16), 0, "a biome it hasn't");
    }
}
