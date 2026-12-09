//! Leaving the world (game/leaving.go): logging off takes LOG_OFF_WAIT out of combat, or no time
//! in a rest area, and anything the player does calls it off. A connection that ends otherwise
//! leaves its character standing in the world for LINGER_FOR, where it can still be hit.

use wanderdelve_combat::{SECOND, Time};
use wanderdelve_protocol::messages::{
    LogOffStoppedFromServer, LoggedOffFromServer, LoggingOffFromServer, ServerMessage,
};

use super::layer::Layer;
use super::{Game, Out};

/// How long logging off takes, out of combat and standing still.
pub const LOG_OFF_WAIT: i64 = 20 * SECOND;
/// How long a character stays in the world after its connection ends.
pub const LINGER_FOR: i64 = 20 * SECOND;

impl Layer {
    /// Calls off a player's logging off, saying why.
    pub(super) fn stop_logging_off(&mut self, id: i64, why: &str) {
        let Some(mut p) = self.player_mut(id) else { return };
        if p.log_off_at.take().is_none() {
            return;
        }
        drop(p);
        let m = ServerMessage::LogOffStopped(LogOffStoppedFromServer { why: why.into() });
        wanderdelve_combat::CombatState::send(self, id, &m);
    }
}

impl Game {
    /// Starts a player logging off (logOff), which takes LOG_OFF_WAIT out of combat, and in a
    /// rest area, no time.
    pub(super) fn log_off(&mut self, id: i64) {
        let now = self.time();
        if self.combat.in_combat(id, now) {
            return self.answer(id, "error", "You can't log off in combat.");
        }
        let resting = wanderdelve_combat::CombatState::resting(&self.combat.state, id);
        let Some(mut p) = self.player_mut(id) else { return };
        if p.log_off_at.is_some() {
            return;
        }
        if resting {
            p.log_off_at = Some(now);
            return;
        }
        p.log_off_at = Some(now.add(LOG_OFF_WAIT));
        drop(p);
        let m = LoggingOffFromServer {
            seconds: (LOG_OFF_WAIT / SECOND) as f64,
        };
        self.send(id, &ServerMessage::LoggingOff(m));
    }

    /// A player's connection ended. Logged off or resting, it leaves the world now; otherwise
    /// it stays there, standing still, for LINGER_FOR.
    pub(super) fn connection_ended(&mut self, id: i64) {
        let now = self.time();
        let resting = wanderdelve_combat::CombatState::resting(&self.combat.state, id);
        let Some(mut p) = self.player_mut(id) else { return };
        if p.logged_off || resting || p.linger_until.is_some() {
            drop(p);
            return self.remove(id);
        }
        p.linger_until = Some(now.add(LINGER_FOR));
        p.log_off_at = None;
    }

    /// Logs off those whose wait is up, and takes out those whose linger is over.
    pub(super) fn leavings(&mut self, now: Time) {
        let ids: Vec<i64> = self.combat.state.by_id.keys().copied().collect();
        for id in ids {
            let Some((log_off_at, linger_until)) = self.player(id).map(|p| (p.log_off_at, p.linger_until))
            else {
                continue;
            };
            if let Some(at) = log_off_at {
                if self.combat.in_combat(id, now) {
                    self.combat.state.stop_logging_off(id, "you're in combat");
                } else if !now.before(at) {
                    self.send(id, &ServerMessage::LoggedOff(LoggedOffFromServer {}));
                    if let Some(mut p) = self.player_mut(id) {
                        p.logged_off = true;
                        let _ = p.out.try_send(Out::Close(None));
                    }
                    self.remove(id);
                    continue;
                }
            }
            if linger_until.is_some_and(|t| !now.before(t)) {
                self.remove(id);
            }
        }
    }
}
