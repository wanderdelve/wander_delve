//! A character's grid spots: the statuses it picked for the spots round each party grid cell, a
//! row each.

use rusqlite::params;
use wanderdelve_protocol::rails::GridSpot;

use crate::{Result, Saves};

impl Saves {
    /// A character's grid spots, by spot.
    pub fn grid_spots(&self, id: i64) -> Result<Vec<GridSpot>> {
        let mut q = self.conn.prepare(
            "SELECT spot, status, color, show FROM grid_spots WHERE character_id = ?1 ORDER BY spot",
        )?;
        let rows = q.query_map([id], |r| {
            Ok(GridSpot {
                spot: r.get(0)?,
                status: r.get(1)?,
                color: r.get(2)?,
                show: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Keeps a character's grid spots, in place of those it had.
    pub fn set_grid_spots(&self, id: i64, spots: &[GridSpot]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM grid_spots WHERE character_id = ?1", [id])?;
        for s in spots {
            tx.execute(
                "INSERT OR REPLACE INTO grid_spots (character_id, spot, status, color, show)
                    VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, s.spot, s.status, s.color, s.show],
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
    fn a_character_keeps_its_grid_spots() {
        let saves = Saves::in_memory().unwrap();
        let id = saves
            .create_character(&NewCharacter {
                player: "Nev".into(),
                origin: "stock/human".into(),
                ..Default::default()
            })
            .unwrap();
        assert!(saves.grid_spots(id).unwrap().is_empty());
        let spot = |spot: &str, status: &str, color: &str| GridSpot {
            spot: spot.into(),
            status: status.into(),
            color: color.into(),
            show: "dot".into(),
        };
        let spots = vec![spot("left", "renew", ""), spot("top", "shield", "#ffcc00")];
        saves.set_grid_spots(id, &spots).unwrap();
        assert_eq!(saves.grid_spots(id).unwrap(), spots);
        let read = saves.character(id).unwrap().unwrap();
        assert_eq!(read.grid_spots, spots, "they come with the character");
        saves.set_grid_spots(id, &[]).unwrap();
        assert!(saves.grid_spots(id).unwrap().is_empty());
    }
}
