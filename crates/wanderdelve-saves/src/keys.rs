//! A character's own keys: whether it plays with them, and those that aren't their action's
//! default, by action id, as the app's key settings write them (`Shift+Digit1`).

use rusqlite::{OptionalExtension, params};
use wanderdelve_protocol::create::CharacterKeys;

use crate::{Result, Saves};

impl Saves {
    /// A character's keys: whether it plays with its own, and its own if it's ever had any.
    pub fn character_keys(&self, id: i64) -> Result<CharacterKeys> {
        let flags: Option<(bool, bool)> = self
            .conn
            .query_row(
                "SELECT own_keys, has_keys FROM characters WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((own, true)) = flags else {
            return Ok(CharacterKeys::default());
        };
        let mut q = self
            .conn
            .prepare("SELECT action, combo FROM character_keys WHERE character_id = ?1")?;
        let rows = q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(CharacterKeys {
            own,
            keys: Some(rows.collect::<rusqlite::Result<_>>()?),
        })
    }

    /// Has a character play with its own keys or its player's, and keeps its own if they're given.
    /// With none given, those it has stay as they are.
    pub fn set_character_keys(&self, id: i64, keys: &CharacterKeys) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE characters SET own_keys = ?2, has_keys = has_keys OR ?3 WHERE id = ?1",
            params![id, keys.own, keys.own || keys.keys.is_some()],
        )?;
        if let Some(keys) = &keys.keys {
            tx.execute("DELETE FROM character_keys WHERE character_id = ?1", [id])?;
            for (action, combo) in keys {
                tx.execute(
                    "INSERT INTO character_keys (character_id, action, combo) VALUES (?1, ?2, ?3)",
                    params![id, action, combo],
                )?;
            }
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
        let none = CharacterKeys::default();
        assert_eq!(saves.character_keys(id).unwrap(), none);
        let keeps = |own, keys: &[(&str, &str)]| CharacterKeys {
            own,
            keys: Some(keys.iter().map(|(a, c)| (a.to_string(), c.to_string())).collect()),
        };
        let own = keeps(true, &[("jump", "KeyF"), ("map", "")]);
        saves.set_character_keys(id, &own).unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), own);
        // Playing with its player's keys, it has its own still, sent again or not.
        let resting = CharacterKeys {
            own: false,
            ..own.clone()
        };
        saves.set_character_keys(id, &resting).unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), resting);
        saves.set_character_keys(id, &none).unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), resting);
        saves
            .set_character_keys(
                id,
                &CharacterKeys {
                    own: true,
                    keys: None,
                },
            )
            .unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), own);
        // All at their defaults, they're its own still.
        saves.set_character_keys(id, &keeps(true, &[])).unwrap();
        assert_eq!(saves.character_keys(id).unwrap(), keeps(true, &[]));
        assert_eq!(saves.character_keys(999).unwrap(), none);
    }
}
