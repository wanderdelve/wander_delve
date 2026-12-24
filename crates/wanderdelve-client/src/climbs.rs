//! Who's climbing a ladder, as the server says: each climbs in place where it stands, at the end
//! it starts from and again at the other once it's there, for as long as the server says.

use std::collections::HashMap;

use wanderdelve_protocol::messages::ServerMessage;

#[derive(Debug, Default)]
pub struct Climbs {
    /// When each one climbing stops, in the scene's seconds.
    until: HashMap<i64, f64>,
}

impl Climbs {
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::Welcome(_) => self.until.clear(),
            ServerMessage::Climbing(m) if m.seconds > 0.0 => {
                self.until.insert(m.id, now + m.seconds);
            }
            ServerMessage::Climbing(m) => {
                self.until.remove(&m.id);
            }
            _ => {}
        }
    }

    /// Whether `id` is climbing at `now`.
    pub fn climbing(&self, id: i64, now: f64) -> bool {
        self.until.get(&id).is_some_and(|&until| now < until)
    }
}
