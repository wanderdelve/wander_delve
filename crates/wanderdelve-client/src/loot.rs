//! Loot, as the server says it: the bodies that hold something for you, the lootable placed
//! objects on your continent and which of them hold something, what you've opened, and your
//! party's group loot rolls waiting on your answer.

use std::collections::BTreeSet;

use wanderdelve_protocol::messages::{
    ClientMessage, LootFromServer, LootRollFromServer, LootableSpot, OpenLootFromClient, ServerMessage,
    TakeLootFromClient,
};

/// How near a body or lootable object you have to be to open it, in feet.
pub const LOOT_REACH_FT: f64 = 20.0;

/// How long auto-loot shows the window before its first take, in seconds.
pub const AUTO_FIRST_S: f64 = 0.35;
/// The pause before each take after the first.
pub const AUTO_NEXT_S: f64 = 0.08;
/// How long a row takes to slide out of the window.
pub const LEAVING_S: f64 = 0.16;

/// Auto-loot emptying what's open: a row at a time, gold first, each sliding out as it's taken.
#[derive(Debug, Clone, PartialEq)]
enum Emptying {
    /// Waiting on the server to say what the body or object holds.
    Opening { id: i64, key: String },
    /// Waiting till `until` to start the next row out.
    Waiting { until: f64 },
    /// Sliding row `slot` out, from `since`.
    Leaving { slot: String, since: f64 },
}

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
    /// What auto-loot is doing, while it empties what's open.
    emptying: Option<Emptying>,
    /// The rows of each take the server hasn't answered for yet, oldest first. They don't show.
    taking: Vec<Vec<String>>,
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
                // The server answers each take with what's left. One that still holds the row
                // taken was refused, as when your bags are full: what's left shows, and
                // auto-loot stops there.
                let same = self
                    .open
                    .as_ref()
                    .is_some_and(|open| open.id == m.id && open.key == m.key);
                if !same {
                    self.taking.clear();
                } else if !self.taking.is_empty() {
                    let taken = self.taking.remove(0);
                    if taken.iter().any(|slot| holds(m, slot)) {
                        self.taking.clear();
                        self.emptying = None;
                    }
                }
                self.open = (!m.items.is_empty() || m.gold > 0).then(|| m.clone());
                self.emptying = match self.emptying.take() {
                    Some(Emptying::Opening { id, key }) if id == m.id && key == m.key => {
                        Some(Emptying::Waiting {
                            until: now + AUTO_FIRST_S,
                        })
                    }
                    Some(Emptying::Opening { .. }) => None,
                    emptying if same => emptying,
                    _ => None,
                };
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
                self.close();
            }
        }
    }

    /// Closes what's open, stopping auto-loot.
    pub fn close(&mut self) {
        self.open = None;
        self.emptying = None;
        self.taking.clear();
    }

    /// What's open, less the rows taken that the server hasn't answered for.
    pub fn shown(&self) -> Option<LootFromServer> {
        let open = self.open.as_ref()?;
        let taking = || self.taking.iter().flatten();
        let gold = if taking().any(|s| s == "gold") {
            0
        } else {
            open.gold
        };
        let items: Vec<_> = open
            .items
            .iter()
            .filter(|item| !taking().any(|s| *s == item.at))
            .cloned()
            .collect();
        Some(LootFromServer {
            gold,
            items,
            ..open.clone()
        })
    }

    /// Takes row `slot` of what's open, a slot, `gold` or `all`: it stops showing at once, and
    /// what's left closes on nothing.
    pub fn take(&mut self, slot: &str) -> Option<ClientMessage> {
        let shown = self.shown()?;
        let message = ClientMessage::TakeLoot(TakeLootFromClient {
            id: shown.id,
            key: shown.key.clone(),
            slot: slot.into(),
            ..Default::default()
        });
        self.taking.push(match slot {
            "all" => rows(&shown),
            slot => vec![slot.to_owned()],
        });
        if self.shown().is_some_and(|left| rows(&left).is_empty()) {
            self.close();
        }
        Some(message)
    }

    /// Moves auto-loot on to `now`, giving the take to send when a row has slid out.
    pub fn auto_step(&mut self, now: f64) -> Option<ClientMessage> {
        match self.emptying.clone()? {
            Emptying::Opening { .. } => None,
            Emptying::Waiting { until } if now >= until => {
                match self.shown().and_then(|shown| rows(&shown).into_iter().next()) {
                    Some(slot) => self.emptying = Some(Emptying::Leaving { slot, since: now }),
                    None => self.emptying = None,
                }
                None
            }
            Emptying::Waiting { .. } => None,
            Emptying::Leaving { slot, since } if now >= since + LEAVING_S => {
                self.emptying = Some(Emptying::Waiting {
                    until: now + AUTO_NEXT_S,
                });
                self.take(&slot)
            }
            Emptying::Leaving { .. } => None,
        }
    }

    /// The row sliding out at `now`, and how far out it is, 0 to 1.
    pub fn leaving(&self, now: f64) -> Option<(&str, f32)> {
        match &self.emptying {
            Some(Emptying::Leaving { slot, since }) => {
                Some((slot, ((now - since) / LEAVING_S).clamp(0.0, 1.0) as f32))
            }
            _ => None,
        }
    }

    /// Whether auto-loot is emptying what's open, and wants frames drawn.
    pub fn emptying(&self) -> bool {
        self.emptying.is_some()
    }

    /// Opens body `id`, or placed object `key`, and with `auto` on, empties it a row at a time.
    pub fn opening(&mut self, id: i64, key: String, auto: bool) -> ClientMessage {
        self.emptying = auto.then(|| Emptying::Opening { id, key: key.clone() });
        ClientMessage::OpenLoot(OpenLootFromClient { id, key })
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

/// The rows `loot` shows, in the order auto-loot takes them: gold first, then each item.
fn rows(loot: &LootFromServer) -> Vec<String> {
    let gold = (loot.gold > 0).then(|| "gold".to_owned());
    gold.into_iter()
        .chain(loot.items.iter().map(|item| item.at.clone()))
        .collect()
}

/// Whether `loot` still holds row `slot`.
fn holds(loot: &LootFromServer, slot: &str) -> bool {
    rows(loot).iter().any(|s| s == slot)
}
