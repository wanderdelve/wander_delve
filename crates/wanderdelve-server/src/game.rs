//! The game: one thread owning everything in play, stepping it on at a fixed tick and taking what
//! connections hand it between ticks. Players are entities in a `hecs` world, in the layer combat
//! works on (`layer.rs`), and each has a unit in combat (`fight.rs`), as do the training dummies
//! and the world's placed mobs (`mobs.rs`), which a thread of their own finds their ways round the
//! players for (`PathAhead`). Death, experience and loot are combat's, which the game asks for and
//! keeps (`death.rs`).
//!
//! Connections talk to it by `Event`s on a channel, and it talks back through each player's
//! `Outbox`, a bounded queue of JSON a connection writes out. A player whose queue is full can't keep
//! up and is dropped, as the Go server does.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{mpsc as tmpsc, oneshot};
use wanderdelve_combat::questobjects::USE_MOVE_FT;
use wanderdelve_combat::{Combat, CombatState, Entering, Time};
use wanderdelve_protocol::messages::{
    AbilityNumbersFromServer, AnsweredFromServer, AskingFromServer, Character as Shown, ClientMessage,
    ClientMove, CorrectFromServer, DayClock, ErrorFromServer, Move, MovedFromServer, PongFromServer,
    ServerMessage, ShutPortal, SnapshotFromServer, VanishFromServer, WelcomeFromServer,
};
use wanderdelve_protocol::rails::{Character, Position, Summon};
use wanderdelve_rules::combat::Build;
use wanderdelve_world::{SPAWN_SPREAD_FT, World};

use crate::motion::{self, Motion, Report, Terrain, Verdict};
use crate::saver::Saver;
use crate::stamps::parse_stamp;
use layer::Layer;
use path_asks::PathAsks;
use wanderdelve_ground::Ground;
use wanderdelve_nav::SeenBy;

mod achievements;
#[cfg(test)]
mod achievements_tests;
mod admin;
#[cfg(test)]
mod admin_tests;
mod commands;
mod copies;
#[cfg(test)]
mod copies_tests;
mod death;
mod fight;
#[cfg(test)]
mod fight_tests;
#[cfg(test)]
mod flags_tests;
mod home;
#[cfg(test)]
mod home_tests;
#[cfg(test)]
mod instanced_tests;
mod keeping;
#[cfg(test)]
mod keeping_tests;
mod ladders;
#[cfg(test)]
mod ladders_tests;
mod layer;
mod leaving;
#[cfg(test)]
mod leaving_tests;
mod mail;
pub(crate) use mail::LIFETIME as LETTER_LIFETIME;
mod hireling_bodies;
#[cfg(test)]
pub(crate) mod hireling_bodies_tests;
mod hireling_orders;
#[cfg(test)]
mod hireling_orders_tests;
mod hireling_play;
#[cfg(test)]
mod hireling_play_tests;
mod hiring;
#[cfg(test)]
mod hiring_tests;
#[cfg(test)]
mod mail_tests;
mod marks;
#[cfg(test)]
mod marks_tests;
pub mod meter;
mod mobs;
mod parties;
mod path_asks;
mod pausing;
mod portals;
#[cfg(test)]
mod portals_tests;
pub mod restart;
#[cfg(test)]
mod restart_tests;
pub mod sim;
#[cfg(test)]
mod sim_tests;
mod social;
#[cfg(test)]
mod social_tests;
mod stones;
pub use hiring::{HIRELING_IDS, is_hireling};
pub use stones::LINKSTONE_REACH_FT;
#[cfg(test)]
mod stones_tests;
mod taverns;
#[cfg(test)]
mod taverns_tests;
mod texts;
#[cfg(test)]
mod texts_tests;
mod warming;

/// How far you go, feet, between being told the gathering nodes a status of yours reveals.
const STRIDE_FT: f64 = 64.0;
/// How often the game steps on.
pub const TICK: Duration = Duration::from_millis(50);
/// How many messages wait for a player before it's taken as unable to keep up.
pub const SEND_QUEUE: usize = 256;
/// A tile's width, feet.
pub const TILE_FT: f64 = 512.0;
/// How far round your tile you see others, in tiles: 1 is the 3×3 tiles around you.
pub const NEAR_TILES: i64 = 1;
/// How often positions that have changed are saved, seconds, besides on leaving, on crossing into
/// another plate and on stopping.
pub const SAVE_EVERY: f64 = 30.0;
/// A plate's width, feet.
pub const PLATE_FT: f64 = 4096.0;
/// A whole day and night.
pub const DAY_LENGTH: Duration = Duration::from_secs(110 * 60);
/// When the day clock began, at the start of a dawn: 2026-01-01 UTC.
pub const DAY_EPOCH_UNIX: u64 = 1_767_225_600;

/// What a connection's writer gets.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Text(String),
    /// Send this last, if any, and close.
    Close(Option<String>),
}

pub type Outbox = tmpsc::Sender<Out>;

/// What connections hand the game.
pub enum Event {
    /// A character comes into the game. The answer is the session's number, or why it can't.
    Enter {
        character: Box<Character>,
        out: Outbox,
        reply: oneshot::Sender<Result<u64, String>>,
    },
    /// A message from a player's connection.
    Message {
        id: i64,
        session: u64,
        message: ClientMessage,
    },
    /// A connection closed.
    Leave { id: i64, session: u64 },
    /// A connection sent what it shouldn't: drop it, telling it why.
    Drop { id: i64, session: u64, why: String },
    /// Stop: answered once everyone's position is saved.
    Stop(oneshot::Sender<()>),
    /// The server restarts in this many seconds: warn everyone, answering how many are playing.
    Restarting(i64, oneshot::Sender<usize>),
    /// Save everyone, stop the game and its clock, and answer once they're on disk.
    Pause(oneshot::Sender<()>),
    /// Go on from where it paused.
    Resume,
}

/// A player in the game.
pub struct Player {
    pub id: i64,
    /// Which connection it plays through: a character entering again gets a new one.
    pub session: u64,
    pub name: String,
    pub look: serde_json::Value,
    /// Its class's id and its level, as others see them: none and 0 without a class.
    pub class: String,
    pub level: i64,
    pub continent: String,
    pub at: [f64; 3],
    pub yaw: f64,
    pub mv: Move,
    /// Its movement checks.
    pub motion: Motion,
    /// Where it's just come out of a portal, till it reports from there (portals.rs).
    came_out: Option<portals::CameOut>,
    /// The continent it was last told of shut portals on, and those.
    shut_portals: (String, Vec<ShutPortal>),
    /// Where it was last saved.
    saved: Position,
    out: Outbox,
    /// How many ways it can ask for.
    path_asks: PathAsks,
    /// How it's been shown each stealthed unit near it, by id.
    shades: HashMap<i64, &'static str>,
    /// Whether those near it were last told it's busy using something.
    using: bool,
    /// Its action bars as it set them, and its phone's.
    pub bars: Option<Vec<Vec<String>>>,
    pub phone_bars: Option<Vec<Vec<String>>>,
    /// The statuses it picked for the spots round each party grid cell.
    pub grid_spots: Vec<wanderdelve_protocol::rails::GridSpot>,
    /// Whether it lies dead, or is a ghost, as others see it; and where a ghost's body lies.
    dead: bool,
    ghost: bool,
    corpse: Option<wanderdelve_combat::death::Corpse>,
    /// Its origin's arrival, which serves as a graveyard on a continent with none: continent, x, z.
    spawn: Option<(String, [f64; 2])>,
    /// When it last looted each lootable object, by its looted key.
    looted: HashMap<String, Time>,
    /// The summons that stay with it, as last saved.
    saved_summons: Vec<Summon>,
    /// Its health, cooldowns and statuses as last saved, without when.
    saved_kept: String,
    /// When it's logged off, while it's logging off; whether it has; and when it leaves the
    /// world, while it lingers after its connection ended.
    pub log_off_at: Option<Time>,
    /// Whether it may use the admin commands, and whether it hears what each hit came to.
    pub admin: bool,
    pub combat_debug: bool,
    /// The placed id of the innkeeper it calls home, or empty.
    pub home: String,
    pub logged_off: bool,
    pub linger_until: Option<Time>,
    /// What it's read and the secrets it's found, by key, each with the zone it was in; the
    /// locations it's discovered; and the zone and location it's in now.
    pub read: BTreeMap<String, String>,
    pub found: BTreeMap<String, String>,
    pub discovered: BTreeSet<String>,
    pub zone: String,
    pub location: String,
    /// The origin it was made as, and the achievement whose title it picked.
    pub origin: String,
    pub title: String,
}

/// A handle connections use to reach the game.
#[derive(Clone)]
pub struct GameHandle {
    tx: mpsc::Sender<Event>,
}

impl GameHandle {
    pub fn send(&self, e: Event) -> bool {
        self.tx.send(e).is_ok()
    }

    /// Asks the game in to take a character in.
    pub async fn enter(&self, character: Character, out: Outbox) -> Result<u64, String> {
        let (reply, rx) = oneshot::channel();
        if !self.send(Event::Enter {
            character: Box::new(character),
            out,
            reply,
        }) {
            return Err("the game has stopped".into());
        }
        rx.await.unwrap_or_else(|_| Err("the game has stopped".into()))
    }

    /// Warns everyone playing that the server restarts in `secs` seconds, and says how many are.
    pub async fn restarting(&self, secs: i64) -> usize {
        let (reply, rx) = oneshot::channel();
        if !self.send(Event::Restarting(secs, reply)) {
            return 0;
        }
        rx.await.unwrap_or(0)
    }

    /// Pauses the game, saving everyone first, without waiting for it.
    pub fn pause(&self) {
        self.send(Event::Pause(oneshot::channel().0));
    }

    /// Goes on from where `pause` stopped.
    pub fn resume(&self) {
        self.send(Event::Resume);
    }

    /// Stops the game, saving everyone first.
    pub async fn stop(&self) {
        let (reply, rx) = oneshot::channel();
        if self.send(Event::Stop(reply)) {
            let _ = rx.await;
        }
    }
}

pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// Presses waiting on time, to fire as it ends: when, and whose.
type Wakes = Arc<Mutex<Vec<(Time, i64)>>>;

pub struct Game {
    world: Arc<World>,
    /// Combat, on the layer that holds the players.
    combat: Combat<Layer>,
    next_session: u64,
    /// The game's clock, which stops while it's paused, and the one it's on, which doesn't.
    now: Clock,
    unpaused: Clock,
    pause: pausing::Pause,
    /// When positions were last saved, by the clock.
    saved_at: f64,
    /// How many ways players have asked for this tick.
    player_searches: usize,
    /// Whether the training dummies and mobs are up, which they go as the first player enters.
    placed: bool,
    wakes: Wakes,
    /// Searches ahead of the mobs round players, on a thread of its own, and when it was last
    /// told where they are, by the clock.
    ahead: Option<Arc<wanderdelve_nav::PathAhead>>,
    ahead_at: f64,
    /// What's kept of characters that left lately.
    left: keeping::Left,
    /// Whether the ground's made ahead of players, and when it was last asked for near them.
    warming: bool,
    warmed_at: Time,
    /// The gear a sim gives characters to wear in place of their bags', by character, and
    /// hirelings' bodies wear.
    sim_gear: HashMap<i64, Vec<wanderdelve_rules::items::Item>>,
    /// Hirelings' bodies, by id.
    bodies: BTreeMap<i64, hireling_bodies::Body>,
    /// The combat log, when it's on.
    logged: Option<meter::Logged>,
    /// The restart warnings still to give: when, and how many seconds they say are left.
    restart_warnings: Vec<(Time, i64)>,
    /// Chat, ignores, allies, friends and zones.
    social: social::Social,
    /// The World's dungeons and the copies there are of them.
    copies: copies::Copies,
    /// The marks over targets each party, or player alone, sees.
    marks: marks::Marks,
}

impl Game {
    pub fn new(world: Arc<World>, saver: Option<Saver>) -> Game {
        let grounds = world
            .continents
            .iter()
            .map(|c| (c.key.clone(), Arc::new(Ground::of(world.source.clone(), &c.key))))
            .collect();
        let mut combat = Combat::new(
            Layer::new(world.clone(), grounds, saver),
            Box::new(|| Time::ZERO),
            Box::new(wanderdelve_rules::combat::random),
        );
        combat.set_items(world.items.clone());
        combat.set_creatures(&world.creatures);
        combat.set_profession_drops(world.profession_drops.clone());
        let unpaused: Clock = Arc::new(SystemTime::now);
        let pause = pausing::Pause::default();
        let mut game = Game {
            copies: copies::Copies::of(&world),
            marks: marks::Marks::default(),
            world,
            combat,
            next_session: 0,
            now: pause.on(unpaused.clone()),
            unpaused,
            pause,
            saved_at: 0.0,
            player_searches: 0,
            placed: false,
            wakes: Arc::new(Mutex::new(Vec::new())),
            ahead: None,
            ahead_at: f64::NEG_INFINITY,
            social: social::Social::default(),
            left: keeping::Left::default(),
            restart_warnings: Vec::new(),
            logged: None,
            warming: false,
            warmed_at: Time::ZERO,
            sim_gear: HashMap::new(),
            bodies: BTreeMap::new(),
        };
        game.hook_clock();
        game.read_lootables();
        game
    }

    /// Leaves the ground unknown, as for a world with no plates: heights are the client's to say.
    pub fn without_ground(mut self) -> Game {
        self.combat.state.grounds.clear();
        self.read_lootables();
        self
    }

    /// Uses another clock, for tests.
    pub fn with_clock(mut self, now: Clock) -> Game {
        self.now = self.pause.on(now.clone());
        self.unpaused = now;
        self.saved_at = self.seconds();
        self.hook_clock();
        self
    }

    /// Has combat go by the game's clock, and wake a press waiting on time as the time comes.
    fn hook_clock(&mut self) {
        self.combat.state.clock = self.now.clone();
        let now = self.now.clone();
        self.combat.set_clock(Box::new(move || time_of(now())));
        let now = self.now.clone();
        let wakes = self.wakes.clone();
        self.combat.wake = Some(Box::new(move |u, wait| {
            if let Ok(mut w) = wakes.lock() {
                w.push((time_of(now()).add(wait), u));
            }
        }));
    }

    /// Runs the game on a thread of its own, till it's told to stop or every handle's gone.
    pub fn start(self) -> GameHandle {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("game".into())
            .spawn(move || self.run(rx))
            .expect("starting the game thread");
        GameHandle { tx }
    }

    fn run(mut self, rx: mpsc::Receiver<Event>) {
        let mut next = Instant::now() + TICK;
        loop {
            let mut wait = next.saturating_duration_since(Instant::now());
            if let Some(wake) = self.next_wake() {
                wait = wait.min(wake);
            }
            // Paused, it only answers what it's sent.
            let sent = if self.pause.paused() {
                rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(wait)
            };
            match sent {
                Ok(Event::Stop(reply)) => {
                    self.stop();
                    let _ = reply.send(());
                    return;
                }
                Ok(e) => self.handle(e),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if Instant::now() >= next {
                        self.tick();
                        next += TICK;
                        // A tick that ran long doesn't make the next ones bunch up.
                        let now = Instant::now();
                        if next < now {
                            next = now + TICK;
                        }
                    } else {
                        self.wake_due();
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.stop();
                    return;
                }
            }
        }
    }

    /// Steps the game on: saves what's due, and moves combat on.
    pub fn tick(&mut self) {
        self.player_searches = 0;
        let now = self.seconds();
        if self.saved_at == 0.0 {
            self.saved_at = now;
        }
        if now - self.saved_at >= SAVE_EVERY {
            self.saved_at = now;
            self.save_all();
        }
        let time = self.time();
        self.combat.tick(time);
        self.tick_log(time);
        self.reshade();
        self.show_using();
        self.combat.release_due(time);
        self.wake_due();
        self.settle();
        self.look_ahead(now);
        self.place_hirelings();
        self.tell_parties();
        self.tell_hirelings();
        self.tell_marks();
        self.check_mail(now);
        self.catch_up_achievements();
        self.show_resting(time);
        self.leavings(time);
        self.tend_copies(now);
        self.tell_shut_portals(now);
        self.warn_of_restart(time);
        self.warm_near_players(time);
        self.settle();
    }

    /// Builds rested experience for players resting, and shows who's in a rest area.
    fn show_resting(&mut self, now: Time) {
        let ids: Vec<i64> = self.combat.state.by_id.keys().copied().collect();
        for id in ids {
            self.combat.show_resting(id, now);
            self.combat.show_solo(id, now);
        }
    }

    /// How long till the next press waiting on time can fire.
    fn next_wake(&self) -> Option<Duration> {
        let left = self.next_wake_at()?.sub(self.time()).max(0);
        Some(Duration::from_nanos(left as u64))
    }

    /// When the first press waiting on time is due, if one is.
    fn next_wake_at(&self) -> Option<Time> {
        let wakes = self.wakes.lock().ok()?;
        wakes.iter().map(|(at, _)| *at).min()
    }

    /// Fires the presses whose wait is over.
    fn wake_due(&mut self) {
        let now = self.time();
        let due: Vec<i64> = match self.wakes.lock() {
            Ok(mut wakes) => {
                let due = wakes
                    .iter()
                    .filter(|(at, _)| !now.before(*at))
                    .map(|(_, u)| *u)
                    .collect();
                wakes.retain(|(at, _)| now.before(*at));
                due
            }
            Err(_) => return,
        };
        for u in due {
            self.combat.fire_queued(u, now);
        }
        self.settle();
    }

    /// Finishes what combat left for the game: shows those a move effect took near each other,
    /// and drops the players who couldn't keep up with what it told them.
    fn settle(&mut self) {
        loop {
            self.log_told();
            self.count_deeds();
            self.settle_homes();
            let relocated = std::mem::take(&mut self.combat.state.relocated);
            let behind = std::mem::take(&mut self.combat.state.behind);
            let appearing = std::mem::take(&mut self.combat.state.appearing);
            let carrying = std::mem::take(&mut self.combat.state.carrying);
            if relocated.is_empty() && behind.is_empty() && appearing.is_empty() && carrying.is_empty() {
                return;
            }
            for (who, to) in appearing {
                let c = self
                    .mob_shown(who)
                    .or_else(|| self.player(who).map(|p| shown(&p)));
                if let Some(c) = c {
                    self.show_to(to, c);
                }
            }
            for id in carrying {
                self.combat.send_bags(id);
                self.save_gear(id);
            }
            for r in relocated {
                // Combat turns it as it moves it.
                let yaw = self.combat.get(r.id).map(|u| u.body.yaw);
                if let (Some(yaw), Some(mut p)) = (yaw, self.player_mut(r.id)) {
                    p.yaw = yaw;
                }
                for o in r.came {
                    self.show(r.id, o);
                    self.show(o, r.id);
                }
                self.show_mobs(r.id, &r.was_continent, r.was_at);
                if self.player(r.id).is_some_and(|p| p.continent != r.was_continent) {
                    self.greet_place(r.id);
                }
            }
            for id in behind {
                tracing::warn!(character = id, "dropped: couldn't keep up with what it was sent");
                self.remove(id);
            }
        }
    }

    /// Saves where everyone is that's moved since it was last saved.
    pub fn save_all(&mut self) {
        let ids: Vec<i64> = self.combat.state.by_id.keys().copied().collect();
        for id in ids {
            self.save(id);
        }
    }

    /// Saves where a player is and the summons that stay with it, if they've changed.
    fn save(&mut self, id: i64) {
        self.combat.state.save(id);
        self.save_kept(id);
        let staying: Vec<Summon> = self
            .combat
            .staying(id)
            .iter()
            .filter_map(|k| serde_json::to_value(k).ok())
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect();
        let Some(mut p) = self.player_mut(id) else {
            return;
        };
        if p.saved_summons != staying {
            p.saved_summons = staying.clone();
            drop(p);
            if let Some(saver) = self.saver() {
                saver.save_summons(id, staying);
            }
        }
    }

    fn saver(&self) -> Option<&Saver> {
        self.combat.state.saver.as_ref()
    }

    /// What's needed before stopping.
    pub fn stop(&mut self) {
        if let Some(ahead) = self.ahead.take() {
            ahead.stop();
        }
        self.save_now();
    }

    /// Saves everyone, and waits till it's on disk.
    fn save_now(&mut self) {
        self.save_all();
        if let Some(saver) = self.saver() {
            saver.flush_blocking();
        }
    }

    pub fn handle(&mut self, e: Event) {
        match e {
            Event::Enter {
                character,
                out,
                reply,
            } => {
                let _ = reply.send(self.enter(*character, out));
            }
            Event::Message { id, session, message } => self.message(id, session, message),
            Event::Leave { id, session } => {
                if self.session_of(id) == Some(session) {
                    self.connection_ended(id);
                }
            }
            Event::Drop { id, session, why } => {
                if self.session_of(id) == Some(session) {
                    self.drop_player(id, &why);
                }
            }
            Event::Restarting(secs, reply) => {
                let _ = reply.send(self.restarting(secs));
            }
            Event::Stop(reply) => {
                self.stop();
                let _ = reply.send(());
            }
            Event::Pause(reply) => {
                self.save_now();
                self.pause.stop((self.unpaused)());
                let _ = reply.send(());
            }
            Event::Resume => self.pause.go_on((self.unpaused)()),
        }
        self.settle();
    }

    /// How many are playing.
    pub fn playing(&self) -> usize {
        self.combat.state.by_id.len()
    }

    pub fn player(&self, id: i64) -> Option<hecs::Ref<'_, Player>> {
        self.combat.state.player(id)
    }

    fn player_mut(&self, id: i64) -> Option<hecs::RefMut<'_, Player>> {
        self.combat.state.player_mut(id)
    }

    /// Where a character arriving at (x, z) on a continent lands: somewhere it can stand within
    /// `within` feet of where it stands there.
    fn arriving(&mut self, continent: &str, x: f64, z: f64, within: f64) -> [f64; 3] {
        let at = self.standing(continent, x, z);
        self.combat.state.arrival(continent, at, within)
    }

    fn session_of(&self, id: i64) -> Option<u64> {
        self.player(id).map(|p| p.session)
    }

    fn grounds(&self) -> &HashMap<String, Arc<Ground>> {
        &self.combat.state.grounds
    }

    /// Where a character put at (x, z) on a continent stands: on its ground, or a swimming depth
    /// under deep water; at 0 where the ground isn't known or can't be read.
    fn standing(&self, continent: &str, x: f64, z: f64) -> [f64; 3] {
        let Some(g) = self.grounds().get(continent) else {
            return [x, 0.0, z];
        };
        g.standing(x, z).unwrap_or_else(|e| {
            tracing::error!(%continent, err = %e, "reading the ground for a spawn");
            [x, 0.0, z]
        })
    }

    /// Places a character: where it last was, if the world still has that continent, or where its
    /// origin starts. A character already playing is dropped from its old connection, and carries on
    /// from where it is. It comes into combat with its class, as its origin plays it, its level,
    /// as far as the world's cap, and its build.
    fn enter(&mut self, c: Character, out: Outbox) -> Result<u64, String> {
        let social = Character {
            id: c.id,
            name: c.name.clone(),
            persona_id: c.persona_id,
            user_id: c.user_id,
            handle: c.handle.clone(),
            ignores: c.ignores.clone(),
            allies: c.allies.clone(),
            ..Character::default()
        };
        let origin = c.origin.clone().unwrap_or_default();
        if !origin.is_empty() && !self.world.offers(&origin) {
            return Err("this world no longer offers your character's origin".into());
        }
        let spawn = self.world.spawn_of(&origin, c.start).cloned();
        if !origin.is_empty() && spawn.is_none() {
            return Err("your character's origin no longer has the spawn it was made to start at".into());
        }
        let class_id = c.class.clone().unwrap_or_default();
        if self.world.class(&class_id).is_some() && !self.world.allows(&origin, &class_id) {
            return Err("this world no longer lets your character's origin take its class".into());
        }
        self.make_test_copy(&c);
        let (mut continent, mut at, mut yaw) = match (self.left_at(&c), &spawn) {
            (Some(p), _) => (p.continent, p.at, p.yaw),
            (_, Some(s)) => {
                let (on, x, z, yaw) = (s.continent.clone(), s.at[0], s.at[1], s.yaw);
                let at = self.arriving(&on, x, z, SPAWN_SPREAD_FT);
                (on, at, yaw)
            }
            _ => return Err("this world has no spawn point".into()),
        };
        let was_in = self.player(c.id).is_some();
        if let Some(old) = self.player(c.id) {
            (continent, at, yaw) = (old.continent.clone(), old.at, old.yaw);
        }
        let spawn_at = spawn.map(|s| (s.continent, s.at));
        if self.combat.state.by_id.contains_key(&c.id) {
            self.drop_player(c.id, "you entered the game somewhere else");
        }
        // Reading the plate it's on now spares the tick the wait when the first report comes.
        if let Some(g) = self.grounds().get(&continent) {
            let _ = g.at(at[0], at[2]);
        }
        self.place_mobs();
        let class = self.world.class_as(&class_id, &origin);
        let level = c.level.max(1).min(self.world.level_cap);
        let mut kept = c.kept.clone().unwrap_or_default();
        self.find_corpse(&c, &mut kept);
        let summons = kept
            .summons
            .iter()
            .filter_map(|k| serde_json::to_value(k).ok())
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect();
        let mv = Move {
            gait: "run".into(),
            ..Default::default()
        };
        let look = if c.look.is_null() {
            serde_json::json!({})
        } else {
            c.look.clone()
        };
        // A look made or changed outside the builder is brought inside its origin's body.
        let look = wanderdelve_world::bodybase::within_base(&look, self.world.made_as(&origin).as_ref());
        // What it has, before its fight, which counts what it wears. One still in has newer bags
        // than its save, if a save hasn't landed.
        let build = Build {
            specialization: c.specialization.clone().unwrap_or_default(),
            talents: c.talents.clone(),
        };
        if !was_in {
            self.combat.set_bags(c.id, death::bags_from(&c));
            self.combat.set_lore(c.id, &c.quests, &c.standings, &c.flags);
            self.combat
                .set_professions(c.id, layer::known_professions(&c.professions));
        }
        if self.combat.give_starting(c.id, class.as_deref(), &build, level) {
            self.save_gear(c.id);
        }
        let look = self.combat.add_player(&Entering {
            id: c.id,
            name: c.name.clone(),
            continent: continent.clone(),
            at,
            yaw,
            mv: mv.clone(),
            look,
            class: class.clone(),
            level,
            build,
            summons,
            gear: self.sim_gear.get(&c.id).cloned().unwrap_or_default(),
            fixed_gear: self.sim_gear.contains_key(&c.id),
            ..Entering::default()
        });
        self.next_session += 1;
        // Put back before it's in, so it's told of none of it but by its greeting, as in Go.
        self.restore(
            c.id,
            c.rested_at.as_deref().unwrap_or(""),
            c.xp,
            c.rested,
            c.resting,
            &kept,
        );
        self.restore_kept(c.id, c.kept.as_ref());
        let death = self.combat.death(c.id).cloned().unwrap_or_default();
        let p = Player {
            id: c.id,
            session: self.next_session,
            name: c.name,
            look,
            class: class.as_ref().map(|k| k.id.clone()).unwrap_or_default(),
            level: if class.is_some() { level } else { 0 },
            // Where it is now is what's saved; this comes before continent, which moves it.
            saved: Position {
                continent: continent.clone(),
                at,
                yaw,
            },
            continent,
            at,
            yaw,
            mv,
            motion: Motion::new(self.seconds()),
            came_out: None,
            shut_portals: Default::default(),
            out,
            path_asks: PathAsks::default(),
            shades: HashMap::new(),
            using: false,
            bars: c.bars,
            phone_bars: c.phone_bars,
            grid_spots: c.grid_spots,
            dead: death.state == wanderdelve_combat::death::Life::Dead,
            ghost: death.state == wanderdelve_combat::death::Life::Ghost,
            corpse: death
                .corpse
                .filter(|_| death.state == wanderdelve_combat::death::Life::Ghost),
            spawn: spawn_at,
            looted: c
                .looted
                .iter()
                .filter_map(|l| Some((l.object.clone(), parse_stamp(&l.at)?)))
                .collect(),
            saved_summons: kept.summons.clone(),
            saved_kept: String::new(),
            log_off_at: None,
            home: c.home.clone().unwrap_or_default(),
            admin: c.system_admin,
            combat_debug: false,
            logged_off: false,
            linger_until: None,
            read: c
                .read
                .iter()
                .map(|r| (r.readable.clone(), r.zone.clone()))
                .collect(),
            found: c
                .found
                .iter()
                .map(|f| (f.secret.clone(), f.zone.clone()))
                .collect(),
            discovered: c.discovered.iter().cloned().collect(),
            zone: String::new(),
            location: String::new(),
            origin: c.origin.clone().unwrap_or_default(),
            title: c.title.clone(),
        };
        let id = p.id;
        let session = p.session;
        let e = self.combat.state.ecs.spawn((p,));
        self.combat.state.by_id.insert(id, e);

        let you = self.player(id).map(|p| shown(&p)).unwrap_or_default();
        let you = self.shown_to(id, you.clone()).unwrap_or(you);
        self.send(
            id,
            &ServerMessage::Welcome(WelcomeFromServer {
                you,
                layer: 1,
                day: self.day(),
            }),
        );
        self.greet_near(id);
        self.greet_death(id);
        self.greet_effect_areas(id);
        self.greet_fight(id);
        self.greet_loot(id);
        self.combat.greet_standings(id);
        self.combat.greet_flags(id);
        self.combat.greet_quests(id);
        if !hiring::is_hireling(id) {
            self.social_enter(&social);
        }
        self.greet_mail(id);
        self.greet_texts(id);
        self.greet_ladders(id);
        self.greet_home(id);
        self.start_achievements(id, &c.achievements, &c.achievements_version);
        self.settle();
        Ok(session)
    }

    /// Shows a player entering who's around it, the mobs first, then ghosts' bodies, and it to
    /// them.
    fn greet_near(&mut self, id: i64) {
        let Some((continent, at)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return;
        };
        let mut characters = Vec::new();
        for m in self.mobs_near(&continent, at) {
            if let Some(c) = self.mob_shown(m).and_then(|c| self.shown_to(id, c)) {
                characters.push(c);
            }
        }
        characters.extend(self.combat.state.bodies_near(&continent, at));
        for o in self.near(id) {
            if let Some(c) = self
                .player(o)
                .map(|o| shown(&o))
                .and_then(|c| self.shown_to(id, c))
            {
                characters.push(c);
            }
            self.show(id, o);
        }
        self.send(id, &ServerMessage::Snapshot(SnapshotFromServer { characters }));
    }

    fn message(&mut self, id: i64, session: u64, message: ClientMessage) {
        if self.session_of(id) != Some(session) {
            return;
        }
        let ask = ask_of(&message);
        if ask > 0 {
            self.send(id, &ServerMessage::Asking(AskingFromServer { ask }));
            self.combat.state.asked.set(Some((id, false)));
        }
        self.answer_message(id, message);
        self.open_asked_mail();
        self.open_asked_taverns();
        self.read_asked_texts();
        self.settle();
        if ask > 0 {
            let refused = self.combat.state.asked.take().is_some_and(|(_, r)| r);
            self.send(id, &ServerMessage::Answered(AnsweredFromServer { ask, refused }));
        }
    }

    /// Does what a player asked.
    fn answer_message(&mut self, id: i64, message: ClientMessage) {
        match message {
            ClientMessage::Ping(_) => self.send(id, &ServerMessage::Pong(PongFromServer {})),
            ClientMessage::Move(m) if self.lying_dead(id, Some(m.at)) => {}
            ClientMessage::Heartbeat(_) if self.lying_dead(id, None) => {}
            ClientMessage::Move(m) => {
                let report = Report {
                    t: m.t,
                    at: m.at,
                    mv: m.r#move.as_ref().map(move_of),
                };
                self.moved(id, report, m.yaw);
            }
            ClientMessage::Heartbeat(m) => self.moved(
                id,
                Report {
                    t: m.t,
                    at: m.at,
                    mv: None,
                },
                m.yaw,
            ),
            ClientMessage::FindPath(m) => self.find_path_for(id, m.spot, m.short),
            ClientMessage::Use(m) => self.use_for(id, &m.ability, m.target, m.spot),
            ClientMessage::Attack(m) => self.attack_for(id, m.target),
            ClientMessage::Target(m) => self.target_for(id, m.target),
            ClientMessage::Stop(_) => self.combat.stop_cast(id),
            ClientMessage::Build(m) => self.choose_build(
                id,
                Build {
                    specialization: m.specialization,
                    talents: m.talents,
                },
            ),
            ClientMessage::Release(_) => self.release_for(id),
            ClientMessage::Resurrect(m) => self.combat.resurrect_for(id, m.healer),
            ClientMessage::AcceptResurrect(m) => self.combat.accept_for(id, m.accept),
            ClientMessage::OpenLoot(m) => self.combat.open_loot(id, m.id, &m.key),
            ClientMessage::TakeLoot(m) => self.combat.take_loot(id, m.id, &m.key, &m.slot),
            ClientMessage::Pet(m) if !self.combat.fallen(id) => self.combat.pet_order(id, &m, self.time()),
            ClientMessage::MoveItem(m) => self.combat.move_item(id, &m.from, &m.to, m.count),
            ClientMessage::DestroyItem(m) => self.combat.destroy_item(id, &m.slot),
            ClientMessage::SortBags(_) => self.combat.sort_bags(id),
            ClientMessage::UseItem(m) => self.combat.use_item(id, &m.slot, m.target),
            ClientMessage::UseObject(m) if m.key.starts_with("mailbox:") => self.use_mailbox(id, &m.key),
            ClientMessage::UseObject(m) if m.key.starts_with(stones::LINKSTONE_PREFIX) => {
                self.use_linkstone(id, &m.key)
            }
            ClientMessage::Travel(m) => self.travel(id, &m.from, &m.to),
            ClientMessage::UseObject(m) if m.key.starts_with(texts::READABLE_PREFIX) => {
                self.read_object(id, &m.key)
            }
            ClientMessage::UseObject(m) if m.key.starts_with(wanderdelve_ground::ladders::LADDER_PREFIX) => {
                self.use_ladder(id, &m.key)
            }
            ClientMessage::Library(_) => self.send_library(id),
            ClientMessage::LogOff(_) => self.log_off(id),
            ClientMessage::AbilityNumbers(m) => {
                let numbers = self.combat.numbers_of(id, &m.ability, self.time());
                let m = AbilityNumbersFromServer {
                    ability: m.ability,
                    numbers,
                };
                self.send(id, &ServerMessage::AbilityNumbers(m));
            }
            ClientMessage::CancelLogOff(_) => self.combat.state.stop_logging_off(id, "you stayed"),
            ClientMessage::Achievements(m) => self.ask_achievements(id, &m.view),
            ClientMessage::Title(m) => self.pick_title(id, &m.achievement),
            ClientMessage::Bars(m) => self.set_bars(id, m.bars, m.phone),
            ClientMessage::GridSpots(m) => self.set_grid_spots(id, m.spots),
            ClientMessage::FoundSecrets(_) => self.send_found_secrets(id),
            ClientMessage::Copies(_) => self.send_copies(id),
            ClientMessage::ResetCopy(m) => self.reset_copy(id, &m.dungeon),
            ClientMessage::Mark(m) => self.mark(id, m.target, &m.mark),
            ClientMessage::UseObject(m) => {
                self.combat.use_object(id, &m.key);
            }
            ClientMessage::SendMail(m) => self.send_mail(id, &m),
            ClientMessage::TakeMail(m) => self.take_mail(id, m.id, &m.take),
            ClientMessage::MailLetter(m) => self.mail_letter(id, m.id, &m.r#do),
            ClientMessage::CloseMail(_) => self.close_mail(id),
            ClientMessage::Talk(m) => self.combat.talk(id, m.id),
            ClientMessage::TalkDo(m) => self.combat.talk_do(id, m.id, &m.r#do),
            ClientMessage::Hire(m) => self.hire(id, m.npc, m.place),
            ClientMessage::Dismiss(m) => {
                if let Err(why) = self.dismiss(id, m.id) {
                    self.answer(id, "error", &why);
                }
            }
            ClientMessage::Hireling(m) => {
                if let Err(why) = self.order_hireling(id, &m) {
                    self.answer(id, "error", &why);
                }
            }
            ClientMessage::Buy(m) => self.combat.buy(id, m.id, &m.slot, m.count),
            ClientMessage::Sell(m) => self.combat.sell(id, m.id, &m.slot),
            ClientMessage::Repair(m) => self.combat.repair(id, m.id, &m.slot),
            ClientMessage::QuestOpen(m) => self.combat.quest_open(id, m.id, &m.object, &m.item, &m.quest),
            ClientMessage::QuestAccept(m) => self.combat.quest_accept(id, m.id, &m.object, &m.item, &m.quest),
            ClientMessage::QuestHandIn(m) => {
                self.combat.quest_hand_in(id, m.id, &m.object, &m.quest, m.choice)
            }
            ClientMessage::QuestAbandon(m) => self.combat.quest_abandon(id, &m.quest),
            ClientMessage::KeepStanding(m) => self.combat.keep_standing(id, &m.faction, &m.flag, m.on),
            ClientMessage::Train(m) => self.combat.train(id, m.id, &m.rank, &m.recipe),
            ClientMessage::Unlearn(m) => self.combat.unlearn(id, &m.profession),
            ClientMessage::CraftOpen(m) => self.combat.open_crafting(id, &m.profession),
            ClientMessage::Craft(m) => self.combat.craft(id, &m.recipe, m.count, &m.slot),
            ClientMessage::Reel(_) => self.combat.reel(id),
            ClientMessage::Chat(m) => self.chat(id, &m.kind, &m.text, &m.to),
            ClientMessage::Emote(m) => self.emote(id, &m.expression),
            ClientMessage::Command(m) => self.command(id, &m.line),
            ClientMessage::Allies(_) => self.send_allies(id),
            ClientMessage::Friends(_) => self.send_friends(id),
            ClientMessage::LootRoll(m) => self.combat.answer_roll(id, m.roll, &m.want),
            // The rest come as the server comes to them.
            _ => {}
        }
    }

    /// Checks where a player says it is and how it moves, and if that adds up, keeps it and tells
    /// those near, before and after: characters coming into each other's area appear to each other,
    /// those leaving it vanish, and those near see it move. Combat moves its unit with it, and a
    /// change in how it moves stops what moving stops and sits it down or stands it up.
    fn moved(&mut self, id: i64, r: Report, yaw: f64) {
        if !r.at.iter().chain([&yaw, &r.t]).all(|v| v.is_finite()) {
            self.drop_player(id, "bad message");
            return;
        }
        let now = self.seconds();
        if self.still_going_through(id, r.at, now) {
            return;
        }
        let flags = self.combat.flags(id);
        let (verdict, why) = {
            let Some(mut p) = self.player_mut(id) else {
                return;
            };
            let from = p.at;
            let arena = self.combat.state.arena.clone();
            let nav = arena.as_deref().map(motion::NavTerrain);
            let here = self.grounds().get(&p.continent).map(|g| SeenBy {
                ground: g.clone(),
                flags: Some(flags),
            });
            let here = here.as_ref().map(|g| motion::NavTerrain(g));
            let ground = nav.as_ref().or(here.as_ref()).map(|g| g as &dyn Terrain);
            p.motion.check(&r, from, now, ground)
        };
        match verdict {
            Verdict::Ignore => return,
            Verdict::Correct => {
                tracing::info!(character = id, %why, "corrected");
                let back = self
                    .player(id)
                    .map(|p| CorrectFromServer { at: p.at, yaw: p.yaw });
                if let Some(back) = back {
                    self.send(id, &ServerMessage::Correct(back));
                }
                return;
            }
            Verdict::Drop => {
                tracing::info!(character = id, %why, "dropped");
                self.drop_player(id, "your movement didn't add up, so the server let you go");
                return;
            }
            Verdict::Accept => {}
        }
        let t = self.time();
        if let Some(fall) = self.player_mut(id).and_then(|mut p| p.motion.last_fall.take()) {
            self.combat.fell(id, fall.ft, t);
        }
        if self.combat.kept_out(id, r.at, t) {
            let back = self
                .player(id)
                .map(|p| CorrectFromServer { at: p.at, yaw: p.yaw });
            if let Some(back) = back {
                self.send(id, &ServerMessage::Correct(back));
            }
            return;
        }
        if self.walk_through(id, r.at) {
            return;
        }
        let before = self.near(id);
        let stepped = self
            .player(id)
            .is_some_and(|p| (r.at[0] - p.at[0]).hypot(r.at[2] - p.at[2]) > USE_MOVE_FT);
        if stepped {
            self.combat.stop_using(id);
            self.combat.stop_fishing(id, "");
        }
        let (crossed, was_continent, was_at) = {
            let Some(mut p) = self.player_mut(id) else {
                return;
            };
            let crossed = plate_of(p.at) != plate_of(r.at);
            let was = (p.continent.clone(), p.at);
            p.at = r.at;
            p.yaw = yaw;
            if let Some(mv) = &r.mv {
                p.mv = motion::clean(mv);
            }
            p.mv.pace = p.motion.pace_shown(&p.mv);
            (crossed, was.0, was.1)
        };
        if crossed {
            self.save(id);
        }
        self.place_unit(id);
        self.combat.credit_reach(id);
        self.combat.entered_areas(id);
        self.check_zone(id);
        if tile_of(was_at) != tile_of(r.at)
            || was_continent != self.player(id).map(|p| p.continent.clone()).unwrap_or_default()
            // How far off a status reveals nodes is from where you are, so they're told more often.
            || stride_of(was_at) != stride_of(r.at) && self.combat.reveals_nodes(id)
        {
            self.combat.send_nodes(id);
        }
        if r.mv.is_some() {
            self.combat.interrupt_moving(id);
            self.sit(id);
        }
        let Some(update) = self.player(id).map(|p| {
            ServerMessage::Moved(MovedFromServer {
                id,
                at: p.at,
                yaw: p.yaw,
                r#move: p.mv.clone(),
            })
        }) else {
            return;
        };
        let after = self.near(id);
        for &o in &after {
            if before.contains(&o) {
                self.send(o, &update);
            } else {
                self.show(id, o);
                self.show(o, id);
            }
        }
        for &o in before.iter().filter(|o| !after.contains(o)) {
            self.send(o, &ServerMessage::Vanish(VanishFromServer { id }));
            self.send(id, &ServerMessage::Vanish(VanishFromServer { id: o }));
        }
        self.show_mobs(id, &was_continent, was_at);
        // The jump is news once; after it the character is just in the air.
        if let Some(mut p) = self.player_mut(id) {
            p.mv.jump = false;
        }
        if let Some(u) = self.combat.get_mut(id) {
            u.body.mv.jump = false;
        }
    }

    /// Moves a player's unit in combat to where the player is.
    fn place_unit(&mut self, id: i64) {
        let Some((continent, at, yaw, mv)) = self
            .player(id)
            .map(|p| (p.continent.clone(), p.at, p.yaw, p.mv.clone()))
        else {
            return;
        };
        self.combat.place(id, &continent, at, yaw, mv);
    }

    /// Shows `who` to `to`, as appearing near it.
    fn show(&mut self, who: i64, to: i64) {
        let Some(c) = self.player(who).map(|p| shown(&p)) else {
            return;
        };
        self.show_to(to, c);
    }

    /// The server's clock, seconds.
    fn seconds(&self) -> f64 {
        (self.now)()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
    }

    /// The server's clock, as combat keeps time.
    fn time(&self) -> Time {
        time_of((self.now)())
    }

    /// Takes a player out, telling those near, and out of combat.
    fn remove(&mut self, id: i64) {
        self.save(id);
        self.keep_leaving(id);
        let social = self.player(id).is_some();
        let near = self.near(id);
        if let Some(e) = self.combat.state.by_id.remove(&id) {
            let _ = self.combat.state.ecs.despawn(e);
        }
        let vanish = ServerMessage::Vanish(VanishFromServer { id });
        for o in near {
            self.send(o, &vanish);
        }
        self.combat.remove(id);
        if social {
            self.social_leave(id);
        }
    }

    /// Drops a player, telling it why.
    fn drop_player(&mut self, id: i64, why: &str) {
        if let Some(p) = self.player(id) {
            let last =
                serde_json::to_string(&ServerMessage::Error(ErrorFromServer { message: why.into() })).ok();
            let _ = p.out.try_send(Out::Close(last));
        }
        self.remove(id);
    }

    /// Queues a message for a player, dropping one that can't keep up.
    fn send(&mut self, id: i64, m: &ServerMessage) {
        if !self.combat.state.put(id, m) {
            tracing::warn!(character = id, "dropped: couldn't keep up with what it was sent");
            self.remove(id);
        }
    }

    /// Everyone else near a player: on its continent, in the tiles round its own.
    fn near(&self, id: i64) -> Vec<i64> {
        self.combat.state.near(id)
    }

    fn day(&self) -> DayClock {
        day_at((self.now)())
    }
}

/// A moment as combat keeps time.
pub fn time_of(t: SystemTime) -> Time {
    let since = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    Time(i64::try_from(since.as_nanos()).unwrap_or(i64::MAX))
}

/// A client's move as the game keeps one.
fn move_of(m: &ClientMove) -> Move {
    Move {
        forward: m.forward,
        strafe: m.strafe,
        turn: m.turn,
        gait: m.gait.clone(),
        swim: m.swim,
        jump: m.jump,
        sit: m.sit,
        pace: 0.0,
    }
}

/// A player as others see it, before what combat says of it (`Game::seen`).
fn shown(p: &Player) -> Shown {
    Shown {
        dead: p.dead,
        ghost: p.ghost,
        id: p.id,
        name: p.name.clone(),
        look: p.look.clone(),
        continent: p.continent.clone(),
        at: p.at,
        yaw: p.yaw,
        r#move: p.mv.clone(),
        class: p.class.clone(),
        level: p.level,
        origin: p.origin.clone(),
        ..Default::default()
    }
}

/// The tile a place is on.
pub fn tile_of(at: [f64; 3]) -> (i64, i64) {
    ((at[0] / TILE_FT).floor() as i64, (at[2] / TILE_FT).floor() as i64)
}

/// The square STRIDE_FT on a side a place is in.
fn stride_of(at: [f64; 3]) -> (i64, i64) {
    (
        (at[0] / STRIDE_FT).floor() as i64,
        (at[2] / STRIDE_FT).floor() as i64,
    )
}

/// The plate a place is on.
pub fn plate_of(at: [f64; 3]) -> (i64, i64) {
    (
        (at[0] / PLATE_FT).floor() as i64,
        (at[2] / PLATE_FT).floor() as i64,
    )
}

/// Whether two places are within NEAR_TILES tiles of each other, each way.
pub fn nearby(a: [f64; 3], b: [f64; 3]) -> bool {
    let (ta, tb) = (tile_of(a), tile_of(b));
    (ta.0 - tb.0).abs() <= NEAR_TILES && (ta.1 - tb.1).abs() <= NEAR_TILES
}

/// The time of day at a moment: days since the clock began, and a day's length in seconds.
pub fn day_at(now: SystemTime) -> DayClock {
    let since = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() - DAY_EPOCH_UNIX as f64;
    DayClock {
        at: since / DAY_LENGTH.as_secs_f64(),
        length: DAY_LENGTH.as_secs() as i64,
    }
}

/// The number the client gave a request it shows the outcome of before the server answers, or 0.
fn ask_of(m: &ClientMessage) -> i64 {
    match m {
        ClientMessage::Build(m) => m.ask,
        ClientMessage::FindPath(m) => m.ask,
        ClientMessage::Pet(m) => m.ask,
        ClientMessage::MoveItem(m) => m.ask,
        ClientMessage::DestroyItem(m) => m.ask,
        ClientMessage::TakeLoot(m) => m.ask,
        ClientMessage::Talk(m) => m.ask,
        ClientMessage::TalkDo(m) => m.ask,
        ClientMessage::Buy(m) => m.ask,
        ClientMessage::Sell(m) => m.ask,
        ClientMessage::Repair(m) => m.ask,
        ClientMessage::QuestAccept(m) => m.ask,
        ClientMessage::QuestHandIn(m) => m.ask,
        ClientMessage::QuestAbandon(m) => m.ask,
        ClientMessage::Train(m) => m.ask,
        ClientMessage::SendMail(m) => m.ask,
        ClientMessage::TakeMail(m) => m.ask,
        ClientMessage::MailLetter(m) => m.ask,
        _ => 0,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use wanderdelve_protocol::messages::MoveFromClient;
    use wanderdelve_protocol::rails::Position;

    const EMPTY_GROUND: f64 = wanderdelve_ground::EMPTY_FT;

    pub(crate) fn test_world() -> Arc<World> {
        world_with("[]")
    }

    /// The test world with these training dummies, and the Frost class the combat tests fight
    /// with (wanderdelve-combat's harness).
    pub(crate) fn world_with(dummies: &str) -> Arc<World> {
        let settings = format!(
            r#"{{"levelCap": 20,
            "origins": [{{"origin": "stock-gameplay:human", "arrivals": ["start"]}}],
            "dummies": {dummies}}}"#
        );
        package_world(
            &settings,
            &["main", "isle"],
            &[
                ("classes", "frst0001", FROST),
                (
                    "main/arrivals",
                    "start",
                    r#"{"id": "start", "at": [100, 200], "yaw": 1.25}"#,
                ),
            ],
        )
    }

    /// A World of these settings, these Lands, empty but for
    /// their records, and these records, each its kind, id and JSON. A kind `<land>/<kind>` is
    /// Land `<land>`'s, such as `main/spawns`. It reads its records as it opens, so its folder
    /// can go after, and its ground has none of its own.
    pub(crate) fn package_world(
        settings: &str,
        lands: &[&str],
        records: &[(&str, &str, &str)],
    ) -> Arc<World> {
        let mut world = wanderdelve_source::testing::bare();
        world.lands.clear();
        world
            .records
            .insert("world", "settings", json_map(settings))
            .unwrap();
        for key in lands {
            let land = wanderdelve_source::Land::new(key).unwrap();
            world.lands.insert(key.to_string(), land);
        }
        put_records(&mut world, records);
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut world);
        Arc::new(World::read_package(set, &world.manifest.slug).unwrap())
    }

    /// Puts these records in World `world`, each its kind, id and JSON, as `package_world` takes
    /// them.
    pub(crate) fn put_records(world: &mut wanderdelve_source::Package, records: &[(&str, &str, &str)]) {
        for (kind, id, json) in records {
            let record = json_map(json);
            match kind.split_once('/') {
                Some((land, kind)) => {
                    let land = world.lands.get_mut(land).expect("the record's Land");
                    land.records.insert(kind, id, record).unwrap();
                }
                None => world.records.insert(kind, id, record).unwrap(),
            }
        }
    }

    /// The fixture World with these records put in it, as `put_records` puts them, and the folder
    /// it's in, kept as long as it's played.
    pub(crate) fn fixture_world_with(records: &[(&str, &str, &str)]) -> (Arc<World>, tempfile::TempDir) {
        let mut world = wanderdelve_source::testing::fixture();
        put_records(&mut world, records);
        let (dir, _, set) = wanderdelve_source::testing::set_with(&mut world);
        (
            Arc::new(World::read_package(set, &world.manifest.slug).unwrap()),
            dir,
        )
    }

    /// A JSON object, read.
    fn json_map(json: &str) -> serde_json::Map<String, serde_json::Value> {
        match serde_json::from_str(json) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => panic!("{json} isn't a JSON object"),
        }
    }

    /// The Frost class the Go tests fight with (combat_test.go's fightWorld).
    pub(crate) const FROST: &str = r#"{
        "id": "frst0001", "name": "Frost", "primaryStats": ["intellect"],
        "resources": [{"key": "mana", "kind": "mana"}],
        "statuses": [{"id": "chill001", "name": "Chilled", "duration": 3},
            {"id": "heavy001", "name": "Heavy", "duration": 3,
             "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5}]}],
        "abilities": [
            {"id": "zap", "target": "enemy", "range": 30, "cost": [{"resource": "mana", "amount": 100}],
             "effects": [{"type": "damage", "affects": "target", "amount": 10}]},
            {"id": "jab", "target": "enemy", "range": "melee",
             "effects": [{"type": "damage", "affects": "target", "amount": 1}]},
            {"id": "bolt", "target": "enemy", "range": 30, "castTime": 2, "speed": 20, "cooldown": 8, "effects": [
                {"type": "damage", "affects": "target", "amount": 5},
                {"type": "status", "affects": "target", "status": "chill001"}]},
            {"id": "dash", "target": "self", "gcd": 0,
             "effects": [{"type": "move", "affects": "self", "kind": "dash", "distance": 10, "speed": 20}]},
            {"id": "heavy", "target": "self", "gcd": 0,
             "effects": [{"type": "status", "affects": "self", "status": "heavy001"}]}
        ]
    }"#;

    pub(crate) fn character(id: i64, name: &str) -> Character {
        Character {
            id,
            name: name.into(),
            origin: Some("stock-gameplay:human".into()),
            level: 3,
            ..Default::default()
        }
    }

    pub(crate) fn at(continent: &str, x: f64, z: f64) -> Option<Position> {
        Some(Position {
            continent: continent.into(),
            at: [x, 10.0, z],
            yaw: 1.0,
        })
    }

    pub(crate) struct Conn {
        pub rx: tmpsc::Receiver<Out>,
    }

    impl Conn {
        /// The types of what it's been sent, and empties the queue.
        pub fn heard(&mut self) -> Vec<serde_json::Value> {
            let mut out = Vec::new();
            while let Ok(m) = self.rx.try_recv() {
                match m {
                    Out::Text(t) => out.push(serde_json::from_str(&t).unwrap()),
                    Out::Close(last) => {
                        out.push(serde_json::json!({"type": "<close>", "last": last}));
                    }
                }
            }
            out
        }

        pub fn types(&mut self) -> Vec<String> {
            self.heard()
                .iter()
                .map(|m| m["type"].as_str().unwrap().to_string())
                .collect()
        }
    }

    pub(crate) fn enter(game: &mut Game, c: Character) -> (Result<u64, String>, Conn) {
        let (out, rx) = tmpsc::channel(SEND_QUEUE);
        (game.enter(c, out), Conn { rx })
    }

    #[test]
    fn a_character_with_no_position_starts_at_its_origins_spawn_facing_its_way() {
        let mut game = Game::new(test_world(), None).without_ground();
        let (session, mut conn) = enter(&mut game, character(1, "Ada"));
        assert!(session.is_ok());
        let heard = conn.heard();
        assert_eq!(heard[0]["type"], "welcome");
        assert_eq!(heard[0]["you"]["at"], serde_json::json!([100.0, 0.0, 200.0]));
        assert_eq!(heard[0]["you"]["continent"], "main");
        assert_eq!(heard[0]["you"]["yaw"], 1.25, "facing the way its spawn faces");
        assert_eq!(heard[0]["you"]["move"]["gait"], "run");
        assert_eq!(heard[0]["layer"], 1);
        assert_eq!(heard[1]["type"], "snapshot");
        assert_eq!(heard[1]["characters"], serde_json::json!([]));
    }

    /// The fixture World, played where it is in the test package set.
    pub(crate) fn fixture_world() -> Arc<World> {
        use wanderdelve_source::testing;
        Arc::new(World::read_package(testing::fixture_set(), testing::FIXTURE).unwrap())
    }

    #[test]
    fn a_spawn_puts_characters_on_the_ground_near_it_and_moves_keep_to_it() {
        let world = fixture_world();
        let ground = Ground::of(world.source.clone(), "main");
        let spawn = ground.standing(256.0, 51.2).unwrap();
        assert!(spawn[1] > EMPTY_GROUND, "the fixture's spawn is on its tiles");
        let mut game = Game::new(world, None);
        let (_, mut conn) = enter(&mut game, character(1, "Ada"));
        let heard = conn.heard();
        let at: [f64; 3] = serde_json::from_value(heard[0]["you"]["at"].clone()).unwrap();
        assert!(
            (at[0] - spawn[0]).hypot(at[2] - spawn[2]) <= SPAWN_SPREAD_FT,
            "{at:?} is past {SPAWN_SPREAD_FT} ft from the spawn"
        );
        let ground_at = ground.standing(at[0], at[2]).unwrap()[1];
        assert!(
            (at[1] - ground_at).abs() < 1e-9,
            "{at:?} isn't on the ground, at {ground_at}"
        );
        // Up through the ground is corrected.
        game.moved(
            1,
            Report {
                t: 1.0,
                at: [at[0], at[1] - 10.0, at[2]],
                mv: None,
            },
            0.0,
        );
        assert!(conn.types().contains(&"correct".to_string()));
    }

    #[test]
    fn a_character_goes_back_where_it_was_unless_its_continent_is_gone() {
        let mut game = Game::new(test_world(), None).without_ground();
        let (_, mut conn) = enter(
            &mut game,
            Character {
                position: at("isle", 5.0, 6.0),
                ..character(1, "Ada")
            },
        );
        assert_eq!(conn.heard()[0]["you"]["at"], serde_json::json!([5.0, 10.0, 6.0]));
        let (_, mut conn) = enter(
            &mut game,
            Character {
                position: at("sunk", 5.0, 6.0),
                ..character(2, "Bob")
            },
        );
        assert_eq!(conn.heard()[0]["you"]["continent"], "main");
    }

    #[test]
    fn refuses_an_origin_or_start_the_world_hasnt_got() {
        let mut game = Game::new(test_world(), None).without_ground();
        let c = Character {
            origin: Some("stock/orc".into()),
            ..character(1, "Ada")
        };
        assert_eq!(
            enter(&mut game, c).0.unwrap_err(),
            "this world no longer offers your character's origin"
        );
        let c = Character {
            start: Some(3),
            ..character(1, "Ada")
        };
        assert!(
            enter(&mut game, c)
                .0
                .unwrap_err()
                .contains("no longer has the spawn")
        );
        assert_eq!(game.playing(), 0);
    }

    #[test]
    fn those_near_see_each_other_come_and_go() {
        let mut game = Game::new(test_world(), None).without_ground();
        let (_, mut ada) = enter(
            &mut game,
            Character {
                position: at("main", 100.0, 100.0),
                ..character(1, "Ada")
            },
        );
        let (bob_session, mut bob) = enter(
            &mut game,
            Character {
                position: at("main", 700.0, 100.0),
                ..character(2, "Bob")
            },
        );
        let (_, mut far) = enter(
            &mut game,
            Character {
                position: at("main", 5000.0, 100.0),
                ..character(3, "Cy")
            },
        );
        let (_, mut isle) = enter(
            &mut game,
            Character {
                position: at("isle", 100.0, 100.0),
                ..character(4, "Di")
            },
        );
        ada.heard();
        let heard = bob.heard();
        assert_eq!(heard[1]["characters"][0]["name"], "Ada");
        assert_eq!(far.heard()[1]["characters"], serde_json::json!([]));
        assert_eq!(isle.heard()[1]["characters"], serde_json::json!([]));

        game.handle(Event::Leave {
            id: 2,
            session: bob_session.unwrap(),
        });
        assert!(ada.heard().is_empty(), "Bob lingers a while");
        game.leavings(game.time().add(leaving::LINGER_FOR));
        assert_eq!(ada.heard(), vec![serde_json::json!({"type": "vanish", "id": 2})]);
        assert!(far.heard().is_empty());
        assert_eq!(game.playing(), 3);
    }

    #[test]
    fn someone_near_hears_a_character_appear() {
        let mut game = Game::new(test_world(), None).without_ground();
        let (_, mut ada) = enter(&mut game, character(1, "Ada"));
        ada.heard();
        let bob = Character {
            class: Some("frst0001".into()),
            ..character(2, "Bob")
        };
        enter(&mut game, bob).0.unwrap();
        let heard = ada.heard();
        assert_eq!(heard[0]["type"], "appear");
        assert_eq!(heard[0]["character"]["name"], "Bob");
        assert_eq!(heard[0]["character"]["level"], 3);
        assert_eq!(heard[0]["character"]["class"], "frst0001");
    }

    #[test]
    fn a_look_is_brought_inside_its_origins_body_on_entering() {
        let mut game = Game::new(test_world(), None).without_ground();
        let mut tall = character(1, "Ada");
        tall.look = serde_json::json!({"height": 9.0, "hair": "long"});
        let mut wolf = character(2, "Bob");
        wolf.look = serde_json::json!({"body": "wolf", "height": 3.0});
        let (r1, _a) = enter(&mut game, tall);
        let (r2, _b) = enter(&mut game, wolf);
        assert!(r1.is_ok() && r2.is_ok(), "{r1:?} {r2:?}");
        let look = &game.player(1).unwrap().look;
        assert_eq!(
            (look["height"].as_f64(), look["hair"].as_str()),
            (Some(6.42), Some("long"))
        );
        assert_eq!(
            game.player(2).unwrap().look,
            serde_json::json!({"body": "wolf", "height": 3.0})
        );
    }

    #[test]
    fn entering_again_drops_the_old_connection_and_keeps_where_it_is() {
        let mut game = Game::new(test_world(), None).without_ground();
        let (old_session, mut old) = enter(
            &mut game,
            Character {
                position: at("isle", 5.0, 6.0),
                ..character(1, "Ada")
            },
        );
        old.heard();
        let (session, mut new) = enter(
            &mut game,
            Character {
                position: at("main", 9.0, 9.0),
                ..character(1, "Ada")
            },
        );
        let heard = old.heard();
        assert_eq!(heard.last().unwrap()["type"], "<close>");
        assert!(
            heard.last().unwrap()["last"]
                .as_str()
                .unwrap()
                .contains("entered the game somewhere else")
        );
        assert_eq!(new.heard()[0]["you"]["continent"], "isle");
        // The old connection closing after doesn't take the new one out.
        game.handle(Event::Leave {
            id: 1,
            session: *old_session.as_ref().unwrap(),
        });
        assert_eq!(game.playing(), 1);
        assert_ne!(session.unwrap(), old_session.unwrap());
    }

    #[test]
    fn answers_a_ping_and_ignores_an_old_session() {
        let mut game = Game::new(test_world(), None).without_ground();
        let (session, mut conn) = enter(&mut game, character(1, "Ada"));
        conn.heard();
        let session = session.unwrap();
        let ping = || ClientMessage::Ping(Default::default());
        game.handle(Event::Message {
            id: 1,
            session,
            message: ping(),
        });
        assert_eq!(conn.types(), vec!["pong"]);
        game.handle(Event::Message {
            id: 1,
            session: session + 1,
            message: ping(),
        });
        assert!(conn.types().is_empty());
    }

    #[test]
    fn drops_a_player_that_sent_a_bad_message() {
        let mut game = Game::new(test_world(), None).without_ground();
        let (session, mut conn) = enter(&mut game, character(1, "Ada"));
        conn.heard();
        game.handle(Event::Drop {
            id: 1,
            session: session.unwrap(),
            why: "bad message".into(),
        });
        let heard = conn.heard();
        assert!(heard[0]["last"].as_str().unwrap().contains("bad message"));
        assert_eq!(game.playing(), 0);
    }

    #[test]
    fn drops_a_player_that_cant_keep_up() {
        let mut game = Game::new(test_world(), None).without_ground();
        let (out, _rx) = tmpsc::channel(3);
        let session = game.enter(character(1, "Ada"), out).unwrap();
        assert_eq!(game.playing(), 1, "welcome, snapshot and inventory fit");
        game.handle(Event::Message {
            id: 1,
            session,
            message: ClientMessage::Ping(Default::default()),
        });
        assert_eq!(game.playing(), 0);
    }

    /// A game on a clock the test moves on, from 2027.
    pub(crate) fn clocked() -> (Game, Arc<std::sync::Mutex<f64>>) {
        clocked_on(test_world())
    }

    /// A game of a world on a clock the test moves on, from 2027.
    pub(crate) fn clocked_on(world: Arc<World>) -> (Game, Arc<std::sync::Mutex<f64>>) {
        let secs = Arc::new(std::sync::Mutex::new(1_800_000_000.0));
        let c = secs.clone();
        let clock: Clock = Arc::new(move || UNIX_EPOCH + Duration::from_secs_f64(*c.lock().unwrap()));
        (Game::new(world, None).without_ground().with_clock(clock), secs)
    }

    pub(crate) fn client(json: &str) -> ClientMessage {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn those_near_see_a_character_move_and_a_correction_isnt_passed_on() {
        let (mut game, clock) = clocked();
        let (_, mut ada) = enter(
            &mut game,
            Character {
                position: at("main", 5376.0, 5376.0),
                ..character(1, "Ada")
            },
        );
        let (bob, mut bob_conn) = enter(
            &mut game,
            Character {
                position: at("main", 5376.0, 5376.0),
                ..character(2, "Bob")
            },
        );
        let bob = bob.unwrap();
        ada.heard();
        bob_conn.heard();
        *clock.lock().unwrap() += 0.5;
        let go = r#"{"type":"move","t":1500,"at":[5376,0,5376],"yaw":0,"move":{"forward":1,"gait":"run"}}"#;
        game.handle(Event::Message {
            id: 2,
            session: bob,
            message: client(go),
        });
        let heard = ada.heard();
        assert_eq!(heard[0]["type"], "moved");
        assert_eq!(heard[0]["move"]["forward"], 1);
        *clock.lock().unwrap() += 0.5;
        let far = r#"{"type":"heartbeat","t":2000,"at":[5876,0,5376],"yaw":0}"#;
        game.handle(Event::Message {
            id: 2,
            session: bob,
            message: client(far),
        });
        let heard = bob_conn.heard();
        assert_eq!(heard[0]["type"], "correct");
        assert_eq!(heard[0]["at"][0], 5376.0);
        assert!(ada.heard().is_empty());
        assert_eq!(game.player(2).unwrap().at[0], 5376.0);
    }

    #[test]
    fn characters_appear_and_vanish_as_they_come_and_go_from_each_others_area() {
        let (mut game, clock) = clocked();
        let (_, mut ada) = enter(
            &mut game,
            Character {
                position: at("main", 100.0, 100.0),
                ..character(1, "Ada")
            },
        );
        let (bob, mut bob_conn) = enter(
            &mut game,
            Character {
                position: at("main", 1530.0, 100.0),
                ..character(2, "Bob")
            },
        );
        let bob = bob.unwrap();
        assert!(
            ada.heard().iter().all(|m| m["type"] != "appear"),
            "Bob's three tiles away"
        );
        bob_conn.heard();
        *clock.lock().unwrap() += 0.1;
        let run = r#"{"type":"move","t":100,"at":[1530,0,100],"yaw":0,"move":{"forward":1,"gait":"run"}}"#;
        game.handle(Event::Message {
            id: 2,
            session: bob,
            message: client(run),
        });
        // Running west, Bob comes into the tiles round Ada's.
        let mut x = 1530.0;
        let mut t = 100.0;
        while x > 1000.0 {
            *clock.lock().unwrap() += 1.0;
            x -= 20.0;
            t += 1000.0;
            let beat = format!(r#"{{"type":"heartbeat","t":{t},"at":[{x},0,100],"yaw":0}}"#);
            game.handle(Event::Message {
                id: 2,
                session: bob,
                message: client(&beat),
            });
        }
        let heard = ada.heard();
        assert_eq!(heard[0]["type"], "appear");
        assert_eq!(heard[0]["character"]["name"], "Bob");
        assert!(
            bob_conn
                .heard()
                .iter()
                .any(|m| m["type"] == "appear" && m["character"]["name"] == "Ada")
        );
        // And going back, he leaves it.
        let back = r#"{"type":"move","t":TIME,"at":[X,0,100],"yaw":3,"move":{"forward":1,"gait":"run"}}"#;
        *clock.lock().unwrap() += 1.0;
        t += 1000.0;
        game.handle(Event::Message {
            id: 2,
            session: bob,
            message: client(
                &back
                    .replace("TIME", &t.to_string())
                    .replace("X", &(x + 20.0).to_string()),
            ),
        });
        x += 20.0;
        while x < 1540.0 {
            *clock.lock().unwrap() += 1.0;
            x += 20.0;
            t += 1000.0;
            let beat = format!(r#"{{"type":"heartbeat","t":{t},"at":[{x},0,100],"yaw":3}}"#);
            game.handle(Event::Message {
                id: 2,
                session: bob,
                message: client(&beat),
            });
        }
        assert!(
            ada.heard()
                .iter()
                .any(|m| m == &serde_json::json!({"type": "vanish", "id": 2}))
        );
        assert!(
            bob_conn
                .heard()
                .iter()
                .any(|m| m == &serde_json::json!({"type": "vanish", "id": 1}))
        );
    }

    #[test]
    fn a_report_that_isnt_a_number_drops_the_player() {
        let (mut game, _) = clocked();
        let (session, mut conn) = enter(&mut game, character(1, "Ada"));
        conn.heard();
        let m = MoveFromClient {
            at: [f64::NAN, 0.0, 0.0],
            ..Default::default()
        };
        game.handle(Event::Message {
            id: 1,
            session: session.unwrap(),
            message: ClientMessage::Move(m),
        });
        assert_eq!(game.playing(), 0);
    }

    #[test]
    fn too_many_corrections_drop_the_player() {
        let (mut game, clock) = clocked();
        let (session, mut conn) = enter(&mut game, character(1, "Ada"));
        let session = session.unwrap();
        conn.heard();
        for i in 0..=motion::MAX_CORRECTIONS {
            *clock.lock().unwrap() += 3.0;
            let t = 1000.0 + 3000.0 * i as f64;
            let far = format!(r#"{{"type":"heartbeat","t":{t},"at":[9000,0,9000],"yaw":0}}"#);
            game.handle(Event::Message {
                id: 1,
                session,
                message: client(&far),
            });
        }
        assert_eq!(game.playing(), 0);
        let last = conn.heard().pop().unwrap();
        assert!(last["last"].as_str().unwrap().contains("didn't add up"));
    }

    /// A game saving to a file, on a clock the test moves on, with Ada in the file.
    fn saving() -> (Game, Arc<std::sync::Mutex<f64>>, tempfile::TempDir, Saver) {
        let dir = tempfile::tempdir().unwrap();
        let saves = wanderdelve_saves::Saves::open(dir.path().join("saves.sqlite")).unwrap();
        saves
            .import_character(&Character {
                position: at("main", 100.0, 100.0),
                ..character(1, "Ada")
            })
            .unwrap();
        let saver = Saver::start(saves);
        let (mut game, clock) = clocked();
        game.combat.state.saver = Some(saver.clone());
        (game, clock, dir, saver)
    }

    fn saved_at(dir: &tempfile::TempDir, saver: &Saver) -> [f64; 3] {
        saver.flush_blocking();
        let saves = wanderdelve_saves::Saves::open(dir.path().join("saves.sqlite")).unwrap();
        saves.character(1).unwrap().unwrap().position.unwrap().at
    }

    fn walk(game: &mut Game, clock: &std::sync::Mutex<f64>, session: u64, x: f64) {
        *clock.lock().unwrap() += 0.1;
        let t = *clock.lock().unwrap() * 1000.0;
        let m = format!(
            r#"{{"type":"move","t":{t},"at":[{x},10,100],"yaw":1,"move":{{"forward":1,"gait":"run"}}}}"#
        );
        game.handle(Event::Message {
            id: 1,
            session,
            message: client(&m),
        });
    }

    #[test]
    fn saves_where_a_player_is_on_leaving() {
        let (mut game, clock, dir, saver) = saving();
        let (session, _conn) = enter(
            &mut game,
            Character {
                position: at("main", 100.0, 100.0),
                ..character(1, "Ada")
            },
        );
        let session = session.unwrap();
        walk(&mut game, &clock, session, 102.0);
        assert_eq!(saved_at(&dir, &saver)[0], 100.0, "not yet");
        game.handle(Event::Leave { id: 1, session });
        game.leavings(game.time().add(leaving::LINGER_FOR));
        assert_eq!(saved_at(&dir, &saver)[0], 102.0);
    }

    #[test]
    fn saves_every_so_often_and_on_crossing_a_plate_and_on_stopping() {
        let (mut game, clock, dir, saver) = saving();
        let (session, _conn) = enter(
            &mut game,
            Character {
                position: at("main", 4094.0, 100.0),
                ..character(1, "Ada")
            },
        );
        let session = session.unwrap();
        walk(&mut game, &clock, session, 4095.0);
        game.tick();
        assert_eq!(saved_at(&dir, &saver)[0], 100.0, "too soon");
        *clock.lock().unwrap() += SAVE_EVERY;
        game.tick();
        assert_eq!(saved_at(&dir, &saver)[0], 4095.0, "every so often");
        walk(&mut game, &clock, session, 4097.0);
        assert_eq!(saved_at(&dir, &saver)[0], 4097.0, "into the next plate");
        walk(&mut game, &clock, session, 4098.0);
        game.stop();
        assert_eq!(saved_at(&dir, &saver)[0], 4098.0, "on stopping");
    }

    #[test]
    fn paused_it_saves_and_its_clock_stops_till_it_goes_on() {
        let (mut game, clock, dir, saver) = saving();
        let (session, _conn) = enter(
            &mut game,
            Character {
                position: at("main", 100.0, 100.0),
                ..character(1, "Ada")
            },
        );
        walk(&mut game, &clock, session.unwrap(), 101.0);
        let before = game.seconds();
        for _ in 0..2 {
            let (reply, mut paused) = oneshot::channel();
            game.handle(Event::Pause(reply));
            assert!(paused.try_recv().is_ok(), "it answers");
            *clock.lock().unwrap() += 1800.0;
            assert!((game.seconds() - before).abs() < 1e-3, "it stands still");
        }
        assert_eq!(saved_at(&dir, &saver)[0], 101.0);
        game.handle(Event::Resume);
        assert!((game.seconds() - before).abs() < 1e-3, "it goes on from there");
        *clock.lock().unwrap() += 2.0;
        assert!((game.seconds() - before - 2.0).abs() < 1e-3);
        game.handle(Event::Resume);
        assert!((game.seconds() - before - 2.0).abs() < 1e-3, "it wasn't paused");
    }

    #[tokio::test]
    async fn paused_it_still_answers_and_stops_when_asked() {
        let handle = Game::new(test_world(), None).without_ground().start();
        let (out, mut rx) = tmpsc::channel(SEND_QUEUE);
        let session = handle.enter(character(1, "Ada"), out).await.unwrap();
        handle.pause();
        handle.send(Event::Message {
            id: 1,
            session,
            message: ClientMessage::Ping(Default::default()),
        });
        loop {
            match rx.recv().await {
                Some(Out::Text(t)) if t.contains("pong") => break,
                Some(Out::Text(_)) => {}
                _ => panic!("it closed"),
            }
        }
        handle.stop().await;
    }

    #[test]
    fn tells_the_time_of_day() {
        let start = UNIX_EPOCH + Duration::from_secs(DAY_EPOCH_UNIX);
        assert_eq!(day_at(start).at, 0.0);
        assert_eq!(day_at(start + DAY_LENGTH / 2).at, 0.5);
        assert_eq!(day_at(start).length, 6600);
    }

    #[test]
    fn finds_tiles_and_whos_near() {
        assert_eq!(tile_of([-1.0, 0.0, 513.0]), (-1, 1));
        assert!(nearby([0.0, 0.0, 0.0], [1023.0, 0.0, -1.0]));
        assert!(!nearby([0.0, 0.0, 0.0], [1024.0, 0.0, 0.0]));
    }

    #[tokio::test]
    async fn runs_on_its_own_thread_and_stops_when_asked() {
        let handle = Game::new(test_world(), None).without_ground().start();
        let (out, mut rx) = tmpsc::channel(SEND_QUEUE);
        let session = handle.enter(character(1, "Ada"), out).await.unwrap();
        handle.send(Event::Message {
            id: 1,
            session,
            message: ClientMessage::Ping(Default::default()),
        });
        let mut types = Vec::new();
        while types.len() < 4 {
            if let Some(Out::Text(t)) = rx.recv().await {
                let v: serde_json::Value = serde_json::from_str(&t).unwrap();
                types.push(v["type"].as_str().unwrap().to_string());
            }
        }
        assert_eq!(types, vec!["welcome", "snapshot", "inventory", "pong"]);
        handle.stop().await;
        assert!(
            handle
                .enter(character(2, "Bob"), tmpsc::channel(1).0)
                .await
                .is_err()
        );
    }
}
