//! A package's source, whole: its manifest, its own records, its assets, its Lands and its dungeons.

use crate::Error;
use crate::assets::Assets;
use crate::dungeon::{DUNGEONS, Dungeon};
use crate::files::Folder;
use crate::land::Land;
use crate::manifest::Manifest;
use crate::records::{Records, is_word};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub manifest: Manifest,
    pub records: Records,
    pub assets: Assets,
    /// Its Lands, by key.
    pub lands: BTreeMap<String, Land>,
    /// Its dungeons, by id.
    pub dungeons: BTreeMap<String, Dungeon>,
}

impl Package {
    pub fn new(manifest: Manifest) -> Self {
        Package {
            manifest,
            records: Records::default(),
            assets: Assets::default(),
            lands: BTreeMap::new(),
            dungeons: BTreeMap::new(),
        }
    }

    /// Whether it's a World: whether it holds a `world` record.
    pub fn is_world(&self) -> bool {
        self.records.of(crate::manifest::WORLD).next().is_some()
    }

    /// The package in folder `path`.
    pub fn read(path: &Path) -> Result<Self, Error> {
        let folder = Folder::open(path)?;
        let manifest = Manifest::read(&folder)?;
        let records = Records::read(&folder, "records")?;
        let assets = Assets::read(&folder)?;
        let mut lands = BTreeMap::new();
        for key in folder.folders("lands")? {
            if !is_word(&key) {
                return Err(Error::Name(format!("lands/{key}")));
            }
            lands.insert(key.clone(), Land::read(&folder, &key)?);
        }
        let mut dungeons = BTreeMap::new();
        for id in folder.folders(DUNGEONS)? {
            dungeons.insert(id.clone(), Dungeon::read(&folder, &id)?);
        }
        Ok(Package {
            manifest,
            records,
            assets,
            lands,
            dungeons,
        })
    }

    /// Writes the package to folder `path`, making it if it isn't there: what changed since it was
    /// read or written. A Land or dungeon it no longer has is taken away.
    pub fn write(&mut self, path: &Path) -> Result<(), Error> {
        let folder = Folder::create(path)?;
        self.manifest.write(&folder)?;
        self.records.write(&folder, "records")?;
        self.assets.write(&folder)?;
        for key in folder.folders("lands")? {
            if !self.lands.contains_key(&key) {
                folder.remove_folder(&format!("lands/{key}"))?;
            }
        }
        for (key, land) in &mut self.lands {
            if land.key != *key {
                return Err(Error::Invalid(
                    format!("lands/{key}"),
                    format!("holds Land {}", land.key),
                ));
            }
            land.write(&folder)?;
        }
        for id in folder.folders(DUNGEONS)? {
            if !self.dungeons.contains_key(&id) {
                folder.remove_folder(&format!("{DUNGEONS}/{id}"))?;
            }
        }
        for (id, dungeon) in &mut self.dungeons {
            if dungeon.id != *id {
                return Err(Error::Invalid(
                    format!("{DUNGEONS}/{id}"),
                    format!("holds dungeon {}", dungeon.id),
                ));
            }
            dungeon.write(&folder)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Chunk;
    use serde_json::json;

    #[test]
    fn round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Package::new(Manifest::new("testbed", "Testbed"));
        let record = json!({"id": "a", "title": "Lore"}).as_object().unwrap().clone();
        p.records.insert("lore", "a", record.clone()).unwrap();
        let mut land = Land::new("verdant").unwrap();
        land.records.insert("spawns", "s1", record).unwrap();
        land.ground.insert(0, 0, Chunk::flat(4));
        land.placements
            .add(crate::placements::Placement::new("tree", 10.0, 10.0))
            .unwrap();
        p.lands.insert("verdant".to_string(), land);
        p.write(dir.path()).unwrap();
        let mut back = Package::read(dir.path()).unwrap();
        assert_eq!(back.manifest, p.manifest);
        assert_eq!(back.records, p.records);
        assert_eq!(back.lands["verdant"].records, p.lands["verdant"].records);
        assert_eq!(back.lands["verdant"].ground.chunk(0, 0), Some(&Chunk::flat(4)));
        assert_eq!(back.lands["verdant"].placements.len(), 1);

        back.lands.clear();
        back.write(dir.path()).unwrap();
        let again = Package::read(dir.path()).unwrap();
        assert!(again.lands.is_empty());
    }

    #[test]
    fn dungeons_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Package::new(Manifest::new("testbed", "Testbed"));
        let map = |v: serde_json::Value| v.as_object().unwrap().clone();
        let mut dungeon = Dungeon::new("cellar").unwrap();
        dungeon.settings = map(json!({"name": "The Cellar", "players": 1}));
        dungeon
            .records
            .insert("spawns", "s1", map(json!({"id": "s1"})))
            .unwrap();
        dungeon
            .placements
            .add(crate::placements::Placement::new("crate", -10.0, 10.0))
            .unwrap();
        p.dungeons.insert("cellar".to_string(), dungeon);
        p.write(dir.path()).unwrap();
        let mut back = Package::read(dir.path()).unwrap();
        let cellar = &back.dungeons["cellar"];
        assert_eq!(cellar.settings["name"], "The Cellar");
        assert_eq!(cellar.records, p.dungeons["cellar"].records);
        assert_eq!(cellar.placements.len(), 1);
        assert!(back.lands.is_empty(), "a dungeon isn't a Land");

        back.dungeons.clear();
        back.write(dir.path()).unwrap();
        assert!(Package::read(dir.path()).unwrap().dungeons.is_empty());
    }

    #[test]
    fn a_dungeon_under_another_id_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Package::new(Manifest::new("x", "X"));
        p.dungeons.insert("a".to_string(), Dungeon::new("b").unwrap());
        assert!(matches!(p.write(dir.path()), Err(Error::Invalid(..))));
    }

    #[test]
    fn a_land_under_another_key_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Package::new(Manifest::new("x", "X"));
        p.lands.insert("a".to_string(), Land::new("b").unwrap());
        assert!(matches!(p.write(dir.path()), Err(Error::Invalid(..))));
        assert!(matches!(
            Package::read(&dir.path().join("nowhere")),
            Err(Error::Io(..))
        ));
    }
}
