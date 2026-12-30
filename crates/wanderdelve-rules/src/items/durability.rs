//! Durability: weapons, shields and armor for the head, shoulders, chest, wrists, hands, waist, legs
//! and feet wear down, and give nothing once they're broken till they're repaired. How much they
//! take goes by what they are and their quality; the rest never wear.

use super::{Entry, ITEM_LEVELS_PER_LEVEL, Item, level_of};
use crate::gomath;

/// The most durability gear has, for poor to uncommon, rare and epic.
fn durabilities(key: &str) -> Option<[i64; 3]> {
    Some(match key {
        "hands" | "waist" | "wrists" => [40, 50, 55],
        "feet" => [55, 65, 80],
        "head" | "shoulders" => [70, 85, 100],
        "legs" => [85, 100, 120],
        "chest" => [115, 140, 165],
        "dagger" | "fist" | "wand" => [55, 65, 80],
        "bow" | "crossbow" | "gun" => [65, 75, 90],
        "sword" | "axe" | "mace" => [75, 90, 110],
        "shield" | "staff" | "polearm" | "greatsword" | "greataxe" | "maul" => [85, 100, 120],
        _ => return None,
    })
}

/// The most durability an item has, or 0 for one that never wears.
pub fn durability(it: &Item) -> i64 {
    let key = if it.weapon_type.is_empty() {
        &it.slot
    } else {
        &it.weapon_type
    };
    let Some(row) = durabilities(key) else {
        return 0;
    };
    match it.quality.as_str() {
        "rare" => row[1],
        "epic" => row[2],
        _ => row[0],
    }
}

/// Whether gear has worn out.
pub fn broken(it: &Item, e: &Entry) -> bool {
    let most = durability(it);
    most > 0 && e.worn >= most
}

/// Takes points of durability off gear, down to none, and says how many it took.
pub fn wear(it: &Item, e: &mut Entry, points: i64) -> i64 {
    let most = durability(it);
    let took = points.max(0).min(most - e.worn);
    if took <= 0 {
        return 0;
    }
    e.worn += took;
    took
}

/// Takes a share of gear's most durability off it, at least a point, and says how many it took.
pub fn wear_share(it: &Item, e: &mut Entry, share: f64) -> i64 {
    wear(it, e, ((durability(it) as f64 * share).round() as i64).max(1))
}

/// How much more a point costs to repair on gear of each quality.
fn repair_quality(quality: &str) -> Option<f64> {
    match quality {
        "rare" => Some(1.25),
        "epic" => Some(2.5),
        _ => None,
    }
}

/// How much durability a death wears off a full set of common gear, in points.
const DEATH_WEAR_POINTS: f64 = 60.0;

/// What a point of durability costs to repair on common gear for `level`, in copper: on a curve
/// through about 75 copper a point at level 70.
fn repair_per_point(level: f64) -> f64 {
    75.0 * gomath::pow(level / 70.0, 2.5)
}

/// What it costs, in copper, to mend the durability gear has lost: by the point, on a curve through
/// about 75 copper a point on gear for level 70, times more for rare and epic.
pub fn repair_cost(it: &Item, e: &Entry) -> i64 {
    if e.worn <= 0 || durability(it) == 0 {
        return 0;
    }
    let mut per = repair_per_point(level_of(it.item_level.max(ITEM_LEVELS_PER_LEVEL)));
    if let Some(q) = repair_quality(&it.quality) {
        per *= q;
    }
    ((per * e.worn as f64).ceil() as i64).max(1)
}

/// What reviving a hireling of `level` costs, in copper: what a death costs a player of its level
/// in repairs.
pub fn revive_cost(level: i64) -> i64 {
    ((repair_per_point(level.max(1) as f64) * DEATH_WEAR_POINTS).ceil() as i64).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{Stats, sum};

    fn gear(slot: &str, weapon_type: &str, quality: &str) -> Item {
        Item {
            slot: slot.into(),
            weapon_type: weapon_type.into(),
            quality: quality.into(),
            ..Item::default()
        }
    }

    #[test]
    fn gear_wears_by_its_slot_or_weapon_and_quality() {
        for (it, want) in [
            (gear("chest", "", "common"), 115),
            (gear("chest", "", "epic"), 165),
            (gear("twoHand", "staff", "rare"), 100),
            (gear("oneHand", "dagger", "poor"), 55),
            (gear("neck", "", "epic"), 0),
            (gear("finger", "", ""), 0),
            (
                Item {
                    name: "Pelt".into(),
                    ..Item::default()
                },
                0,
            ),
        ] {
            assert_eq!(durability(&it), want, "{it:?}");
        }
    }

    #[test]
    fn wear_stops_at_broken_and_repairs_cost_by_level_and_quality() {
        let boots = Item {
            item_level: 350,
            ..gear("feet", "", "common")
        };
        let mut e = Entry::default();
        let took = wear_share(&boots, &mut e, 0.1);
        assert!(
            took == 6 && e.worn == 6,
            "a tenth of 55 took {took}, worn {}",
            e.worn
        );
        assert!(
            wear(&boots, &mut e, 100) == 49 && broken(&boots, &e) && wear(&boots, &mut e, 1) == 0,
            "wear went past broken: {e:?}"
        );
        let worn = |n| Entry {
            worn: n,
            ..Entry::default()
        };
        assert_eq!(repair_cost(&boots, &worn(10)), 750, "10 points at level 70");
        assert_eq!(
            repair_cost(
                &Item {
                    item_level: 350,
                    ..gear("feet", "", "epic")
                },
                &worn(10)
            ),
            1875,
            "epic"
        );
        assert_eq!(
            repair_cost(
                &Item {
                    item_level: 5,
                    ..gear("feet", "", "")
                },
                &worn(1)
            ),
            1,
            "a point at level 1"
        );
        assert_eq!(
            repair_cost(&boots, &Entry::default()),
            0,
            "whole gear costs to repair"
        );
    }

    #[test]
    fn broken_gear_gives_nothing() {
        let gear = [
            Item {
                slot: "chest".into(),
                stats: Stats::from([("stamina".into(), 5.0)]),
                ..Item::default()
            },
            Item {
                slot: "legs".into(),
                stats: Stats::from([("stamina".into(), 3.0)]),
                broken: true,
                ..Item::default()
            },
        ];
        assert_eq!(sum(&gear).stats["stamina"], 5.0, "stamina with the legs broken");
    }

    #[test]
    fn a_hireling_s_revive_costs_what_a_death_costs_in_repairs_at_its_level() {
        let costs: Vec<i64> = [10, 20, 40, 70].map(revive_cost).to_vec();
        assert_eq!(costs[3], 4500, "60 points at 75 copper");
        assert!(
            (30..=40).contains(&costs[0]) && (150..=250).contains(&costs[1]),
            "{costs:?}"
        );
        assert!(costs.windows(2).all(|w| w[0] < w[1]), "{costs:?}");
        assert_eq!(revive_cost(0), revive_cost(1));
    }
}
