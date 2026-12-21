//! Items: what an item's level gives it, its stat budget, weapon damage and armor, and what it's
//! worth and how it wears. A port of the Go server's `internal/items`.

mod durability;
mod entries;
mod levels;
mod price;
mod roll;
mod rules;

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;

use crate::gomath;

pub use durability::*;
pub use entries::*;
pub use levels::*;
pub use price::*;
pub use roll::*;
pub use rules::*;

/// Stats by name, such as "stamina" or "critRating", and how many points of each.
pub type Stats = BTreeMap<String, f64>;

/// An item as its collection file (items/<collection>.json) has it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    pub quality: String,
    pub item_level: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub required_level: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub slot: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub armor_type: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub weapon_type: String,
    #[serde(skip_serializing_if = "is_zero_f64")]
    pub speed: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<[f64; 2]>,
    /// Makes a weapon a caster's: it gives spell power in place of weapon damage.
    #[serde(skip_serializing_if = "is_false")]
    pub caster: bool,
    #[serde(skip_serializing_if = "Stats::is_empty", deserialize_with = "null_default")]
    pub stats: Stats,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Gear worn out, which gives nothing till it's repaired. It's never in a file.
    #[serde(skip)]
    pub broken: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The one or two colours its icon is drawn in, to tell it from others with its icon.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "null_default")]
    pub icon_colors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "null_default")]
    pub colors: Vec<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub price: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub stack: i64,
    /// Makes it a bag, which adds this many slots to what its owner carries while it's in a bag
    /// slot.
    #[serde(skip_serializing_if = "is_zero")]
    pub slots: i64,
    /// The ability using it casts, and the statuses that ability puts on, both in the class formats
    /// (the Go server's combat.ItemClass reads them). consumed says using it spends one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#use: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statuses: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "is_false")]
    pub consumed: bool,
    /// What using it turns it into, for a quest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub makes: Option<Makes>,
    /// What sort of thing it is, in place of the kind worked out from the rest.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// The recipe using it teaches, <profession>/<recipe id>, for a recipe item.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub teaches: String,
    /// Makes it readable: its Markdown pages, read from the bags. look is the reading window's
    /// look, in_library (true when None) whether reading it keeps it in the Library, and set the
    /// Library set it's gathered into.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub look: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_library: Option<bool>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub set: String,
    /// A profession's skill you need to use or wear it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_profession: Option<ProfessionNeed>,
    /// A standing with a reputation faction you need to buy, use or wear it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_standing: Option<StandingNeed>,
    /// Makes it a gathering profession's tool, as a fishing pole is: using it from your bags
    /// gathers with it, and its bonus adds to your skill while you do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gather_tool: Option<GatherTool>,
    /// What using it, such as a lure, adds to a profession's skill for a while.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boost: Option<Boost>,
    /// What using it, a scroll, works onto the gear you wear where it says, using it up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enchant: Option<Enchant>,
    /// What the scroll an entry was enchanted with adds to it: Library::resolve fills it.
    #[serde(skip)]
    pub enchanted: Option<Enchanted>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

fn is_zero_f64(n: &f64) -> bool {
    *n == 0.0
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Reads null as the default, as Go reads it into a nil map or slice.
fn null_default<'de, D, T>(d: D) -> std::result::Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// A reputation faction, by id, and the standing with it you need, by its id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StandingNeed {
    pub faction: String,
    pub standing: String,
}

/// A profession, by id, and the skill in it you need.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfessionNeed {
    pub profession: String,
    pub skill: i64,
}

/// A gathering profession's tool, and the skill it adds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GatherTool {
    pub profession: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub bonus: i64,
}

/// Adds skill to a profession for duration seconds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Boost {
    pub profession: String,
    pub skill: i64,
    pub duration: f64,
}

/// Stats a scroll works onto worn gear: on what's worn in slot, an armor slot (chest, back, wrists,
/// hands or feet), or on a weapon: "weapon" for any in the main hand, "twoHand" for a two-handed
/// one, "ranged" for a bow, crossbow or gun, or "shield" for a shield in the off hand.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Enchant {
    pub slot: String,
    #[serde(deserialize_with = "null_default")]
    pub stats: Stats,
}

/// Where an enchant can go.
pub const ENCHANT_SLOTS: &[&str] = &[
    "chest", "back", "wrists", "hands", "feet", "weapon", "twoHand", "shield", "ranged",
];

/// The enchant on a piece of gear: the scroll's name and the stats it adds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Enchanted {
    pub scroll: String,
    pub stats: Stats,
}

impl Enchant {
    /// Whether gear worn in an equipment slot takes the enchant: a weapon's by the weapon, and the
    /// rest by where it's worn.
    pub fn fits(&self, worn: &str, it: &Item) -> bool {
        match self.slot.as_str() {
            "weapon" => worn == "mainHand" && is_weapon(&it.weapon_type),
            "twoHand" => {
                worn == "mainHand"
                    && is_weapon(&it.weapon_type)
                    && (it.slot == "twoHand" || TWO_HANDED.contains(&it.weapon_type.as_str()))
            }
            "shield" => worn == "offHand" && it.weapon_type == "shield",
            "ranged" => worn == "mainHand" && RANGED.contains(&it.weapon_type.as_str()),
            _ => worn == self.slot && it.slot == self.slot,
        }
    }

    /// The equipment slot the enchant goes on.
    pub fn worn_for(&self) -> &str {
        match self.slot.as_str() {
            "weapon" | "twoHand" | "ranged" => "mainHand",
            "shield" => "offHand",
            _ => &self.slot,
        }
    }
}

/// An item that using another makes: it uses that one up, and uses besides, and gives count of
/// item, chance of the time. near is an object type it has to be used by.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Makes {
    pub item: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub count: i64,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "null_default")]
    pub uses: Vec<ItemUsed>,
    #[serde(skip_serializing_if = "is_zero_f64")]
    pub chance: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub near: String,
}

/// Some of an item that making something uses up.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemUsed {
    pub item: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub count: i64,
}

impl ItemUsed {
    /// How many it is, 1 by default.
    pub fn amount(&self) -> i64 {
        self.count.max(1)
    }
}

impl Makes {
    /// How many it makes, 1 by default.
    pub fn amount(&self) -> i64 {
        self.count.max(1)
    }

    /// The chance it works, every time by default.
    pub fn odds(&self) -> f64 {
        if self.chance <= 0.0 { 1.0 } else { self.chance }
    }
}

/// What a point of each gear stat costs from a budget, against a point of a primary stat.
pub(crate) const STAT_COST: &[(&str, f64)] = &[
    ("strength", 1.0),
    ("agility", 1.0),
    ("intellect", 1.0),
    ("stamina", 1.0),
    ("critRating", 1.0),
    ("hasteRating", 1.0),
    ("masteryRating", 1.0),
    ("versatilityRating", 1.0),
    ("leechRating", 1.0),
    ("avoidanceRating", 1.0),
    ("speedRating", 1.0),
    ("armor", 0.1),
    (WEARER_PRIMARY, 1.0),
];

/// Looks a name up in a table, as Go reads a map: 0 for a name that isn't there.
fn lookup(table: &[(&str, f64)], key: &str) -> f64 {
    looked(table, key).unwrap_or(0.0)
}

/// Looks a name up in a table, None for one that isn't there.
fn looked(table: &[(&str, f64)], key: &str) -> Option<f64> {
    table.iter().find(|(k, _)| *k == key).map(|&(_, v)| v)
}

/// The stat that stands for whichever primary stat the wearer's class uses.
pub const WEARER_PRIMARY: &str = "primary";

impl Item {
    /// The item with its WEARER_PRIMARY stat turned into `primary`, the wearer's primary stat. With
    /// no primary, it has none of it.
    pub fn for_wearer(&self, primary: &str) -> Item {
        let mut it = self.clone();
        it.stats = stats_for(&it.stats, primary);
        if let Some(en) = &mut it.enchanted {
            en.stats = stats_for(&en.stats, primary);
        }
        it
    }
}

/// Stats with the wearer's primary stat standing for WEARER_PRIMARY.
pub fn stats_for(stats: &Stats, primary: &str) -> Stats {
    let Some(&n) = stats.get(WEARER_PRIMARY) else {
        return stats.clone();
    };
    let mut stats = stats.clone();
    stats.remove(WEARER_PRIMARY);
    if !primary.is_empty() {
        *stats.entry(primary.to_string()).or_default() += n;
    }
    stats
}

/// What a point of a gear stat costs from a budget, or 0 for a stat that isn't one.
pub fn cost(stat: &str) -> f64 {
    lookup(STAT_COST, stat)
}

/// How much of a full budget each slot gets.
pub(crate) const SLOT_SHARE: &[(&str, f64)] = &[
    ("head", 1.0),
    ("chest", 1.0),
    ("legs", 1.0),
    ("twoHand", 1.0),
    ("shoulders", 0.74),
    ("hands", 0.74),
    ("waist", 0.74),
    ("feet", 0.74),
    ("neck", 0.54),
    ("back", 0.54),
    ("wrists", 0.54),
    ("finger", 0.54),
    ("trinket", 0.68),
    ("offHand", 0.52),
    ("oneHand", 0.42),
    ("mainHand", 0.42),
];

/// Whether a weapon type is one you hit with, so not a shield or an orb.
pub fn is_weapon(kind: &str) -> bool {
    ONE_HANDED.contains(&kind) || TWO_HANDED.contains(&kind)
}

/// How much of a full budget each quality gives. From uncommon up it's all of it: better gear has
/// more because its item level is higher, not because of its quality.
pub(crate) const BUDGET_SHARE: &[(&str, f64)] = &[
    ("poor", 0.0),
    ("common", 0.6),
    ("uncommon", 1.0),
    ("rare", 1.0),
    ("epic", 1.0),
];

/// The curve a full slot's budget grows on: fast early, as the offset falls away, then by
/// budget_growth with each item level, about 0.69%, which is 3.5% a character level.
pub fn budget_growth() -> f64 {
    static GROWTH: LazyLock<f64> = LazyLock::new(|| gomath::pow(1.035, 1.0 / ITEM_LEVELS_PER_LEVEL as f64));
    *GROWTH
}

pub(crate) const BUDGET_SCALE: f64 = 4.0;
pub(crate) const BUDGET_OFFSET: f64 = -3.0;

/// A full slot's worth of stat points at an item level.
pub fn full_budget(item_level: i64) -> f64 {
    (BUDGET_SCALE * gomath::pow(budget_growth(), item_level as f64) + BUDGET_OFFSET).max(0.0)
}

impl Item {
    /// How much of a full budget the item gets for its slot. An off hand that's a weapon gets a
    /// one-handed weapon's share.
    fn share(&self) -> f64 {
        if self.slot == "offHand" && is_weapon(&self.weapon_type) {
            return lookup(SLOT_SHARE, "oneHand");
        }
        lookup(SLOT_SHARE, &self.slot)
    }

    /// How many points of stats the item could have, by cost.
    pub fn budget(&self) -> f64 {
        full_budget(self.item_level) * lookup(BUDGET_SHARE, &self.quality) * self.share()
    }
}

/// How much budget some stats come to.
pub fn spent(stats: &Stats) -> f64 {
    let mut sum = 0.0;
    for (stat, n) in stats {
        sum += n.abs() * cost(stat);
    }
    sum
}

/// Where a stat comes in an item's ties, lowest first: the FNV-1a hash of the seed, a slash and the
/// stat, as client/src/items/budget.js has it.
pub fn tie_order(seed: &str, stat: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in seed.bytes().chain(std::iter::once(b'/')).chain(stat.bytes()) {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

/// Splits a budget among stats by weight, each a whole number, keeping what they come to near the
/// budget: each takes its whole points, then the points left go to the stats nearest their next,
/// the heavier first, while at least half of one's cost is left. So a small budget still gives a
/// point or two rather than rounding every stat away. Ties go by a hash of seed, the item's id or
/// some such, and the stat (tie_order), so a stat wins some items' ties and loses others'. Stats
/// that cost nothing are left out.
pub fn spread(budget: f64, weights: &Stats, seed: &str) -> Stats {
    let mut total = 0.0;
    let mut stats: Vec<&str> = Vec::new();
    for (stat, &w) in weights {
        if cost(stat) > 0.0 && w > 0.0 {
            total += w;
            stats.push(stat);
        }
    }
    let mut out = Stats::new();
    if total == 0.0 || budget <= 0.0 {
        return out;
    }
    let mut exact: BTreeMap<&str, f64> = BTreeMap::new();
    let mut left = budget;
    for &stat in &stats {
        let e = budget * weights[stat] / total / cost(stat);
        exact.insert(stat, e);
        out.insert(stat.to_string(), e.floor());
        left -= e.floor() * cost(stat);
    }
    stats.sort_by(|&a, &b| {
        gomath::compare(exact[b] - out[b], exact[a] - out[a])
            .then_with(|| gomath::compare(weights[b], weights[a]))
            .then_with(|| tie_order(seed, a).cmp(&tie_order(seed, b)))
            .then_with(|| a.cmp(b))
    });
    for stat in stats {
        let c = cost(stat);
        if left >= c / 2.0 {
            *out.get_mut(stat).expect("spread stat") += 1.0;
            left -= c;
        }
    }
    out.retain(|_, n| *n > 0.0);
    out
}

impl Item {
    /// The level you need to wear the item: as it says, or five under the level its item level is
    /// gear for.
    pub fn required(&self) -> i64 {
        if self.required_level > 0 {
            return self.required_level;
        }
        (level_for(self.item_level) - 5).max(1)
    }
}

/// The swing times weapons have when an item doesn't say.
const SPEEDS: &[(&str, f64)] = &[
    ("dagger", 1.8),
    ("fist", 2.4),
    ("sword", 2.6),
    ("axe", 2.6),
    ("mace", 2.6),
    ("wand", 1.6),
    ("greatsword", 3.4),
    ("greataxe", 3.4),
    ("maul", 3.4),
    ("polearm", 3.2),
    ("staff", 3.0),
    ("bow", 2.8),
    ("crossbow", 3.0),
    ("gun", 2.8),
];

impl Item {
    /// A weapon's swing time.
    pub fn swing_speed(&self) -> f64 {
        if self.speed > 0.0 {
            return self.speed;
        }
        looked(SPEEDS, &self.weapon_type).unwrap_or(2.6)
    }
}

/// How much of a weapon's damage, or armor's armor, below uncommon quality gives: from uncommon up,
/// better gear does more by its higher item level, as stats do. 1 for the rest, as Go's
/// cmp.Or(weaponShare[quality], 1) has it.
fn weapon_share(quality: &str) -> f64 {
    match quality {
        "poor" => 0.8,
        "common" => 0.9,
        _ => 1.0,
    }
}

/// A one-handed uncommon weapon's damage a second for each point of a full slot's budget at its
/// item level, so weapon damage grows as stats do: 27.2 for gear for level 60.
const DPS_PER_BUDGET: f64 = 0.954;

/// How much spell power a caster weapon gives for each point of damage a second it would otherwise
/// do: what that damage adds to attack power (combat's AP_PER_DPS), so a caster's weapon carries the
/// power a fighter's does.
pub const SPELL_POWER_PER_DPS: f64 = 6.0;

/// What a weapon does with each swing, and how often it swings.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hit {
    pub min: f64,
    pub max: f64,
    pub speed: f64,
}

impl Item {
    /// Whether it's held in two hands: worn as a two-hander, or of a two-handed type.
    fn two_handed(&self) -> bool {
        self.slot == "twoHand" || TWO_HANDED.contains(&self.weapon_type.as_str())
    }

    /// The damage a second a weapon does for its item level, quality and slot, before attack
    /// power: in proportion to the stat budget at its item level, so weapons grow with stats.
    /// Two-handed weapons do 30% more than one-handed ones. A caster weapon gives spell power by it
    /// instead.
    pub fn dps(&self) -> f64 {
        if !is_weapon(&self.weapon_type) {
            return 0.0;
        }
        let mut dps = DPS_PER_BUDGET * full_budget(self.item_level) * weapon_share(&self.quality);
        if self.two_handed() {
            dps *= 1.3;
        }
        dps
    }

    /// What a caster weapon gives in spell power, by its item level, quality and slot, or 0 for any
    /// other item.
    pub fn spell_power(&self) -> f64 {
        if !self.caster || !is_weapon(&self.weapon_type) {
            return 0.0;
        }
        (SPELL_POWER_PER_DPS * self.dps()).round()
    }

    /// A weapon's damage: as the item says, or worked out from its DPS, 20% either side of the
    /// average.
    pub fn weapon_hit(&self) -> Hit {
        let speed = self.swing_speed();
        if let Some([min, max]) = self.damage {
            return Hit { min, max, speed };
        }
        let avg = self.dps() * speed;
        Hit {
            min: (avg * 0.8).round().max(1.0),
            max: (avg * 1.2).round().max(1.0),
            speed,
        }
    }
}

/// How much of a chest's armor each slot with armor gets.
const ARMOR_SHARE: &[(&str, f64)] = &[
    ("chest", 1.0),
    ("legs", 0.875),
    ("head", 0.8125),
    ("shoulders", 0.75),
    ("feet", 0.6875),
    ("hands", 0.625),
    ("waist", 0.5625),
    ("wrists", 0.4375),
];

/// Each armor type's armor, against leather's. Heavier armor is only a little tougher: against a
/// same-level attacker, plate takes about 0.93 of what leather does, and chain 0.96.
const TYPE_SHARE: &[(&str, f64)] = &[("cloth", 0.5), ("leather", 1.0), ("chain", 1.25), ("plate", 1.5)];

/// A shield's armor, against a leather chest's: a tank's, far more than any armor.
const SHIELD_SHARE: f64 = 10.08;

/// An uncommon leather chest's armor for each point of a full slot's budget at its item level, so
/// armor grows as stats do: 160 for gear for level 60.
const ARMOR_PER_BUDGET: f64 = 5.6116;

/// A leather chest's armor at uncommon quality.
fn chest_armor(item_level: i64) -> f64 {
    ARMOR_PER_BUDGET * full_budget(item_level)
}

impl Item {
    /// The armor the item gives for its level, type, slot and quality, before any armor in its
    /// stats. Backs are cloth whatever they say, and shields have SHIELD_SHARE times a leather
    /// chest's.
    pub fn armor(&self) -> f64 {
        let q = weapon_share(&self.quality); // as for weapons: poor and common have less
        if self.slot == "back" {
            return (chest_armor(self.item_level) * lookup(TYPE_SHARE, "cloth") * 0.55 * q).round();
        }
        if self.weapon_type == "shield" {
            return (chest_armor(self.item_level) * SHIELD_SHARE * q).round();
        }
        let (Some(share), Some(kind)) = (
            looked(ARMOR_SHARE, &self.slot),
            looked(TYPE_SHARE, &self.armor_type),
        ) else {
            return 0.0;
        };
        (chest_armor(self.item_level) * kind * share * q).round()
    }
}

/// What a set of items adds up to: their stats with their armor, and the hits of the main and off
/// hand weapons, if they hold any.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Totals {
    pub stats: Stats,
    pub main: Option<Hit>,
    pub off: Option<Hit>,
    pub two_handed_main: bool,
}

/// Adds up what a set of items gives.
pub fn sum(gear: &[Item]) -> Totals {
    let mut t = Totals::default();
    for it in gear {
        if it.broken {
            continue;
        }
        for (stat, n) in &it.stats {
            *t.stats.entry(stat.clone()).or_default() += n;
        }
        if let Some(en) = &it.enchanted {
            for (stat, n) in &en.stats {
                *t.stats.entry(stat.clone()).or_default() += n;
            }
        }
        let a = it.armor();
        if a > 0.0 {
            *t.stats.entry("armor".to_string()).or_default() += a;
        }
        let sp = it.spell_power();
        if sp > 0.0 {
            *t.stats.entry("spellPower".to_string()).or_default() += sp;
            continue; // a caster weapon swings no harder than a bare hand
        }
        if !is_weapon(&it.weapon_type) {
            continue;
        }
        let hit = it.weapon_hit();
        if it.slot == "offHand" {
            t.off = Some(hit);
        } else if t.main.is_none() {
            t.main = Some(hit);
            t.two_handed_main = it.two_handed();
        } else {
            t.off = Some(hit);
        }
    }
    t
}

#[cfg(test)]
mod tests;
