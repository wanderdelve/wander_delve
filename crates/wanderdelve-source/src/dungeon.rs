//! A dungeon in a package's source, `dungeons/<id>/`: a small space of its own that borrows the
//! outside of the Land it stands in. It keeps its settings, its records (what's placed in it) and
//! the trees and objects placed in it.

use serde_json::{Map, Value};

use crate::files::Folder;
use crate::placements::Placements;
use crate::records::{Records, is_word};
use crate::{Error, pretty};

/// The folder a package's dungeons are in.
pub const DUNGEONS: &str = "dungeons";

/// A dungeon: its id (its folder's name), settings, records and placements.
#[derive(Debug, Clone, PartialEq)]
pub struct Dungeon {
    pub id: String,
    pub settings: Map<String, Value>,
    pub records: Records,
    pub placements: Placements,
}

impl Dungeon {
    pub fn new(id: &str) -> Result<Self, Error> {
        if !is_word(id) {
            return Err(Error::Name(format!("{DUNGEONS}/{id}")));
        }
        Ok(Dungeon {
            id: id.to_string(),
            settings: Map::new(),
            records: Records::default(),
            placements: Placements::default(),
        })
    }

    /// Dungeon `id` of the package in `folder`.
    pub fn read(folder: &Folder, id: &str) -> Result<Self, Error> {
        let mut dungeon = Dungeon::read_records(folder, id)?;
        dungeon.placements = Placements::read(folder, &format!("{DUNGEONS}/{id}/placements"))?;
        Ok(dungeon)
    }

    /// Dungeon `id` of the package in `folder`, its settings and records alone, leaving its
    /// placements unread.
    pub fn read_records(folder: &Folder, id: &str) -> Result<Self, Error> {
        let mut dungeon = Dungeon::new(id)?;
        dungeon.settings = Dungeon::settings(folder, id)?;
        dungeon.records = Records::read(folder, &format!("{DUNGEONS}/{id}/records"))?;
        Ok(dungeon)
    }

    /// Dungeon `id`'s settings, `dungeon.json`, which it has to have.
    pub fn settings(folder: &Folder, id: &str) -> Result<Map<String, Value>, Error> {
        let path = format!("{DUNGEONS}/{id}/dungeon.json");
        if let Some(contents) = folder.release_contents() {
            return contents?
                .dungeon_settings(id)
                .ok_or_else(|| Error::Invalid(path, "isn't there".to_string()));
        }
        let Some(bytes) = folder.read(&path)? else {
            return Err(Error::Invalid(path, "isn't there".to_string()));
        };
        match serde_json::from_slice(&bytes).map_err(|e| Error::Json(path.clone(), e))? {
            Value::Object(settings) => Ok(settings),
            _ => Err(Error::Invalid(path, "isn't a JSON object".to_string())),
        }
    }

    /// Writes the dungeon's settings, records and placements where they changed.
    pub fn write(&mut self, folder: &Folder) -> Result<(), Error> {
        let dir = format!("{DUNGEONS}/{}", self.id);
        let path = format!("{dir}/dungeon.json");
        let settings = pretty(&Value::Object(self.settings.clone()));
        if folder.read(&path)?.as_deref() != Some(&settings[..]) {
            folder.write(&path, &settings)?;
        }
        self.records.write(folder, &format!("{dir}/records"))?;
        self.placements.write(folder, &format!("{dir}/placements"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dungeon_needs_its_settings() {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        assert!(matches!(Dungeon::read(&f, "cellar"), Err(Error::Invalid(..))));
        f.write("dungeons/cellar/dungeon.json", b"[]").unwrap();
        assert!(matches!(Dungeon::read(&f, "cellar"), Err(Error::Invalid(..))));
        f.write("dungeons/cellar/dungeon.json", b"{").unwrap();
        assert!(matches!(Dungeon::read(&f, "cellar"), Err(Error::Json(..))));
        f.write("dungeons/cellar/dungeon.json", b"{}").unwrap();
        assert_eq!(
            Dungeon::read(&f, "cellar").unwrap(),
            Dungeon::new("cellar").unwrap()
        );
    }

    #[test]
    fn an_id_that_isnt_a_plain_word_is_refused() {
        for bad in ["", "Cellar", "a/b", "..", "my cellar"] {
            assert!(matches!(Dungeon::new(bad), Err(Error::Name(_))), "{bad}");
        }
    }
}
