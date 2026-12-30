//! A hireling: a character the game plays for a party, directed by the game. While its party
//! isn't fighting, it follows its leader along its way (trail.rs) and starts nothing. Once its
//! party is, it fights by its role (roles.rs) and its rotation, fighting only the target the game
//! gives it, or nothing when it gives none. Fighting or following, it keeps out of harm.
//!
//! Its leader can order it about. Stopped, it stands where it is and fights nothing. Sent to a
//! spot, it goes there and waits, fighting from there once its party is: a melee hireling steps
//! out to its target and comes back after. Sent to use an object, it goes to it, uses it once and
//! waits by it as at a spot. Told to attack a target, it fights that one, whatever the marks say,
//! and starts the fight itself when its party isn't in one.

use wanderdelve_protocol::messages::{ClientMessage, UseObjectFromClient};

use super::controls::Controls;
use super::fight::Fight;
use super::state::{State, distance};
use super::strategies::Strategy;
use super::trail::Trail;

/// How near its spot it stops, in feet.
pub const SPOT_FT: f64 = 2.0;
/// How near an object it goes to use it, in feet, well inside the server's reach.
pub const USE_FT: f64 = 6.0;

/// What its leader has it do out of a fight, and how it fights.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Order {
    /// It follows its leader.
    #[default]
    Follow,
    /// It stands where it is and fights nothing.
    Stop,
    /// It goes to the spot and waits there.
    Spot([f64; 3]),
    /// It goes to the object `key` standing at `at`, uses it once, and waits by it.
    Use { key: String, at: [f64; 3] },
}

pub struct Hireling {
    pub fight: Fight,
    pub follow: Trail,
    /// Whether its party is fighting, as the game says.
    pub engaged: bool,
    /// What it's to fight, by id, as the game says.
    pub target: Option<i64>,
    pub order: Order,
    /// What its leader told it to attack, by id, in place of `target`.
    pub attack: Option<i64>,
    /// The object it's used under its order, by key.
    used: Option<String>,
}

impl Hireling {
    pub fn new(fight: Fight, follow: Trail) -> Hireling {
        Hireling {
            fight,
            follow,
            engaged: false,
            target: None,
            order: Order::Follow,
            attack: None,
            used: None,
        }
    }

    /// Where it waits under its order, if anywhere.
    fn post(&self) -> Option<[f64; 3]> {
        match &self.order {
            Order::Spot(at) | Order::Use { at, .. } => Some(*at),
            _ => None,
        }
    }

    /// Goes to its object and uses it, once it's near enough. Gives whether it's still on its way.
    fn use_object(&mut self, c: &mut Controls) -> bool {
        let Order::Use { key, at } = &self.order else {
            return false;
        };
        if self.used.as_ref() == Some(key) {
            return false;
        }
        if distance(c.at, *at) > USE_FT {
            c.walk_to(*at, USE_FT - 1.0);
            return true;
        }
        c.stop();
        c.act(ClientMessage::UseObject(UseObjectFromClient { key: key.clone() }));
        self.used = Some(key.clone());
        false
    }
}

impl Strategy for Hireling {
    fn tick(&mut self, s: &mut State, c: &mut Controls, now: f64) {
        if !matches!(self.order, Order::Use { .. }) {
            self.used = None;
        }
        let stopped = self.order == Order::Stop;
        let target = self.attack.or(self.target);
        self.fight.only = Some(if stopped {
            Vec::new()
        } else {
            target.into_iter().collect()
        });
        // Told whom to attack, it starts the fight; stopped, it fights nothing.
        let engaged = !stopped && (self.engaged || self.attack.is_some());
        if !engaged && self.fight.dodging(s, c, now) {
            return;
        }
        if !engaged && self.use_object(c) {
            return;
        }
        if engaged {
            self.fight.tick(s, c, now);
            return;
        }
        if s.attacking != 0 {
            c.attack(0);
        }
        match (stopped, self.post()) {
            (true, _) => c.stop(),
            (_, Some(at)) if distance(c.at, at) > SPOT_FT => c.walk_to(at, SPOT_FT / 2.0),
            (_, Some(_)) => c.stop(),
            (_, None) => self.follow.tick(s, c),
        }
    }

    fn fight(&mut self) -> Option<&mut Fight> {
        Some(&mut self.fight)
    }

    fn hireling(&mut self) -> Option<&mut Hireling> {
        Some(self)
    }
}
