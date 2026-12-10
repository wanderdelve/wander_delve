//! Loot, as the server says it: the bodies that hold something for you, the lootable placed
//! objects on your continent and which of them hold something, what you've opened, and your
//! party's group loot rolls waiting on your answer.

use std::collections::BTreeSet;

use wanderdelve_protocol::messages::{LootFromServer, LootRollFromServer, LootableSpot, ServerMessage};

/// How near a body or lootable object you have to be to open it, in feet.
pub const LOOT_REACH_FT: f64 = 20.0;

/// A roll waiting on your answer, and till when, in the scene's seconds.
#[derive(Debug, Clone)]
pub struct Roll {
    pub roll: LootRollFromServer,
    pub until: f64,
}

#[derive(Debug, Default)]
pub struct Loot {
    /// The bodies that hold something for you, by id.
    pub bodies: BTreeSet<i64>,
    /// The lootable placed objects on your continent, and the keys of those known to hold nothing
    /// for you now. The server says whether one holds something as it's opened.
    pub spots: Vec<LootableSpot>,
    pub emptied: BTreeSet<String>,
    /// What you've opened, while it holds something.
    pub open: Option<LootFromServer>,
    pub rolls: Vec<Roll>,
    /// What auto-loot opened, by body id and object key, till the server says what it holds.
    auto: Option<(i64, String)>,
    /// Auto-loot's take of all it holds, waiting to be sent, and the window hidden while it's
    /// taken. What's left, as when your bags are full, shows.
    pub take_all: bool,
    pub hidden: bool,
}

impl Loot {
    /// Takes in what the server said, at `now` in seconds.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::Lootable(m) if m.key.is_empty() => {
                if m.has {
                    self.bodies.insert(m.id);
                } else {
                    self.bodies.remove(&m.id);
                }
            }
            ServerMessage::Lootable(m) => {
                if m.has {
                    self.emptied.remove(&m.key);
                } else {
                    self.emptied.insert(m.key.clone());
                }
            }
            ServerMessage::Lootables(m) => self.spots = m.lootables.clone(),
            ServerMessage::Loot(m) => {
                self.open = (!m.items.is_empty() || m.gold > 0).then(|| m.clone());
                let auto = self.auto.take_if(|(id, key)| *id == m.id && *key == m.key);
                self.take_all = auto.is_some() && self.open.is_some();
                self.hidden = self.take_all;
            }
            ServerMessage::LootRoll(m) => {
                self.rolls.retain(|r| r.roll.roll != m.roll);
                self.rolls.push(Roll {
                    roll: m.clone(),
                    until: now + m.seconds,
                });
            }
            ServerMessage::LootRollEnd(m) => self.rolls.retain(|r| r.roll.roll != m.roll),
            ServerMessage::Welcome(_) => *self = Loot::default(),
            _ => {}
        }
        // What's open goes once it holds nothing more for you.
        if let Some(open) = &self.open {
            let emptied = if open.key.is_empty() {
                !self.bodies.contains(&open.id)
            } else {
                self.emptied.contains(&open.key)
            };
            if emptied && matches!(message, ServerMessage::Lootable(_)) {
                self.open = None;
            }
        }
    }

    /// Opens body `id`, or placed object `key`, and with `auto` on, takes all it holds at once.
    pub fn opening(
        &mut self,
        id: i64,
        key: String,
        auto: bool,
    ) -> wanderdelve_protocol::messages::ClientMessage {
        self.auto = auto.then(|| (id, key.clone()));
        wanderdelve_protocol::messages::ClientMessage::OpenLoot(
            wanderdelve_protocol::messages::OpenLootFromClient { id, key },
        )
    }

    /// The rolls still waiting at `now`, dropping those run out.
    pub fn rolls_at(&mut self, now: f64) -> &[Roll] {
        self.rolls.retain(|r| r.until > now);
        &self.rolls
    }

    /// The lootable placed object within reach of `at`, not known to be empty, nearest first.
    pub fn spot_near(&self, at: [f64; 3]) -> Option<&LootableSpot> {
        self.spots
            .iter()
            .filter(|s| !self.emptied.contains(&s.key))
            .map(|s| (s, (s.at[0] - at[0]).hypot(s.at[1] - at[2])))
            .filter(|(_, gap)| *gap <= LOOT_REACH_FT)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(s, _)| s)
    }
}
