//! What the Object, Structure and Template tools share: the things used last, how the next one's
//! turned, and the rolls that vary them.

/// The most things the strip of those used last holds.
pub const RECENT: usize = 12;

/// Puts `new` first in `recent`, in place of any that's the `same`.
pub fn lead<T>(recent: &mut Vec<T>, new: T, same: impl Fn(&T) -> bool) {
    recent.retain(|r| !same(r));
    recent.insert(0, new);
    recent.truncate(RECENT);
}

/// A turn of `turn` degrees turned `by` more.
pub fn turned(turn: f64, by: f64) -> f64 {
    (turn + by).rem_euclid(360.0)
}

/// Turn `deg`, kept counterclockwise from above, as panels show it: clockwise, from 0 up to 360.
/// It's its own way back.
pub fn turn_shown(deg: f64) -> f64 {
    (-deg).rem_euclid(360.) % 360.
}

/// Facing `yaw` in radians as panels show it: degrees clockwise from above, from 0 up to 360.
pub fn facing_shown(yaw: f64) -> f64 {
    (-yaw.to_degrees()).rem_euclid(360.).round() % 360.
}

/// A tool's own rolls, the same each time it's started.
#[derive(Clone, Debug)]
pub struct Rolls(u64);

impl Default for Rolls {
    fn default() -> Self {
        Self(0x9e37_79b9_7f4a_7c15)
    }
}

impl Rolls {
    /// The next number from 0 to 1.
    pub fn roll(&mut self) -> f64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Another of `set` than `now`, at random; None when there's no other.
    pub fn another(&mut self, set: &[String], now: Option<&str>) -> Option<String> {
        let others: Vec<&String> = set.iter().filter(|k| Some(k.as_str()) != now).collect();
        if others.is_empty() {
            return None;
        }
        let pick = (self.roll() * others.len() as f64) as usize;
        Some(others[pick.min(others.len() - 1)].clone())
    }
}
