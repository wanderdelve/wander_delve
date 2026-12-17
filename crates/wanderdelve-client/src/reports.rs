//! Telling the server how you move, and taking what it says back about where you are. A port of
//! the old client's `play/game.js` reporting.
//!
//! A `move` goes as soon as how you move changes or you jump, a `heartbeat` twice a second while
//! you move or turn and once a second otherwise, and one at once after a step that went round
//! something (`Walker::slid`), so the line between reports never cuts a corner. The server puts
//! you back where it disagrees (`correct`), carries you on effects' trips (`forced`), moves you
//! (`teleport`) and says how fast you go (`speed`).

use wanderdelve_protocol::messages::{
    ClientMessage, ClientMove, HeartbeatFromClient, MoveFromClient, ServerMessage,
};

use crate::walker::{Controls, Gait, Walker};

/// How long between heartbeats, ms, moving or turning and otherwise.
const HEARTBEAT_MOVING_MS: f64 = 500.0;
const HEARTBEAT_STILL_MS: f64 = 1000.0;

/// What was sent last.
#[derive(Debug, Clone)]
struct Sent {
    mv: ClientMove,
    yaw: f64,
    ms: f64,
}

/// Your reports to the server.
#[derive(Debug, Clone, Default)]
pub struct Reporter {
    last: Option<Sent>,
    /// The walker's last jump, as last seen.
    jumped_at: Option<f64>,
    /// Real seconds since the last report.
    quiet: f64,
}

/// How the walker moves, as `move` says it. Turning is the turning keys', not the mouse's.
pub fn movement_of(walker: &Walker, controls: &Controls) -> ClientMove {
    ClientMove {
        forward: walker.motion.forward,
        strafe: walker.motion.strafe,
        turn: i64::from(controls.turn_left) - i64::from(controls.turn_right),
        gait: match walker.gait {
            Gait::Walk => "walk",
            Gait::Run => "run",
        }
        .into(),
        jump: false,
        swim: walker.motion.swimming,
        sit: walker.sitting,
    }
}

impl Reporter {
    /// What to send now, `now_ms` by the client's clock, if anything's due.
    pub fn next(&mut self, walker: &Walker, controls: &Controls, now_ms: f64) -> Option<ClientMessage> {
        // While a trip carries you, the server knows where you're going; you report afresh after.
        if walker.trip.is_some() {
            self.last = None;
            return None;
        }
        let mv = movement_of(walker, controls);
        let jumped = self.jumped_at.is_some_and(|at| at != walker.jumped_at);
        self.jumped_at = Some(walker.jumped_at);
        let moving = |m: &ClientMove| m.forward != 0 || m.strafe != 0 || m.turn != 0;
        let send_move = match &self.last {
            None => true,
            Some(last) => last.mv != mv || jumped,
        };
        let due = match &self.last {
            None => true,
            Some(last) => {
                let turning = moving(&mv) || walker.yaw != last.yaw;
                let gap = if turning {
                    HEARTBEAT_MOVING_MS
                } else {
                    HEARTBEAT_STILL_MS
                };
                now_ms - last.ms >= gap || walker.slid
            }
        };
        if !send_move && !due {
            return None;
        }
        let message = if send_move {
            ClientMessage::Move(MoveFromClient {
                t: now_ms,
                at: walker.at,
                yaw: walker.yaw,
                r#move: Some(ClientMove {
                    jump: jumped,
                    ..mv.clone()
                }),
            })
        } else {
            ClientMessage::Heartbeat(HeartbeatFromClient {
                t: now_ms,
                at: walker.at,
                yaw: walker.yaw,
            })
        };
        self.quiet = 0.0;
        self.last = Some(Sent {
            mv,
            yaw: walker.yaw,
            ms: now_ms,
        });
        Some(message)
    }

    /// Counts `seconds` of real time passing. The client's clock falls behind it at a few frames a
    /// second, and the server takes a client it hasn't heard from for gone.
    pub fn waited(&mut self, seconds: f64) {
        self.quiet += seconds;
        if self.quiet * 1000.0 >= HEARTBEAT_STILL_MS {
            self.report_soon();
        }
    }

    /// Has the next frame report where you are, whatever's due: as you turn a corner you were
    /// steered round, so the line between reports doesn't cut it.
    pub fn report_soon(&mut self) {
        if let Some(last) = &mut self.last {
            last.ms = f64::NEG_INFINITY;
        }
    }

    /// Takes what the server says about you, character `you`: where it's put you, a trip it's
    /// carrying you on, and how fast you go. Says whether it was about you.
    pub fn hear(&mut self, message: &ServerMessage, you: i64, walker: &mut Walker) -> bool {
        match message {
            ServerMessage::Correct(m) => {
                walker.put(m.at, m.yaw);
                self.last = None;
            }
            ServerMessage::Teleport(m) => {
                walker.put(m.at, m.yaw);
                self.last = None;
            }
            ServerMessage::Forced(m) if m.id == you => {
                walker.travel(m.from, m.at, m.yaw, m.seconds, m.height);
                self.last = None;
            }
            ServerMessage::Speed(m) => {
                walker.speed_share = m.movement_speed / 100.0;
                walker.swim_share = m.swim_speed / 100.0;
            }
            _ => return false,
        }
        true
    }
}
