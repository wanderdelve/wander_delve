//! What a host keeps about players and characters while their Game's stopped: who's deleted,
//! which can be undone, and who's banned. A deleted player or character keeps its rows and its
//! name, and can't log in or play till it's restored; a banned player can't log in.

use rusqlite::{OptionalExtension, params};

use crate::{Result, Saves};

/// An invite as Manage lists it: when it was made, and who claimed it, if anyone has.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InviteRow {
    pub id: i64,
    pub made_at: String,
    pub claimed_by: Option<String>,
}

/// A player as Manage lists them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayerRow {
    pub id: i64,
    pub name: String,
    pub has_password: bool,
    /// They're an admin of the Game: they can manage it remotely, and their characters use the
    /// admin commands in play.
    pub admin: bool,
    /// When they were deleted or banned, if they are.
    pub deleted_at: Option<String>,
    pub banned_at: Option<String>,
    /// Their characters, deleted ones too.
    pub characters: i64,
}

/// A character as Manage shows it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ManagedCharacter {
    pub id: i64,
    pub origin: Option<String>,
    pub class: Option<String>,
    pub specialization: Option<String>,
    pub level: i64,
    /// Its continent and where on it, if it's been placed.
    pub continent: Option<String>,
    pub at: Option<(f64, f64)>,
    /// Its money, in copper.
    pub copper: i64,
    /// What it wears and carries.
    pub items: i64,
    pub deleted_at: Option<String>,
}

/// Why a player can't log in, if they can't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Barred {
    Deleted,
    Banned,
}

impl Saves {
    /// Every invite, oldest first, with who claimed each.
    pub fn invites(&self) -> Result<Vec<InviteRow>> {
        let mut q = self.conn.prepare(
            "SELECT i.id, i.made_at, p.name FROM invites i
             LEFT JOIN players p ON p.id = i.player_id ORDER BY i.id",
        )?;
        let rows = q.query_map([], |r| {
            Ok(InviteRow {
                id: r.get(0)?,
                made_at: r.get(1)?,
                claimed_by: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Takes back an invite no one has claimed. Says whether it did: a claimed one stays.
    pub fn revoke_invite(&self, id: i64) -> Result<bool> {
        let gone = self
            .conn
            .execute("DELETE FROM invites WHERE id = ?1 AND player_id IS NULL", [id])?;
        Ok(gone == 1)
    }

    /// Every player, by name.
    pub fn players(&self) -> Result<Vec<PlayerRow>> {
        let mut q = self.conn.prepare(
            "SELECT p.id, p.name, p.password IS NOT NULL, p.deleted_at, p.banned_at,
                    (SELECT count(*) FROM characters c WHERE c.user_id = p.id), p.admin
             FROM players p ORDER BY p.name COLLATE NOCASE, p.id",
        )?;
        let rows = q.query_map([], |r| {
            Ok(PlayerRow {
                id: r.get(0)?,
                name: r.get(1)?,
                has_password: r.get(2)?,
                deleted_at: r.get(3)?,
                banned_at: r.get(4)?,
                characters: r.get(5)?,
                admin: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A player's characters, deleted ones too, highest level first.
    pub fn characters_of_player(&self, player: i64) -> Result<Vec<ManagedCharacter>> {
        let mut q = self.conn.prepare(
            "SELECT c.id, c.origin, c.class, c.specialization, c.level, c.continent, c.x, c.z, c.gold,
                    (SELECT count(*) FROM equipment e WHERE e.character_id = c.id)
                  + (SELECT count(*) FROM backpack b WHERE b.character_id = c.id)
                  + (SELECT count(*) FROM bag_items i WHERE i.character_id = c.id),
                    c.deleted_at
             FROM characters c WHERE c.user_id = ?1 ORDER BY c.level DESC, c.id",
        )?;
        let rows = q.query_map([player], |r| {
            let x: Option<f64> = r.get(6)?;
            let z: Option<f64> = r.get(7)?;
            Ok(ManagedCharacter {
                id: r.get(0)?,
                origin: r.get(1)?,
                class: r.get(2)?,
                specialization: r.get(3)?,
                level: r.get(4)?,
                continent: r.get(5)?,
                at: x.zip(z),
                copper: r.get(8)?,
                items: r.get(9)?,
                deleted_at: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Why the player with this id can't log in, if they can't.
    pub fn barred(&self, player: i64) -> Result<Option<Barred>> {
        let row: Option<(Option<String>, Option<String>)> = self
            .conn
            .query_row(
                "SELECT deleted_at, banned_at FROM players WHERE id = ?1",
                [player],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(match row {
            Some((Some(_), _)) => Some(Barred::Deleted),
            Some((None, Some(_))) => Some(Barred::Banned),
            _ => None,
        })
    }

    /// Deletes a player as of `at`, or restores them with None.
    pub fn set_player_deleted(&self, player: i64, at: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE players SET deleted_at = ?2 WHERE id = ?1",
            params![player, at],
        )?;
        Ok(())
    }

    /// Bans a player as of `at`, or lets them back with None.
    pub fn set_player_banned(&self, player: i64, at: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE players SET banned_at = ?2 WHERE id = ?1",
            params![player, at],
        )?;
        Ok(())
    }

    /// Makes a player an admin of the Game, or not.
    pub fn set_admin(&self, player: i64, admin: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE players SET admin = ?2 WHERE id = ?1",
            params![player, admin],
        )?;
        Ok(())
    }

    /// Whether the player with this id is an admin of the Game.
    pub fn is_admin(&self, player: i64) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT admin FROM players WHERE id = ?1", [player], |r| r.get(0))
            .optional()?
            .unwrap_or(false))
    }

    /// Clears a player's password, so they set a new one as they next log in.
    pub fn clear_password(&self, player: i64) -> Result<()> {
        self.conn
            .execute("UPDATE players SET password = NULL WHERE id = ?1", [player])?;
        Ok(())
    }

    /// Deletes a character as of `at`, or restores it with None.
    pub fn set_character_deleted(&self, character: i64, at: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE characters SET deleted_at = ?2 WHERE id = ?1",
            params![character, at],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use wanderdelve_protocol::create::NewCharacter;

    use super::*;

    fn made(saves: &Saves, player: &str) -> i64 {
        saves
            .create_character(&NewCharacter {
                player: player.into(),
                origin: "stock/human".into(),
                class: "stock/knight".into(),
                ..Default::default()
            })
            .unwrap()
    }

    #[test]
    fn players_list_with_their_characters_and_marks() {
        let saves = Saves::in_memory().unwrap();
        let ada = made(&saves, "Ada");
        made(&saves, "Ada");
        made(&saves, "bob");
        let players = saves.players().unwrap();
        let names: Vec<(&str, i64)> = players.iter().map(|p| (p.name.as_str(), p.characters)).collect();
        assert_eq!(names, [("Ada", 2), ("bob", 1)]);
        assert!(!players[0].has_password);

        let id = players[0].id;
        saves.set_player_banned(id, Some("2026-12-10")).unwrap();
        assert_eq!(saves.barred(id).unwrap(), Some(Barred::Banned));
        saves.set_player_deleted(id, Some("2026-12-10")).unwrap();
        assert_eq!(
            saves.barred(id).unwrap(),
            Some(Barred::Deleted),
            "deleted says more"
        );
        saves.set_player_deleted(id, None).unwrap();
        saves.set_player_banned(id, None).unwrap();
        assert_eq!(saves.barred(id).unwrap(), None);

        saves.set_password("Ada", "hash").unwrap();
        saves.clear_password(id).unwrap();
        assert_eq!(saves.player("ada").unwrap(), Some((id, None)));

        let characters = saves.characters_of_player(id).unwrap();
        assert_eq!(characters.len(), 2);
        assert_eq!(characters[0].class.as_deref(), Some("stock/knight"));
        assert_eq!((characters[0].level, characters[0].items), (1, 0));
        assert!(characters.iter().any(|c| c.id == ada));
    }

    #[test]
    fn an_admins_characters_are_admins_in_play() {
        let saves = Saves::in_memory().unwrap();
        let ada = made(&saves, "Ada");
        let bob = made(&saves, "Bob");
        let id = saves.player("Ada").unwrap().unwrap().0;
        assert!(!saves.is_admin(id).unwrap());
        assert!(!saves.character(ada).unwrap().unwrap().system_admin);

        saves.set_admin(id, true).unwrap();
        assert!(saves.is_admin(id).unwrap());
        assert!(saves.character(ada).unwrap().unwrap().system_admin);
        assert!(!saves.character(bob).unwrap().unwrap().system_admin);
        let players = saves.players().unwrap();
        let listed: Vec<(&str, bool)> = players.iter().map(|p| (p.name.as_str(), p.admin)).collect();
        assert_eq!(listed, [("Ada", true), ("Bob", false)]);

        saves.set_admin(id, false).unwrap();
        assert!(!saves.character(ada).unwrap().unwrap().system_admin);
    }

    #[test]
    fn a_deleted_character_or_players_characters_dont_list_or_play_till_restored() {
        let saves = Saves::in_memory().unwrap();
        let first = made(&saves, "Ada");
        let second = made(&saves, "Ada");
        saves.set_character_deleted(first, Some("2026-12-10")).unwrap();
        let listed: Vec<i64> = saves.characters_of("Ada").unwrap().iter().map(|c| c.id).collect();
        assert_eq!(listed, [second]);
        assert!(saves.to_play("Ada", first).unwrap().is_none());
        assert!(
            saves
                .characters_of_player(1)
                .unwrap()
                .iter()
                .any(|c| c.deleted_at.is_some())
        );

        let ada = saves.player("Ada").unwrap().unwrap().0;
        saves.set_player_deleted(ada, Some("2026-12-10")).unwrap();
        assert!(saves.characters_of("Ada").unwrap().is_empty());
        assert!(saves.to_play("Ada", second).unwrap().is_none());

        saves.set_player_deleted(ada, None).unwrap();
        saves.set_character_deleted(first, None).unwrap();
        assert_eq!(saves.characters_of("Ada").unwrap().len(), 2);
        assert!(saves.to_play("Ada", first).unwrap().is_some());
    }
}
