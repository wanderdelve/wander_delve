//! Rolling gear from templates, as mobs drop it.

use super::{Entry, Library, PRIMARIES, Rolled, SECONDARIES, Template, item_level_for, most_secondaries};

/// How many item levels above the gear for the mob's level gear of each quality rolls at. Better
/// quality is worth more by these alone.
fn quality_levels(quality: &str) -> i64 {
    match quality {
        "uncommon" => 10,
        "rare" => 20,
        "epic" => 35,
        _ => 0,
    }
}

/// Slots whose gear keeps its template's `primary` as the wearer's, so it follows their
/// specialization: armor and backs. Gear for the other slots names a primary stat as it rolls.
const FOLLOWS_WEARER: &[&str] = &[
    "head",
    "shoulders",
    "chest",
    "wrists",
    "hands",
    "waist",
    "legs",
    "feet",
    "back",
];

/// What gear to roll: for a mob of level, of a template of slot and of armor or weapon type kind
/// if those are set, with a template's `primary` weight going to primary, or a primary stat at
/// random if that's empty. Armor and backs keep `primary`, the wearer's (FOLLOWS_WEARER).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wanted {
    pub level: i64,
    pub slot: String,
    pub primary: String,
    pub kind: String,
}

impl Library {
    /// Gear rolled from a template that drops at that level, picked evenly among those. None if
    /// there's no such template. dice gives numbers from 0 up to 1.
    pub fn roll(&self, w: &Wanted, dice: &mut impl FnMut() -> f64) -> Option<Entry> {
        let mut ids: Vec<&String> = self
            .templates
            .iter()
            .filter(|(_, t)| {
                w.level >= t.levels[0]
                    && w.level <= t.levels[1]
                    && (w.slot.is_empty() || w.slot == t.slot)
                    && (w.kind.is_empty() || w.kind == t.armor_type || w.kind == t.weapon_type)
            })
            .map(|(id, _)| id)
            .collect();
        ids.sort();
        if ids.is_empty() {
            return None;
        }
        let t = &self.templates[ids[pick(dice, ids.len())]];
        let quality = t.roll_quality(dice);
        let mut r = Rolled {
            template: t.id.clone(),
            item_level: item_level_for(w.level) + quality_levels(&quality),
            quality,
            ..Rolled::default()
        };
        for stat in t.stats.keys() {
            r.stats.push(match stat.as_str() {
                "primary" if FOLLOWS_WEARER.contains(&t.slot.as_str()) => stat.clone(),
                "primary" if !w.primary.is_empty() => w.primary.clone(),
                "primary" => PRIMARIES[pick(dice, PRIMARIES.len())].to_string(),
                "secondary" => SECONDARIES[pick(dice, SECONDARIES.len())].to_string(),
                _ => stat.clone(),
            });
        }
        r.stats = keep_secondaries(r.stats, most_secondaries(&r.quality));
        if !t.names.is_empty() {
            r.name = pick(dice, t.names.len()) as i64;
        }
        if !t.colors.is_empty() {
            r.colors = pick(dice, t.colors.len()) as i64;
        }
        Some(Entry {
            rolled: Some(r),
            ..Entry::default()
        })
    }
}

impl Template {
    /// Picks one of the template's qualities by weight, or common if it lists none.
    fn roll_quality(&self, dice: &mut impl FnMut() -> f64) -> String {
        let total: f64 = self.qualities.values().fold(0.0, |n, w| n + w);
        let mut left = dice() * total;
        let mut quality = "common";
        for (q, w) in &self.qualities {
            quality = q;
            left -= w;
            if left < 0.0 {
                break;
            }
        }
        quality.to_string()
    }
}

/// One of n, picked evenly by a roll of the dice.
fn pick(dice: &mut impl FnMut() -> f64, n: usize) -> usize {
    ((dice() * n as f64) as usize).min(n - 1)
}

/// Stats with no more than `most` secondary ratings, the first of them kept.
fn keep_secondaries(stats: Vec<String>, most: i64) -> Vec<String> {
    let mut out = Vec::new();
    let mut held = 0;
    for stat in stats {
        if SECONDARIES.contains(&stat.as_str()) {
            if held == most {
                continue;
            }
            held += 1;
        }
        out.push(stat);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Stats;

    /// Dice that give these numbers in turn, and then 0.
    fn dice(rolls: &[f64]) -> impl FnMut() -> f64 {
        let mut rolls = rolls.iter().copied();
        move || rolls.next().unwrap_or(0.0)
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn stats(list: &[(&str, f64)]) -> Stats {
        list.iter().map(|&(k, v)| (k.to_string(), v)).collect()
    }

    fn roll_library() -> Library {
        let mut lib = Library::default();
        for t in [
            Template {
                id: "aaaa".into(),
                names: strings(&["Low Cap", "Lower Cap"]),
                slot: "head".into(),
                armor_type: "leather".into(),
                levels: [1, 10],
                qualities: stats(&[("common", 3.0), ("rare", 1.0)]),
                stats: stats(&[("primary", 2.0), ("stamina", 2.0), ("secondary", 1.0)]),
                colors: vec![strings(&["#111111", "#222222"]), strings(&["#333333", "#444444"])],
                ..Template::default()
            },
            Template {
                id: "bbbb".into(),
                names: strings(&["Low Sword"]),
                slot: "oneHand".into(),
                weapon_type: "sword".into(),
                levels: [1, 10],
                qualities: stats(&[("uncommon", 1.0)]),
                stats: stats(&[("primary", 1.0)]),
                ..Template::default()
            },
            Template {
                id: "cccc".into(),
                names: strings(&["High Cap"]),
                slot: "head".into(),
                levels: [11, 20],
                qualities: stats(&[("epic", 1.0)]),
                stats: stats(&[("stamina", 1.0)]),
                ..Template::default()
            },
        ] {
            lib.templates.insert(t.id.clone(), t);
        }
        lib
    }

    fn wanted(level: i64, slot: &str, primary: &str) -> Wanted {
        Wanted {
            level,
            slot: slot.into(),
            primary: primary.into(),
            ..Wanted::default()
        }
    }

    #[test]
    fn roll_picks_a_template_by_level_and_slot() {
        let lib = roll_library();
        let r = lib
            .roll(&wanted(15, "", ""), &mut dice(&[]))
            .unwrap()
            .rolled
            .unwrap();
        assert!(
            r.template == "cccc" && r.item_level == 110 && r.quality == "epic",
            "level 15: {r:?}"
        );
        let r = lib
            .roll(&wanted(5, "oneHand", ""), &mut dice(&[]))
            .unwrap()
            .rolled
            .unwrap();
        assert!(r.template == "bbbb" && r.item_level == 35, "a one-hander: {r:?}");
        for w in [wanted(21, "", ""), wanted(15, "oneHand", "")] {
            assert!(lib.roll(&w, &mut dice(&[])).is_none(), "{w:?} rolled something");
        }
    }

    #[test]
    fn roll_keeps_to_the_armor_or_weapon_type_asked_for() {
        let lib = roll_library();
        let of = |kind: &str| {
            let w = Wanted {
                kind: kind.into(),
                ..wanted(5, "", "")
            };
            lib.roll(&w, &mut dice(&[])).map(|e| e.rolled.unwrap().template)
        };
        assert_eq!(of("leather").as_deref(), Some("aaaa"));
        assert_eq!(of("sword").as_deref(), Some("bbbb"));
        assert_eq!(of("plate"), None, "there's no plate");
    }

    #[test]
    fn roll_picks_quality_stats_name_and_colors() {
        let lib = roll_library();
        // The first template, rare, a secondary of haste, the second name and the second colors.
        let e = lib
            .roll(&wanted(5, "", "agility"), &mut dice(&[0.0, 0.9, 0.3, 0.6, 0.6]))
            .unwrap();
        let r = e.rolled.as_ref().unwrap();
        assert!(
            r.template == "aaaa" && r.quality == "rare" && r.item_level == 45 && r.name == 1 && r.colors == 1,
            "rolled {r:?}"
        );
        assert_eq!(
            r.stats,
            ["primary", "hasteRating", "stamina"],
            "a cap's primary is its wearer's"
        );
        let (it, ok) = lib.resolve(&e);
        assert!(
            ok && it.name == "Lower Cap" && it.colors[0] == "#333333" && it.slot == "head",
            "resolved {it:?}"
        );
    }

    #[test]
    fn roll_picks_a_primary_stat_when_no_one_asked() {
        let e = roll_library()
            .roll(&wanted(5, "oneHand", ""), &mut dice(&[0.0, 0.0, 0.99]))
            .unwrap();
        assert_eq!(e.rolled.unwrap().stats[0], "intellect");
    }

    #[test]
    fn only_epics_roll_a_third_secondary() {
        let stats_list = strings(&["agility", "critRating", "hasteRating", "masteryRating", "stamina"]);
        let got = keep_secondaries(stats_list.clone(), most_secondaries("rare"));
        assert!(
            got.len() == 4 && got[3] == "stamina" && !got.contains(&"masteryRating".to_string()),
            "rare kept {got:?}"
        );
        let got = keep_secondaries(stats_list, most_secondaries("epic"));
        assert_eq!(got.len(), 5, "epic kept {got:?}");
        assert_eq!(
            most_secondaries("legendary"),
            2,
            "an unknown quality carries more than two"
        );
        let mut lib = Library::default();
        lib.templates.insert(
            "dddd".into(),
            Template {
                id: "dddd".into(),
                slot: "head".into(),
                levels: [1, 60],
                qualities: stats(&[("rare", 1.0)]),
                stats: stats(&[("critRating", 1.0), ("hasteRating", 1.0), ("masteryRating", 1.0)]),
                ..Template::default()
            },
        );
        let r = lib
            .roll(&wanted(10, "", ""), &mut dice(&[]))
            .unwrap()
            .rolled
            .unwrap();
        assert_eq!(r.stats.len(), 2, "a rare rolled {:?}", r.stats);
    }
}
