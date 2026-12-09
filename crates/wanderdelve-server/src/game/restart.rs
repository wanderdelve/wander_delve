//! Restart warnings (game/restart.go): before the server stops for a restart, everyone playing
//! hears how long they have, at each of RESTART_WARNINGS that comes before it.

use wanderdelve_combat::{SECOND, Time};
use wanderdelve_protocol::messages::{RestartingFromServer, ServerMessage};

use super::Game;

/// How long before a restart the server tells everyone playing, in seconds.
pub const RESTART_WARNINGS: &[i64] = &[60, 30, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];
/// How long the server warns before it stops for a restart.
pub const RESTART_WARNING_SECS: i64 = 60;

impl Game {
    /// Warns everyone playing that the server restarts in `secs` seconds: at each of
    /// RESTART_WARNINGS no later than that, and at once with what's left otherwise. Says how many
    /// are playing, so a restart with no one on needn't wait.
    pub(super) fn restarting(&mut self, secs: i64) -> usize {
        let n = self.playing();
        if n == 0 {
            return 0;
        }
        if secs > 0 && (secs > RESTART_WARNINGS[0] || !RESTART_WARNINGS.contains(&secs)) {
            self.tell_restart(secs);
        }
        let now = self.time();
        self.restart_warnings = RESTART_WARNINGS
            .iter()
            .filter(|&&left| left <= secs)
            .map(|&left| (now.add((secs - left) * SECOND), left))
            .collect();
        n
    }

    /// Gives the restart warnings that are due.
    pub(super) fn warn_of_restart(&mut self, now: Time) {
        while let Some(&(at, left)) = self.restart_warnings.first() {
            if now.before(at) {
                return;
            }
            self.restart_warnings.remove(0);
            self.tell_restart(left);
        }
    }

    fn tell_restart(&mut self, left: i64) {
        let m = ServerMessage::Restarting(RestartingFromServer { r#in: left });
        let ids: Vec<i64> = self.combat.state.by_id.keys().copied().collect();
        for id in ids {
            self.send(id, &m);
        }
    }
}
