//! What's kept of a character between visits beyond its death and summons: when it was kept, its
//! health, its cooldowns, by ability, and the statuses it put on itself, a row each in order.

use rusqlite::{Connection, params};
use wanderdelve_protocol::rails::{Character, Kept, Status};

use crate::{Result, Saves};

impl Saves {
    /// Keeps a character's health, cooldowns and statuses as they were at `kept.at`, in place of
    /// what was kept, all at once.
    pub fn save_kept(&mut self, id: i64, kept: &Kept) -> Result<()> {
        let tx = self.conn.transaction()?;
        save_kept(&tx, id, kept)?;
        tx.commit()?;
        Ok(())
    }

    /// Reads what's kept of a character's health, cooldowns and statuses into it, when any is.
    pub(crate) fn kept_of(&self, c: &mut Character) -> Result<()> {
        let (at, health, cooldowns): (String, f64, String) = self.conn.query_row(
            "SELECT kept_at, health, cooldowns FROM characters WHERE id = ?1",
            [c.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let mut q = self.conn.prepare(
            "SELECT status, class, since, until, stacks, uses, spent, ability, absorb, stored, ticks, fired,
                counts FROM kept_statuses WHERE character_id = ?1 ORDER BY position",
        )?;
        type Row = (
            String,
            String,
            String,
            Option<String>,
            i64,
            i64,
            f64,
            String,
            f64,
            f64,
            String,
            String,
            String,
        );
        let rows: Vec<Row> = q
            .query_map([c.id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        if at.is_empty() {
            return Ok(());
        }
        let mut statuses = Vec::new();
        for (id, class, since, until, stacks, uses, spent, ability, absorb, stored, ticks, fired, counts) in
            rows
        {
            statuses.push(Status {
                id,
                class,
                since,
                until,
                stacks,
                uses,
                spent,
                ability,
                absorb,
                stored,
                ticks: serde_json::from_str(&ticks)?,
                fired: serde_json::from_str(&fired)?,
                counts: serde_json::from_str(&counts)?,
            });
        }
        let k = c.kept.get_or_insert_with(Kept::default);
        k.at = at;
        k.health = health;
        k.cooldowns = serde_json::from_str(&cooldowns)?;
        k.statuses = Some(statuses);
        Ok(())
    }
}

pub(crate) fn save_kept(conn: &Connection, id: i64, kept: &Kept) -> Result<()> {
    conn.execute(
        "UPDATE characters SET kept_at = ?2, health = ?3, cooldowns = ?4 WHERE id = ?1",
        params![id, kept.at, kept.health, serde_json::to_string(&kept.cooldowns)?],
    )?;
    conn.execute("DELETE FROM kept_statuses WHERE character_id = ?1", [id])?;
    for (n, s) in kept.statuses.iter().flatten().enumerate() {
        conn.execute(
            "INSERT INTO kept_statuses (character_id, position, status, class, since, until, stacks, uses,
                spent, ability, absorb, stored, ticks, fired, counts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                id,
                n as i64,
                s.id,
                s.class,
                s.since,
                s.until,
                s.stacks,
                s.uses,
                s.spent,
                s.ability,
                s.absorb,
                s.stored,
                serde_json::to_string(&s.ticks)?,
                serde_json::to_string(&s.fired)?,
                serde_json::to_string(&s.counts)?,
            ],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_cooldowns_and_statuses_are_kept_and_imported() {
        let mut saves = Saves::in_memory().unwrap();
        let c = Character {
            id: 1,
            name: "Ada".into(),
            ..Character::default()
        };
        saves.import_character(&c).unwrap();
        assert!(
            saves.character(1).unwrap().unwrap().kept.is_none(),
            "nothing kept yet"
        );
        let kept = Kept {
            at: "2026-12-09T00:00:00Z".into(),
            health: 40.0,
            cooldowns: [("bolt".to_string(), vec!["2026-12-09T00:00:08Z".to_string()])].into(),
            statuses: Some(vec![Status {
                id: "ward".into(),
                class: "frst0001".into(),
                since: "2026-12-08T23:59:00Z".into(),
                stacks: 1,
                ticks: [("0".to_string(), "2026-12-09T00:00:01Z".to_string())].into(),
                ..Status::default()
            }]),
            ..Kept::default()
        };
        saves.save_kept(1, &kept).unwrap();
        assert_eq!(saves.character(1).unwrap().unwrap().kept, Some(kept.clone()));
        let again = Character {
            kept: Some(kept.clone()),
            ..c
        };
        saves.import_character(&again).unwrap();
        assert_eq!(saves.character(1).unwrap().unwrap().kept, Some(kept));
    }
}
