//! What a Game keeps of its Taverns: each one's roster of hirelings the game made, a row per
//! hireling by the Tavern and its place, and the Game's seed, which they're made from.

use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};

use crate::{Result, Saves};

/// The setting that holds the Game's seed.
const SEED: &str = "seed";

/// A hireling the game made for a Tavern, as the Game keeps it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeptHireling {
    /// Its place in its Tavern's roster.
    pub place: i64,
    pub name: String,
    pub origin: String,
    pub class: String,
    pub specialization: String,
    pub look: Map<String, Value>,
}

impl Saves {
    /// The Game's seed, made and kept the first time it's asked for.
    pub fn seed(&self) -> Result<u64> {
        if let Some(seed) = self.setting(SEED)?.and_then(|s| s.parse().ok()) {
            return Ok(seed);
        }
        let seed = fresh_seed();
        self.set_setting(SEED, Some(&seed.to_string()))?;
        Ok(seed)
    }

    /// Tavern `tavern`'s roster as it was kept, in order of place, or None where it has none yet.
    pub fn roster(&self, tavern: &str) -> Result<Option<Vec<KeptHireling>>> {
        let made: Option<i64> = self
            .conn
            .query_row("SELECT 1 FROM rosters WHERE tavern = ?1", [tavern], |r| r.get(0))
            .optional()?;
        if made.is_none() {
            return Ok(None);
        }
        let mut q = self.conn.prepare(
            "SELECT place, name, origin, class, specialization, look FROM hirelings
             WHERE tavern = ?1 ORDER BY place",
        )?;
        let rows = q.query_map([tavern], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get::<_, String>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (place, name, origin, class, specialization, look) = row?;
            out.push(KeptHireling {
                place,
                name,
                origin,
                class,
                specialization,
                look: serde_json::from_str(&look).unwrap_or_default(),
            });
        }
        Ok(Some(out))
    }

    /// Every Tavern's roster as it was kept, by the Tavern.
    pub fn rosters(&self) -> Result<std::collections::BTreeMap<String, Vec<KeptHireling>>> {
        let taverns: Vec<String> = {
            let mut q = self.conn.prepare("SELECT tavern FROM rosters ORDER BY tavern")?;
            q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        let mut out = std::collections::BTreeMap::new();
        for t in taverns {
            if let Some(roster) = self.roster(&t)? {
                out.insert(t, roster);
            }
        }
        Ok(out)
    }

    /// Keeps `hirelings` as Tavern `tavern`'s roster, in place of what it had.
    pub fn set_roster(&self, tavern: &str, hirelings: &[KeptHireling]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM hirelings WHERE tavern = ?1", [tavern])?;
        tx.execute(
            "INSERT INTO rosters (tavern) VALUES (?1) ON CONFLICT DO NOTHING",
            [tavern],
        )?;
        for h in hirelings {
            tx.execute(
                "INSERT INTO hirelings (tavern, place, name, origin, class, specialization, look)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    tavern,
                    h.place,
                    h.name,
                    h.origin,
                    h.class,
                    h.specialization,
                    serde_json::to_string(&h.look)?
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Drops the rosters of every Tavern but `taverns`, as a World without the rest has them.
    pub fn keep_rosters(&self, taverns: &[String]) -> Result<usize> {
        let mut gone = Vec::new();
        {
            let mut q = self.conn.prepare("SELECT tavern FROM rosters")?;
            for t in q.query_map([], |r| r.get::<_, String>(0))? {
                let t = t?;
                if !taverns.contains(&t) {
                    gone.push(t);
                }
            }
        }
        let tx = self.conn.unchecked_transaction()?;
        for t in &gone {
            tx.execute("DELETE FROM hirelings WHERE tavern = ?1", [t])?;
            tx.execute("DELETE FROM rosters WHERE tavern = ?1", [t])?;
        }
        tx.commit()?;
        Ok(gone.len())
    }
}

/// A seed no other Game is likely to have.
fn fresh_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default(),
    );
    h.finish()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::KeptHireling;
    use crate::Saves;

    fn hireling(place: i64, name: &str) -> KeptHireling {
        KeptHireling {
            place,
            name: name.into(),
            origin: "stock-gameplay:human".into(),
            class: "stock-gameplay:warrior".into(),
            specialization: "protector".into(),
            look: json!({"hair": "bun"}).as_object().unwrap().clone(),
        }
    }

    #[test]
    fn a_games_seed_is_made_once_and_kept() {
        let saves = Saves::in_memory().unwrap();
        let seed = saves.seed().unwrap();
        assert_eq!(saves.seed().unwrap(), seed);
    }

    #[test]
    fn a_taverns_roster_is_kept_in_order_of_place_and_none_till_made() {
        let saves = Saves::in_memory().unwrap();
        assert_eq!(saves.roster("main/p1").unwrap(), None);
        saves
            .set_roster("main/p1", &[hireling(4, "Bea"), hireling(0, "Ada")])
            .unwrap();
        let kept = saves.roster("main/p1").unwrap().unwrap();
        assert_eq!(kept, [hireling(0, "Ada"), hireling(4, "Bea")]);
        saves.set_roster("main/p1", &[hireling(1, "Cal")]).unwrap();
        assert_eq!(saves.roster("main/p1").unwrap().unwrap(), [hireling(1, "Cal")]);
        saves.set_roster("main/p2", &[]).unwrap();
        assert_eq!(
            saves.roster("main/p2").unwrap(),
            Some(vec![]),
            "made, with nothing in it"
        );
    }

    #[test]
    fn the_rosters_of_taverns_a_world_no_longer_has_are_dropped() {
        let saves = Saves::in_memory().unwrap();
        saves.set_roster("main/p1", &[hireling(0, "Ada")]).unwrap();
        saves.set_roster("main/p2", &[hireling(0, "Bea")]).unwrap();
        assert_eq!(saves.rosters().unwrap().len(), 2);
        assert_eq!(saves.keep_rosters(&["main/p2".into()]).unwrap(), 1);
        assert_eq!(saves.rosters().unwrap().keys().collect::<Vec<_>>(), ["main/p2"]);
        assert_eq!(saves.roster("main/p1").unwrap(), None);
        assert!(saves.roster("main/p2").unwrap().is_some());
    }
}
