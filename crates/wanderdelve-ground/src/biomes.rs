//! The stock biomes' names and tags, read from the client's own list
//! (client/src/world/builtin/biomes.json), and water types (client/src/v2/water.js). Each biome's
//! first terrain is its own ground, named as the biome, then one per sub-biome,
//! "<biome>/<sub-biome>".

use serde::Deserialize;
use std::sync::LazyLock;

/// The most terrains a biome has, as plates keep them.
pub const BIOME_TERRAINS: usize = 16;

pub const WATER_TYPES: [&str; 5] = ["sea", "lake", "pond", "swamp", "river"];
pub const SEA_TYPE: u8 = 0;

#[derive(Deserialize)]
pub struct StockBiome {
    pub id: usize,
    pub name: String,
    pub tags: Vec<String>,
    #[serde(rename = "subBiomes", default)]
    pub sub_biomes: Vec<SubBiome>,
}

#[derive(Deserialize)]
pub struct SubBiome {
    pub id: usize,
    pub name: String,
}

pub struct Biomes {
    pub stock: Vec<StockBiome>,
    /// Each biome's terrains' names.
    pub terrains: Vec<Vec<String>>,
    /// Every terrain, each biome's in turn: what a tile's cells hold.
    pub names: Vec<String>,
    /// Each biome's first terrain's place in names.
    pub first: Vec<usize>,
}

pub static BIOMES: LazyLock<Biomes> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct File {
        biomes: Vec<StockBiome>,
    }
    let file: File =
        serde_json::from_str(include_str!("../../../data/stock/biomes.json")).expect("the stock biomes");
    let mut terrains = Vec::new();
    let mut names = Vec::new();
    let mut first = Vec::new();
    for (k, b) in file.biomes.iter().enumerate() {
        assert_eq!(b.id, k, "stock biome {} is out of place", b.name);
        let mut own = vec![b.name.clone()];
        for (s, sub) in b.sub_biomes.iter().enumerate() {
            assert_eq!(
                sub.id,
                s + 1,
                "stock biome {}/{} is out of place",
                b.name,
                sub.name
            );
            own.push(format!("{}/{}", b.name, sub.name));
        }
        first.push(names.len());
        names.extend(own.iter().cloned());
        terrains.push(own);
    }
    Biomes {
        stock: file.biomes,
        terrains,
        names,
        first,
    }
});

/// A terrain's name, or "" for one that isn't.
pub fn biome_name(b: u8) -> &'static str {
    BIOMES.names.get(b as usize).map(String::as_str).unwrap_or("")
}

/// The tags of the biome a terrain is part of; a sub-biome has its biome's.
pub fn biome_tags(b: u8) -> &'static [String] {
    let b = b as usize;
    if b >= BIOMES.names.len() {
        return &[];
    }
    for k in (0..BIOMES.first.len()).rev() {
        if b >= BIOMES.first[k] {
            return &BIOMES.stock[k].tags;
        }
    }
    &[]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_tags_come_from_the_list() {
        assert_eq!(biome_name(BIOMES.first[30] as u8 + 1), "dunes/rock");
        assert_eq!(biome_tags(BIOMES.first[1] as u8 + 1), ["forest"]);
    }
}
