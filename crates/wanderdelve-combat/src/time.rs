//! Time as the Go server keeps it: nanoseconds, with a zero that means never.

/// A moment, in nanoseconds since the Unix epoch. `Time::ZERO` is Go's zero time: unset, and
/// before every real moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(pub i64);

/// A span of time in nanoseconds, as Go's time.Duration.
pub type Duration = i64;

pub const MILLISECOND: Duration = 1_000_000;
pub const SECOND: Duration = 1_000_000_000;
pub const MINUTE: Duration = 60 * SECOND;

impl Time {
    pub const ZERO: Time = Time(0);
    /// A moment that never comes.
    pub const NEVER: Time = Time(i64::MAX);

    /// The moment `secs` seconds and `nanos` nanoseconds after the epoch, as time.Unix.
    pub fn unix(secs: i64, nanos: i64) -> Time {
        Time(secs * SECOND + nanos)
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(self, d: Duration) -> Time {
        Time(self.0.saturating_add(d))
    }

    /// How long after `earlier` this is, as time.Time.Sub.
    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, earlier: Time) -> Duration {
        self.0.saturating_sub(earlier.0)
    }

    pub fn before(self, other: Time) -> bool {
        self.0 < other.0
    }

    pub fn after(self, other: Time) -> bool {
        self.0 > other.0
    }
}

/// A float number of seconds as a duration, truncated as Go's conversion is.
pub fn seconds(s: f64) -> Duration {
    (s * SECOND as f64) as i64
}

/// A duration in seconds, as time.Duration.Seconds works it out.
pub fn secs(d: Duration) -> f64 {
    let s = d / SECOND;
    let n = d % SECOND;
    s as f64 + n as f64 / 1e9
}

/// The earlier of two moments.
pub fn earlier(a: Time, b: Time) -> Time {
    if a.before(b) { a } else { b }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_go_both_ways() {
        assert_eq!(seconds(1.5), 1_500_000_000);
        assert_eq!(secs(seconds(2.25)), 2.25);
        assert_eq!(secs(-1_500_000_000), -1.5);
        assert!(Time::ZERO.before(Time::unix(1000, 0)));
        assert_eq!(Time::unix(1, 0).sub(Time::unix(0, 500)), 999_999_500);
    }
}
