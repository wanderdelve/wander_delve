//! Sims run fights on the game's own combat, the game run in-process on a clock of its own, with
//! bots playing the characters through the messages a player sends, for tuning. Only the
//! command-line tools reach it: nothing in the game server does.

mod arena;
mod balance;
mod config;
mod extra;
mod fights;
mod group;
mod spread;
mod threat;
mod weights;

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wanderdelve_combat::typical::{Typical, typical_gear};
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{ClientMessage, ServerMessage};
use wanderdelve_protocol::rails::{Character, Entry, Position};
use wanderdelve_rules::combat::{Build, Pcg};
use wanderdelve_rules::items::Item;
use wanderdelve_server::game::sim::{SimConn, SimGame, SimSetup};
use wanderdelve_world::World;

use wanderdelve_bots::{Config as BotConfig, Conn, Log, Runner, build};

pub use arena::{ARENA, Arena, MIDDLE};
pub use balance::{Outcome, Scenario, measure, read_scenarios};
pub use config::{Config, load_once, read_config};
pub use extra::{WEAPON_DAMAGE, with_extra};
pub use fights::{
    FightFile, FightMember, FightMob, LoggedFight, Played, Rotations, percentile, read_fight, read_fights,
    rotations_in,
};
pub use group::{Member, MemberRun, SPIKE_WINDOW, Spikes};
pub use spread::{MemberSummary, Spread, Summary, many, spread_of, summarize};
pub use threat::{OPENING_SECONDS, Threat};
pub use weights::{WEIGHTED_STATS, WEIGHTS_DELTA, WEIGHTS_SPREAD, Weight, Weights, secondary, weigh};

use group::{Bot, Group, Tally};

/// One sim: a character, or a group, against a world's creatures.
#[derive(Clone)]
pub struct Setup {
    pub world: Arc<World>,
    /// The character: its name ("Simbot" when blank), class by id, level, specialization and
    /// talents, and what it wears: gear, or else typical gear for its level as typical says.
    pub name: String,
    pub class: String,
    pub level: i64,
    pub specialization: String,
    pub talents: BTreeMap<String, String>,
    pub gear: Option<Vec<Item>>,
    pub typical: Typical,
    /// Stats added to what it wears, by gear stat (as "critRating" or "primary"), and
    /// "weaponDamage" for damage a second on its weapon: what stat weights add to see what a
    /// point is worth.
    pub extra: BTreeMap<String, f64>,
    /// The world's creature it fights, by id, at creature_level (the character's when 0), in the
    /// middle of the arena, with the character starting distance feet from it (5 when 0).
    pub creature: String,
    pub creature_level: i64,
    /// When set, makes every creature placed that kind ("elite", say), whatever the world says
    /// of it, for fights the world has no such creature for.
    pub classification: String,
    pub distance: f64,
    /// The creatures placed, in place of the one creature in the middle; or layout places
    /// several of creature.
    pub units: Vec<Unit>,
    pub layout: Option<Layout>,
    /// More characters playing beside the setup's own, each with its own bot, and role how the
    /// setup's own plays in one: "tank", "healer" or "damage" (bot::Fight).
    pub group: Vec<Member>,
    pub role: String,
    /// How every bot picks what to fight: "" or "nearest", "attacker" (what's hitting it),
    /// "lowest" (lowest health), or "focus", all on one at a time in a set order.
    pub targeting: String,
    /// Leaves out the crowd control units marked for it get, to compare.
    pub no_cc: bool,
    /// Every player fights as in a dungeon for one, holding the solo buffs.
    pub alone: bool,
    /// The radius of the round, flat arena they fight in, in feet (200 when 0, past a mob's
    /// leash from the middle). No one can walk past its edge.
    pub arena: f64,
    /// More of the fight strategy's config (bot::Fight): abilities, heal_below, range_feet,
    /// kite, spam, potion_below and the rest.
    pub bot: BotConfig,
    /// How far from perfect the bot plays: perfect (when ""), good or casual. Sloppier bots
    /// start fights short of full.
    pub sloppiness: String,
    /// Items the character carries, by id, with how many.
    pub bags: BTreeMap<String, i64>,
    /// How many seconds a run goes before it's called off (300 when 0).
    pub limit: f64,
    /// Where the bot logs the fight, or None for nowhere.
    pub log: Option<Log>,
    /// Where the game writes its combat log of the fights, or None for nowhere.
    pub combat_log: Option<Arc<Mutex<dyn Write + Send>>>,
}

impl Setup {
    /// A setup on a world, with everything else left to its default.
    pub fn new(world: Arc<World>) -> Setup {
        Setup {
            world,
            name: String::new(),
            class: String::new(),
            level: 1,
            specialization: String::new(),
            talents: BTreeMap::new(),
            gear: None,
            typical: Typical::default(),
            extra: BTreeMap::new(),
            creature: String::new(),
            creature_level: 0,
            classification: String::new(),
            distance: 0.0,
            units: Vec::new(),
            layout: None,
            group: Vec::new(),
            role: String::new(),
            targeting: String::new(),
            no_cc: false,
            alone: false,
            arena: 0.0,
            bot: BotConfig::new(),
            sloppiness: String::new(),
            bags: BTreeMap::new(),
            limit: 0.0,
            log: None,
            combat_log: None,
        }
    }
}

/// A creature placed in the arena: one of the world's by id at a level (the setup's creature
/// and level when left out), at feet [x, z] from the middle.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Unit {
    pub creature: String,
    pub level: i64,
    pub at: [f64; 2],
    /// Those sharing one aggro together.
    pub pack: String,
    /// Marked for crowd control: bots that have it keep it on, and the rest leave it be.
    pub cc: bool,
    /// Named places its creature's phases and summons send it or its adds to, as a placement's
    /// spots: [x, y, z] feet from the middle, y over the arena's floor.
    pub spots: BTreeMap<String, [f64; 3]>,
}

/// Places count of the setup's creature: in a "row" going away from the character, spacing feet
/// apart from the middle on, or round a "camp", spacing feet from the middle. packed puts them
/// all in one pack, a pull of count. A "route" is count pulls in a row going away, spacing feet
/// apart, each a pack of pack round its spot.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub kind: String,
    pub count: i64,
    pub spacing: f64,
    pub packed: bool,
    pub pack: i64,
}

/// How one seeded run went.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub seed: u64,
    /// Every creature died, every character died, the character ran till the creature gave
    /// up, or it ran out of time.
    pub won: bool,
    pub died: bool,
    pub fled: bool,
    pub timed_out: bool,
    /// The seconds from the start to the first hit either way, and from then to the creature's
    /// death (or the run's end).
    pub engage: f64,
    pub time_to_kill: f64,
    /// The most of its health any character was down, as a share of its most, and the damage
    /// all the characters took and dealt.
    pub health_lost: f64,
    pub damage_taken: f64,
    pub damage_dealt: f64,
    /// The seconds the bot spent resting.
    pub rested: f64,
    /// How many creatures died, each one's seconds from its fight's start to its death, and the
    /// kills over the run's length.
    pub kills: usize,
    pub kill_times: Vec<f64>,
    pub kills_per_minute: f64,
    /// How many pulls (packs, or units alone) were cleared, and those over the run's length.
    pub pulls: usize,
    pub pulls_per_hour: f64,
    /// The seconds spent with something fighting the bot, on the move otherwise, and standing
    /// about otherwise.
    pub fighting: f64,
    pub walking: f64,
    pub recovering: f64,
    /// The damage dealt over the time to kill.
    pub dps: f64,
    /// The damage dealt with each ability, "swing" for auto-attacks.
    pub by_ability: BTreeMap<String, f64>,
    /// What the first character had of each resource at the start and end, and spent in all.
    pub start: BTreeMap<String, f64>,
    pub end: BTreeMap<String, f64>,
    pub spent: BTreeMap<String, f64>,
    /// How each character did, the setup's own first; how many died, and how many times a
    /// creature fighting a tank turned on someone else.
    pub members: Vec<MemberRun>,
    pub deaths: usize,
    pub threat_losses: usize,
    /// How far ahead a tank kept on threat.
    pub threat: Threat,
    /// When each creature died, in seconds from the first hit, and which each was, by its place
    /// among those placed, both in the order they died.
    pub killed_at: Vec<f64>,
    pub kill_order: Vec<usize>,
    /// The first tank's health (or the setup's own character's, with no tank) as a share of its
    /// most, each second from the first hit; and how many seconds it would have lasted from full
    /// with no healing, at the damage it took from the first hit to the first kill, then from
    /// each kill to the next, the last stretch to the run's end (0 for a stretch it took nothing
    /// in).
    pub tank_health: Vec<f64>,
    pub tank_unhealed: Vec<f64>,
}

impl Setup {
    fn distance(&self) -> f64 {
        if self.distance <= 0.0 { 5.0 } else { self.distance }
    }

    fn radius(&self) -> f64 {
        if self.arena <= 0.0 { 200.0 } else { self.arena }
    }

    fn limit(&self) -> f64 {
        if self.limit <= 0.0 { 300.0 } else { self.limit }
    }

    /// Where the character starts: distance feet short of the middle, along z.
    fn start(&self) -> [f64; 3] {
        [MIDDLE[0], 0.0, MIDDLE[2] - self.distance()]
    }

    fn ground(&self) -> Arc<dyn NavGround> {
        Arc::new(Arena {
            radius: self.radius(),
        })
    }

    /// What a character wears, before any extra: its gear, or typical gear for its level.
    fn gear_of(&self, m: &Member) -> Vec<Item> {
        if let Some(gear) = &m.gear {
            return gear.clone();
        }
        let Some(class) = &m.class_def else {
            return Vec::new();
        };
        let level = m.level.max(1);
        let build = Build {
            specialization: m.specialization.clone(),
            talents: m.talents.clone(),
        };
        let typical = m.typical.clone().unwrap_or_else(|| self.typical.clone());
        typical_gear(class, &class.allowed(&build, level), level, &typical)
    }

    /// The characters a sim's game enters: side by side at the start, a few feet apart, the
    /// first in the middle.
    fn character(&self, i: usize, m: &Member) -> Character {
        let start = self.start();
        let mut side = i.div_ceil(2) as f64 * 4.0;
        if i % 2 == 1 {
            side = -side;
        }
        Character {
            id: i as i64 + 1,
            name: m.name.clone(),
            origin: Some("stock-gameplay:human".into()),
            class: Some(m.class.clone()),
            level: m.level,
            specialization: Some(m.specialization.clone()).filter(|s| !s.is_empty()),
            talents: m.talents.clone(),
            position: Some(Position {
                continent: ARENA.into(),
                at: [start[0] + side, 0.0, start[2]],
                ..Position::default()
            }),
            backpack: m
                .bags
                .iter()
                .map(|(item, count)| {
                    Some(Entry {
                        item: item.clone(),
                        count: *count,
                        ..Entry::default()
                    })
                })
                .collect(),
            ..Character::default()
        }
    }

    /// The i'th member's bot, with what it tallies for the run.
    fn bot(&self, i: usize, m: &Member, marked: &[i64], seed: u64) -> Result<Bot, String> {
        let mut config = BotConfig::new();
        config.insert("notice_feet".into(), 1000.0.into());
        config.insert("seed".into(), ((seed + i as u64 * 7919) as f64).into());
        if !self.targeting.is_empty() {
            config.insert("pick".into(), self.targeting.clone().into());
        }
        if !m.role.is_empty() {
            config.insert("role".into(), m.role.clone().into());
        }
        for (k, v) in &m.bot {
            config.insert(k.clone(), v.clone());
        }
        if !m.sloppiness.is_empty() {
            config.insert("sloppiness".into(), Value::from(m.sloppiness.clone()));
        }
        let mut strategy = build("fight", &config).map_err(|e| e.to_string())?;
        if let Some(f) = strategy.fight() {
            f.marked = marked.to_vec();
        }
        let mut runner = Runner::new(strategy);
        if i == 0
            && let Some(log) = &self.log
        {
            runner.log = log.clone();
        }
        let ground = self.ground();
        runner.ground = Box::new(move |_| Some(ground.clone()));
        let class = m.class_def.clone();
        runner.class = Box::new(move |id| class.clone().filter(|c| c.id == id));
        Ok(Bot {
            runner,
            conn: None,
            tally: Tally::new(m, i as i64 + 1),
        })
    }
}

/// Runs the setup once on its seed.
pub fn once(s: &Setup, seed: u64) -> Result<Run, String> {
    let mut run = Run {
        seed,
        ..Run::default()
    };
    let members = s.members()?;
    let (world, units) = s.world()?;
    let packs: Vec<String> = world.placed.iter().map(|p| p.pack.clone()).collect();
    let mut game = SimGame::new(SimSetup {
        world: Arc::new(world),
        seed,
        ground: Some(s.ground()),
        alone: s.alone,
    });
    if let Some(out) = &s.combat_log {
        game.log_fights(Box::new(Shared(out.clone())));
    }
    let mut g = Group::new(packs);
    let mut marked = Vec::new();
    for (i, m) in members.iter().enumerate() {
        game.wear(i as i64 + 1, with_extra(&s.gear_of(m), &m.extra, &m.primary()));
        let conn = game.enter(s.character(i, m))?;
        if i == 0 && !s.no_cc {
            let (_, mobs) = game.units();
            for (j, u) in units.iter().enumerate() {
                if u.cc && j < mobs.len() {
                    marked.push(mobs[j].id);
                }
            }
        }
        let mut b = s.bot(i, m, &marked, seed)?;
        b.conn = Some(conn);
        g.bots.push(b);
    }
    let tanks = g.of_role("tank");
    for b in &mut g.bots {
        if let Some(f) = b.runner.strategy.fight() {
            f.tanks = tanks.clone();
        }
    }
    let result = s.play(&mut g, &mut game, &mut run, seed);
    g.finish(&mut run, game.seconds());
    let mut err = result.err();
    for b in &mut g.bots {
        if let Some(conn) = &b.conn {
            game.leave(conn);
        }
        // A rotation that went wrong played nothing worth measuring.
        if let Some(f) = b.runner.strategy.fight()
            && !f.rotation_err.is_empty()
            && err.is_none()
        {
            err = Some(format!("{}'s rotation: {}", b.tally.member.name, f.rotation_err));
        }
    }
    match err {
        Some(e) => Err(e),
        None => Ok(run),
    }
}

impl Setup {
    /// Steps the game and the bots till the run's over: won, lost, fled or out of time.
    fn play(&self, g: &mut Group, game: &mut SimGame, run: &mut Run, seed: u64) -> Result<(), String> {
        let mut dice = Pcg::new(seed ^ 0x51ed270b, seed);
        for step in 0.. {
            game.step();
            let now = game.seconds();
            let waiting = g.resting();
            for (i, b) in g.bots.iter_mut().enumerate() {
                if let Some(f) = b.runner.strategy.fight() {
                    // Waits while the rest of its group rests, so it doesn't pull without them.
                    f.waiting = waiting.iter().enumerate().any(|(j, r)| j != i && *r);
                    if step == 0 && f.sloppy.start < 1.0 {
                        // A sloppier player starts short of full.
                        let from = f.sloppy.start;
                        let health = from + dice.float64() * (1.0 - from);
                        let resources = from + dice.float64() * (1.0 - from);
                        game.start_short(i as i64 + 1, health, resources);
                    }
                }
                let Some(mut conn) = b.conn.take() else { continue };
                let mut linked = Linked {
                    game,
                    conn: &mut conn,
                    tally: &mut b.tally,
                    now,
                };
                b.runner.step(&mut linked, now);
                b.conn = Some(conn);
            }
            let (players, mobs) = game.units();
            g.look(run, &players, &mobs, now);
            if g.mobs_dead {
                run.won = true;
            } else if g.all_dead() {
                run.died = true;
            } else if g.bots.len() == 1 && g.bots[0].fled() > 0 && !g.fought {
                run.fled = true;
            } else if now >= self.limit() {
                run.timed_out = true;
            } else if g.stopped() {
                return Err("a bot stopped".into());
            } else {
                continue;
            }
            return Ok(());
        }
        Ok(())
    }
}

/// A writer that runs share.
struct Shared(Arc<Mutex<dyn Write + Send>>);

impl Write for Shared {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .map_err(|_| std::io::Error::other("a poisoned log"))?
            .write(b)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0
            .lock()
            .map_err(|_| std::io::Error::other("a poisoned log"))?
            .flush()
    }
}

/// A bot's connection straight to its player in the sim's game, with what it hears tallied.
struct Linked<'a> {
    game: &'a mut SimGame,
    conn: &'a mut SimConn,
    tally: &'a mut Tally,
    now: f64,
}

impl Conn for Linked<'_> {
    fn read(&mut self) -> Vec<ServerMessage> {
        let got: Vec<ServerMessage> = self
            .game
            .read(self.conn)
            .iter()
            .filter_map(|t| serde_json::from_str(t).ok())
            .collect();
        for m in &got {
            self.tally.heard(m, self.now);
        }
        got
    }

    fn send(&mut self, m: ClientMessage) {
        self.game.send_message(self.conn, m);
    }

    fn closed(&self) -> Option<String> {
        self.conn.closed.clone()
    }

    fn close(&mut self) {
        self.game.leave(self.conn);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod play_tests;
