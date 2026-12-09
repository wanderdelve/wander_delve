//! What loot a world rolls besides a creature's own table: what its professions add to kills
//! (worlds/professions.go's ProfessionDrop), and its lootable placed objects with the tables they
//! roll from (worlds/lootables.go, loottables.go). These are the shapes the game plays with;
//! reading them from a world's files comes with the rest of professions and placed objects.

use serde::Deserialize;
use wanderdelve_rules::items::{Library, item_level_for};

use crate::Creature;

/// Something a profession adds to what mobs drop: Item, or the best of Tiered for the mob's
/// level, from the creatures From picks, at the levels it lists, Chance of the time, Count of it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ProfessionDrop {
    pub id: String,
    pub from: DropFrom,
    pub tiered: Vec<String>,
    pub item: String,
    pub levels: Option<[i64; 2]>,
    pub chance: f64,
    pub count: Option<[i64; 2]>,
}

/// Picks the creatures a drop comes from, by one of these.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DropFrom {
    pub r#type: String,
    pub family: String,
    pub creature: String,
    pub tag: String,
}

impl DropFrom {
    /// Whether a creature is one of those it picks.
    pub fn picks(&self, c: &Creature) -> bool {
        (!self.r#type.is_empty() && self.r#type == c.creature_type)
            || (!self.family.is_empty() && self.family == c.family)
            || (!self.creature.is_empty() && self.creature == c.id)
            || (!self.tag.is_empty() && c.tags.contains(&self.tag))
    }
}

impl ProfessionDrop {
    /// Whether it comes from a creature, at a level.
    pub fn fits(&self, c: &Creature, level: i64) -> bool {
        self.from.picks(c) && self.levels.is_none_or(|l| level >= l[0] && level <= l[1])
    }

    /// The item it drops from a mob of a level: its Item, or the highest of Tiered at or under the
    /// item level gear for the level has, or "" when none is.
    pub fn item_at(&self, level: i64, library: &Library) -> String {
        if !self.item.is_empty() {
            return self.item.clone();
        }
        let (mut best, mut best_level) = (String::new(), -1);
        for id in &self.tiered {
            if let Some(it) = library.item(id)
                && it.item_level <= item_level_for(level)
                && it.item_level > best_level
            {
                (best, best_level) = (id.clone(), it.item_level);
            }
        }
        best
    }
}

/// A loot table a lootable object rolls from: bands by level.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LootTable {
    pub id: String,
    pub name: String,
    pub bands: Vec<LootBand>,
}

/// What a table rolls from level `from` up to the next band's. Gold is times the usual copper for
/// the level, as a creature's `gold` is, and Gear the chance of gear rolled for the level.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LootBand {
    pub from: i64,
    pub gold: f64,
    pub gear: f64,
    pub pools: Vec<LootPool>,
}

/// Rolls once, at Chance, for one of Items picked evenly, Count of it: [least, most], or one when
/// it's left out.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LootPool {
    pub chance: f64,
    pub items: Vec<String>,
    pub count: Vec<i64>,
}

impl LootTable {
    /// The band for a level: the last whose From is at most it, or the first for one under them
    /// all.
    pub fn band(&self, level: i64) -> Option<&LootBand> {
        let mut at = 0;
        for (i, b) in self.bands.iter().enumerate() {
            if b.from <= level {
                at = i;
            }
        }
        self.bands.get(at)
    }
}

impl LootPool {
    /// Its least and most, at least one each.
    pub fn counts(&self) -> (i64, i64) {
        counts(&self.count)
    }
}

fn counts(count: &[i64]) -> (i64, i64) {
    if count.len() == 2 {
        return (count[0].max(1), count[1].max(1));
    }
    (1, 1)
}

/// An item a lootable object always holds, at its chance (1 when it doesn't say), Count of it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FixedLoot {
    pub item: String,
    pub chance: Option<f64>,
    pub count: Vec<i64>,
}

impl FixedLoot {
    /// Its chance, 1 when it doesn't say.
    pub fn odds(&self) -> f64 {
        self.chance.unwrap_or(1.0)
    }

    /// Its least and most, at least one each.
    pub fn counts(&self) -> (i64, i64) {
        counts(&self.count)
    }
}

/// How long a lootable object takes to fill again for a character when it doesn't say, seconds.
pub const DEFAULT_REFILL: f64 = 4.0 * 60.0 * 60.0;

/// A placed object with loot.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lootable {
    pub id: String,
    pub r#type: String,
    pub x: f64,
    pub z: f64,
    /// How far its edge is from its middle, ft.
    pub edge: f64,
    /// What it rolls, or None for only its fixed items.
    pub table: Option<LootTable>,
    /// The level it rolls for: its own, or its zone's middle, at least 1.
    pub level: i64,
    pub items: Vec<FixedLoot>,
    /// Seconds till it's full again for a character.
    pub refill: f64,
    /// It's only ever full once for a character.
    pub never: bool,
    /// It has text to read too.
    pub readable: bool,
    /// It's a secret, so it never rolls and fills once.
    pub secret: bool,
}

impl Lootable {
    /// The band of its table for its level, or None without a table (lootables.go's lootBand).
    pub fn band(&self) -> Option<&LootBand> {
        self.table.as_ref()?.band(self.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tables_band_is_the_last_it_has_reached() {
        let t = LootTable {
            bands: vec![
                LootBand {
                    from: 5,
                    gold: 1.0,
                    ..LootBand::default()
                },
                LootBand {
                    from: 20,
                    gold: 2.0,
                    ..LootBand::default()
                },
            ],
            ..LootTable::default()
        };
        assert_eq!(t.band(1).unwrap().gold, 1.0);
        assert_eq!(t.band(19).unwrap().gold, 1.0);
        assert_eq!(t.band(20).unwrap().gold, 2.0);
        assert!(LootTable::default().band(1).is_none());
        assert_eq!(LootPool::default().counts(), (1, 1));
        assert_eq!(
            LootPool {
                count: vec![0, 3],
                ..LootPool::default()
            }
            .counts(),
            (1, 3)
        );
    }
}
