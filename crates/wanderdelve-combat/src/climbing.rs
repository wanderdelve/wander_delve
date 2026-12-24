//! Climbing a ladder: a use that takes a second, which moving or being hurt stops, and which puts
//! the climber at the ladder's other end, facing away from it, where it's seen climbing a second
//! more. Mobs don't climb after it.

use wanderdelve_protocol::messages::{ClimbingFromServer, ObjectUsingFromServer, ServerMessage};

use crate::combat::Combat;
use crate::lore::Using;
use crate::state::CombatState;
use crate::time::seconds;

/// How long a climb takes, seconds, however long the ladder.
pub const CLIMB_S: f64 = 1.0;
/// How long a climber's seen climbing at the other end, seconds, once it's there.
pub const ARRIVE_S: f64 = 1.0;

/// Where a climb puts the climber, and which way it faces then: `up` from the foot to the top.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Climb {
    pub to: [f64; 3],
    pub yaw: f64,
    pub up: bool,
}

impl<S: CombatState> Combat<S> {
    /// Starts player `id` climbing the ladder `key`, as `climb` says, stopping what else it was
    /// using.
    pub fn start_climb(&mut self, id: i64, key: &str, climb: Climb) {
        if !self.present(id) {
            return;
        }
        self.stop_using(id);
        if self.fallen(id) {
            let why = self.dead_message(id);
            self.answer(id, "error", why);
            return;
        }
        let health = self.units.get(&id).map_or(0.0, |u| u.health);
        let until = self.now().add(seconds(CLIMB_S));
        self.lore_mut(id).using = Some(Using {
            key: key.to_string(),
            until,
            health,
            climb: Some(climb),
            ..Using::default()
        });
        let m = ObjectUsingFromServer {
            label: "Climbing".into(),
            time: CLIMB_S,
        };
        self.send(id, &ServerMessage::ObjectUsing(m));
        self.tell_climbing(id, key, climb.up, CLIMB_S);
    }

    /// Tells player `id` and those near that it's climbing ladder `key` for `seconds`, or has
    /// stopped, for 0.
    pub(crate) fn tell_climbing(&mut self, id: i64, key: &str, up: bool, seconds: f64) {
        let m = ClimbingFromServer {
            id,
            key: key.to_string(),
            up,
            seconds,
        };
        self.tell_of(id, &ServerMessage::Climbing(m));
    }

    /// Puts player `id` where its climb of ladder `key` took it, seen climbing there a moment.
    pub(crate) fn finish_climb(&mut self, id: i64, key: &str, climb: Climb) {
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        u.body.yaw = climb.yaw;
        let continent = u.body.continent.clone();
        self.teleport(id, &continent, climb.to);
        self.tell_climbing(id, key, climb.up, ARRIVE_S);
    }
}
