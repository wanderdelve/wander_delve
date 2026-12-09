//! Queuing a press (queue.go): a player's press that's refused only because they can't use it yet
//! waits, and fires as soon as it can, so lag doesn't cost them time between abilities. That's
//! when their global cooldown, cast or the ability's cooldown ends within QUEUE_WINDOW, or when
//! they're short of what it costs. One press waits at a time, and a later one takes its place.

use wanderdelve_protocol::messages::{QueuedFromServer, ServerMessage};

use crate::combat::{Combat, cooldown_key, live};
use crate::state::CombatState;
use crate::time::{Duration, MILLISECOND, SECOND, Time};
use crate::unit::{Use, WaitingUse};

/// How soon a global cooldown, cast or cooldown has to end for a press to wait on it.
pub const QUEUE_WINDOW: Duration = 400 * MILLISECOND;
/// How long a press waits before it gives up.
pub const QUEUE_LASTS: Duration = 2 * SECOND;

/// Whether a press refused for `why` can wait to fire: on time passing or resources coming.
fn waits(why: &str) -> bool {
    why == "you're busy" || why == "not ready yet" || why.starts_with("not enough ")
}

impl<S: CombatState> Combat<S> {
    /// Has a player's refused press wait, when it can, and says whether it does.
    pub(crate) fn hold(&mut self, u: i64, m: &Use, why: &str, now: Time) -> bool {
        if !self.units.get(&u).is_some_and(|v| v.player) || !waits(why) {
            return false;
        }
        let wait = self.wait_for(u, m, why, now);
        if wait > QUEUE_WINDOW {
            return false;
        }
        if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) {
            f.queued = Some(WaitingUse {
                m: m.clone(),
                until: now.add(QUEUE_LASTS),
            });
        }
        self.send(
            u,
            &ServerMessage::Queued(QueuedFromServer {
                ability: m.ability.clone(),
            }),
        );
        if wait > 0
            && let Some(wake) = self.wake.as_mut()
        {
            wake(u, wait);
        }
        true
    }

    /// How long till what refused a press for `why` is over, as far as time goes: 0 for a cost,
    /// which comes as resources do (queue.go's readyIn).
    fn wait_for(&mut self, u: i64, m: &Use, why: &str, now: Time) -> Duration {
        let Some(f) = self.units.get(&u).and_then(|v| v.fighter.as_ref()) else {
            return 0;
        };
        match why {
            "you're busy" => f
                .cast
                .and_then(|k| self.casts.get(&k))
                .map_or(0, |c| c.ends.sub(now)),
            "not ready yet" => {
                let mut wait = f.gcd_until.sub(now);
                let found = f.class.as_ref().and_then(|c| c.ability(&m.ability)).cloned();
                if let Some(a) = found {
                    let forced = self.in_force(u, &a, now);
                    let a = self.resolved(u, &forced, now);
                    let f = self.units[&u].fighter.as_ref().expect("a fighter");
                    let spent = live(f.cooldowns.get(&cooldown_key(&a)).map_or(&[][..], |v| v), now);
                    if spent.len() >= a.charges.max(1) as usize {
                        let mut first = spent[0];
                        for t in &spent {
                            if t.before(first) {
                                first = *t;
                            }
                        }
                        wait = wait.max(first.sub(now));
                    }
                }
                wait
            }
            _ => 0,
        }
    }

    /// Fires a player's waiting press if it can now, or gives it up when it never will, or has
    /// waited long enough.
    pub fn fire_queued(&mut self, u: i64, now: Time) {
        let Some(q) = self
            .units
            .get(&u)
            .and_then(|v| v.fighter.as_ref())
            .and_then(|f| f.queued.clone())
        else {
            return;
        };
        let gone = ServerMessage::Queued(QueuedFromServer {
            ability: String::new(),
        });
        if !self.casts_now(self.uref(u)) {
            if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) {
                f.queued = None;
            }
            self.send(u, &gone);
            return;
        }
        // The first lets go of a cast that's due, and the second forgets it once it's over.
        self.advance_cast(u, now);
        self.advance_cast(u, now);
        let why = self.check(u, &q.m, now).err().unwrap_or_default();
        if !why.is_empty() && waits(&why) && now.before(q.until) {
            return;
        }
        if let Some(f) = self.units.get_mut(&u).and_then(|v| v.fighter.as_mut()) {
            f.queued = None;
        }
        self.send(u, &gone);
        if !why.is_empty() {
            self.debug_line(u, format!("{}: gave up waiting: {why}", q.m.ability));
            self.refuse(u, &q.m.ability, &why);
            return;
        }
        self.use_ability(u, &q.m);
    }
}
