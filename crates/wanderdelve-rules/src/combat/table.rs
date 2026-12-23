//! The attack table: how an attack comes out, what blocks and armor take off, and how ratings and
//! haste count.

use super::{HitContext, LEVEL_AVOID, MISS_CHANCE, Stats};
use crate::items;

/// What a block takes off a hit.
pub const BLOCK_SHARE: f64 = 0.3;
pub const START_DODGE: f64 = 3.0;
pub const START_PARRY: f64 = 3.0;
/// What armor counts against from an attacker of level 60: it cuts armor / (armor + ARMOR_AT_60) of
/// physical damage.
pub const ARMOR_AT_60: f64 = 5500.0;
pub const ARMOR_MOST: f64 = 0.85;
pub const LOWEST_GCD: f64 = 0.75;
/// The points of crit typical gear gives from rating, a sixth of its budget: about twice that
/// putting a third into it. Below items::GREEN_LEVEL a character wears fewer uncommons, so it has
/// less.
pub const TYPICAL_CRIT: f64 = 10.0;

/// How much rating makes a point of what it feeds at a level: a sixth of the budget of typical
/// gear for the level over TYPICAL_CRIT, so a share of an item's budget, which grows as typical
/// gear's does, is worth the same from level to level. It never falls with level.
pub fn rating_per_point(level: i64) -> f64 {
    let level = level.max(1);
    items::typical_budget(level) / 6.0 / TYPICAL_CRIT
}

impl Stats {
    /// What a block takes off a hit: BLOCK_SHARE and the holder's `blockShare` in points, all of
    /// it at most.
    pub fn block_share(&self) -> f64 {
        (BLOCK_SHARE + self.other("blockShare") / 100.0).clamp(0.0, 1.0)
    }

    /// A stat that only sheet works out, like armor or a rating.
    pub fn other(&self, name: &str) -> f64 {
        self.others.get(name).copied().unwrap_or(0.0)
    }

    /// The holder's haste, as a share: 0.1 is 10% faster.
    pub fn haste(&self) -> f64 {
        self.other("haste").max(0.0) / 100.0
    }

    /// The holder's versatility, in points.
    pub fn versatility(&self) -> f64 {
        self.other("versatility")
    }

    /// How long something takes for someone with this haste.
    pub fn hasted(&self, seconds: f64) -> f64 {
        seconds / (1.0 + self.haste())
    }

    /// A global cooldown for someone with this haste, `gcdHaste` counting toward it too.
    pub fn hasted_gcd(&self, seconds: f64) -> f64 {
        seconds / (1.0 + self.haste() + self.other("gcdHaste").max(0.0) / 100.0)
    }
}

/// How an attack comes out against someone with these stats: "miss", "dodge", "parry", or "" for a
/// hit. It's one roll. Only melee can be dodged, and only from in front can it be parried.
/// extra_miss is how many more points of it miss, and `over` how many levels the target has over
/// the attacker, which makes each more likely, and less likely below.
pub fn attack_roll(
    on: &Stats,
    melee: bool,
    front: bool,
    extra_miss: f64,
    over: i64,
    roll: &mut dyn FnMut() -> f64,
) -> &'static str {
    let gap = LEVEL_AVOID * over as f64;
    let r = 100.0 * roll();
    let mut up_to = (MISS_CHANCE * 100.0 + extra_miss + gap).max(0.0);
    if r < up_to {
        return "miss";
    }
    if melee {
        up_to += (on.dodge + gap).max(0.0);
        if r < up_to {
            return "dodge";
        }
        if front {
            up_to += (on.parry + gap).max(0.0);
            if r < up_to {
                return "parry";
            }
        }
    }
    ""
}

/// Whether a melee hit from in front gets blocked. It's a roll of its own.
pub fn blocks(on: &Stats, melee: bool, front: bool, roll: &mut dyn FnMut() -> f64) -> bool {
    melee && front && on.block > 0.0 && 100.0 * roll() < on.block
}

/// What armor counts against from an attacker of a level: more at higher levels, as the armor of
/// typical gear for the level grows, so each armor type cuts the same share at every level.
pub fn armor_against(level: i64) -> f64 {
    ARMOR_AT_60 * items::typical_armor(level.max(1)) / items::typical_armor(60)
}

impl Stats {
    /// What armor leaves of physical damage from someone of this level.
    pub fn armored(&self, n: f64, schools: &[String], level: i64) -> f64 {
        let armor = self.other("armor");
        if armor <= 0.0 || !schools.iter().any(|s| s == "physical") {
            return n;
        }
        n * (1.0 - (armor / (armor + armor_against(level))).min(ARMOR_MOST))
    }

    /// What's left of a hit on someone with these stats, from someone of this level: armor,
    /// avoidance against effect areas and half of versatility, as well as what it holds.
    pub fn taken(&self, n: f64, ctx: &HitContext, level: i64) -> f64 {
        let mut n = self.armored(n, &ctx.schools, level)
            * self.damage_taken
            * (1.0 - self.other("versatility") / 200.0);
        if ctx.kinds.iter().any(|k| k == "effectArea") {
            n *= 1.0 - self.other("avoidance").clamp(0.0, 100.0) / 100.0;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::*;
    use super::super::*;

    fn at(n: f64) -> impl FnMut() -> f64 {
        move || n / 100.0
    }

    #[test]
    fn attack_roll_comes_out_by_the_table() {
        let on = Stats {
            dodge: 10.0,
            parry: 10.0,
            ..Stats::default()
        };
        for (r, melee, front, want) in [
            (2.0, true, true, "miss"),
            (2.0, false, false, "miss"),
            (3.0, true, true, "dodge"),
            (12.0, true, false, "dodge"),
            (13.0, true, true, "parry"),
            (22.0, true, true, "parry"),
            (13.0, true, false, ""),
            (23.0, true, true, ""),
            (4.0, false, true, ""),
        ] {
            assert_eq!(
                attack_roll(&on, melee, front, 0.0, 0, &mut at(r)),
                want,
                "{r} {melee} {front}"
            );
        }
    }

    /// Each level the target has over the attacker makes it 1.5 points likelier to miss, dodge and
    /// parry.
    #[test]
    fn levels_change_the_attack_roll() {
        let on = Stats {
            dodge: 3.0,
            parry: 3.0,
            ..Stats::default()
        };
        assert!(
            attack_roll(&on, true, true, 0.0, 2, &mut at(5.9)) == "miss"
                && attack_roll(&on, true, true, 0.0, 2, &mut at(10.9)) == "dodge"
                && attack_roll(&on, true, true, 0.0, 2, &mut at(16.9)) == "parry"
                && attack_roll(&on, true, true, 0.0, 2, &mut at(18.0)).is_empty(),
            "two levels over"
        );
        assert!(
            attack_roll(&on, true, true, 0.0, -3, &mut at(0.0)).is_empty(),
            "three levels under, it still missed"
        );
    }

    #[test]
    fn ratings_diminish_past_30() {
        for (points, want) in [
            (20.0, 20.0),
            (30.0, 30.0),
            (39.0, 38.1),
            (50.0, 46.6),
            (200.0, 30.0 + 8.1 + 6.4 + 4.9 + 7.2 + 30.0),
        ] {
            let got = diminished(points);
            assert!(
                (got - want).abs() <= 1e-9,
                "{points} points come to {got}, want {want}"
            );
        }
    }

    #[test]
    fn blocks_roll_their_own() {
        let on = Stats {
            block: 20.0,
            ..Stats::default()
        };
        assert!(
            blocks(&on, true, true, &mut at(19.0))
                && !blocks(&on, true, true, &mut at(20.0))
                && !blocks(&on, false, true, &mut at(0.0))
                && !blocks(&on, true, false, &mut at(0.0))
                && !blocks(&Stats::default(), true, true, &mut at(0.0)),
            "blocks"
        );
    }

    /// A number as Go's strconv.FormatFloat(n, 'f', -1, 64) writes it.
    fn num(n: f64) -> String {
        format!("{n}")
    }

    #[test]
    fn ratings_feed_what_they_feed() {
        let base = stats_for(&Class::default(), 10);
        let per = rating_per_point(10);
        let s = sheet(
            &base,
            &[],
            &[
                mod_of(
                    &format!(
                        r#"{{"type":"stat","stat":"critRating","add":{}}}"#,
                        num(per * 7.0)
                    ),
                    1,
                ),
                mod_of(
                    &format!(
                        r#"{{"type":"stat","stat":"hasteRating","add":{}}}"#,
                        num(per * 10.0)
                    ),
                    1,
                ),
                mod_of(
                    &format!(
                        r#"{{"type":"stat","stat":"masteryRating","add":{}}}"#,
                        num(per * 2.0)
                    ),
                    1,
                ),
                mod_of(
                    &format!(
                        r#"{{"type":"stat","stat":"speedRating","add":{}}}"#,
                        num(per * 5.0)
                    ),
                    1,
                ),
            ],
        );
        assert!(
            s.crit_chance == 12.0
                && s.mastery_percent() == 2.0
                && s.movement_speed == 105.0
                && s.haste() == 0.1,
            "{s:?}"
        );
        assert!((s.hasted(1.1) - 1.0).abs() <= 1e-9, "hasted {}", s.hasted(1.1));
        assert!(
            base.dodge == START_DODGE && base.parry == START_PARRY && base.block == 0.0,
            "start {base:?}"
        );
        assert_eq!(plain(1.0).dodge, 0.0, "plain units dodge");
    }

    #[test]
    fn taken_counts_armor_avoidance_and_versatility() {
        let s = sheet(
            &plain(100.0),
            &[],
            &[
                mod_of(r#"{"type":"stat","stat":"armor","add":5500}"#, 1),
                mod_of(r#"{"type":"stat","stat":"avoidance","add":10}"#, 1),
                mod_of(r#"{"type":"stat","stat":"versatility","add":20}"#, 1),
            ],
        );
        let ctx = |schools: &[&str], kinds: &[&str]| HitContext {
            schools: strs(schools),
            kinds: strs(kinds),
            ..HitContext::default()
        };
        assert_eq!(
            s.taken(100.0, &ctx(&["holy"], &[]), 1),
            90.0,
            "holy, versatility only"
        );
        let got = s.taken(100.0, &ctx(&["physical"], &[]), 60);
        // armor as much as it counts against at 60
        assert!((got - 45.0).abs() <= 1e-9, "physical, half from armor: {got}");
        let got = s.taken(100.0, &ctx(&["holy"], &["effectArea"]), 1);
        assert!((got - 81.0).abs() <= 1e-9, "effect area: {got}");
    }
}
