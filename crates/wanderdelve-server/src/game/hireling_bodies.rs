//! Hirelings' bodies: a hireling has one only inside a dungeon, in the copy its party's leader is
//! in, where the copy has room. It comes in beside the leader, and goes when the leader leaves
//! the copy, the hireling leaves the party, or the party ends. A body is a character as a
//! player's is, at its leader's level and wearing on-level uncommon gear, with no connection or
//! save of its own. A bot plays it inside the game (`wanderdelve_bots`), hearing what the game
//! sends it and sending what it does, as a player's client would. For now it follows its leader.

use std::sync::Arc;

use serde_json::Value;
use tokio::sync::mpsc as tmpsc;
use wanderdelve_bots::{Conn, Follow, Runner, Strategy};
use wanderdelve_combat::typical::{Typical, typical_gear};
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::ClientMessage;
use wanderdelve_protocol::messages::{ServerMessage, VanishFromServer};
use wanderdelve_protocol::rails::{Character, Position};
use wanderdelve_rules::combat::Build;

use super::hiring::Hired;
use super::{Game, Out, SEND_QUEUE};

/// How far from its leader a hireling's body comes in, at most, in feet.
pub const COMES_IN_WITHIN_FT: f64 = 8.0;
/// The quality of the gear hirelings wear.
pub const HIRELING_GEAR: &str = "uncommon";
/// How near its leader a hireling following them stops, in feet.
pub const FOLLOWS_WITHIN_FT: f64 = 10.0;
/// How far off a hireling still sees its leader to follow them, in feet.
const FOLLOWS_FROM_FT: f64 = 5000.0;

/// A hireling's body: its session in the game, what the game sends it, the bot that plays it,
/// and the leader it follows, by id.
pub(crate) struct Body {
    pub session: u64,
    pub rx: tmpsc::Receiver<Out>,
    pub runner: Runner,
    pub leader: i64,
}

/// A body's connection to the game: what's been sent it, and what it sends, kept for the game
/// to take in once it's done.
struct Linked<'a> {
    rx: &'a mut tmpsc::Receiver<Out>,
    sent: Vec<ClientMessage>,
}

impl Conn for Linked<'_> {
    fn read(&mut self) -> Vec<ServerMessage> {
        let mut got = Vec::new();
        while let Ok(o) = self.rx.try_recv() {
            if let Out::Text(t) = o
                && let Ok(m) = serde_json::from_str(&t)
            {
                got.push(m);
            }
        }
        got
    }

    fn send(&mut self, m: ClientMessage) {
        self.sent.push(m);
    }

    fn closed(&self) -> Option<String> {
        None
    }

    fn close(&mut self) {}
}

impl Game {
    /// Gives hirelings bodies in the copies their leaders are in, and takes away those whose
    /// leader has left, then has each body's bot play a step, as the game ticks.
    pub(super) fn place_hirelings(&mut self) {
        let mut wanted = Vec::new();
        for pt in self.combat.state.parties.list.values() {
            let Some((continent, at)) = self.player(pt.leader).map(|p| (p.continent.clone(), p.at)) else {
                continue;
            };
            if !self.copies.list.contains_key(&continent) {
                continue;
            }
            for h in &pt.hirelings {
                wanted.push((h.clone(), pt.leader, continent.clone(), at));
            }
        }
        let gone: Vec<i64> = self
            .bodies
            .keys()
            .copied()
            .filter(|id| {
                let here = self.player(*id).map(|p| p.continent.clone());
                !wanted
                    .iter()
                    .any(|(h, _, c, _)| h.id == *id && here.as_ref() == Some(c))
            })
            .collect();
        for id in gone {
            self.remove_body(id);
        }
        for (h, leader, continent, at) in wanted {
            let follows = self.bodies.get(&h.id).map(|b| b.leader);
            match follows {
                Some(was) if was != leader => {
                    let name = self.player(leader).map(|p| p.name.clone()).unwrap_or_default();
                    if let Some(body) = self.bodies.get_mut(&h.id) {
                        body.leader = leader;
                        body.runner.strategy = follow(name);
                    }
                }
                Some(_) => {}
                None if self.no_room(&continent, h.id).is_none() => {
                    self.make_body(&h, leader, &continent, at);
                }
                None => {}
            }
        }
        self.play_hirelings();
    }

    /// Has each body's bot hear what it's been sent and play a step, and takes in what it does.
    pub(super) fn play_hirelings(&mut self) {
        let now = self.seconds();
        let ids: Vec<i64> = self.bodies.keys().copied().collect();
        for id in ids {
            let Some(mut body) = self.bodies.remove(&id) else {
                continue;
            };
            let mut conn = Linked {
                rx: &mut body.rx,
                sent: Vec::new(),
            };
            body.runner.step(&mut conn, now);
            let (sent, session) = (conn.sent, body.session);
            self.bodies.insert(id, body);
            for m in sent {
                self.message(id, session, m);
            }
        }
    }

    /// Brings hireling `h` in, beside its leader `leader` at `at` in copy `continent`.
    fn make_body(&mut self, h: &Hired, leader: i64, continent: &str, at: [f64; 3]) {
        let level = self.player(leader).map_or(1, |p| p.level.max(1));
        let e = &h.entry;
        let spot = self.arriving(continent, at[0], at[2], COMES_IN_WITHIN_FT);
        let c = Character {
            id: h.id,
            name: e.name.clone(),
            origin: Some(e.origin.clone()),
            class: Some(e.class.clone()),
            specialization: Some(e.specialization.clone()),
            level,
            look: Value::Object(e.look.clone()),
            position: Some(Position {
                continent: continent.into(),
                at: spot,
                yaw: self.player(leader).map_or(0.0, |p| p.yaw),
            }),
            ..Character::default()
        };
        if let Some(class) = self.world.class_as(&e.class, &e.origin) {
            let build = Build {
                specialization: e.specialization.clone(),
                ..Build::default()
            };
            let typical = Typical {
                quality: HIRELING_GEAR.into(),
                ..Typical::default()
            };
            let gear = typical_gear(&class, &class.allowed(&build, level), level, &typical);
            self.sim_gear.insert(h.id, gear);
        }
        let (out, rx) = tmpsc::channel(SEND_QUEUE * 64);
        let leader_name = self.player(leader).map(|p| p.name.clone()).unwrap_or_default();
        let mut runner = Runner::new(follow(leader_name));
        let ground: Option<Arc<dyn NavGround>> = self
            .grounds()
            .get(continent)
            .map(|g| g.clone() as Arc<dyn NavGround>);
        runner.ground = Box::new(move |_| ground.clone());
        let classes = self.world.classes.clone();
        runner.class = Box::new(move |id| classes.iter().find(|c| c.id == id).cloned());
        match self.enter(c, out) {
            Ok(session) => {
                let body = Body {
                    session,
                    rx,
                    runner,
                    leader,
                };
                self.bodies.insert(h.id, body);
            }
            Err(why) => {
                self.sim_gear.remove(&h.id);
                tracing::warn!(hireling = h.id, %why, "a hireling couldn't come into its dungeon");
            }
        }
    }

    /// Takes hireling `id`'s body out of the game, telling those near.
    pub(super) fn remove_body(&mut self, id: i64) {
        self.bodies.remove(&id);
        self.sim_gear.remove(&id);
        let near = self.near(id);
        if let Some(e) = self.combat.state.by_id.remove(&id) {
            let _ = self.combat.state.ecs.despawn(e);
        }
        let vanish = ServerMessage::Vanish(VanishFromServer { id });
        for o in near {
            self.send(o, &vanish);
        }
        self.combat.remove(id);
    }
}

/// A bot that follows the character called `leader`.
fn follow(leader: String) -> Box<dyn Strategy> {
    Box::new(Follow {
        target: leader,
        notice: FOLLOWS_FROM_FT,
        stop: FOLLOWS_WITHIN_FT,
    })
}
