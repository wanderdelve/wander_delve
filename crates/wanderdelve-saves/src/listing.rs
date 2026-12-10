//! Reading a save file without changing it, for the app's Play screen to list characters while
//! no server runs.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, params};

use crate::{Error, MIGRATIONS, Result};

/// A save file open to read only. It never migrates, so it reads files from older servers as
/// they are, and refuses ones from newer servers.
pub struct ReadOnly {
    conn: Connection,
}

/// A character as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: i64,
    pub origin: Option<String>,
    pub class: Option<String>,
    pub specialization: Option<String>,
    pub level: i64,
}

impl ReadOnly {
    /// Opens the save file at `path`, which must exist.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let have: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let have = usize::try_from(have).unwrap_or(usize::MAX);
        if have > MIGRATIONS.len() {
            return Err(Error::Newer {
                have,
                know: MIGRATIONS.len(),
            });
        }
        Ok(ReadOnly { conn })
    }

    /// The characters of the account with this handle, whatever its case, highest level first.
    pub fn characters_of(&self, handle: &str) -> Result<Vec<Listed>> {
        characters_of(&self.conn, handle)
    }
}

/// The characters of the account with this handle, whatever its case, highest level first,
/// leaving out deleted ones and those of a deleted player.
pub(crate) fn characters_of(conn: &Connection, handle: &str) -> Result<Vec<Listed>> {
    // A file from before deleting was kept has nothing deleted.
    let deletes: bool = conn.query_row(
        "SELECT count(*) > 0 FROM pragma_table_info('characters') WHERE name = 'deleted_at'",
        [],
        |r| r.get(0),
    )?;
    let sql = if deletes {
        "SELECT id, origin, class, specialization, level FROM characters c
         WHERE handle = ?1 COLLATE NOCASE AND c.deleted_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM players p WHERE p.id = c.user_id AND p.deleted_at IS NOT NULL)
         ORDER BY level DESC, id"
    } else {
        "SELECT id, origin, class, specialization, level FROM characters
         WHERE handle = ?1 COLLATE NOCASE ORDER BY level DESC, id"
    };
    let mut query = conn.prepare(sql)?;
    let rows = query.query_map(params![handle.trim()], |row| {
        Ok(Listed {
            id: row.get(0)?,
            origin: row.get(1)?,
            class: row.get(2)?,
            specialization: row.get(3)?,
            level: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use wanderdelve_protocol::rails::Character;

    use super::*;
    use crate::Saves;

    fn character(id: i64, name: &str, handle: &str, level: i64) -> Character {
        Character {
            id,
            name: name.into(),
            handle: handle.into(),
            class: Some("stock/knight".into()),
            specialization: Some("praesidium".into()),
            level,
            ..Default::default()
        }
    }

    #[test]
    fn an_accounts_characters_list_highest_level_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saves.sqlite");
        let mut saves = Saves::open(&path).unwrap();
        saves
            .import_characters(&[
                character(1, "Ada", "nev", 3),
                character(2, "Bob", "Nev", 24),
                character(3, "Cy", "someone", 10),
            ])
            .unwrap();
        drop(saves);

        let listing = ReadOnly::open(&path).unwrap();
        let listed = listing.characters_of("NEV").unwrap();
        assert_eq!(listed.iter().map(|c| c.id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(listed[0].class.as_deref(), Some("stock/knight"));
        assert_eq!(listed[0].specialization.as_deref(), Some("praesidium"));
        assert_eq!(listed[0].level, 24);
        assert!(listing.characters_of("nobody").unwrap().is_empty());
    }

    #[test]
    fn a_missing_or_newer_file_doesnt_open() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ReadOnly::open(dir.path().join("none.sqlite")).is_err());
        assert!(!dir.path().join("none.sqlite").exists());

        let path = dir.path().join("newer.sqlite");
        let saves = Saves::open(&path).unwrap();
        drop(saves);
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 999).unwrap();
        drop(conn);
        assert!(matches!(
            ReadOnly::open(&path),
            Err(Error::Newer { have: 999, .. })
        ));
    }
}
