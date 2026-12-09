//! Guilds: groups of accounts, each in at most one, with a leader, the accounts that have applied
//! to join, and their chat lines.

use rusqlite::params;
use wanderdelve_protocol::rails::GuildLine;

use crate::{Result, Saves};

/// A guild as the save file keeps it: its members and applicants by account, in the order they
/// came, and its chat lines, oldest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Guild {
    pub id: i64,
    pub name: String,
    pub leader: i64,
    pub leader_since: String,
    pub members: Vec<i64>,
    pub applications: Vec<i64>,
    pub lines: Vec<GuildLine>,
}

impl Saves {
    /// Every guild, with its members, applicants and lines.
    pub fn guilds(&self) -> Result<Vec<Guild>> {
        let mut out = Vec::new();
        let mut q = self
            .conn
            .prepare("SELECT id, name, leader, leader_since FROM guilds ORDER BY id")?;
        for r in q.query_map([], |r| {
            Ok(Guild {
                id: r.get(0)?,
                name: r.get(1)?,
                leader: r.get(2)?,
                leader_since: r.get(3)?,
                ..Guild::default()
            })
        })? {
            out.push(r?);
        }
        let mut members = self
            .conn
            .prepare("SELECT user_id FROM guild_members WHERE guild = ?1 ORDER BY place")?;
        let mut asks = self
            .conn
            .prepare("SELECT user_id FROM guild_applications WHERE guild = ?1 ORDER BY place")?;
        let mut lines = self.conn.prepare(
            "SELECT id, user_id, character, name, text, at FROM guild_lines WHERE guild = ?1 ORDER BY id",
        )?;
        for g in &mut out {
            for m in members.query_map([g.id], |r| r.get(0))? {
                g.members.push(m?);
            }
            for m in asks.query_map([g.id], |r| r.get(0))? {
                g.applications.push(m?);
            }
            for l in lines.query_map([g.id], |r| {
                let character: i64 = r.get(2)?;
                Ok(GuildLine {
                    id: r.get(0)?,
                    user_id: r.get(1)?,
                    character,
                    name: r.get(3)?,
                    text: r.get(4)?,
                    at: r.get(5)?,
                    from_page: character == 0,
                })
            })? {
                g.lines.push(l?);
            }
        }
        Ok(out)
    }

    /// Keeps a guild as it is now: its name, leader, members and applicants, but not its lines.
    pub fn save_guild(&self, g: &Guild) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO guilds (id, name, name_key, leader, leader_since) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, name_key = excluded.name_key,
                leader = excluded.leader, leader_since = excluded.leader_since",
            params![g.id, g.name, g.name.to_lowercase(), g.leader, g.leader_since],
        )?;
        tx.execute("DELETE FROM guild_members WHERE guild = ?1", [g.id])?;
        for (n, m) in g.members.iter().enumerate() {
            tx.execute(
                "INSERT INTO guild_members (user_id, guild, place) VALUES (?1, ?2, ?3)
                 ON CONFLICT (user_id) DO UPDATE SET guild = excluded.guild, place = excluded.place",
                params![m, g.id, n as i64],
            )?;
        }
        tx.execute("DELETE FROM guild_applications WHERE guild = ?1", [g.id])?;
        for (n, m) in g.applications.iter().enumerate() {
            tx.execute(
                "INSERT INTO guild_applications (guild, user_id, place) VALUES (?1, ?2, ?3)",
                params![g.id, m, n as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Keeps a line said in a guild's chat, and forgets those before `keep_after` and past the
    /// newest `most`.
    pub fn save_guild_line(&self, guild: i64, l: &GuildLine, keep_after: &str, most: i64) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO guild_lines (id, guild, user_id, character, name, text, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![l.id, guild, l.user_id, l.character, l.name, l.text, l.at],
        )?;
        tx.execute(
            "DELETE FROM guild_lines WHERE guild = ?1 AND (at < ?2 OR id NOT IN
                (SELECT id FROM guild_lines WHERE guild = ?1 ORDER BY id DESC LIMIT ?3))",
            params![guild, keep_after, most],
        )?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: i64, at: &str) -> GuildLine {
        GuildLine {
            id,
            user_id: 100,
            character: 1,
            name: "Ada".into(),
            text: format!("line {id}"),
            at: at.into(),
            from_page: false,
        }
    }

    #[test]
    fn guilds_keep_members_applicants_and_their_latest_lines() {
        let saves = Saves::in_memory().unwrap();
        let mut g = Guild {
            id: 1,
            name: "Lantern Bearers".into(),
            leader: 100,
            leader_since: "2026-12-09T00:00:00Z".into(),
            members: vec![100, 200],
            applications: vec![300],
            lines: Vec::new(),
        };
        saves.save_guild(&g).unwrap();
        saves
            .save_guild_line(1, &line(1, "2026-12-01T00:00:00Z"), "2026-12-02T00:00:00Z", 2)
            .unwrap();
        for n in 2..=4 {
            saves
                .save_guild_line(1, &line(n, "2026-12-09T00:00:00Z"), "2026-12-02T00:00:00Z", 2)
                .unwrap();
        }
        g.lines = vec![line(3, "2026-12-09T00:00:00Z"), line(4, "2026-12-09T00:00:00Z")];
        assert_eq!(saves.guilds().unwrap(), vec![g.clone()]);
        g.members = vec![200, 300];
        g.leader = 200;
        g.applications.clear();
        saves.save_guild(&g).unwrap();
        let kept = &saves.guilds().unwrap()[0];
        assert_eq!(
            (kept.leader, &kept.members, kept.applications.len()),
            (200, &vec![200, 300], 0)
        );
        let clash = Guild {
            id: 2,
            name: "LANTERN bearers".into(),
            ..g.clone()
        };
        assert!(saves.save_guild(&clash).is_err(), "names are unique in any case");
    }
}
