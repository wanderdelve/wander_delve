//! Runs one bot on a connection to the game: it keeps the State, ticks the strategy and reports
//! the bot's movement, until the strategy quits or the connection closes. Then it stops moving
//! and leaves.

use std::sync::Arc;

use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{
    ClientMessage, CommandFromClient, LootRollFromClient, OpenLootFromClient, PickFromClient, ServerMessage,
    TakeLootFromClient,
};
use wanderdelve_rules::combat::Class;

use super::controls::Controls;
use super::log::Log;
use super::state::State;
use super::strategies::Strategy;

/// How often the strategy runs and the bot moves, in seconds.
pub const TICK: f64 = 0.1;

/// Finds a continent's ground by its key.
pub type GroundOf = Box<dyn Fn(&str) -> Option<Arc<dyn NavGround>> + Send>;

/// Finds one of the world's classes by its id.
pub type ClassOf = Box<dyn Fn(&str) -> Option<Arc<Class>> + Send>;

/// The bot's connection to the game.
pub trait Conn {
    /// The messages that have come since the last read, maybe none.
    fn read(&mut self) -> Vec<ServerMessage>;
    fn send(&mut self, m: ClientMessage);
    /// Why the connection closed, once it has.
    fn closed(&self) -> Option<String>;
    /// Leaves the game.
    fn close(&mut self);
}

pub struct Runner {
    pub strategy: Box<dyn Strategy>,
    pub log: Log,
    /// A continent's ground, or None for none.
    pub ground: GroundOf,
    /// One of the world's classes by id.
    pub class: ClassOf,
    /// Lines typed with a slash, such as "/invite Bobbe", sent once on entering.
    pub commands: Vec<String>,
    /// Has the bot open each body that holds something for it, take everything, greed on each
    /// group loot roll, and log what it gets, to test how kills share loot.
    pub loot: bool,
    pub state: State,
    pub controls: Controls,
    commanded: bool,
    last_tick: Option<f64>,
}

impl Runner {
    pub fn new(strategy: Box<dyn Strategy>) -> Runner {
        Runner {
            strategy,
            log: Log::discard(),
            ground: Box::new(|_| None),
            class: Box::new(|_| None),
            commands: Vec::new(),
            loot: false,
            state: State::default(),
            controls: Controls::new(),
            commanded: false,
            last_tick: None,
        }
    }

    /// Handles the messages that have come, ticks the strategy when a tick's due, and sends what
    /// the bot does. now is the time in seconds.
    pub fn step(&mut self, conn: &mut dyn Conn, now: f64) {
        for m in conn.read() {
            self.handle(&m, now);
        }
        if self.state.entered() && self.last_tick.is_none_or(|t| now - t >= TICK - 1e-9) {
            self.tick(now);
        }
        self.flush(conn);
    }

    fn flush(&mut self, conn: &mut dyn Conn) {
        for m in self.controls.outbox.drain(..) {
            self.log.verbose(|| serde_json::to_string(&m).unwrap_or_default());
            conn.send(m);
        }
    }

    fn tick(&mut self, now: f64) {
        let dt = self.last_tick.map_or(0.0, |t| now - t);
        self.controls.now = now; // for walk_to
        self.strategy.tick(&mut self.state, &mut self.controls, now);
        self.controls.advance(dt);
        self.controls.report(now);
        self.last_tick = Some(now);
    }

    fn send(&mut self, m: ClientMessage) {
        self.controls.outbox.push(m);
    }

    fn handle(&mut self, m: &ServerMessage, now: f64) {
        use ServerMessage as M;
        let raw = || serde_json::to_string(m).unwrap_or_default();
        if matches!(m, M::Moved(_)) {
            self.log.debug(raw);
        } else {
            self.log.verbose(raw);
        }
        self.state.now = now;
        self.state.apply(m);
        self.log_fight(m);
        match m {
            M::Error(e) => self.log.warn(&format!("server: {}", e.message)),
            M::PickClass(p) => {
                if let Some(class) = p.classes.first() {
                    self.log.info(&format!("Picking class {class}"));
                    self.send(ClientMessage::Pick(PickFromClient { class: class.clone() }));
                }
            }
            M::Welcome(w) => {
                let me = &w.you;
                self.state.class = (self.class)(&me.class);
                self.arrive(&me.continent.clone());
                let me = self.state.me.as_ref().expect("welcomed");
                let line = format!(
                    "Entered as {}, on {} at ({:.0}, {:.0}, {:.0})",
                    me.name, me.continent, me.at[0], me.at[1], me.at[2]
                );
                self.log.info(&line);
                if !self.commanded {
                    self.commanded = true;
                    for line in self.commands.clone() {
                        self.log.info(&format!("Typing {line}"));
                        self.send(ClientMessage::Command(CommandFromClient { line }));
                    }
                }
            }
            M::Teleport(t) => {
                self.arrive(&t.continent);
                let line = format!(
                    "The server moved the bot to {} at ({:.0}, {:.0}, {:.0})",
                    t.continent, t.at[0], t.at[1], t.at[2]
                );
                self.log.info(&line);
            }
            M::Forced(f) => {
                // An effect moved the bot, as a charge: it's there already, and goes on from there.
                if self.state.is_me(f.id) {
                    self.controls.stop();
                    self.controls.adopt(f.at, f.yaw);
                }
            }
            M::Correct(c) => {
                self.controls.adopt(c.at, c.yaw);
                let line = format!(
                    "The server put the bot back at ({:.0}, {:.0}, {:.0})",
                    c.at[0], c.at[1], c.at[2]
                );
                self.log.warn(&line);
            }
            M::Path(p) => {
                self.log.debug(|| {
                    let why = if p.why.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", p.why)
                    };
                    format!("The way to {:.0?} has {} places{why}", p.spot, p.places.len())
                });
                self.controls.path(p);
            }
            M::PartyInvite(p) => {
                // A bot joins any party it's asked to, so several can be put in one.
                self.log.info(&format!("Joining {}'s party", p.name));
                self.send(ClientMessage::Command(CommandFromClient {
                    line: "/accept".into(),
                }));
            }
            M::Lootable(_) | M::Loot(_) | M::LootRoll(_) | M::Log(_) if self.loot => self.take(m),
            M::Appear(a) => self.log.info(&format!("{} came near", a.character.name)),
            _ => {}
        }
    }

    /// Opens what the bot can loot, takes it all, greeds on rolls, and logs what it got.
    fn take(&mut self, m: &ServerMessage) {
        use ServerMessage as M;
        match m {
            M::Lootable(l) if l.has => self.send(ClientMessage::OpenLoot(OpenLootFromClient {
                id: l.id,
                key: l.key.clone(),
            })),
            M::Loot(l) => {
                let items: Vec<String> = l
                    .items
                    .iter()
                    .map(|it| format!("{} ({})", it.name, it.quality))
                    .collect();
                let line = format!(
                    "Loot on {}: {} copper, {}",
                    self.state.name_of(l.id),
                    l.gold,
                    items.join(", ")
                );
                self.log.info(&line);
                self.send(ClientMessage::TakeLoot(TakeLootFromClient {
                    id: l.id,
                    key: l.key.clone(),
                    slot: "all".into(),
                    ..TakeLootFromClient::default()
                }));
            }
            M::LootRoll(r) => {
                self.log.info(&format!("Rolling greed on {}", r.item.name));
                self.send(ClientMessage::LootRoll(LootRollFromClient {
                    roll: r.roll,
                    want: "greed".into(),
                }));
            }
            M::Log(l) if l.kind == "status" || l.kind == "reply" => {
                self.log.info(&format!("Log: {}", l.text));
            }
            _ => {}
        }
    }

    /// Logs what the bot does in a fight and what's done to it, so a run reads as a fight log.
    fn log_fight(&mut self, m: &ServerMessage) {
        use ServerMessage as M;
        let s = &self.state;
        let Some(me) = s.me.as_ref().map(|me| me.id) else {
            return;
        };
        let line = match m {
            M::Used(u) if u.id == me => format!("Used {} on {}", u.ability, s.name_of(u.target)),
            M::Refused(r) => {
                let what = if r.ability.is_empty() {
                    "auto-attack"
                } else {
                    &r.ability
                };
                format!("Refused {what}: {}", r.why)
            }
            M::Attacking(a) if a.target == 0 => "Stopped auto-attacking".into(),
            M::Attacking(a) => format!("Auto-attacking {}", s.name_of(a.target)),
            M::Died(d) => format!("{} died", s.name_of(d.id)),
            M::Hit(h) if h.from == me || h.on == me => {
                let mut with = if h.ability.is_empty() {
                    "a swing"
                } else {
                    &h.ability
                };
                if !h.ticked.is_empty() {
                    with = &h.ticked;
                }
                let what = if !h.avoided.is_empty() {
                    format!("{}d", h.avoided)
                } else if h.missed {
                    "missed".into()
                } else if h.crit {
                    format!("{} {:.0} (crit)", h.effect, h.amount)
                } else {
                    format!("{} {:.0}", h.effect, h.amount)
                };
                let line = format!(
                    "{} -> {}, {with}: {what}, {:.0}/{:.0} left",
                    s.name_of(h.from),
                    s.name_of(h.on),
                    h.health,
                    h.max_health
                );
                if h.on == me && h.health == 0.0 {
                    self.log.info(&line);
                    "The bot died".into()
                } else {
                    line
                }
            }
            _ => return,
        };
        self.log.info(&line);
    }

    /// Takes the bot's place and the ground from the state, on entering or being moved.
    fn arrive(&mut self, continent: &str) {
        let Some(me) = &self.state.me else { return };
        let (at, yaw) = (me.at, me.yaw);
        self.controls.stop();
        self.controls.ground = (self.ground)(continent);
        self.controls.adopt(at, yaw);
    }

    /// Whether the runner's stopped: the strategy quit, or the connection closed.
    pub fn done(&mut self, conn: &dyn Conn) -> bool {
        if let Some(why) = self.controls.quitting() {
            let line = if why.is_empty() {
                "The strategy quit.".to_string()
            } else {
                format!("The strategy quit: {why}.")
            };
            self.log.info(&line);
            return true;
        }
        if let Some(why) = conn.closed() {
            self.log.info(&format!("The server closed the connection: {why}"));
            return true;
        }
        false
    }

    /// Stops moving, says where, and leaves.
    pub fn shut_down(&mut self, conn: &mut dyn Conn, now: f64) {
        if conn.closed().is_some() {
            return;
        }
        self.log.info("Leaving...");
        if self.state.entered() {
            self.controls.stop();
            self.controls.report(now);
            self.flush(conn);
        }
        conn.close();
        self.log.info("Left.");
    }
}
