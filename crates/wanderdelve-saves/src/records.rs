//! What a character finds out and earns in the world: the flags it has, the locations it's discovered, the texts it
//! has read and the secrets it has found, each with the zone it was in, its achievements, and the
//! title and action bars it picked.

use rusqlite::{Connection, params};
use wanderdelve_protocol::rails::{AchievementProgress, Character, FoundSecret, ReadText};

use crate::{Result, Saves};

impl Saves {
    /// Keeps that a character has discovered a location.
    pub fn save_discovered(&self, id: i64, location: &str) -> Result<()> {
        save_discovered(&self.conn, id, location)
    }

    /// Keeps that a character has a flag, or with `on` false that it hasn't.
    pub fn save_flag(&self, id: i64, flag: &str, on: bool) -> Result<()> {
        save_flag(&self.conn, id, flag, on)
    }

    /// Keeps that a character has read a readable, by its key, in a zone.
    pub fn save_read(&self, id: i64, r: &ReadText) -> Result<()> {
        save_read(&self.conn, id, r)
    }

    /// Keeps that a character has found a secret, by its key, in a zone.
    pub fn save_found(&self, id: i64, f: &FoundSecret) -> Result<()> {
        save_found(&self.conn, id, f)
    }

    /// Keeps where a character stands with an achievement.
    pub fn save_achievement(&self, id: i64, a: &AchievementProgress) -> Result<()> {
        save_achievement(&self.conn, id, a)
    }

    /// Where every character stands with each achievement, by character, for the panel's view
    /// of an account's characters together.
    pub fn all_achievements(&self) -> Result<Vec<(i64, AchievementProgress)>> {
        let mut q = self.conn.prepare(
            "SELECT character_id, achievement, count, parts, earned_at FROM achievements ORDER BY character_id, achievement",
        )?;
        let rows: Vec<(i64, String, i64, String, Option<String>)> = q
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut out = Vec::new();
        for (character, id, count, parts, earned_at) in rows {
            let parts = serde_json::from_str(&parts)?;
            out.push((
                character,
                AchievementProgress {
                    id,
                    count,
                    parts,
                    earned_at,
                },
            ));
        }
        Ok(out)
    }

    /// Keeps the version of the world's achievements a character was last checked against.
    pub fn save_achievements_version(&self, id: i64, version: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE characters SET achievements_version = ?2 WHERE id = ?1",
            params![id, version],
        )?;
        Ok(())
    }

    /// Keeps the achievement whose title a character picked, or none.
    pub fn save_title(&self, id: i64, title: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE characters SET title = ?2 WHERE id = ?1",
            params![id, title],
        )?;
        Ok(())
    }

    /// Keeps a character's action bars and its phone's.
    pub fn save_bars(
        &self,
        id: i64,
        bars: Option<&Vec<Vec<String>>>,
        phone: Option<&Vec<Vec<String>>>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE characters SET bars = ?2, phone_bars = ?3 WHERE id = ?1",
            params![
                id,
                bars.map(serde_json::to_string).transpose()?,
                phone.map(serde_json::to_string).transpose()?
            ],
        )?;
        Ok(())
    }

    /// What a character has discovered, read, found and earned.
    pub(crate) fn records_of(&self, c: &mut Character) -> Result<()> {
        let mut q = self
            .conn
            .prepare("SELECT location FROM discovered WHERE character_id = ?1 ORDER BY rowid")?;
        for r in q.query_map([c.id], |r| r.get(0))? {
            c.discovered.push(r?);
        }
        let mut q = self
            .conn
            .prepare("SELECT flag FROM character_flags WHERE character_id = ?1 ORDER BY flag")?;
        for r in q.query_map([c.id], |r| r.get(0))? {
            c.flags.push(r?);
        }
        let mut q = self
            .conn
            .prepare("SELECT readable, zone FROM read_texts WHERE character_id = ?1 ORDER BY rowid")?;
        for r in q.query_map([c.id], |r| {
            Ok(ReadText {
                readable: r.get(0)?,
                zone: r.get(1)?,
            })
        })? {
            c.read.push(r?);
        }
        let mut q = self
            .conn
            .prepare("SELECT secret, zone FROM found_secrets WHERE character_id = ?1 ORDER BY rowid")?;
        for r in q.query_map([c.id], |r| {
            Ok(FoundSecret {
                secret: r.get(0)?,
                zone: r.get(1)?,
            })
        })? {
            c.found.push(r?);
        }
        let mut q = self.conn.prepare(
            "SELECT achievement, count, parts, earned_at FROM achievements WHERE character_id = ?1 ORDER BY achievement",
        )?;
        let rows: Vec<(String, i64, String, Option<String>)> = q
            .query_map([c.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (id, count, parts, earned_at) in rows {
            c.achievements.push(AchievementProgress {
                id,
                count,
                parts: serde_json::from_str(&parts)?,
                earned_at,
            });
        }
        Ok(())
    }
}

fn save_discovered(conn: &Connection, id: i64, location: &str) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO discovered (character_id, location) VALUES (?1, ?2)",
        params![id, location],
    )?;
    Ok(())
}

pub(crate) fn save_flag(conn: &Connection, id: i64, flag: &str, on: bool) -> Result<()> {
    conn.execute(
        if on {
            "INSERT OR IGNORE INTO character_flags (character_id, flag) VALUES (?1, ?2)"
        } else {
            "DELETE FROM character_flags WHERE character_id = ?1 AND flag = ?2"
        },
        params![id, flag],
    )?;
    Ok(())
}

fn save_read(conn: &Connection, id: i64, r: &ReadText) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO read_texts (character_id, readable, zone) VALUES (?1, ?2, ?3)",
        params![id, r.readable, r.zone],
    )?;
    Ok(())
}

pub(crate) fn save_found(conn: &Connection, id: i64, f: &FoundSecret) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO found_secrets (character_id, secret, zone) VALUES (?1, ?2, ?3)",
        params![id, f.secret, f.zone],
    )?;
    Ok(())
}

pub(crate) fn save_achievement(conn: &Connection, id: i64, a: &AchievementProgress) -> Result<()> {
    conn.execute(
        "INSERT INTO achievements (character_id, achievement, count, parts, earned_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (character_id, achievement) DO UPDATE SET count = excluded.count,
            parts = excluded.parts, earned_at = excluded.earned_at",
        params![id, a.id, a.count, serde_json::to_string(&a.parts)?, a.earned_at],
    )?;
    Ok(())
}

/// Puts a character's flags, discoveries, reads, finds and achievements from Rails' export in place of
/// those kept.
pub(crate) fn import_records(conn: &Connection, c: &Character) -> Result<()> {
    for table in [
        "character_flags",
        "discovered",
        "read_texts",
        "found_secrets",
        "achievements",
    ] {
        conn.execute(&format!("DELETE FROM {table} WHERE character_id = ?1"), [c.id])?;
    }
    for f in &c.flags {
        save_flag(conn, c.id, f, true)?;
    }
    for l in &c.discovered {
        save_discovered(conn, c.id, l)?;
    }
    for r in &c.read {
        save_read(conn, c.id, r)?;
    }
    for f in &c.found {
        save_found(conn, c.id, f)?;
    }
    for a in &c.achievements {
        save_achievement(conn, c.id, a)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discoveries_reads_finds_and_achievements_are_kept_and_imported() {
        let saves = Saves::in_memory().unwrap();
        let mut c = Character {
            id: 1,
            name: "Ada".into(),
            discovered: vec!["loc1".into()],
            achievements: vec![AchievementProgress {
                id: "stock/kills/10".into(),
                count: 3,
                ..AchievementProgress::default()
            }],
            ..Character::default()
        };
        saves.import_character(&c).unwrap();
        saves.save_discovered(1, "loc2").unwrap();
        saves.save_discovered(1, "loc1").unwrap();
        let read = ReadText {
            readable: "object:main:obj1".into(),
            zone: "vale".into(),
        };
        saves.save_read(1, &read).unwrap();
        let found = FoundSecret {
            secret: "object:main:obj2".into(),
            zone: "vale".into(),
        };
        saves.save_found(1, &found).unwrap();
        let earned = AchievementProgress {
            id: "stock/kills/10".into(),
            count: 10,
            parts: vec!["a".into()],
            earned_at: Some("2026-12-09T00:00:00Z".into()),
        };
        saves.save_achievement(1, &earned).unwrap();
        saves.save_title(1, "stock/kills/10").unwrap();
        saves.save_achievements_version(1, "v2").unwrap();
        let bars = vec![vec!["a".to_string()]];
        saves.save_bars(1, Some(&bars), None).unwrap();
        let kept = saves.character(1).unwrap().unwrap();
        assert_eq!(kept.discovered, ["loc1", "loc2"]);
        assert_eq!((kept.read, kept.found), (vec![read], vec![found]));
        assert_eq!(kept.achievements, vec![earned.clone()]);
        assert_eq!(saves.all_achievements().unwrap(), vec![(1, earned)]);
        assert_eq!(
            (kept.title.as_str(), kept.achievements_version.as_str()),
            ("stock/kills/10", "v2")
        );
        assert_eq!(kept.bars, Some(bars));
        c.discovered.clear();
        saves.import_character(&c).unwrap();
        let kept = saves.character(1).unwrap().unwrap();
        assert!(kept.discovered.is_empty() && kept.read.is_empty());
        assert_eq!(kept.achievements[0].count, 3);
    }

    #[test]
    fn flags_are_kept_imported_and_taken_back() {
        let saves = Saves::in_memory().unwrap();
        let ada = Character {
            id: 7,
            name: "Ada".into(),
            look: serde_json::json!({}),
            flags: vec!["cellar".into()],
            ..Default::default()
        };
        saves.import_character(&ada).unwrap();
        let flags = || saves.character(7).unwrap().unwrap().flags;
        assert_eq!(flags(), ["cellar"]);
        saves.save_flag(7, "attic", true).unwrap();
        saves.save_flag(7, "attic", true).unwrap();
        assert_eq!(flags(), ["attic", "cellar"]);
        saves.save_flag(7, "cellar", false).unwrap();
        assert_eq!(flags(), ["attic"]);
    }
}
