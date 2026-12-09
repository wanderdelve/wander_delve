//! The base line: what a character with no specialization should see at each level
//! (docs/balance.md).

use super::{base_stamina, health_per_stamina};
use crate::gomath;
use crate::items;

/// What a character with no specialization, fighting a same-level normal mob alone in typical
/// gear, should see at a level (docs/balance.md's base line).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Target {
    /// Seconds from the first hit to the mob's death.
    pub kill_time: f64,
    /// Damage a second landing on the mob, after its armor.
    pub dps: f64,
    /// Seconds the mob takes to kill the character if it doesn't fight back or heal.
    pub time_to_live: f64,
}

impl Target {
    /// The health of the mob the target's for: what that damage does in that time.
    pub fn mob_health(&self) -> f64 {
        self.dps * self.kill_time
    }

    /// The share of the character's health the fight costs it.
    pub fn health_per_kill(&self) -> f64 {
        self.kill_time / self.time_to_live
    }
}

/// docs/balance.md's table: level, kill time, damage a second, time to live.
const BASE_LINE: [[f64; 4]; 18] = [
    [1.0, 5.6, 7.5, 93.0],
    [2.0, 6.3, 8.7, 82.0],
    [3.0, 7.3, 9.7, 78.0],
    [4.0, 8.3, 10.4, 75.0],
    [5.0, 9.3, 11.0, 73.0],
    [6.0, 10.0, 12.0, 70.0],
    [8.0, 11.6, 13.4, 66.0],
    [10.0, 13.5, 14.7, 64.0],
    [12.0, 14.7, 16.8, 66.0],
    [14.0, 15.6, 19.2, 67.0],
    [16.0, 15.9, 22.4, 65.0],
    [18.0, 16.9, 24.7, 66.0],
    [20.0, 17.9, 27.0, 66.0],
    [25.0, 18.4, 38.0, 65.0],
    [30.0, 18.9, 50.5, 63.0],
    [40.0, 19.9, 76.6, 66.0],
    [50.0, 20.9, 106.0, 70.0],
    [60.0, 21.9, 139.4, 73.0],
];

// Past 60 the base line goes on as it went near 60: damage a second grows by PAST_GROWTH a level,
// kill time by PAST_KILL_TIME seconds and time to live by PAST_TIME_TO_LIVE.
const PAST_GROWTH: f64 = 1.03;
const PAST_KILL_TIME: f64 = 0.1;
const PAST_TIME_TO_LIVE: f64 = 0.3;

/// The base line's target at a level: straight lines between its rows, the first row below them,
/// and past 60 going on as it went.
pub fn base_line(level: i64) -> Target {
    let level = level.max(1);
    let last = BASE_LINE[BASE_LINE.len() - 1];
    let past = level as f64 - last[0];
    if past > 0.0 {
        return Target {
            kill_time: last[1] + PAST_KILL_TIME * past,
            dps: last[2] * gomath::pow(PAST_GROWTH, past),
            time_to_live: last[3] + PAST_TIME_TO_LIVE * past,
        };
    }
    for i in 1..BASE_LINE.len() {
        let (a, b) = (BASE_LINE[i - 1], BASE_LINE[i]);
        if level as f64 <= b[0] {
            let t = (level as f64 - a[0]) / (b[0] - a[0]);
            let at = |k: usize| a[k] + t * (b[k] - a[k]);
            return Target {
                kill_time: at(1),
                dps: at(2),
                time_to_live: at(3),
            };
        }
    }
    Target {
        kill_time: last[1],
        dps: last[2],
        time_to_live: last[3],
    }
}

/// A character's health in the gear it wears at its level (items::worn_stamina).
pub fn typical_health(level: i64) -> f64 {
    let level = level.max(1);
    (health_per_stamina(level) * (base_stamina(level) + items::worn_stamina(level))).round()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gomath;

    fn target(kill_time: f64, dps: f64, time_to_live: f64) -> Target {
        Target {
            kill_time,
            dps,
            time_to_live,
        }
    }

    #[test]
    fn the_base_line_is_balance_mds_table_with_lines_between() {
        for (level, want) in [
            (1, target(5.6, 7.5, 93.0)),
            (20, target(17.9, 27.0, 66.0)),
            (60, target(21.9, 139.4, 73.0)),
            (7, target(10.8, 12.7, 68.0)),
        ] {
            let got = base_line(level);
            assert!(
                (got.kill_time - want.kill_time).abs() <= 1e-9
                    && (got.dps - want.dps).abs() <= 1e-9
                    && (got.time_to_live - want.time_to_live).abs() <= 1e-9,
                "level {level}: {got:?}, want {want:?}"
            );
        }
        assert_eq!(base_line(0), base_line(1), "below level 1 isn't level 1");
        let h = base_line(60).mob_health();
        assert!((h - 3052.0).abs() <= 1.0, "a level 60 mob's health {h}");
        let p = base_line(60).health_per_kill();
        assert!((p - 0.3).abs() <= 0.01, "health per kill at 60 {p}");
    }

    #[test]
    fn the_base_line_goes_on_past_60() {
        let (at60, at70) = (base_line(60), base_line(70));
        assert!(
            (at70.dps / at60.dps - gomath::pow(1.03, 10.0)).abs() <= 1e-9
                && (at70.kill_time - 22.9).abs() <= 1e-9
                && (at70.time_to_live - 76.0).abs() <= 1e-9,
            "at 70: {at70:?}"
        );
        for level in 2..=90 {
            assert!(
                base_line(level).mob_health() > base_line(level - 1).mob_health(),
                "a mob's health falls at {level}"
            );
        }
    }

    #[test]
    fn typical_health_is_what_typical_gear_gives() {
        let (at1, at60) = (typical_health(1), typical_health(60));
        assert!(
            at1 == 83.0 && (3450.0..=3550.0).contains(&at60),
            "typical health {at1} at 1, {at60} at 60"
        );
    }
}
