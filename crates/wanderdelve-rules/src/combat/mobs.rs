//! A normal mob's numbers, worked out from the base line (base_line) and a typical character, so
//! they follow it at every level, past 60 too.

use std::sync::LazyLock;

use super::{
    LevelCurve, MISS_CHANCE, START_DODGE, START_PARRY, armor_against, base_line, curve, typical_health,
};
use crate::items;

/// A normal mob's health at a level: what the base line's damage does in its kill time.
pub fn mob_health(level: i64) -> f64 {
    base_line(level).mob_health().round()
}

/// The level a boss's health is set at: its fight lasts as long at every level as it does here.
pub const BOSS_LENGTH_LEVEL: i64 = 35;

/// The lowest level a boss's health follows the base line from: below it, a boss's health is
/// scaled as at this level. Dungeons start here.
pub const BOSS_SCALE_FROM: i64 = 10;

/// What a boss's health is scaled by at a level, so its fight lasts as long as at
/// BOSS_LENGTH_LEVEL: the base line's kill time there over its kill time at the level. It's 1.44
/// at 10, 1 at 35 and 0.89 at 60, and goes on falling past 60 as the base line goes on.
pub fn boss_health_scale(level: i64) -> f64 {
    base_line(BOSS_LENGTH_LEVEL).kill_time / base_line(level.max(BOSS_SCALE_FROM)).kill_time
}

/// How much of a same-level character's physical damage a normal mob's armor takes off, by level:
/// little at first, about 28% from 10 to 35, then more to 40% at 60, and the same past it.
static MOB_ARMOR_CUT: LazyLock<LevelCurve> =
    LazyLock::new(|| curve(&[(1, 0.016), (10, 0.27), (35, 0.286), (45, 0.389), (60, 0.405)]));

/// A normal mob's armor at a level: what cuts MOB_ARMOR_CUT against a same-level attacker.
pub fn mob_armor(level: i64) -> f64 {
    let cut = MOB_ARMOR_CUT.at(level);
    (cut / (1.0 - cut) * armor_against(level)).round()
}

/// How much of a normal mob's swinging lands on a typical character: what its armor leaves, as
/// typical leather's, of what it doesn't miss, or isn't dodged or parried. Mobs' swings don't crit.
fn mob_lands(level: i64) -> f64 {
    let armor = items::worn_armor(level);
    let cut = armor / (armor + armor_against(level));
    let avoided = MISS_CHANCE + (START_DODGE + START_PARRY) / 100.0;
    (1.0 - cut) * (1.0 - avoided)
}

/// What a normal mob's swing does on average at a level, before the target's stats, for a swing
/// every `speed` seconds: enough that a typical character standing still dies in the base line's
/// time to live.
pub fn mob_swing(level: i64, speed: f64) -> f64 {
    let per_second = typical_health(level) / base_line(level).time_to_live / mob_lands(level);
    (per_second * speed * 100.0).round() / 100.0
}

/// How much more a mob's abilities do at a level than at level 10, where they do what they say.
pub fn mob_ability_scale(level: i64) -> f64 {
    mob_swing(level, 2.0) / mob_swing(10, 2.0)
}

// How a mob above your level fares against you, past what its level's numbers give it: each level
// it has over you makes its hits do MOB_UP_HITS more, and yours on it MOB_UP_TAKEN less, down to
// MOB_UP_LEAST of what they'd do.
pub const MOB_UP_HITS: f64 = 0.06;
pub const MOB_UP_TAKEN: f64 = 0.04;
pub const MOB_UP_LEAST: f64 = 0.1;

/// What a mob `over` levels above a player multiplies its damage to that player by, and the
/// player's damage to it, as (hits, taken). A mob at or below the player's level gets nothing from
/// it.
pub fn mob_up(over: i64) -> (f64, f64) {
    if over <= 0 {
        return (1.0, 1.0);
    }
    (
        1.0 + MOB_UP_HITS * over as f64,
        MOB_UP_LEAST.max(1.0 - MOB_UP_TAKEN * over as f64),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bosss_health_scale_holds_its_fight_at_its_length_at_35() {
        for (level, want) in [
            (10, 1.437),
            (20, 1.084),
            (35, 1.0),
            (50, 0.928),
            (60, 0.886),
            (70, 0.847),
        ] {
            let got = boss_health_scale(level);
            assert!((got - want).abs() <= 0.001, "level {level}: {got}");
        }
        for level in [1, 5, 9] {
            assert_eq!(boss_health_scale(level), boss_health_scale(10), "level {level}");
        }
        assert!(
            boss_health_scale(80) < boss_health_scale(70),
            "it stopped falling past 70"
        );
    }

    #[test]
    fn mobs_above_you_hit_harder_and_take_less() {
        for (over, want_hits, want_taken) in [(-3, 1.0, 1.0), (0, 1.0, 1.0), (3, 1.18, 0.88), (30, 2.8, 0.1)]
        {
            let (hits, taken) = mob_up(over);
            assert!(
                (hits - want_hits).abs() <= 1e-9 && (taken - want_taken).abs() <= 1e-9,
                "{over} levels over: hits {hits}, taken {taken}"
            );
        }
    }
}
