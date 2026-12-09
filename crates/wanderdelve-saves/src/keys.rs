//! A character's own keys: whether it keeps its own, and those that aren't their action's default,
//! by action id, as the app's key settings write them (`Shift+Digit1`).

use std::collections::BTreeMap;

use rusqlite::params;

use crate::{Result, Saves};

impl Saves {
    /// A character's own keys, changes from the defaults by action, or None if it plays with its
    /// player's.
    pub fn character_keys(&self, id: i64) -> Result<Option<BTreeMap<String, String>>> {
        let own: Option<bool> = self
            .conn
            .query_row("SELECT own_keys FROM characters WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .ok();
        if own != Some(true) {
            return Ok(None);
        }
        let mut q = self
            .conn
            .prepare("SELECT action, combo FROM character_keys WHERE character_id = ?1")?;
        let rows = q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(Some(rows.collect::<rusqlite::Result<_>>()?))
    }

    /// Keeps a character's own keys, or with None has it play with its player's again.
    pub fn set_character_keys(&self, id: i64, keys: Option<&BTreeMap<String, String>>) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE characters SET own_keys = ?2 WHERE id = ?1",
            params![id, keys.is_some()],
        )?;
        tx.execute("DELETE FROM character_keys WHERE character_id = ?1", [id])?;
        for (action, combo) in keys.into_iter().flatten() {
            tx.execute(
                "INSERT INTO character_keys (character_id, action, combo) VALUES (?1, ?2, ?3)",
                params![id, action, combo],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_protocol::create::NewCharacter;

    #[test]
    fn a_character_keeps_its_own_keys_or_plays_with_its_players() {
        let saves = Saves::in_memory().unwrap();
        let id = saves
            .create_character(&NewCharacter {
                player: "Nev".into(),
                origin: "stock/human".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), None);
        let own = BTreeMap::from([
            ("jump".to_string(), "KeyF".to_string()),
            ("map".to_string(), String::new()),
        ]);
        saves.set_character_keys(id, Some(&own)).unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), Some(own));
        saves.set_character_keys(id, Some(&BTreeMap::new())).unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), Some(BTreeMap::new()));
        saves.set_character_keys(id, None).unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), None);
        assert_eq!(saves.character_keys(999).unwrap(), None);
    }
}
