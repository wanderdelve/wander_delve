//! How the bot moves, and where that takes it. The bot works out its own position from its
//! movement, as a player's client does, and reports it: a move when the movement changes, and
//! heartbeats between. The server checks the reports add up, and puts the bot back when they
//! don't. Given the ground, it keeps to it as a walker does: on the ground or slabs, swimming in
//! deep water, not up slopes too steep to walk, and not into what's in its way. One keeping off
//! harm steps neither into a cave's lava nor into the harmful areas it's given, though it can
//! walk on out of either. Yaw is radians, 0 facing +z (south); x is east.

use std::sync::Arc;

use wanderdelve_nav::NavGround;
use wanderdelve_nav::cover::Cover;
use wanderdelve_protocol::messages::{
    AttackFromClient, ChatFromClient, ClientMessage, ClientMove, HeartbeatFromClient, MoveFromClient,
    UseFromClient,
};

use super::walk::Walk;

pub(crate) const RUN_FT: f64 = 21.0;
const SWIM_FT: f64 = 14.2;
/// The rise over run the bot walks up, a little under what the server allows.
const MAX_CLIMB: f64 = 1.2;
/// How far up the bot steps onto a slab, as a player's walker does.
pub(crate) const STEP_FT: f64 = 1.5;
/// How far its body reaches each side, for the areas it keeps out of.
pub(crate) const BODY_FT: f64 = 1.5;

/// How often the bot reports where it is between moves, in seconds, moving and not.
fn heartbeat(moving: bool) -> f64 {
    if moving { 0.5 } else { 1.0 }
}

#[derive(Default)]
pub struct Controls {
    pub at: [f64; 3],
    pub yaw: f64,
    pub forward: i64,
    /// The ground it walks on, or None to walk through everything, keeping its height.
    pub ground: Option<Arc<dyn NavGround>>,
    /// Whether it keeps out of a cave's lava, and the areas it keeps out of.
    pub keep_off_lava: bool,
    pub keep_off: Vec<Cover>,
    /// What it's sent and not yet handed the server.
    pub outbox: Vec<ClientMessage>,
    pub(super) goal: Option<Goal>,
    /// Where it walks by the server's way (walk.rs).
    pub(super) walk: Option<Walk>,
    /// As of the last report, in seconds.
    pub(super) now: f64,
    /// When it last asked the way.
    pub(super) asked_at: f64,
    /// It turned at a turn in the way since the last report.
    turning: bool,
    swimming: bool,
    sent_move: Option<ClientMove>,
    sent_yaw: f64,
    sent_at: f64,
    /// Sent after the next report, so the server has the bot where it is.
    pub(super) actions: Vec<ClientMessage>,
    quit: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Goal {
    pub x: f64,
    pub z: f64,
    pub stop_within: f64,
    pub y: Option<f64>,
}

impl Controls {
    pub fn new() -> Controls {
        Controls {
            asked_at: f64::NEG_INFINITY,
            ..Controls::default()
        }
    }

    /// Takes where the server put the bot, on entering or when it moves the bot, and reports
    /// afresh from there. It settles onto what's there to stand on, as a walker would, swimming
    /// if that's in water too deep to stand in.
    pub fn adopt(&mut self, at: [f64; 3], yaw: f64) {
        (self.at, self.yaw, self.sent_move, self.swimming) = (at, yaw, None, false);
        self.off_the_way();
        let Some(g) = &self.ground else { return };
        if let Ok(Some(s)) = g.at(at[0], at[2])
            && let Some(stand) = s.stand(at[1], STEP_FT)
        {
            (self.at[1], self.swimming) = (stand.at, stand.swimming);
        }
    }

    /// Walks straight to continent feet (x, z), stopping within stop_within feet, with no way
    /// found (walk_to finds one). On the ground, a slope too steep to walk stops it. Without the
    /// ground, nothing stops it, and it keeps its height unless given one, which it climbs or
    /// drops toward no faster than it moves across.
    pub fn move_toward(&mut self, x: f64, z: f64, stop_within: f64, y: Option<f64>) {
        self.goal = Some(Goal { x, z, stop_within, y });
        self.walk = None;
    }

    /// Turns the bot toward continent feet (x, z).
    pub fn face(&mut self, x: f64, z: f64) {
        let (dx, dz) = (x - self.at[0], z - self.at[2]);
        if dx != 0.0 || dz != 0.0 {
            self.yaw = dx.atan2(dz);
        }
    }

    /// Asks to use an ability on a target, 0 for no one.
    pub fn use_ability(&mut self, ability: &str, target: i64) {
        self.actions.push(ClientMessage::Use(UseFromClient {
            ability: ability.to_string(),
            target,
            ..UseFromClient::default()
        }));
    }

    /// Says a line, as kind say, yell, zone, world or whisper, a whisper to the character named.
    pub fn chat(&mut self, kind: &str, text: &str, to: &str) {
        self.actions.push(ClientMessage::Chat(ChatFromClient {
            kind: kind.to_string(),
            text: text.to_string(),
            to: to.to_string(),
        }));
    }

    /// Starts auto-attacking a target, or stops with 0.
    pub fn attack(&mut self, target: i64) {
        self.actions
            .push(ClientMessage::Attack(AttackFromClient { target }));
    }

    /// Sends a message after the next report.
    pub fn act(&mut self, m: ClientMessage) {
        self.actions.push(m);
    }

    pub fn stop(&mut self) {
        (self.goal, self.walk, self.forward) = (None, None, 0);
    }

    /// Ends the run, saying why when there's a reason worth logging.
    pub fn quit(&mut self, reason: &str) {
        self.quit = Some(reason.to_string());
    }

    pub fn quitting(&self) -> Option<&str> {
        self.quit.as_deref()
    }

    /// Whether it has somewhere to go.
    pub fn going(&self) -> bool {
        self.goal.is_some()
    }

    /// Moves the bot on by dt seconds: toward its goal, if it has one, or straight on as it's
    /// going.
    pub fn advance(&mut self, dt: f64) {
        let speed = if self.swimming { SWIM_FT } else { RUN_FT };
        let mut step = speed * dt * self.forward as f64;
        if let Some(g) = self.goal.clone() {
            let (dx, dz) = (g.x - self.at[0], g.z - self.at[2]);
            let left = dx.hypot(dz) - g.stop_within;
            if left <= 0.0 && self.on_the_way() {
                // At a turn in the way: it turns there, and reports it, so the server has it
                // going round the corner, not across it.
                if let Some(next) = &self.goal {
                    let (x, z) = (next.x, next.z);
                    self.face(x, z);
                }
                (self.forward, self.turning) = (1, true);
                return;
            }
            if left <= 0.0 {
                (self.goal, self.forward) = (None, 0); // there, still knowing the way it walked
                return;
            }
            self.yaw = dx.atan2(dz);
            self.forward = 1;
            step = (speed * dt).min(left);
            if let Some(y) = g.y
                && self.ground.is_none()
            {
                self.at[1] += (y - self.at[1]).clamp(-step, step);
            }
        }
        if step == 0.0 {
            return;
        }
        let (x, z) = (
            self.at[0] + self.yaw.sin() * step,
            self.at[2] + self.yaw.cos() * step,
        );
        if self.ground.is_none() {
            (self.at[0], self.at[2]) = (x, z);
            return;
        }
        self.step_onto(x, z, step);
    }

    /// Steps onto what's at (x, z) to stand on, unless there's nothing, it's too steep to climb
    /// or goes up onto ground whose face is, or something's in the way.
    fn step_onto(&mut self, x: f64, z: f64, step: f64) {
        let Some(g) = self.ground.clone() else { return };
        if !matches!(g.enters(self.at, [x, self.at[1], z]), Ok(None)) {
            return self.blocked();
        }
        let Ok(Some(s)) = g.at(x, z) else {
            return self.blocked();
        };
        let Some(stand) = s.stand(self.at[1], STEP_FT) else {
            return self.blocked();
        };
        let to = [x, stand.at, z];
        let into = |c: &Cover| c.holds(to, BODY_FT) && !c.holds(self.at, BODY_FT);
        let burns = |at: [f64; 3]| s.lava_for(at[1]).is_some();
        let here_burns =
            matches!(g.at(self.at[0], self.at[2]), Ok(Some(h)) if h.lava_for(self.at[1]).is_some());
        if (self.keep_off_lava && burns(to) && !here_burns) || self.keep_off.iter().any(into) {
            return self.blocked();
        }
        let rise = stand.at - self.at[1];
        // Nor up onto ground whose face is too steep, however gently the step climbs it.
        let on_steep = !stand.swimming && s.slope_of(stand.at) > MAX_CLIMB;
        if !stand.swimming && !self.swimming && (rise > MAX_CLIMB * step || (rise > 0.0 && on_steep)) {
            return self.blocked();
        }
        self.at = [x, stand.at, z];
        self.swimming = stand.swimming;
    }

    /// Stops the bot where something stopped it, keeping where it walks to, off the way.
    fn blocked(&mut self) {
        (self.goal, self.forward) = (None, 0);
        self.off_the_way();
    }

    /// Sends a move when the movement has changed since the last one, when it has turned
    /// standing still or at a turn in the way, or when it's never sent one, and a heartbeat when
    /// one's due. Then it sends what the bot asked to do. now is in seconds.
    pub fn report(&mut self, now: f64) {
        self.now = now;
        let mv = ClientMove {
            forward: self.forward,
            gait: "run".to_string(),
            swim: self.swimming,
            ..ClientMove::default()
        };
        let turned = mv.forward == 0 && (self.yaw - self.sent_yaw).abs() > 0.01;
        if self.sent_move.as_ref() != Some(&mv) || turned || self.turning {
            self.outbox.push(ClientMessage::Move(MoveFromClient {
                t: now * 1000.0,
                at: self.at,
                yaw: self.yaw,
                r#move: Some(mv.clone()),
            }));
            (self.sent_yaw, self.sent_at, self.turning) = (self.yaw, now, false);
            self.sent_move = Some(mv);
        } else if now - self.sent_at >= heartbeat(self.forward != 0) {
            self.outbox.push(ClientMessage::Heartbeat(HeartbeatFromClient {
                t: now * 1000.0,
                at: self.at,
                yaw: self.yaw,
            }));
            (self.sent_yaw, self.sent_at) = (self.yaw, now);
        }
        self.outbox.append(&mut self.actions);
    }
}
