//! Pausing a game played alone, while its menu or map is open. Its clock stops with it, so nothing has run
//! out when it goes on.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use super::Clock;

/// Stops a clock, and starts it again from where it stopped.
#[derive(Clone, Default)]
pub(super) struct Pause(Arc<Mutex<Held>>);

#[derive(Default)]
struct Held {
    /// When it stopped, by the clock it's on, while it's stopped.
    since: Option<SystemTime>,
    /// How long it's been stopped in all, before now.
    behind: Duration,
}

impl Pause {
    /// `clock`, less the time it's been stopped.
    pub(super) fn on(&self, clock: Clock) -> Clock {
        let held = self.0.clone();
        Arc::new(move || {
            let held = held.lock().unwrap_or_else(PoisonError::into_inner);
            held.since.unwrap_or_else(&*clock) - held.behind
        })
    }

    pub(super) fn paused(&self) -> bool {
        self.held().since.is_some()
    }

    /// Stops it at `now`, by the clock it's on. Stopped already, it stays where it was.
    pub(super) fn stop(&self, now: SystemTime) {
        self.held().since.get_or_insert(now);
    }

    /// Starts it again at `now`, by the clock it's on.
    pub(super) fn go_on(&self, now: SystemTime) {
        let mut held = self.held();
        if let Some(since) = held.since.take() {
            held.behind += now.duration_since(since).unwrap_or_default();
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
