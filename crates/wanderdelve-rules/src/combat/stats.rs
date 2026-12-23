//! Stats: what a character's class and level give it, what its weapons do, and rolling amounts.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};

use super::{Amount, Class, HitContext, Resource, START_DODGE, START_PARRY};
use crate::gomath;
use crate::items::{self, Item};

// A character's numbers until gear and levels feed in.

/// How long a swing takes with no weapon held.
pub const SWING_SECONDS: f64 = 2.0;
/// What fighting bare-handed does, against a common one-handed weapon of your level, so any weapon
/// does more.
pub const UNARMED_SHARE: f64 = 0.5;
/// How much attack power adds a point to a weapon's damage a second.
pub const AP_PER_DPS: f64 = 6.0;
pub const MISS_CHANCE: f64 = 0.03;
/// How many more points of attacks miss, or are dodged or parried, for each level the target has
/// over the attacker.
pub const LEVEL_AVOID: f64 = 1.5;
/// How many more points of swings miss while you hold a weapon in each hand.
pub const DUAL_MISS: f64 = 19.0;
/// How much of its damage an off hand weapon's swings do.
pub const OFF_HAND_SHARE: f64 = 0.5;
/// The least melee reaches, center to center.
pub const MELEE_FT: f64 = 15.0;
/// How far melee reaches past both bodies' edges.
pub const MELEE_GAP_FT: f64 = 4.0;
/// How far a player's body reaches from its center, ft.
pub const PLAYER_REACH: f64 = 4.5;
pub const GCD_SECONDS: f64 = 1.5;

/// What a character's class and level give it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub strength: f64,
    pub agility: f64,
    pub intellect: f64,
    pub stamina: f64,
    pub attack_power: f64,
    pub spell_power: f64,
    pub max_health: f64,

    /// Percentages, in points. A crit does 100 + crit_damage percent, or crit_healing for a heal.
    pub crit_chance: f64,
    pub crit_damage: f64,
    pub crit_healing: f64,
    pub crit_taken: f64,
    pub leech: f64,
    /// 100 is as fast as anyone goes.
    pub movement_speed: f64,
    pub attack_speed: f64,
    /// 100 swims at plain speed, on top of movement_speed.
    pub swim_speed: f64,
    pub dodge: f64,
    pub parry: f64,
    pub block: f64,

    /// The level it attacks at.
    pub level: i64,

    /// Its main hand's, or none for a bare-handed swing.
    pub weapon: Weapon,
    /// Its off hand's, if it holds a weapon there.
    pub offhand: Weapon,

    /// What multiplies what a unit does and takes.
    pub damage_done: f64,
    pub healing_done: f64,
    pub damage_taken: f64,
    pub healing_taken: f64,

    /// The rest, once sheet's worked them out.
    pub others: BTreeMap<String, f64>,
}

// Base stats are small, so gear carries most of a character's power at the cap: about 85% at 60 in
// the gear for its level, and little early on, when it wears only whites (items::worn_stamina).
// Level curves carry growth from level to level.

/// A class's primary stats.
fn base_primary(level: i64) -> f64 {
    8.0 + 0.75 * level as f64
}

/// Its other stats.
fn base_other(level: i64) -> f64 {
    base_primary(level) / 2.0
}

pub(crate) fn base_stamina(level: i64) -> f64 {
    4.0 + 0.2 * level as f64
}

/// The health a point of stamina gave when base stamina was 10 + 2 a level, which health per
/// stamina is sized from, so a character in typical gear has the health it did.
fn old_health_per_stamina(level: i64) -> f64 {
    4.4 + 0.19 * level as f64
}

/// How much health a point of stamina gives at a level: more as you level, and as much as a
/// character in the gear it really wears at its level (items::worn_stamina) needs for the health a
/// character in typical gear had when base stamina was larger. Early on, when it wears little, its
/// own stamina carries that health.
pub fn health_per_stamina(level: i64) -> f64 {
    let level = level.max(1);
    let had = 10.0 + 2.0 * level as f64 + items::typical_stamina(level);
    old_health_per_stamina(level) * had / (base_stamina(level) + items::worn_stamina(level))
}

/// What a weapon does with each swing, and how many seconds a swing takes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Weapon {
    pub min: f64,
    pub max: f64,
    pub speed: f64,
}

impl Stats {
    /// The weapon a unit swings: its own, or a bare hand's.
    pub fn hand(&self) -> Weapon {
        if self.weapon.speed <= 0.0 {
            return unarmed(self.level);
        }
        self.weapon
    }
}

/// What a bare-handed swing does at a level: UNARMED_SHARE of a common one-handed weapon's damage
/// for the level, a swing every SWING_SECONDS.
pub fn unarmed(level: i64) -> Weapon {
    let it = Item {
        slot: "mainHand".into(),
        weapon_type: "sword".into(),
        quality: "common".into(),
        item_level: items::item_level_for(level.max(1)),
        ..Item::default()
    };
    let n = UNARMED_SHARE * it.dps() * SWING_SECONDS;
    Weapon {
        min: n,
        max: n,
        speed: SWING_SECONDS,
    }
}

impl Stats {
    /// What a swing of a unit's weapon does: its damage, and attack power over its speed.
    pub fn weapon_hit(&self, roll: &mut dyn FnMut() -> f64) -> f64 {
        self.hand().hit(self, roll)
    }

    /// What a swing of a unit's off hand weapon does, before OFF_HAND_SHARE.
    pub fn off_hit(&self, roll: &mut dyn FnMut() -> f64) -> f64 {
        if self.offhand.speed <= 0.0 {
            return 0.0;
        }
        self.offhand.hit(self, roll)
    }

    /// Whether a unit holds a weapon in each hand.
    pub fn dual_wields(&self) -> bool {
        self.offhand.speed > 0.0
    }
}

impl Weapon {
    fn hit(&self, s: &Stats, roll: &mut dyn FnMut() -> f64) -> f64 {
        let mut n = self.min;
        if self.max > self.min {
            n += (self.max - self.min) * roll();
        }
        n + s.attack_power / AP_PER_DPS * self.speed
    }
}

impl Stats {
    /// The attack power abilities use: a unit's own, and six times its main hand weapon's damage a
    /// second, if it holds one.
    pub fn ability_power(&self) -> f64 {
        if self.weapon.speed <= 0.0 {
            return self.attack_power;
        }
        self.attack_power + AP_PER_DPS * (self.weapon.min + self.weapon.max) / 2.0 / self.weapon.speed
    }
}

/// The stats of something with only health.
pub fn plain(health: f64) -> Stats {
    Stats {
        max_health: health,
        crit_chance: 5.0,
        crit_damage: 100.0,
        crit_healing: 100.0,
        movement_speed: 100.0,
        attack_speed: 100.0,
        swim_speed: 100.0,
        damage_done: 1.0,
        healing_done: 1.0,
        damage_taken: 1.0,
        healing_taken: 1.0,
        ..Stats::default()
    }
}

/// A character's base stats: its class's primary stats are twice the rest. Each point of strength
/// or agility, the higher, gives a point of attack power, and of intellect a point of spell power.
pub fn stats_for(c: &Class, level: i64) -> Stats {
    let per = |stat: &str| {
        if c.primary_stats.iter().any(|p| p == stat) {
            base_primary(level)
        } else {
            base_other(level)
        }
    };
    let mut s = plain(0.0);
    s.strength = per("strength");
    s.agility = per("agility");
    s.intellect = per("intellect");
    s.stamina = base_stamina(level);
    s.attack_power = s.strength.max(s.agility);
    s.spell_power = s.intellect;
    s.max_health = (health_per_stamina(level) * s.stamina).round();
    s.dodge = START_DODGE;
    s.parry = START_PARRY;
    s.level = level;
    s
}

/// The health a level's mana and consumables are sized by: what a character had before its gear
/// when base stamina was 10 + 2 a level, a little under half what it has in typical gear.
pub fn level_health(level: i64) -> f64 {
    let level = level.max(1);
    (old_health_per_stamina(level) * (10.0 + 2.0 * level as f64)).round()
}

/// How much mana a character of a level holds: 20 times its level's health, so it grows with
/// level as health does. Gear doesn't change it.
pub fn mana_at(level: i64) -> f64 {
    (20.0 * old_health_per_stamina(level.max(1)) * (10.0 + 2.0 * level.max(1) as f64)).round()
}

/// How many seconds mana takes to fill from empty, so its regen keeps pace with it.
const MANA_REFILL: f64 = 50.0;

/// How much of a resource a character of a level can hold.
pub fn max_resource(r: &Resource, level: i64) -> f64 {
    match r.kind.as_str() {
        "mana" => mana_at(level),
        "points" => r.max.max(1) as f64,
        _ => 100.0,
    }
}

/// How much of a resource a character enters with: rage and points build from none.
pub fn start_resource(r: &Resource, level: i64) -> f64 {
    if r.kind == "rage" || r.kind == "points" {
        return 0.0;
    }
    max_resource(r, level)
}

/// How much of a resource comes back each second, in or out of combat. Points do as their class
/// says.
pub fn regen_of(r: &Resource, level: i64) -> f64 {
    match r.kind.as_str() {
        "mana" => mana_at(level) / MANA_REFILL,
        "energy" => 10.0,
        "rage" => 0.0,
        _ => r.regen,
    }
}

/// How much of its holder's haste speeds a resource's regen, from 0 to 1.
pub fn haste_factor_of(r: &Resource) -> f64 {
    let usual = if r.kind == "energy" { 1.0 } else { 0.0 };
    r.haste_factor.unwrap_or(usual).clamp(0.0, 1.0)
}

/// How much of a resource drains each second out of combat. Rage falls, and points do as their
/// class says.
pub fn decay_of(r: &Resource) -> f64 {
    match r.kind.as_str() {
        "rage" => 1.0,
        "points" => r.decay,
        _ => 0.0,
    }
}

impl Stats {
    /// The holder's mastery, once sheet's worked it out.
    pub fn mastery_percent(&self) -> f64 {
        self.others.get("mastery").copied().unwrap_or(0.0)
    }
}

impl Amount {
    /// An amount as it comes to on a unit with this much health.
    pub fn on(&self, max_health: f64) -> Amount {
        let mut a = self.clone();
        a.min += a.max_health * max_health;
        a.max += a.max_health * max_health;
        a.max_health = 0.0;
        a
    }

    /// An amount that many times over.
    pub fn scaled(&self, by: f64) -> Amount {
        let mut a = self.clone();
        a.scale(by);
        a
    }
}

/// What one of `count` units hit gets, past a soft cap.
pub fn shared(a: &Amount, soft_cap: i64, count: i64) -> Amount {
    a.scaled(past_cap(soft_cap, count))
}

/// The share each of `count` units hit takes past a soft cap: the square root of cap over count,
/// so a bigger crowd still takes a little more in all. All of it within the cap.
pub fn past_cap(soft_cap: i64, count: i64) -> f64 {
    if soft_cap > 0 && count > soft_cap {
        return (soft_cap as f64 / count as f64).sqrt();
    }
    1.0
}

/// What an amount comes to for someone with these stats, and whether it crit. rng gives numbers
/// in [0, 1).
pub fn roll(a: &Amount, s: &Stats, can_crit: bool, rng: &mut dyn FnMut() -> f64) -> (f64, bool) {
    let mut n =
        a.min + (a.max - a.min) * rng() + a.attack_power * s.ability_power() + a.spell_power * s.spell_power;
    if a.weapon != 0.0 {
        n += a.weapon * s.weapon_hit(rng);
    }
    if a.off_hand != 0.0 {
        n += a.off_hand * s.off_hit(rng);
    }
    let mastery = s.mastery_percent();
    n = (n + a.mast * mastery) * (1.0 + a.by_mastery * mastery / 100.0);
    let crit = can_crit && rng() < s.crit_chance / 100.0;
    if crit {
        n *= 1.0 + s.crit_damage / 100.0;
    }
    if let Some(least) = &a.minimum {
        let (least, _) = roll(least, s, false, rng);
        n = n.max(least);
    }
    if let Some(most) = &a.maximum {
        let (most, _) = roll(most, s, false, rng);
        n = n.min(most);
    }
    (n, crit)
}

/// An amount and stats with what a hit says about crits counted.
pub fn with_crit_rules(a: &Amount, s: &Stats, ctx: &HitContext) -> (Amount, Stats) {
    let mut a = a.clone();
    let mut s = s.clone();
    if ctx.scales_with_crit {
        a = a.grown(1.0 + s.crit_chance.max(0.0) / 100.0);
    }
    if ctx.always_crit {
        s.crit_chance = 100.0;
    }
    if ctx.crit_multiplier != 0.0 {
        s.crit_damage = (ctx.crit_multiplier - 1.0) * 100.0;
    }
    if ctx.no_crit || ctx.ability.is_some_and(|a| a.no_crit) {
        s.crit_chance = f64::NEG_INFINITY;
    }
    (a, s)
}

/// What goes into an amount for someone with these stats.
pub fn describe_amount(a: &Amount, s: &Stats) -> String {
    let mut parts: Vec<String> = Vec::new();
    if a.min != 0.0 || a.max != 0.0 {
        if a.min == a.max {
            parts.push(gomath::format_g(a.min));
        } else {
            parts.push(format!(
                "{} to {}",
                gomath::format_g(a.min),
                gomath::format_g(a.max)
            ));
        }
    }
    for (name, share, value) in [
        ("attack power", a.attack_power, s.ability_power()),
        ("spell power", a.spell_power, s.spell_power),
        ("weapon", a.weapon, s.average_hit()),
    ] {
        if share != 0.0 {
            parts.push(format!(
                "{} x {name} {}",
                gomath::format_g(share),
                gomath::format_g(value)
            ));
        }
    }
    if parts.is_empty() {
        return "0".into();
    }
    parts.join(" + ")
}

impl Stats {
    /// What a swing of a unit's weapon does on average.
    fn average_hit(&self) -> f64 {
        self.weapon_hit(&mut || 0.5)
    }
}

/// Go's math/rand/v2 PCG source: a 128-bit LCG with a DXSM output, so seeded rolls come out as
/// Go's do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pcg {
    hi: u64,
    lo: u64,
}

impl Pcg {
    /// A PCG seeded as Go's rand.NewPCG(seed1, seed2) is.
    pub fn new(seed1: u64, seed2: u64) -> Pcg {
        Pcg { hi: seed1, lo: seed2 }
    }

    fn next(&mut self) -> (u64, u64) {
        const MUL: u128 = (2549297995355413924u128 << 64) | 4865540595714422341u128;
        const INC: u128 = (6364136223846793005u128 << 64) | 1442695040888963407u128;
        let state = (((self.hi as u128) << 64) | self.lo as u128)
            .wrapping_mul(MUL)
            .wrapping_add(INC);
        self.hi = (state >> 64) as u64;
        self.lo = state as u64;
        (self.hi, self.lo)
    }

    /// The next number, as Go's PCG.Uint64.
    pub fn uint64(&mut self) -> u64 {
        let (mut hi, lo) = self.next();
        const CHEAP_MUL: u64 = 0xda942042e4dd58b5;
        hi ^= hi >> 32;
        hi = hi.wrapping_mul(CHEAP_MUL);
        hi ^= hi >> 48;
        hi.wrapping_mul(lo | 1)
    }

    /// A number in [0, 1), as Go's rand.Rand.Float64 makes one.
    pub fn float64(&mut self) -> f64 {
        ((self.uint64() << 11) >> 11) as f64 / (1u64 << 53) as f64
    }
}

thread_local! {
    static RANDOM: RefCell<Pcg> = RefCell::new({
        let seed = RandomState::new();
        Pcg::new(seed.hash_one(1u8), seed.hash_one(2u8))
    });
}

/// The roll to use outside of tests: a number in [0, 1).
pub fn random() -> f64 {
    RANDOM.with(|r| r.borrow_mut().float64())
}

#[cfg(test)]
mod tests {
    use super::super::testutil::*;
    use super::super::*;
    use crate::items::{self, Item};

    #[test]
    fn past_its_cap_each_takes_the_square_root_of_cap_over_count() {
        assert_eq!(past_cap(5, 5), 1.0, "within it, all");
        assert_eq!(past_cap(5, 20), 0.5);
        assert_eq!(past_cap(0, 20), 1.0, "no cap");
        let ten = Amount {
            min: 10.0,
            max: 10.0,
            ..Amount::default()
        };
        assert_eq!(shared(&ten, 4, 16).min, 5.0);
    }

    #[test]
    fn stats_favor_primary_stats() {
        let s = stats_for(
            &Class {
                primary_stats: strs(&["intellect"]),
                ..Class::default()
            },
            60,
        );
        assert!(
            s.intellect == 53.0
                && s.strength == 26.5
                && s.spell_power == 53.0
                && s.attack_power == 26.5
                && s.stamina == 16.0,
            "{s:?}"
        );
        assert!(
            level_health(1) == 55.0 && mana_at(1) == 1102.0,
            "level health {}, mana {}",
            level_health(1),
            mana_at(1)
        );
    }

    #[test]
    fn roll_adds_parts_and_crits() {
        let mut s = plain(0.0);
        s.spell_power = 10.0;
        s.attack_power = 20.0;
        let a = Amount {
            min: 2.0,
            max: 4.0,
            spell_power: 1.0,
            attack_power: 0.5,
            weapon: 1.0,
            ..Amount::default()
        };
        let (n, crit) = roll(&a, &s, true, &mut always(0.5));
        // A bare hand's swing adds attack power over its 2 s.
        let want = 3.0 + 10.0 + 10.0 + unarmed(0).min + 20.0 / AP_PER_DPS * SWING_SECONDS;
        assert!((n - want).abs() <= 1e-9 && !crit, "{n} {crit}");
        let five = Amount {
            min: 5.0,
            max: 5.0,
            ..Amount::default()
        };
        let (n, crit) = roll(&five, &s, true, &mut always(0.0));
        assert!(n == 10.0 && crit, "crit: {n} {crit}");
    }

    #[test]
    fn weapons_swing_their_own_damage() {
        let mut s = plain(0.0);
        s.attack_power = 12.0;
        s.weapon = Weapon {
            min: 4.0,
            max: 8.0,
            speed: 3.0,
        };
        assert_eq!(s.weapon_hit(&mut always(0.5)), 6.0 + 12.0 / 6.0 * 3.0, "hit");
        // Abilities count six times the weapon's 2 damage a second.
        let ap = Amount {
            attack_power: 1.0,
            ..Amount::default()
        };
        assert_eq!(roll(&ap, &s, false, &mut always(0.5)).0, 12.0 + 12.0, "hit");
        assert!(
            s.hand().speed == 3.0 && plain(0.0).hand().speed == SWING_SECONDS,
            "speed"
        );
    }

    #[test]
    fn bare_hands_do_less_than_any_weapon() {
        for level in [1, 2, 5, 10, 20, 40, 60, 80] {
            let bare = unarmed(level);
            let per_second = bare.min / bare.speed;
            for quality in ["poor", "common", "uncommon"] {
                let it = Item {
                    slot: "mainHand".into(),
                    weapon_type: "dagger".into(),
                    quality: quality.into(),
                    item_level: items::item_level_for(level),
                    ..Item::default()
                };
                assert!(
                    it.dps() > per_second,
                    "level {level}: a {quality} dagger does {} a second, bare hands {per_second}",
                    it.dps()
                );
            }
            if level > 1 {
                assert!(
                    per_second > unarmed(level - 1).min / SWING_SECONDS,
                    "bare hands don't grow at {level}"
                );
            }
        }
        // A unit with no weapon swings bare-handed for its level.
        let mut s = plain(0.0);
        s.level = 30;
        assert_eq!(s.hand(), unarmed(30));
    }

    #[test]
    fn resources_start_and_regen_by_kind() {
        let kind = |k: &str| Resource {
            kind: k.into(),
            ..Resource::default()
        };
        assert!(
            start_resource(&kind("mana"), 1) == 1102.0
                && start_resource(&kind("mana"), 20) == 8200.0
                && regen_of(&kind("mana"), 20) == 164.0
                && regen_of(&kind("energy"), 1) == 10.0,
            "mana or energy"
        );
        assert!(
            start_resource(&kind("rage"), 1) == 0.0
                && regen_of(&kind("rage"), 1) == 0.0
                && decay_of(&kind("rage")) == 1.0,
            "rage"
        );
        let points = Resource {
            kind: "points".into(),
            max: 5,
            regen: 2.0,
            ..Resource::default()
        };
        assert!(
            max_resource(&points, 1) == 5.0 && regen_of(&points, 1) == 2.0,
            "points"
        );
    }

    #[test]
    fn off_hands_hit_for_half_and_dual_wielders_miss() {
        let mut s = plain(0.0);
        s.offhand = Weapon {
            min: 10.0,
            max: 10.0,
            speed: 2.0,
        };
        let off = Amount {
            off_hand: OFF_HAND_SHARE,
            ..Amount::default()
        };
        let (n, _) = roll(&off, &s, false, &mut always(0.5));
        assert!(n == 5.0 && s.dual_wields(), "off hand hit {n}");
        assert!(
            attack_roll(&plain(0.0), true, false, DUAL_MISS, 0, &mut always(0.2)) == "miss"
                && attack_roll(&plain(0.0), true, false, 0.0, 0, &mut always(0.2)).is_empty(),
            "dual wielding didn't miss more"
        );
    }

    #[test]
    fn no_crit_wins_over_always_crit() {
        let s = Stats {
            crit_chance: 50.0,
            crit_damage: 100.0,
            ..Stats::default()
        };
        let ten = Amount {
            min: 10.0,
            max: 10.0,
            ..Amount::default()
        };
        let never = Ability {
            no_crit: true,
            ..Ability::default()
        };
        for (name, ctx) in [
            (
                "the hit",
                HitContext {
                    no_crit: true,
                    always_crit: true,
                    ..HitContext::default()
                },
            ),
            (
                "its ability",
                HitContext {
                    ability: Some(&never),
                    always_crit: true,
                    ..HitContext::default()
                },
            ),
        ] {
            let (a, rolled) = with_crit_rules(&ten, &s, &ctx);
            let (n, crit) = roll(&a, &rolled, true, &mut always(0.0));
            assert!(!crit && n == 10.0, "noCrit on {name}: {n}, crit {crit}");
        }
        assert!(
            roll(&ten, &s, true, &mut always(0.0)).1,
            "without it, a roll of 0 should crit"
        );
    }

    /// Not a port of a Go test: %g writes as Go's does.
    #[test]
    fn describe_amount_says_its_parts() {
        let mut s = plain(0.0);
        s.spell_power = 1234567.0;
        let a = Amount {
            min: 2.0,
            max: 4.5,
            spell_power: 0.5,
            ..Amount::default()
        };
        assert_eq!(
            describe_amount(&a, &s),
            "2 to 4.5 + 0.5 x spell power 1.234567e+06"
        );
        assert_eq!(describe_amount(&Amount::default(), &s), "0");
    }
}
