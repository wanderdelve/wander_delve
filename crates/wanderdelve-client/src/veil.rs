//! Arriving somewhere, the world stays hidden till the buildings round you are ready to draw, so
//! you never see out through walls that aren't there yet: what's beyond them, and those near,
//! drawn before the building you stand in. It waits no longer than `MOST`.

use std::time::{Duration, Instant};

/// The longest the world stays hidden as you arrive.
pub const MOST: Duration = Duration::from_secs(10);

/// The world hidden as you arrive.
#[derive(Debug, Clone)]
pub struct Veil {
    since: Instant,
    asked: bool,
    lifted: bool,
}

impl Veil {
    /// One put up `now`.
    pub fn new(now: Instant) -> Veil {
        Veil {
            since: now,
            asked: false,
            lifted: false,
        }
    }

    /// Whether it still hides the world `now`, by `ready`, what the window said of the last view
    /// it drew: whether it's ready round you, or None where no window says. The first time, what
    /// it says is from before you arrived, so it's forgotten and asked again.
    pub fn hides(&mut self, ready: &mut Option<bool>, now: Instant) -> bool {
        if self.lifted {
            return false;
        }
        if !self.asked {
            self.asked = true;
            *ready = None;
            return true;
        }
        if *ready != Some(false) || now.duration_since(self.since) >= MOST {
            self.lifted = true;
        }
        !self.lifted
    }
}

#[cfg(test)]
#[path = "veil_tests.rs"]
mod tests;
