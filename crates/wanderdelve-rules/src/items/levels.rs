//! Item levels: what gear a character of a level has, typical and as it's really worn.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use super::{Item, SECONDARIES, Stats, spread};
use crate::gomath;

/// Item level means power. It reads like a profession's skill: gear for a character level is
/// ITEM_LEVELS_PER_LEVEL item levels a level, so a level 60 character's questing greens are about
/// 300.
pub const ITEM_LEVELS_PER_LEVEL: i64 = 5;

/// How many item levels each gear tier at a level cap sits over the one before: D0, dungeon blues
/// with sets, a step over the cap's greens; D1, heroics, and R1, raids with sets, two steps; D2 and
/// R2 three; D3 and R3 four. A step is about a sixth more power.
pub const TIER_STEP: i64 = 25;

/// How many secondary ratings an item of a quality carries: epics three, and the rest two.
pub(crate) const MOST_SECONDARIES: &[(&str, i64)] = &[
    ("poor", 2),
    ("common", 2),
    ("uncommon", 2),
    ("rare", 2),
    ("epic", 3),
];

/// How many secondary ratings an item of a quality carries.
pub fn most_secondaries(quality: &str) -> i64 {
    MOST_SECONDARIES
        .iter()
        .find(|(q, _)| *q == quality)
        .map_or(2, |&(_, n)| n)
}

/// The slots typical gear fills, past weapons (the Go server's game.TypicalGear), a third of each
/// item's budget going to stamina.
pub const TYPICAL_SLOTS: &[&str] = &[
    "head",
    "neck",
    "shoulders",
    "back",
    "chest",
    "wrists",
    "hands",
    "waist",
    "legs",
    "feet",
    "finger",
    "finger",
];

/// Typical gear for a level, with a two-handed weapon, without its stats.
fn typical_items(level: i64) -> Vec<Item> {
    TYPICAL_SLOTS
        .iter()
        .chain(&["twoHand"])
        .map(|slot| Item {
            slot: slot.to_string(),
            quality: "uncommon".to_string(),
            item_level: item_level_for(level),
            ..Item::default()
        })
        .collect()
}

/// Keeps what's worked out for each level, as stats are read on every hit.
struct ByLevel {
    held: Mutex<HashMap<i64, f64>>,
    work: fn(i64) -> f64,
}

impl ByLevel {
    fn new(work: fn(i64) -> f64) -> ByLevel {
        ByLevel {
            held: Mutex::new(HashMap::new()),
            work,
        }
    }

    fn at(&self, level: i64) -> f64 {
        if let Some(&n) = self.held.lock().expect("by level").get(&level) {
            return n;
        }
        let n = (self.work)(level);
        self.held.lock().expect("by level").insert(level, n);
        n
    }
}

static TYPICAL_BUDGET: LazyLock<ByLevel> =
    LazyLock::new(|| ByLevel::new(|level| typical_items(level).iter().fold(0.0, |n, it| n + it.budget())));

/// How many points of stats typical gear for a level carries in all.
pub fn typical_budget(level: i64) -> f64 {
    TYPICAL_BUDGET.at(level)
}

/// How typical gear shares each item's budget: a third to the primary stat, a third to stamina, and
/// the last third among the secondary ratings by focus's weights, or a sixth each to crit and haste
/// with no focus.
pub fn typical_weights(primary: &str, focus: &Stats) -> Stats {
    let mut out = Stats::from([("stamina".to_string(), 2.0)]);
    if !primary.is_empty() {
        out.insert(primary.to_string(), 2.0);
    }
    let mut total = 0.0;
    for &w in focus.values() {
        total += w.max(0.0);
    }
    let crit_haste;
    let mut focus = focus;
    if total == 0.0 {
        crit_haste = Stats::from([("critRating".to_string(), 1.0), ("hasteRating".to_string(), 1.0)]);
        (focus, total) = (&crit_haste, 2.0);
    }
    for (stat, &w) in focus {
        if w > 0.0 {
            out.insert(stat.clone(), 2.0 * w / total);
        }
    }
    out
}

/// Spreads the budgets of a set of typical gear, piece by piece: the primary stat or stamina,
/// whichever is behind so far in the set, is a touch heavier, and so is the secondary rating
/// furthest behind its share, so the points small budgets have left over go to each alike.
#[derive(Debug, Clone)]
pub struct TypicalSpreader {
    primary: String,
    focus: Stats,
    held: Stats,
}

impl TypicalSpreader {
    /// Starts a set of typical gear for a primary stat and a focus, the weights its secondary
    /// ratings share their third by (typical_weights).
    pub fn new(primary: &str, focus: Stats) -> TypicalSpreader {
        TypicalSpreader {
            primary: primary.to_string(),
            focus,
            held: Stats::new(),
        }
    }

    /// What the set holds so far, by stat.
    pub fn held(&self) -> &Stats {
        &self.held
    }

    fn held_of(&self, stat: &str) -> f64 {
        self.held.get(stat).copied().unwrap_or(0.0)
    }

    /// The next piece's stats from its budget.
    pub fn stats(&mut self, budget: f64) -> Stats {
        let mut weights = typical_weights(&self.primary, &self.focus);
        if weights.contains_key(&self.primary) {
            let behind = if self.held_of(&self.primary) <= self.held_of("stamina") {
                self.primary.as_str()
            } else {
                "stamina"
            };
            *weights.get_mut(behind).expect("behind") *= 1.001;
        }
        // The secondaries furthest behind their shares get the biggest nudges, so each of a
        // budget's leftover points goes to the next one behind. Ties go in SECONDARIES order.
        let mut behind: Vec<&str> = SECONDARIES
            .iter()
            .copied()
            .filter(|s| weights.contains_key(*s))
            .collect();
        behind.sort_by(|a, b| gomath::compare(self.held_of(a) / weights[*a], self.held_of(b) / weights[*b]));
        let n = behind.len();
        for (i, stat) in behind.into_iter().enumerate() {
            *weights.get_mut(stat).expect("secondary") *= 1.0 + 0.001 * (n - i) as f64 / n as f64;
        }
        let stats = spread(budget, &weights, "");
        for (stat, n) in &stats {
            *self.held.entry(stat.clone()).or_default() += n;
        }
        stats
    }
}

/// What typical gear for a level carries in all.
fn typical_stats(level: i64) -> Stats {
    let mut s = TypicalSpreader::new("strength", Stats::new());
    for it in typical_items(level) {
        s.stats(it.budget());
    }
    s.held
}

static TYPICAL_ARMOR: LazyLock<ByLevel> = LazyLock::new(|| {
    ByLevel::new(|level| {
        let mut n = 0.0;
        for mut it in typical_items(level) {
            it.armor_type = "leather".to_string();
            n += it.armor();
        }
        n
    })
});

/// The armor typical leather gear for a level carries, back and all.
pub fn typical_armor(level: i64) -> f64 {
    TYPICAL_ARMOR.at(level)
}

static TYPICAL_STAMINA: LazyLock<ByLevel> =
    LazyLock::new(|| ByLevel::new(|level| typical_stats(level).get("stamina").copied().unwrap_or(0.0)));

/// The stamina typical gear for a level carries, with a two-handed weapon.
pub fn typical_stamina(level: i64) -> f64 {
    TYPICAL_STAMINA.at(level)
}

// What a character of a level really wears, its worn gear: a new character has only its trainee
// whites, which carry armor and no stats, and uncommons come in over the early levels, from quests
// and drops, a slot at a time, till by GREEN_LEVEL every slot holds one, as typical gear has it.
// Till then, the slots without one hold commons of the character's level. Typical gear stays the
// measure of what an item level is worth, rating costs and armor's cut going by it; what a
// character's health and mobs' damage are sized against goes by worn gear.

/// The last level with no uncommons.
pub const FIRST_GREEN_LEVEL: i64 = 2;
/// The first level with nothing but uncommons.
pub const GREEN_LEVEL: i64 = 20;

/// The share of a character's slots that hold uncommons at a level.
pub fn green_share(level: i64) -> f64 {
    ((level - FIRST_GREEN_LEVEL) as f64 / (GREEN_LEVEL - FIRST_GREEN_LEVEL) as f64).clamp(0.0, 1.0)
}

/// The order slots get their uncommons in: weapons and the big pieces first, as quests give them,
/// and the jewellery last.
pub const WORN_ORDER: &[&str] = &[
    "twoHand",
    "mainHand",
    "offHand",
    "chest",
    "legs",
    "shoulders",
    "head",
    "feet",
    "hands",
    "waist",
    "wrists",
    "back",
    "neck",
    "finger",
];

/// Which of a set of pieces, by their slots, hold uncommons at a level: as many as green_share of
/// them, first in WORN_ORDER; the rest hold commons.
pub fn worn_greens(level: i64, slots: &[&str]) -> Vec<bool> {
    let rank = |i: usize| {
        WORN_ORDER
            .iter()
            .position(|s| *s == slots[i])
            .unwrap_or(WORN_ORDER.len())
    };
    let mut order: Vec<usize> = (0..slots.len()).collect();
    order.sort_by_key(|&i| rank(i));
    let mut green = vec![false; slots.len()];
    for &i in &order[..(green_share(level) * slots.len() as f64).round() as usize] {
        green[i] = true;
    }
    green
}

/// The gear worn at a level, with a two-handed weapon, without its stats.
fn worn_items(level: i64) -> Vec<Item> {
    let mut out = typical_items(level);
    let slots: Vec<&str> = out.iter().map(|it| it.slot.as_str()).collect();
    let greens = worn_greens(level, &slots);
    for (it, green) in out.iter_mut().zip(greens) {
        if !green {
            it.quality = "common".to_string();
        }
    }
    out
}

static WORN_STAMINA: LazyLock<ByLevel> = LazyLock::new(|| {
    ByLevel::new(|level| {
        let mut s = TypicalSpreader::new("strength", Stats::new());
        for it in worn_items(level) {
            if it.quality != "common" {
                s.stats(it.budget());
            }
        }
        s.held_of("stamina")
    })
});

/// The stamina a character of a level wears: its uncommons', the commons carrying none.
pub fn worn_stamina(level: i64) -> f64 {
    WORN_STAMINA.at(level)
}

static WORN_ARMOR: LazyLock<ByLevel> = LazyLock::new(|| {
    ByLevel::new(|level| {
        let mut n = 0.0;
        for mut it in worn_items(level) {
            it.armor_type = "leather".to_string();
            n += it.armor();
        }
        n
    })
});

/// The armor worn leather gear for a level carries, back and all.
pub fn worn_armor(level: i64) -> f64 {
    WORN_ARMOR.at(level)
}

/// The item level of the uncommon gear a character of a level quests in.
pub fn item_level_for(level: i64) -> i64 {
    (ITEM_LEVELS_PER_LEVEL * level).max(1)
}

/// The character level an item level is gear for, in fractions of a level. What's sized by
/// character level, like required levels, repair costs and vendor prices, reads item levels by it.
pub fn level_of(item_level: i64) -> f64 {
    item_level as f64 / ITEM_LEVELS_PER_LEVEL as f64
}

/// level_of, rounded to a whole level.
pub(crate) fn level_for(item_level: i64) -> i64 {
    level_of(item_level).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::full_budget;

    #[test]
    fn item_levels_are_five_a_character_level() {
        assert_eq!(item_level_for(60), 300);
        assert_eq!(item_level_for(1), 5);
        assert_eq!(item_level_for(0), 1);
        assert_eq!(level_of(300), 60.0);
        assert_eq!(level_for(52), 10);
    }

    /// A level's greens have the budget they had when item level was character level: 3.5% a level.
    #[test]
    fn gear_for_a_level_grows_by_three_and_a_half_percent_a_level() {
        for level in [10, 40, 60, 90] {
            let want = 4.0 * 1.035f64.powf(level as f64) - 3.0;
            let got = full_budget(item_level_for(level));
            assert!((got - want).abs() <= 1e-9, "level {level}: {got}, want {want}");
        }
        // A tier step at 60 is about a fifth more budget: the 0.69% an item level, and a little
        // more while the offset still counts.
        let step = full_budget(item_level_for(60) + TIER_STEP) / full_budget(item_level_for(60));
        assert!(
            (1.19..=1.22).contains(&step),
            "a tier step at 60 grows the budget {step} times"
        );
    }

    /// Typical gear shares out the points its small budgets have left over between the pairs that
    /// tie, so crit and haste, and the primary stat and stamina, stay within a point.
    #[test]
    fn typical_gear_keeps_its_pairs_even() {
        let at = |s: &Stats, k: &str| s.get(k).copied().unwrap_or(0.0);
        for level in [5, 10, 14, 20, 60] {
            let got = typical_stats(level);
            let d = at(&got, "critRating") - at(&got, "hasteRating");
            assert!((-1.0..=1.0).contains(&d), "level {level}: {got:?}");
            let d = at(&got, "strength") - at(&got, "stamina");
            assert!((-1.0..=1.0).contains(&d), "level {level}: {got:?}");
        }
        assert_eq!(typical_stamina(60), typical_stats(60)["stamina"]);
    }

    /// A new character wears whites; uncommons come in a slot at a time from level 2, weapons and
    /// the big pieces first, till by 20 it wears typical gear.
    #[test]
    fn worn_gear_gains_uncommons_over_the_early_levels() {
        assert_eq!(green_share(1), 0.0);
        assert_eq!(green_share(FIRST_GREEN_LEVEL), 0.0);
        assert_eq!(green_share(GREEN_LEVEL), 1.0);
        assert_eq!(green_share(60), 1.0);
        let slots = ["finger", "neck", "chest", "twoHand", "head", "finger"];
        assert!(!worn_greens(1, &slots).contains(&true), "level 1 wears uncommons");
        // A third of the way, two of six: the weapon, then the chest.
        assert_eq!(worn_greens(8, &slots), [false, false, true, true, false, false]);
        assert!(
            !worn_greens(20, &slots).contains(&false),
            "level 20 wears commons"
        );
        assert_eq!(worn_stamina(1), 0.0);
        assert_eq!(worn_stamina(GREEN_LEVEL), typical_stamina(GREEN_LEVEL));
        assert_eq!(worn_armor(60), typical_armor(60));
        for level in 2..=25 {
            assert!(
                worn_stamina(level) >= worn_stamina(level - 1) && worn_armor(level) >= worn_armor(level - 1),
                "worn gear falls at {level}"
            );
            assert!(
                worn_armor(level) <= typical_armor(level) && worn_armor(level) > 0.0,
                "level {level}: worn armor {}, typical {}",
                worn_armor(level),
                typical_armor(level)
            );
        }
    }

    fn stats(list: &[(&str, f64)]) -> Stats {
        list.iter().map(|&(k, v)| (k.to_string(), v)).collect()
    }

    /// A focus shares the secondary third by its weights, scaled so the third stays a third.
    #[test]
    fn a_focus_shares_the_secondary_third_by_its_weights() {
        let got = typical_weights(
            "agility",
            &stats(&[
                ("masteryRating", 3.0),
                ("versatilityRating", 1.0),
                ("critRating", 0.0),
            ]),
        );
        let want = stats(&[
            ("agility", 2.0),
            ("stamina", 2.0),
            ("masteryRating", 1.5),
            ("versatilityRating", 0.5),
        ]);
        assert_eq!(got, want);
        let none = typical_weights("", &Stats::new());
        assert!(
            none["critRating"] == 1.0 && none["hasteRating"] == 1.0 && none.len() == 3,
            "with no focus or primary: {none:?}"
        );
    }

    /// Leftover points go to whichever focused rating is furthest behind its share, so a set's
    /// ratings end up near their weights.
    #[test]
    fn a_focused_spreader_keeps_its_ratings_near_their_shares() {
        let mut s = TypicalSpreader::new(
            "strength",
            stats(&[
                ("critRating", 1.0),
                ("hasteRating", 1.0),
                ("masteryRating", 1.0),
                ("versatilityRating", 1.0),
            ]),
        );
        let mut held = Stats::new();
        for _ in 0..16 {
            for (stat, n) in s.stats(7.0) {
                *held.entry(stat).or_default() += n;
            }
        }
        let at = |k: &str| held.get(k).copied().unwrap_or(0.0);
        let (mut lo, mut hi) = (at("critRating"), at("critRating"));
        for stat in SECONDARIES {
            (lo, hi) = (lo.min(at(stat)), hi.max(at(stat)));
        }
        assert!(hi - lo <= 1.0 && lo != 0.0, "ratings spread unevenly: {held:?}");
        let all: f64 = [
            "strength",
            "stamina",
            "critRating",
            "hasteRating",
            "masteryRating",
            "versatilityRating",
        ]
        .iter()
        .map(|k| at(k))
        .sum();
        assert!(all != 0.0, "no stats at all: {held:?}");
    }
}
