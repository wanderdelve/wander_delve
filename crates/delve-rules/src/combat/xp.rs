//! Experience: what a kill is worth, what each level takes, and rested experience.

use std::time::Duration;

/// The highest level a world can set as its cap, for now.
pub const MAX_LEVEL: i64 = 60;

/// The experience it takes to go from a level to the next: 8 times the level, and a little more
/// from 29 (level_difficulty), times what a kill of the level is worth in full (45 and 5 a level),
/// to the nearest 100.
pub fn to_next_level(level: i64) -> i64 {
    let l = level.clamp(1, MAX_LEVEL);
    (((8 * l + level_difficulty(l)) * (45 + 5 * l)) as f64 / 100.0).round() as i64 * 100
}

/// What to_next_level adds to 8 times the level, so later levels take longer.
fn level_difficulty(level: i64) -> i64 {
    match level {
        ..=28 => 0,
        29 => 1,
        30 => 3,
        31 => 6,
        _ => 5 * (level - 30),
    }
}

/// The highest mob level that's worth no experience to a character of this level.
pub fn gray_level(level: i64) -> i64 {
    if level <= 5 {
        0
    } else if level < 40 {
        level - level / 10 - 5
    } else if level < 60 {
        level - level / 5 - 1
    } else {
        level - 9
    }
}

/// How many levels below you a mob's experience falls to nothing over.
fn zero_difference(level: i64) -> f64 {
    for (up_to, zd) in [
        (7, 5),
        (9, 6),
        (11, 7),
        (15, 8),
        (19, 9),
        (29, 11),
        (39, 12),
        (44, 13),
        (49, 14),
        (54, 15),
        (59, 16),
    ] {
        if level <= up_to {
            return zd as f64;
        }
    }
    17.0
}

/// The share of 45 and 5 a mob level that a kill gives, kept low so quests do most of the
/// levelling.
pub const KILL_SHARE: f64 = 0.5;

/// What killing a mob is worth to a character, before rested experience: half of 45 and 5 a mob
/// level (KILL_SHARE), 5% more for each level it has over you up to 4, less down to nothing for
/// those below, twice as much for an elite, and nothing for a trivial one or a gray one.
pub fn kill_experience(level: i64, mob_level: i64, classification: &str) -> i64 {
    if classification == "trivial" || mob_level <= gray_level(level) {
        return 0;
    }
    let mut n = (mob_level * 5 + 45) as f64 * KILL_SHARE;
    let over = mob_level - level;
    let under = level - mob_level;
    if over > 0 {
        n *= 1.0 + 0.05 * over.min(4) as f64;
    } else if under > 0 {
        n *= (1.0 - under as f64 / zero_difference(level)).max(0.0);
    }
    if classification == "elite" || classification == "boss" {
        n *= 2.0;
    }
    n.round() as i64
}

// Rested experience: a pool that doubles what kills give while it lasts. It fills by a twentieth
// of your level's experience every 8 hours resting, or a quarter as fast logged off anywhere else,
// up to one and a half levels' worth.
const RESTED_EVERY_HOURS: f64 = 8.0;
const RESTED_SHARE: f64 = 0.05;
const RESTED_AWAY_CUT: f64 = 0.25;
const RESTED_MOST: f64 = 1.5;

/// The most rested experience a character of this level can hold.
pub fn most_rested(level: i64) -> f64 {
    RESTED_MOST * to_next_level(level) as f64
}

/// A duration in hours, as Go's Duration.Hours works it out.
fn hours(d: Duration) -> f64 {
    const HOUR: u128 = 3_600_000_000_000;
    let ns = d.as_nanos();
    (ns / HOUR) as f64 + (ns % HOUR) as f64 / (60.0 * 60.0 * 1e9)
}

/// The rested experience a character of this level has after d resting, or away from a rest area
/// if `resting` is false.
pub fn rest(rested: f64, level: i64, resting: bool, d: Duration) -> f64 {
    if d.is_zero() {
        return rested;
    }
    let mut rate = RESTED_SHARE * to_next_level(level) as f64;
    if !resting {
        rate *= RESTED_AWAY_CUT;
    }
    (rested + rate * hours(d) / RESTED_EVERY_HOURS).min(most_rested(level).max(rested))
}

/// What a kill worth n gives with `rested` experience in the pool, and what's left in it: up to n
/// more, and the pool goes down by all the kill gave. It's (given, bonus, left).
pub fn with_rest(n: i64, rested: f64) -> (i64, i64, f64) {
    let bonus = (n as f64).min(rested.floor()) as i64;
    (n + bonus, bonus, (rested - (n + bonus) as f64).max(0.0))
}

/// What quests of levels 1 to 9 are worth in full, set by hand: small at first, so the first
/// levels take several quests each.
const EARLY_QUEST_XP: [i64; 9] = [40, 170, 250, 360, 450, 550, 625, 700, 775];

/// What a quest of a level is worth in full: from level 10, what a kill of that level is, times 7
/// and a fifth of the level, and below that EARLY_QUEST_XP.
pub fn quest_experience(quest_level: i64) -> i64 {
    let l = quest_level.max(1);
    if l < 10 {
        return EARLY_QUEST_XP[(l - 1) as usize];
    }
    let n = (45 + 5 * l) as f64 * (7.0 + l as f64 / 5.0);
    ((n / 5.0).round() * 5.0) as i64
}

/// How much of a quest's experience a character of a level gets: all of it up to 5 levels over
/// the quest, then a fifth less for each level more, down to a tenth from 10 over.
pub fn quest_share(level: i64, quest_level: i64) -> f64 {
    let over = level - quest_level;
    if over <= 5 {
        return 1.0;
    }
    if over >= 10 {
        return 0.1;
    }
    1.0 - 0.2 * (over - 5) as f64
}

/// The copper a quest of a level pays: two and a half times the level squared.
pub fn quest_money(quest_level: i64) -> i64 {
    let l = quest_level.max(1);
    (2.5 * (l * l) as f64).round() as i64
}

/// The copper a character at its level cap gets for each point of a quest's experience, in place
/// of it.
pub const CAP_MONEY_PER_XP: f64 = 0.6;

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);

    #[test]
    fn kill_experience_goes_by_levels_and_classification() {
        for (level, mob, class, want) in [
            (1, 1, "normal", 25),
            (20, 18, "normal", 55), // 67.5 times 1 - 2/11
            (5, 9, "normal", 54),   // 4 over: 45 times 1.2
            (5, 12, "normal", 63),  // past 4 over it stops growing: 52.5 times 1.2
            (10, 10, "elite", 95),
            (10, 4, "normal", 0), // gray at 10 is 4
            (10, 5, "normal", 10),
            (3, 3, "trivial", 0),
        ] {
            assert_eq!(
                kill_experience(level, mob, class),
                want,
                "level {level} killing a level {mob} {class}"
            );
        }
    }

    #[test]
    fn rested_experience_fills_and_doubles() {
        assert_eq!(rest(0.0, 10, true, 8 * HOUR), 380.0, "8 hours resting at 10");
        assert_eq!(rest(0.0, 10, false, 8 * HOUR), 95.0, "8 hours away at 10");
        assert_eq!(rest(0.0, 10, true, 1000 * HOUR), 11400.0, "a long rest at 10");
        assert_eq!(
            with_rest(100, 150.0),
            (200, 100, 0.0),
            "a kill of 100 with 150 rested"
        );
        assert_eq!(
            with_rest(100, 40.0),
            (140, 40, 0.0),
            "a kill of 100 with 40 rested"
        );
        assert!(
            to_next_level(1) == 400 && to_next_level(20) == 23200 && gray_level(20) == 13,
            "the tables are off"
        );
    }

    #[test]
    fn to_next_level_grows() {
        let first = [
            400, 900, 1400, 2100, 2800, 3600, 4500, 5400, 6500, 7600, 8800, 10100, 11400, 12900, 14400,
            16000, 17700, 19400, 21300, 23200,
        ];
        for (i, want) in first.iter().enumerate() {
            let level = i as i64 + 1;
            assert_eq!(to_next_level(level), *want, "level {level}, as it always has");
        }
        for (level, want) in [
            (29, 44300),
            (30, 47400),
            (31, 50800),
            (40, 90700),
            (45, 117500),
            (59, 209800),
            (60, 217400),
            (61, 217400),
        ] {
            assert_eq!(to_next_level(level), want, "level {level}");
        }
        for level in 2..=MAX_LEVEL {
            assert!(
                to_next_level(level) > to_next_level(level - 1),
                "level {level} takes no more than level {}",
                level - 1
            );
        }
    }

    #[test]
    fn quest_rewards() {
        for (level, want) in [(1, 40), (2, 170), (5, 450), (9, 775), (10, 855), (20, 1595)] {
            assert_eq!(
                quest_experience(level),
                want,
                "a level {level} quest's experience"
            );
        }
        for (over, want) in [(-3, 1.0), (5, 1.0), (6, 0.8), (9, 0.2), (10, 0.1), (30, 0.1)] {
            let got = quest_share(10 + over, 10);
            assert!(
                (got - want).abs() <= 1e-9,
                "{over} levels over a quest: {got}, want {want}"
            );
        }
        assert_eq!(quest_money(20), 1000, "a level 20 quest's money");
    }
}
