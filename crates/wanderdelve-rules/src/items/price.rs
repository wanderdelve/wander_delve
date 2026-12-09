//! Prices: what gear costs at a vendor.

use super::{Item, level_of, looked};
use crate::gomath;

/// What gear for a slot, or of a weapon type, costs next to a chest of the same item level.
const SLOT_PRICE: &[(&str, f64)] = &[
    ("chest", 1.0),
    ("legs", 1.0),
    ("head", 0.77),
    ("shoulders", 0.75),
    ("feet", 0.75),
    ("back", 0.6),
    ("wrists", 0.5),
    ("hands", 0.5),
    ("waist", 0.5),
    ("neck", 0.75),
    ("finger", 0.75),
    ("trinket", 0.75),
    ("shield", 1.26),
    ("orb", 0.75),
    ("offHand", 0.75),
    ("oneHand", 1.7),
    ("twoHand", 2.1),
    ("bow", 1.35),
    ("crossbow", 1.35),
    ("gun", 1.35),
    ("wand", 1.2),
];

/// How much more gear of a quality is worth than common gear.
const QUALITY_PRICE: &[(&str, f64)] = &[
    ("poor", 0.5),
    ("common", 1.0),
    ("uncommon", 1.5),
    ("rare", 2.0),
    ("epic", 3.0),
];

/// What a plain common piece of gear for a level costs at a vendor, in copper: about level^2.85 / 2
/// for a chest, less or more for other slots. kind is its weapon type, such as "bow" or "shield",
/// or its slot.
pub fn gear_price(slot: &str, kind: &str, level: f64) -> f64 {
    let share = looked(SLOT_PRICE, kind).unwrap_or_else(|| looked(SLOT_PRICE, slot).unwrap_or(0.0));
    share * 0.505 * gomath::pow(level, 2.85)
}

impl Item {
    /// What a vendor would sell it for: its price, or for gear with none, as a quest's reward often
    /// has, what plain gear of its slot and item level costs, more for better quality.
    pub fn worth(&self) -> i64 {
        if self.price > 0 || self.slot.is_empty() {
            return self.price;
        }
        let kind = if self.weapon_type.is_empty() {
            &self.slot
        } else {
            &self.weapon_type
        };
        let q = looked(QUALITY_PRICE, &self.quality).unwrap_or(1.0);
        (q * gear_price(&self.slot, kind, level_of(self.item_level))).round() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::item_level_for;

    fn gear(slot: &str, weapon_type: &str, quality: &str, level: i64) -> Item {
        Item {
            slot: slot.into(),
            weapon_type: weapon_type.into(),
            quality: quality.into(),
            item_level: item_level_for(level),
            ..Item::default()
        }
    }

    #[test]
    fn worth_is_the_price_or_what_gear_of_the_slot_and_level_costs() {
        let priced = Item {
            price: 7,
            ..gear("chest", "", "common", 20)
        };
        assert_eq!(priced.worth(), 7, "an item with a price");
        assert_eq!(
            gear("", "", "common", 20).worth(),
            0,
            "a priceless item that isn't gear"
        );
        let chest = gear("chest", "", "common", 20);
        assert_eq!(
            chest.worth(),
            (gear_price("chest", "chest", 20.0) + 0.5) as i64,
            "a common chest for level 20"
        );
        let green = gear("chest", "", "uncommon", 20);
        assert!(
            green.worth() > chest.worth(),
            "an uncommon chest is worth {}, a common one {}",
            green.worth(),
            chest.worth()
        );
        let bow = gear("twoHand", "bow", "common", 20);
        let staff = gear("twoHand", "staff", "common", 20);
        assert!(
            bow.worth() < staff.worth(),
            "a bow is worth {}, a staff {}",
            bow.worth(),
            staff.worth()
        );
    }
}
