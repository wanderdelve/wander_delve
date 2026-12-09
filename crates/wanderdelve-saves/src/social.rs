//! Who characters keep as allies and ignore, by persona as their accounts' pages kept them, which
//! accounts are friends or have asked to be, and where each account was last seen playing.

use rusqlite::{Connection, params};
use wanderdelve_protocol::rails::{Ally, Character, Ignored};

use crate::{Result, Saves};

/// A character as social lookups find it: by name, its persona, its account and handle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Person {
    pub id: i64,
    pub name: String,
    pub persona: i64,
    pub user_id: i64,
    pub handle: String,
}

/// Where an account was last seen playing: as which character, in what zone, at what level, and
/// when.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pub character: String,
    pub zone: String,
    pub level: i64,
    pub seen_at: String,
}

/// Everything social the game keeps in memory, read as it starts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct People {
    pub characters: Vec<Person>,
    /// Pairs of accounts that are friends, each pair both ways.
    pub friends: Vec<(i64, i64)>,
    /// Accounts that have asked another to be friends: from, to.
    pub asks: Vec<(i64, i64)>,
    /// Where each account was last seen, by account.
    pub seen: Vec<(i64, Seen)>,
}

/// Where players' personas start: a character made for a player goes by PLAYER_PERSONAS past its
/// player's id, well past any persona from Rails.
pub const PLAYER_PERSONAS: i64 = 1 << 40;

/// The persona a character goes by: its own, or for one with none, its id made negative, so it
/// can't be taken for another's.
pub fn persona_of(id: i64, persona: i64) -> i64 {
    if persona != 0 { persona } else { -id }
}

impl Saves {
    /// Everything social the game keeps in memory.
    pub fn people(&self) -> Result<People> {
        let mut out = People::default();
        // A player's character goes by its player's name.
        let mut q = self.conn.prepare(
            "SELECT c.id, CASE WHEN c.persona_id >= ?1 THEN COALESCE(p.name, c.name) ELSE c.name END,
                c.persona_id, c.user_id, c.handle
             FROM characters c LEFT JOIN players p ON p.id = c.user_id ORDER BY c.id",
        )?;
        for r in q.query_map([PLAYER_PERSONAS], |r| {
            Ok(Person {
                id: r.get(0)?,
                name: r.get(1)?,
                persona: persona_of(r.get(0)?, r.get(2)?),
                user_id: r.get(3)?,
                handle: r.get(4)?,
            })
        })? {
            out.characters.push(r?);
        }
        let mut q = self
            .conn
            .prepare("SELECT user_id, other FROM friends ORDER BY rowid")?;
        for r in q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
            out.friends.push(r?);
        }
        let mut q = self
            .conn
            .prepare("SELECT user_id, other FROM friend_asks ORDER BY rowid")?;
        for r in q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
            out.asks.push(r?);
        }
        let mut q = self
            .conn
            .prepare("SELECT user_id, character, zone, level, seen_at FROM seen ORDER BY user_id")?;
        for r in q.query_map([], |r| {
            Ok((
                r.get(0)?,
                Seen {
                    character: r.get(1)?,
                    zone: r.get(2)?,
                    level: r.get(3)?,
                    seen_at: r.get(4)?,
                },
            ))
        })? {
            out.seen.push(r?);
        }
        Ok(out)
    }

    /// Keeps a persona ignoring another, by its name, or stops it with on false.
    pub fn save_ignore(&self, persona: i64, other: &Ignored, on: bool) -> Result<()> {
        save_ignore(&self.conn, persona, other, on)
    }

    /// Keeps a persona's ally, with its note, after its others, or where it was for one it keeps
    /// already; or forgets it with None.
    pub fn save_ally(&self, persona: i64, other: i64, ally: Option<&Ally>) -> Result<()> {
        save_ally(&self.conn, persona, other, ally)
    }

    /// Keeps two accounts as friends, both ways, forgetting either's asking; or forgets they are.
    pub fn save_friends(&self, a: i64, b: i64, on: bool) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for (x, y) in [(a, b), (b, a)] {
            tx.execute(
                "DELETE FROM friend_asks WHERE user_id = ?1 AND other = ?2",
                params![x, y],
            )?;
            tx.execute(
                "DELETE FROM friends WHERE user_id = ?1 AND other = ?2",
                params![x, y],
            )?;
            if on {
                tx.execute(
                    "INSERT INTO friends (user_id, other) VALUES (?1, ?2)",
                    params![x, y],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Keeps an account asking another to be friends.
    pub fn save_friend_ask(&self, from: i64, to: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO friend_asks (user_id, other) VALUES (?1, ?2)",
            params![from, to],
        )?;
        Ok(())
    }

    /// Keeps where an account was last seen.
    pub fn save_seen(&self, user: i64, s: &Seen) -> Result<()> {
        self.conn.execute(
            "INSERT INTO seen (user_id, character, zone, level, seen_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (user_id) DO UPDATE SET character = excluded.character, zone = excluded.zone,
                level = excluded.level, seen_at = excluded.seen_at",
            params![user, s.character, s.zone, s.level, s.seen_at],
        )?;
        Ok(())
    }

    /// Who a persona ignores, oldest first, and keeps as allies, oldest first.
    pub(crate) fn social_of(&self, c: &mut Character) -> Result<()> {
        let persona = persona_of(c.id, c.persona_id);
        let mut q = self
            .conn
            .prepare("SELECT other, name FROM ignores WHERE persona = ?1 ORDER BY rowid")?;
        for r in q.query_map([persona], |r| {
            Ok(Ignored {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })? {
            c.ignores.push(r?);
        }
        let mut q = self
            .conn
            .prepare("SELECT other, name, note FROM allies WHERE persona = ?1 ORDER BY rowid")?;
        for r in q.query_map([persona], |r| {
            Ok(Ally {
                id: r.get(0)?,
                name: r.get(1)?,
                note: r.get(2)?,
            })
        })? {
            c.allies.push(r?);
        }
        Ok(())
    }
}

/// Puts a character's ignores and allies from Rails' export in place of those kept.
pub(crate) fn import_social(conn: &Connection, c: &Character) -> Result<()> {
    let persona = persona_of(c.id, c.persona_id);
    conn.execute("DELETE FROM ignores WHERE persona = ?1", [persona])?;
    for i in &c.ignores {
        save_ignore(conn, persona, i, true)?;
    }
    conn.execute("DELETE FROM allies WHERE persona = ?1", [persona])?;
    for a in &c.allies {
        save_ally(conn, persona, a.id, Some(a))?;
    }
    Ok(())
}

fn save_ignore(conn: &Connection, persona: i64, other: &Ignored, on: bool) -> Result<()> {
    if on {
        conn.execute(
            "INSERT INTO ignores (persona, other, name) VALUES (?1, ?2, ?3)
             ON CONFLICT (persona, other) DO UPDATE SET name = excluded.name",
            params![persona, other.id, other.name],
        )?;
    } else {
        conn.execute(
            "DELETE FROM ignores WHERE persona = ?1 AND other = ?2",
            params![persona, other.id],
        )?;
    }
    Ok(())
}

fn save_ally(conn: &Connection, persona: i64, other: i64, ally: Option<&Ally>) -> Result<()> {
    match ally {
        Some(a) => conn.execute(
            "INSERT INTO allies (persona, other, name, note) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (persona, other) DO UPDATE SET name = excluded.name, note = excluded.note",
            params![persona, other, a.name, a.note],
        )?,
        None => conn.execute(
            "DELETE FROM allies WHERE persona = ?1 AND other = ?2",
            params![persona, other],
        )?,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(id: i64, name: &str, persona: i64, user: i64) -> Character {
        Character {
            id,
            name: name.into(),
            persona_id: persona,
            user_id: user,
            handle: format!("{name}-player"),
            ..Default::default()
        }
    }

    #[test]
    fn ignores_and_allies_are_kept_by_persona_and_imported() {
        let saves = Saves::in_memory().unwrap();
        let mut ada = character(1, "Ada", 10, 100);
        ada.allies = vec![Ally {
            id: 20,
            name: "Bob".into(),
            note: "tank".into(),
        }];
        saves.import_character(&ada).unwrap();
        saves.import_character(&character(2, "Bob", 20, 200)).unwrap();
        saves.import_character(&character(3, "Cy", 0, 0)).unwrap();
        let cy = Ignored {
            id: -3,
            name: "Cy".into(),
        };
        saves.save_ignore(10, &cy, true).unwrap();
        let mut c = saves.character(1).unwrap().unwrap();
        assert_eq!((c.ignores.clone(), c.allies.len()), (vec![cy.clone()], 1));
        saves.save_ignore(10, &cy, false).unwrap();
        saves.save_ally(10, 20, None).unwrap();
        c = saves.character(1).unwrap().unwrap();
        assert_eq!((c.ignores.len(), c.allies.len()), (0, 0));
        let people = saves.people().unwrap();
        let personas: Vec<_> = people.characters.iter().map(|p| p.persona).collect();
        assert_eq!(personas, [10, 20, -3]);
    }

    #[test]
    fn friends_asks_and_where_accounts_were_seen_are_kept() {
        let saves = Saves::in_memory().unwrap();
        saves.save_friend_ask(100, 200).unwrap();
        assert_eq!(saves.people().unwrap().asks, [(100, 200)]);
        saves.save_friends(100, 200, true).unwrap();
        let seen = Seen {
            character: "Ada".into(),
            zone: "Vale".into(),
            level: 5,
            seen_at: "2026-12-09T00:00:00Z".into(),
        };
        saves.save_seen(100, &seen).unwrap();
        let people = saves.people().unwrap();
        assert_eq!(people.friends, [(100, 200), (200, 100)]);
        assert!(people.asks.is_empty());
        assert_eq!(people.seen, [(100, seen)]);
        saves.save_friends(200, 100, false).unwrap();
        assert!(saves.people().unwrap().friends.is_empty());
    }
}
