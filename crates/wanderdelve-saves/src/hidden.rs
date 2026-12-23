//! What a Game's World no longer defines, kept out of play: a row per thing a character had, with
//! its kind, the id it names and the thing as the game sees it. Matching a save against a newer
//! World hides what that World lacks and brings back what it defines again. And the World release
//! the save was last matched against.

use rusqlite::params;
use serde_json::Value;
use wanderdelve_protocol::rails::Character;

use crate::mail::save_letter;
use crate::{KeptLetter, Result, Saves, import, records};

/// The setting that names the World release a save was last matched against.
const MATCHED_WORLD: &str = "matched_world";

/// A character as matching left it, the things to hide as kind, id and value, and the hidden
/// rows brought back.
pub type Rematched = (Character, Vec<(String, String, Value)>, Vec<i64>);

/// A thing kept out of play.
#[derive(Debug, Clone, PartialEq)]
pub struct Hidden {
    pub id: i64,
    pub character_id: i64,
    /// What it is: `item`, `quest`, `flag`, `recipe` and so on.
    pub kind: String,
    /// The id of the World thing it names.
    pub thing: String,
    /// The thing as the game sees it, such as an item stack or a quest's progress.
    pub value: Value,
}

impl Saves {
    /// Keeps a thing of character `character_id` out of play, and gives its row's id.
    pub fn hide(&self, character_id: i64, kind: &str, thing: &str, value: &Value) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO hidden (character_id, kind, thing, value) VALUES (?1, ?2, ?3, ?4)",
            params![character_id, kind, thing, serde_json::to_string(value)?],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Every hidden thing, in the order it was hidden.
    pub fn hidden(&self) -> Result<Vec<Hidden>> {
        let mut q = self
            .conn
            .prepare("SELECT id, character_id, kind, thing, value FROM hidden ORDER BY id")?;
        let rows: Vec<(i64, i64, String, String, String)> = q
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter()
            .map(|(id, character_id, kind, thing, value)| {
                Ok(Hidden {
                    id,
                    character_id,
                    kind,
                    thing,
                    value: serde_json::from_str(&value)?,
                })
            })
            .collect()
    }

    /// Takes a hidden thing's row away, once it's back in play.
    pub fn unhide(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM hidden WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Every character's id, deleted ones too, in order.
    pub fn character_ids(&self) -> Result<Vec<i64>> {
        let mut q = self.conn.prepare("SELECT id FROM characters ORDER BY id")?;
        let ids = q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }

    /// Keeps characters as matching against a World left them, all at once: each whole, with
    /// its flags, found secrets and achievements, the things to hide as kind, id and value, and
    /// the hidden rows brought back; and letters, each new one, with id 0, given the next.
    pub fn save_matched(&mut self, matched: &[Rematched], letters: &[KeptLetter]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for (c, hide, unhide) in matched {
            import(&tx, c)?;
            for table in ["character_flags", "found_secrets", "achievements"] {
                tx.execute(&format!("DELETE FROM {table} WHERE character_id = ?1"), [c.id])?;
            }
            for flag in &c.flags {
                records::save_flag(&tx, c.id, flag, true)?;
            }
            for f in &c.found {
                records::save_found(&tx, c.id, f)?;
            }
            for a in &c.achievements {
                records::save_achievement(&tx, c.id, a)?;
            }
            for (kind, thing, value) in hide {
                tx.execute(
                    "INSERT INTO hidden (character_id, kind, thing, value) VALUES (?1, ?2, ?3, ?4)",
                    params![c.id, kind, thing, serde_json::to_string(value)?],
                )?;
            }
            for id in unhide {
                tx.execute("DELETE FROM hidden WHERE id = ?1", [id])?;
            }
        }
        for l in letters {
            let mut l = l.clone();
            if l.id == 0 {
                l.id = tx.query_row("SELECT COALESCE(MAX(id), 0) + 1 FROM letters", [], |r| r.get(0))?;
                l.key = format!("letter-{}", l.id);
            }
            save_letter(&tx, &l)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The World release this save was last matched against, as `slug version`, if it has been.
    pub fn matched_world(&self) -> Result<Option<String>> {
        self.setting(MATCHED_WORLD)
    }

    /// Notes that this save has been matched against World release `release`.
    pub fn set_matched_world(&self, release: &str) -> Result<()> {
        self.set_setting(MATCHED_WORLD, Some(release))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use wanderdelve_protocol::create::NewCharacter;

    use crate::Saves;
    use crate::hidden::Hidden;

    fn new_character(saves: &Saves) -> i64 {
        saves
            .create_character(&NewCharacter {
                player: "Nev".into(),
                origin: "human".into(),
                class: "knight".into(),
                look: Default::default(),
            })
            .unwrap()
    }

    #[test]
    fn a_hidden_thing_is_kept_till_it_is_unhidden() {
        let saves = Saves::in_memory().unwrap();
        let ada = new_character(&saves);
        let stack = json!({"item": "old-sword", "count": 1});
        let id = saves.hide(ada, "item", "old-sword", &stack).unwrap();
        saves.hide(ada, "flag", "met-the-hermit", &json!(true)).unwrap();
        let hidden = saves.hidden().unwrap();
        assert_eq!(
            hidden[0],
            Hidden {
                id,
                character_id: ada,
                kind: "item".into(),
                thing: "old-sword".into(),
                value: stack
            }
        );
        assert_eq!(hidden.len(), 2);
        saves.unhide(id).unwrap();
        assert_eq!(saves.hidden().unwrap().len(), 1);
    }

    #[test]
    fn a_character_s_hidden_things_go_with_it() {
        let saves = Saves::in_memory().unwrap();
        let ada = new_character(&saves);
        saves.hide(ada, "quest", "wolves", &json!({})).unwrap();
        saves
            .conn
            .execute("DELETE FROM characters WHERE id = ?1", [ada])
            .unwrap();
        assert_eq!(saves.hidden().unwrap(), []);
    }

    #[test]
    fn the_matched_world_release_is_kept() {
        let saves = Saves::in_memory().unwrap();
        assert_eq!(saves.matched_world().unwrap(), None);
        saves.set_matched_world("fragment 0.4").unwrap();
        assert_eq!(saves.matched_world().unwrap().as_deref(), Some("fragment 0.4"));
    }
}
