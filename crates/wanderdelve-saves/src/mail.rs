//! Letters in the world's mail: from one character to another, or from an NPC by name with no
//! sender, with what's still on them, each item a row.

use rusqlite::{Connection, params};
use wanderdelve_protocol::rails::{Entry, Gear};

use crate::{Result, Saves, save_gear};

/// A letter as the save file keeps it. `sender` is 0 for one from an NPC, which `from_name`
/// names. `sent_at` is when it reaches its recipient, which for an NPC's can be later than it was
/// sent. `payment` marks a letter paying for one sent cash on delivery.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeptLetter {
    pub id: i64,
    pub key: String,
    pub sender: i64,
    pub from_name: String,
    pub recipient: i64,
    pub subject: String,
    pub body: String,
    pub gold: i64,
    pub cod: i64,
    pub items: Vec<Entry>,
    pub read: bool,
    pub returned: bool,
    pub payment: bool,
    pub sent_at: String,
    pub expires_at: String,
}

impl Saves {
    /// Every letter, oldest first.
    pub fn letters(&self) -> Result<Vec<KeptLetter>> {
        let mut out = Vec::new();
        let mut q = self.conn.prepare(
            "SELECT id, key, sender, from_name, recipient, subject, body, gold, cod, read, returned,
                payment, sent_at, expires_at FROM letters ORDER BY id",
        )?;
        for r in q.query_map([], |r| {
            Ok(KeptLetter {
                id: r.get(0)?,
                key: r.get(1)?,
                sender: r.get(2)?,
                from_name: r.get(3)?,
                recipient: r.get(4)?,
                subject: r.get(5)?,
                body: r.get(6)?,
                gold: r.get(7)?,
                cod: r.get(8)?,
                read: r.get(9)?,
                returned: r.get(10)?,
                payment: r.get(11)?,
                sent_at: r.get(12)?,
                expires_at: r.get(13)?,
                items: Vec::new(),
            })
        })? {
            out.push(r?);
        }
        let mut q = self
            .conn
            .prepare("SELECT entry FROM letter_items WHERE letter = ?1 ORDER BY slot")?;
        for l in &mut out {
            for e in q.query_map([l.id], |r| r.get::<_, String>(0))? {
                l.items.push(serde_json::from_str(&e?)?);
            }
        }
        Ok(out)
    }

    /// Keeps letters as they are now, and with them what a character wears and carries, all in
    /// one transaction, so the save file has both or neither.
    pub fn save_letters(&self, letters: &[KeptLetter], gear: Option<(i64, &Gear)>) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for l in letters {
            save_letter(&tx, l)?;
        }
        if let Some((id, g)) = gear {
            save_gear(&tx, id, g)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Forgets a letter.
    pub fn drop_letter(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM letters WHERE id = ?1", [id])?;
        Ok(())
    }
}

pub(crate) fn save_letter(conn: &Connection, l: &KeptLetter) -> Result<()> {
    conn.execute(
        "INSERT INTO letters (id, key, sender, from_name, recipient, subject, body, gold, cod, read,
            returned, payment, sent_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
         ON CONFLICT (id) DO UPDATE SET sender = excluded.sender, from_name = excluded.from_name,
            recipient = excluded.recipient, gold = excluded.gold, cod = excluded.cod,
            read = excluded.read, returned = excluded.returned, sent_at = excluded.sent_at,
            expires_at = excluded.expires_at",
        params![
            l.id,
            l.key,
            l.sender,
            l.from_name,
            l.recipient,
            l.subject,
            l.body,
            l.gold,
            l.cod,
            l.read,
            l.returned,
            l.payment,
            l.sent_at,
            l.expires_at
        ],
    )?;
    conn.execute("DELETE FROM letter_items WHERE letter = ?1", [l.id])?;
    for (slot, e) in l.items.iter().enumerate() {
        conn.execute(
            "INSERT INTO letter_items (letter, slot, entry) VALUES (?1, ?2, ?3)",
            params![l.id, slot as i64, serde_json::to_string(e)?],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_protocol::rails::Character;

    #[test]
    fn letters_are_kept_with_their_items_and_the_senders_gear() {
        let saves = Saves::in_memory().unwrap();
        for (id, name) in [(1, "Ada"), (2, "Bob")] {
            saves
                .import_character(&Character {
                    id,
                    name: name.into(),
                    gold: 50,
                    ..Default::default()
                })
                .unwrap();
        }
        let pelt = Entry {
            item: "pelt0001".into(),
            count: 3,
            ..Entry::default()
        };
        let mut l = KeptLetter {
            id: 1,
            key: "k1".into(),
            sender: 1,
            recipient: 2,
            subject: "Pelts".into(),
            gold: 10,
            items: vec![pelt.clone()],
            sent_at: "2026-12-09T00:00:00Z".into(),
            expires_at: "2027-01-08T00:00:00Z".into(),
            ..KeptLetter::default()
        };
        let gear = Gear {
            gold: 20,
            ..Gear::default()
        };
        saves
            .save_letters(std::slice::from_ref(&l), Some((1, &gear)))
            .unwrap();
        assert_eq!(saves.letters().unwrap(), vec![l.clone()]);
        assert_eq!(saves.character(1).unwrap().unwrap().gold, 20);
        l.items.clear();
        l.read = true;
        saves.save_letters(std::slice::from_ref(&l), None).unwrap();
        assert_eq!(saves.letters().unwrap(), vec![l]);
        saves.drop_letter(1).unwrap();
        assert!(saves.letters().unwrap().is_empty());
    }
}
