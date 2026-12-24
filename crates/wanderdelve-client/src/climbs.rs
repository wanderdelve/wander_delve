//! Who's climbing a ladder, as the server says: each drawn on it at the end it starts from,
//! facing it and climbing, till the server puts it at the other end.

use std::collections::HashMap;

use wanderdelve_protocol::messages::{LadderSpot, ServerMessage};

/// How far in front of a ladder's middle line a climber's drawn, feet.
const CLIMBER_OUT_FT: f64 = 1.1;
/// How far along the ladder a climber's feet are from its foot going up, and below its top going
/// down, feet.
const UP_FROM_FOOT_FT: f64 = 0.3;
const DOWN_FROM_TOP_FT: f64 = 4.5;

/// One climbing: the ladder's key, which way, and when it stops, in the scene's seconds.
#[derive(Debug, Clone, PartialEq)]
struct Climber {
    key: String,
    up: bool,
    until: f64,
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
                    until: now + m.seconds,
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
        let c = self.by_id.get(&id).filter(|c| now < c.until)?;
        let l = ladders.iter().find(|l| l.key == c.key)?;
        let d: [f64; 3] = [0, 1, 2].map(|k| l.top[k] - l.foot[k]);
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
        let from_foot = if c.up {
            UP_FROM_FOOT_FT
        } else {
            length - DOWN_FROM_TOP_FT
        };
        let u = (from_foot / length).clamp(0.0, 1.0);
        let (out_x, out_z) = (l.yaw.sin() * CLIMBER_OUT_FT, l.yaw.cos() * CLIMBER_OUT_FT);
        let along = |k: usize| l.foot[k] + d[k] * u;
        Some((
            [along(0) + out_x, along(1), along(2) + out_z],
            l.yaw + std::f64::consts::PI,
        ))
    }
}
