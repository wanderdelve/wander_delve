//! A sim: the game run on its own clock, which stands still till the sim moves it on, with seeded
//! dice, on a world it's given (simhub.go, simrails.go). Bots play through connections straight
//! to their players, with no socket between. Nothing here is reachable through the server's own
//! endpoints.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::mpsc as tmpsc;
use wanderdelve_combat::Time;
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{ClientMessage, Move};
use wanderdelve_protocol::rails::Character;
use wanderdelve_rules::combat::Pcg;
use wanderdelve_rules::items::Item;
use wanderdelve_world::World;

use super::{Event, Game, Out, SEND_QUEUE, TICK, time_of};

/// When every sim's clock starts, so the time of day is the same in each: 2026-01-01 12:00 UTC.
pub fn sim_epoch() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_767_268_800)
}

/// What a sim plays.
pub struct SimSetup {
    pub world: Arc<World>,
    pub seed: u64,
    /// What every continent's ground is, or None for the world's own.
    pub ground: Option<Arc<dyn NavGround>>,
    /// Every player fights as if alone in a dungeon for one, holding its solo buffs.
    pub alone: bool,
}

/// The game as a sim runs it.
pub struct SimGame {
    game: Game,
    clock: Arc<Mutex<SystemTime>>,
}

/// A bot's connection straight to its player: what it sends is handled at once, and what the
/// game sends waits till the bot reads it.
pub struct SimConn {
    pub id: i64,
    session: u64,
    rx: tmpsc::Receiver<Out>,
    /// Why it was dropped, once it was.
    pub closed: Option<String>,
}

/// What a sim reports of a unit.
#[derive(Clone, Debug, Default)]
pub struct SimUnit {
    pub id: i64,
    pub name: String,
    pub health: f64,
    pub max_health: f64,
    pub dead: bool,
    pub at: [f64; 3],
    pub mv: Move,
    /// A player's resources, and the most of each it can have.
    pub resources: BTreeMap<String, f64>,
    pub most: BTreeMap<String, f64>,
    /// Whether a mob's fighting someone, whom, and its threat on each unit fighting it.
    pub fighting: bool,
    pub target: i64,
    pub threat: BTreeMap<i64, f64>,
}

impl SimGame {
    pub fn new(s: SimSetup) -> SimGame {
        let clock = Arc::new(Mutex::new(sim_epoch()));
        let read = clock.clone();
        let mut game =
            Game::new(s.world, None).with_clock(Arc::new(move || *read.lock().expect("the sim's clock")));
        let mut dice = Pcg::new(s.seed, s.seed ^ 0x9e3779b97f4a7c15);
        let mut wear = Pcg::new(s.seed ^ 0x5bd1e995, s.seed);
        game.combat.set_roll(Box::new(move || dice.float64()));
        game.combat.set_wear_rolls(Box::new(move || wear.float64()));
        if s.ground.is_some() {
            game = game.without_ground();
        }
        game.combat.state.arena = s.ground;
        game.combat.state.alone = s.alone;
        SimGame { game, clock }
    }

    /// Leaves the ground unknown, as for a world with no plates.
    pub fn without_ground(mut self) -> SimGame {
        self.game = self.game.without_ground();
        self
    }

    /// Logs fights to out, as the server's combat log does.
    pub fn log_fights(&mut self, out: Box<dyn std::io::Write + Send>) {
        self.game.combat.state.logging = Some(Vec::new());
        self.game.logged = Some(super::meter::Logged {
            log: wanderdelve_combat::combatlog::CombatLog::new(Some(out)),
            ended: Arc::new(Mutex::new(Vec::new())),
            last_fight: std::collections::HashMap::new(),
        });
    }

    /// Has a character wear these items, whatever its bags hold, from when it enters.
    pub fn wear(&mut self, id: i64, gear: Vec<Item>) {
        self.game.sim_gear.insert(id, gear);
    }

    /// Brings a character in, connected straight to the sim.
    pub fn enter(&mut self, c: Character) -> Result<SimConn, String> {
        let (out, rx) = tmpsc::channel(SEND_QUEUE * 64);
        let id = c.id;
        let session = self.game.enter(c, out)?;
        Ok(SimConn {
            id,
            session,
            rx,
            closed: None,
        })
    }

    /// Hands the game what a bot sent, dropping it for what the game can't read.
    pub fn send(&mut self, conn: &mut SimConn, text: &str) {
        if conn.closed.is_some() {
            return;
        }
        match serde_json::from_str::<ClientMessage>(text) {
            Ok(message) => self.game.handle(Event::Message {
                id: conn.id,
                session: conn.session,
                message,
            }),
            Err(e) => {
                let why = format!("bad message: {e}");
                self.game.handle(Event::Drop {
                    id: conn.id,
                    session: conn.session,
                    why: why.clone(),
                });
                conn.closed = Some(why);
            }
        }
    }

    /// Hands the game a message a bot sent.
    pub fn send_message(&mut self, conn: &mut SimConn, message: ClientMessage) {
        if conn.closed.is_some() {
            return;
        }
        self.game.handle(Event::Message {
            id: conn.id,
            session: conn.session,
            message,
        });
    }

    /// What the game has sent a bot since it last read.
    pub fn read(&mut self, conn: &mut SimConn) -> Vec<String> {
        let mut got = Vec::new();
        while let Ok(o) = conn.rx.try_recv() {
            match o {
                Out::Text(t) => got.push(t),
                Out::Close(last) => {
                    got.extend(last);
                    conn.closed.get_or_insert_with(|| "dropped".to_string());
                }
            }
        }
        if got.is_empty() && conn.rx.is_closed() {
            conn.closed.get_or_insert_with(|| "dropped".to_string());
        }
        got
    }

    /// Takes a bot's player out, as its connection closing would.
    pub fn leave(&mut self, conn: &SimConn) {
        self.game.handle(Event::Leave {
            id: conn.id,
            session: conn.session,
        });
    }

    /// Moves the clock on a tick, firing what's due on the way at the time it's due, then steps
    /// the game.
    pub fn step(&mut self) {
        let to = self.now() + TICK;
        while let Some(due) = self.game.next_wake_at()
            && !time_of(to).before(due)
        {
            self.set_now(self.now().max(time_of_inverse(due)));
            self.game.wake_due();
        }
        self.set_now(to);
        self.game.tick();
    }

    /// How long the clock has run.
    pub fn seconds(&self) -> f64 {
        self.now()
            .duration_since(sim_epoch())
            .unwrap_or_default()
            .as_secs_f64()
    }

    /// Has a player start a fight short of full: with that share of its health, and of each
    /// resource that fills up at rest.
    pub fn start_short(&mut self, id: i64, health: f64, resources: f64) {
        self.game.combat.start_short(id, health, resources);
    }

    /// The players and the mobs, leaving out players' summons, which fight on their side.
    pub fn units(&self) -> (Vec<SimUnit>, Vec<SimUnit>) {
        let c = &self.game.combat;
        let mut players = Vec::new();
        let mut mobs = Vec::new();
        for id in c.unit_ids() {
            let Some(u) = c.unit(id, "") else { continue };
            let mut s = SimUnit {
                id,
                name: u.body.name.clone(),
                health: u.health,
                max_health: u.max_health,
                dead: u.body.dead,
                at: u.body.at,
                mv: u.body.mv.clone(),
                ..SimUnit::default()
            };
            if u.player {
                if let Some(p) = self.game.player(id) {
                    s.dead = p.dead;
                    s.mv = p.mv.clone();
                }
                if let Some(f) = &u.fighter {
                    s.resources = f.resources.clone();
                }
                s.most = c.most(id);
                players.push(s);
            } else if let Some(m) = &u.mob {
                if m.summon.is_some() {
                    continue; // a player's summon fights on their side, not one to kill
                }
                s.fighting = m.mind.mode == "fight";
                if s.fighting {
                    s.target = m.mind.target;
                    s.threat = m.mind.threat.clone();
                }
                mobs.push(s);
            }
        }
        (players, mobs)
    }

    /// The game itself, for what the sim doesn't wrap.
    pub fn game(&mut self) -> &mut Game {
        &mut self.game
    }

    fn now(&self) -> SystemTime {
        *self.clock.lock().expect("the sim's clock")
    }

    fn set_now(&self, t: SystemTime) {
        *self.clock.lock().expect("the sim's clock") = t;
    }
}

/// The wall time a game time stands for.
fn time_of_inverse(t: Time) -> SystemTime {
    UNIX_EPOCH + Duration::from_nanos(t.0.max(0) as u64)
}

/// A sim's characters as `Game::enter` takes them: none are saved.
pub fn sim_character(id: i64, name: &str) -> Character {
    Character {
        id,
        name: name.to_string(),
        ..Character::default()
    }
}
