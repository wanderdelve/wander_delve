//! Who's climbing a ladder, as the server says: each drawn going up or down it over the climb's
//! seconds, facing it, till the server puts them at its other end.

use std::collections::HashMap;

use wanderdelve_protocol::messages::{LadderSpot, ServerMessage};

/// How far in front of a ladder's middle line a climber's drawn, feet.
const CLIMBER_OUT_FT: f64 = 1.1;

/// One climbing: the ladder's key, which way, and when the climb began and how long it takes, in
/// the scene's seconds.
#[derive(Debug, Clone, PartialEq)]
struct Climber {
    key: String,
    up: bool,
    began: f64,
    seconds: f64,
}

#[derive(Debug, Default)]
pub struct Climbs {
    by_id: HashMap<i64, Climber>,
}

impl Climbs {
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::Welcome(_) => self.by_id.clear(),
            ServerMessage::Climbing(m) if m.seconds > 0.0 => {
                let climber = Climber {
                    key: m.key.clone(),
                    up: m.up,
                    began: now,
                    seconds: m.seconds,
                };
                self.by_id.insert(m.id, climber);
            }
            ServerMessage::Climbing(m) => {
                self.by_id.remove(&m.id);
            }
            _ => {}
        }
    }

    /// Where `id` is drawn on the ladder it's climbing, of `ladders`, and the way it faces, at
    /// `now`, or None for one not climbing one of them.
    pub fn drawn(&self, id: i64, ladders: &[LadderSpot], now: f64) -> Option<([f64; 3], f64)> {
        let c = self.by_id.get(&id)?;
        let l = ladders.iter().find(|l| l.key == c.key)?;
        let gone = ((now - c.began) / c.seconds).clamp(0.0, 1.0);
        let u = if c.up { gone } else { 1.0 - gone };
        let (out_x, out_z) = (l.yaw.sin() * CLIMBER_OUT_FT, l.yaw.cos() * CLIMBER_OUT_FT);
        let along = |k: usize| l.foot[k] + (l.top[k] - l.foot[k]) * u;
        Some((
            [along(0) + out_x, along(1), along(2) + out_z],
            l.yaw + std::f64::consts::PI,
        ))
    }
}
