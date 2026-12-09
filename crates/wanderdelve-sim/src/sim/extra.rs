//! Stats added to what a sim's character wears, for stat weights.

use std::collections::BTreeMap;

use wanderdelve_rules::items::{Item, WEARER_PRIMARY, is_weapon};

/// The extra stat for damage a second on a character's weapon.
pub const WEAPON_DAMAGE: &str = "weaponDamage";

/// Gear with extra stats on it: each gear stat on its first piece, "primary" as the wearer's
/// primary stat, and weapon damage on its main weapon, spread over each swing.
pub fn with_extra(gear: &[Item], extra: &BTreeMap<String, f64>, primary: &str) -> Vec<Item> {
    let mut out = gear.to_vec();
    if extra.is_empty() || out.is_empty() {
        return out;
    }
    let first = &mut out[0];
    for (stat, n) in extra {
        if stat == WEAPON_DAMAGE {
            continue;
        }
        let stat = if stat == WEARER_PRIMARY && !primary.is_empty() {
            primary
        } else {
            stat
        };
        *first.stats.entry(stat.to_string()).or_default() += n;
    }
    let dps = extra.get(WEAPON_DAMAGE).copied().unwrap_or(0.0);
    if dps != 0.0
        && let Some(w) = main_weapon(&mut out)
    {
        let hit = w.weapon_hit();
        w.damage = Some([hit.min + dps * hit.speed, hit.max + dps * hit.speed]);
    }
    out
}

/// The weapon a character swings in its main hand, or None for none or a caster's.
pub(super) fn main_weapon(gear: &mut [Item]) -> Option<&mut Item> {
    gear.iter_mut()
        .find(|w| (w.slot == "mainHand" || w.slot == "twoHand") && is_weapon(&w.weapon_type) && !w.caster)
}
