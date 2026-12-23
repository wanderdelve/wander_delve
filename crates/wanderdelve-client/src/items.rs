//! What you wear and carry, as the server says it in `inventory`, and what the bag and character
//! windows say of items: tooltips, money, and where an item goes. Each item is by its place:
//! an equipment slot (`head`, `mainHand`), a carried slot (`bag:0` and up, the backpack's 20 and
//! then each bag's), or a bag slot (`bags:0` to `bags:3`). The server checks every move and sends
//! the whole of it after each change.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{ServerMessage, ShownItem};

/// The equipment slots, in the gear rules' order.
pub const EQUIPMENT_SLOTS: [&str; 16] = [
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
    "finger1",
    "finger2",
    "trinket1",
    "trinket2",
    "mainHand",
    "offHand",
];

/// The character window's layout: down its left side, down its right, and along its foot.
pub const LEFT_SLOTS: [&str; 6] = ["head", "neck", "shoulders", "back", "chest", "wrists"];
pub const RIGHT_SLOTS: [&str; 8] = [
    "hands", "waist", "legs", "feet", "finger1", "finger2", "trinket1", "trinket2",
];
pub const HAND_SLOTS: [&str; 2] = ["mainHand", "offHand"];

pub const BACKPACK_SLOTS: usize = 20;
pub const BAG_SLOTS: usize = 4;

/// What you wear and carry, and your gold in copper.
#[derive(Debug, Default, Clone)]
pub struct Inventory {
    pub items: BTreeMap<String, ShownItem>,
    pub gold: i64,
    /// Whether the server's said yet.
    pub known: bool,
}

/// A bag in a bag slot, and the carried slots it holds: `bag:from` up to but not `bag:to`.
#[derive(Debug, Clone, PartialEq)]
pub struct Bag {
    pub place: String,
    pub from: usize,
    pub to: usize,
}

impl Inventory {
    /// Takes in what the server said.
    pub fn hear(&mut self, message: &ServerMessage) {
        if let ServerMessage::Inventory(m) = message {
            self.items = m.items.iter().map(|i| (i.at.clone(), i.clone())).collect();
            self.gold = m.gold;
            self.known = true;
        }
    }

    /// The item at a place, if there's one.
    pub fn at(&self, place: &str) -> Option<&ShownItem> {
        self.items.get(place)
    }

    /// The bags in your bag slots, in order, and how many carried slots there are in all.
    pub fn bags(&self) -> (Vec<Bag>, usize) {
        let mut bags = Vec::new();
        let mut next = BACKPACK_SLOTS;
        for k in 0..BAG_SLOTS {
            let place = format!("bags:{k}");
            let Some(item) = self.at(&place) else {
                continue;
            };
            let slots = item.slots.max(0) as usize;
            bags.push(Bag {
                place,
                from: next,
                to: next + slots,
            });
            next += slots;
        }
        (bags, next)
    }

    /// Where a quick move sends what's at `from`: worn things and bags in bag slots to the first
    /// empty carried slot (not one of the bag's own), a carried bag to the first empty bag slot,
    /// and things you can wear to the first empty slot they fit, or else the first they fit.
    pub fn quick_move(&self, from: &str) -> Option<String> {
        let item = self.at(from)?;
        if is_equipment(from) || from.starts_with("bags:") {
            let (bags, slots) = self.bags();
            let own = bags.iter().find(|b| b.place == from);
            return (0..slots)
                .filter(|i| !own.is_some_and(|b| (b.from..b.to).contains(i)))
                .map(|i| format!("bag:{i}"))
                .find(|place| self.at(place).is_none());
        }
        if item.slots > 0 {
            return (0..BAG_SLOTS)
                .map(|k| format!("bags:{k}"))
                .find(|place| self.at(place).is_none());
        }
        let fits = wear_slots(&item.slot);
        fits.iter()
            .find(|s| self.at(s).is_none())
            .or(fits.first())
            .map(|s| s.to_string())
    }

    /// The first empty carried slot, for half a stack split off.
    pub fn empty_slot(&self) -> Option<String> {
        let (_, slots) = self.bags();
        (0..slots)
            .map(|i| format!("bag:{i}"))
            .find(|place| self.at(place).is_none())
    }

    /// The first item you carry that's used as `ability`, and how many of it you carry in all.
    pub fn of_use(&self, ability: &str) -> Option<(&ShownItem, i64)> {
        let first = self.at(self.carrying_use(ability)?)?;
        let count = self
            .items
            .iter()
            .filter(|(at, item)| at.starts_with("bag:") && item.r#use == ability)
            .map(|(_, item)| item.count.max(1))
            .sum();
        Some((first, count))
    }

    /// The carried slot of the first item you carry that's used as `ability`, an item's use as a
    /// bar holds it.
    pub fn carrying_use(&self, ability: &str) -> Option<&str> {
        self.items
            .iter()
            .filter(|(at, _)| at.starts_with("bag:"))
            .filter(|(_, item)| item.r#use == ability)
            .min_by_key(|(at, _)| {
                at.trim_start_matches("bag:")
                    .parse::<usize>()
                    .unwrap_or(usize::MAX)
            })
            .map(|(at, _)| at.as_str())
    }

    /// What it costs to repair everything you wear and carry, in copper.
    pub fn repair_cost(&self) -> i64 {
        self.items.values().map(|i| i.repair_cost).sum()
    }
}

/// Whether a bar slot's id is an item's use, which is used from your bags.
pub fn is_item_use(id: &str) -> bool {
    id.starts_with("item:")
}

/// Whether a place is an equipment slot.
pub fn is_equipment(place: &str) -> bool {
    !place.starts_with("bag:") && !place.starts_with("bags:")
}

/// The equipment slots an item worn as `slot` can go in, best first.
pub fn wear_slots(slot: &str) -> Vec<&'static str> {
    match slot {
        "finger" => vec!["finger1", "finger2"],
        "trinket" => vec!["trinket1", "trinket2"],
        "oneHand" => vec!["mainHand", "offHand"],
        "twoHand" => vec!["mainHand"],
        _ => EQUIPMENT_SLOTS.iter().copied().filter(|s| *s == slot).collect(),
    }
}

/// An equipment slot's or wearing slot's name.
pub fn slot_name(slot: &str) -> &str {
    match slot {
        "head" => "Head",
        "neck" => "Neck",
        "shoulders" => "Shoulders",
        "back" => "Back",
        "chest" => "Chest",
        "wrists" => "Wrists",
        "hands" => "Hands",
        "waist" => "Waist",
        "legs" => "Legs",
        "feet" => "Feet",
        "finger" | "finger1" | "finger2" => "Finger",
        "trinket" | "trinket1" | "trinket2" => "Trinket",
        "oneHand" => "One-Hand",
        "mainHand" => "Main Hand",
        "offHand" => "Off Hand",
        "twoHand" => "Two-Hand",
        other => other,
    }
}

fn stat_name(key: &str) -> &str {
    match key {
        "primary" => "Wearer's Primary",
        "strength" => "Strength",
        "agility" => "Agility",
        "intellect" => "Intellect",
        "stamina" => "Stamina",
        "critRating" => "Critical Strike",
        "hasteRating" => "Haste",
        "masteryRating" => "Mastery",
        "versatilityRating" => "Versatility",
        "leechRating" => "Leech",
        "avoidanceRating" => "Avoidance",
        "speedRating" => "Speed",
        "spellPower" => "Spell Power",
        "armor" => "Armor",
        other => other,
    }
}

const PRIMARY: [&str; 6] = [
    "primary",
    "strength",
    "agility",
    "intellect",
    "stamina",
    "spellPower",
];

fn weapon_name(kind: &str) -> String {
    match kind {
        "greatsword" => "Two-Handed Sword".into(),
        "greataxe" => "Two-Handed Axe".into(),
        "maul" => "Two-Handed Mace".into(),
        "fist" => "Fist Weapon".into(),
        "orb" => "Held In Off Hand".into(),
        other => title(other),
    }
}

fn enchant_on(slot: &str) -> &str {
    match slot {
        "chest" => "chest armor",
        "back" => "cloak",
        "wrists" => "bracers",
        "hands" => "gloves",
        "feet" => "boots",
        "weapon" => "weapon",
        "twoHand" => "two-handed weapon",
        "ranged" => "bow, crossbow or gun",
        "shield" => "shield",
        other => other,
    }
}

fn title(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Stats as words: `+5 Stamina and +3 Haste`.
pub fn stat_words(stats: &BTreeMap<String, f64>) -> String {
    let words: Vec<String> = stats
        .iter()
        .filter(|(_, n)| **n != 0.0)
        .map(|(key, n)| format!("+{} {}", n.round(), stat_name(key)))
        .collect();
    match words.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// How a tooltip line shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    /// Something you can't: too low a level, a broken item.
    Bad,
    Rating,
    Use,
    Flavor,
    Money,
}

/// A tooltip line: words at its left, maybe at its right, and how it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub left: String,
    pub right: String,
    pub look: Look,
    /// Muted words just after left, as what a stat would be for the class's other
    /// specializations.
    pub aside: String,
}

/// What an item's tooltip says, under its name, for a character at `level`.
pub fn item_lines(item: &ShownItem, level: i64) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut add = |left: String, right: String, look: Look| {
        lines.push(Line {
            left,
            right,
            look,
            aside: String::new(),
        })
    };
    if item.lost {
        add(
            "The world no longer has what this was.".into(),
            String::new(),
            Look::Flavor,
        );
        return lines;
    }
    let kind_line = match item.kind.as_str() {
        "tool" => "Tool",
        "consumable" => "Consumable",
        "quest" => "Quest Item",
        "material" => "Material",
        "recipe" => "Recipe",
        "junk" => "Junk",
        _ => "",
    };
    if !kind_line.is_empty() {
        add(kind_line.into(), String::new(), Look::Plain);
    }
    if item.slots > 0 {
        add(format!("{} Slot Bag", item.slots), String::new(), Look::Plain);
    }
    if !item.slot.is_empty() {
        let kind = if !item.weapon_type.is_empty() {
            weapon_name(&item.weapon_type)
        } else {
            title(&item.armor_type)
        };
        let kind = if item.weapon_type == "orb" && item.slot == "offHand" {
            String::new()
        } else {
            kind
        };
        add(slot_name(&item.slot).into(), kind, Look::Plain);
    }
    let [min, max] = item.damage;
    if max > 0.0 {
        let speed = if item.speed > 0.0 {
            format!("Speed {:.2}", item.speed)
        } else {
            String::new()
        };
        add(
            format!("{} - {} Damage", min.round(), max.round()),
            speed,
            Look::Plain,
        );
        if item.speed > 0.0 {
            add(
                format!("({:.1} damage per second)", (min + max) / 2.0 / item.speed),
                String::new(),
                Look::Plain,
            );
        }
    }
    if item.armor != 0.0 {
        add(
            format!("{} Armor", item.armor.round()),
            String::new(),
            Look::Plain,
        );
    }
    let stats: Vec<_> = item
        .stats
        .iter()
        .filter(|(k, n)| *k != "armor" && **n != 0.0)
        .collect();
    let mut follows = String::new();
    for (key, n) in stats.iter().filter(|(k, _)| PRIMARY.contains(&k.as_str())) {
        let left = format!("+{} {}", n.round(), stat_name(key));
        if **key == item.follows_as && item.following > 0.0 && !item.other_primaries.is_empty() {
            follows = left.clone();
        }
        add(left, String::new(), Look::Plain);
    }
    for (key, n) in stats.iter().filter(|(k, _)| !PRIMARY.contains(&k.as_str())) {
        add(
            format!("+{} {}", n.round(), stat_name(key)),
            String::new(),
            Look::Rating,
        );
    }
    if let Some(e) = &item.enchanted {
        add(
            format!("Enchanted: {}", stat_words(&e.stats)),
            String::new(),
            Look::Use,
        );
    }
    if item.starts_quest {
        add("This item begins a quest".into(), String::new(), Look::Use);
    }
    if item.readable {
        add("Use: Read it.".into(), String::new(), Look::Use);
    }
    if let Some(e) = &item.enchant {
        add(
            format!(
                "Use: Enchants the {} you wear with {}, replacing its enchant.",
                enchant_on(&e.slot),
                stat_words(&e.stats)
            ),
            String::new(),
            Look::Use,
        );
    }
    if !item.r#use.is_empty() || item.makes {
        let what = if item.use_text.is_empty() {
            "does something."
        } else {
            &item.use_text
        };
        add(format!("Use: {what}"), String::new(), Look::Use);
    }
    if let Some(t) = &item.teaches {
        add(
            format!("Use: Teaches you how to make {}.", t.name),
            String::new(),
            Look::Use,
        );
        if t.known {
            add("Already known".into(), String::new(), Look::Bad);
        } else {
            let look = if t.ready { Look::Plain } else { Look::Bad };
            add(
                format!("Requires {} ({})", t.profession, t.skill),
                String::new(),
                look,
            );
        }
    }
    if let Some(p) = &item.requires_profession {
        let look = if p.ready { Look::Plain } else { Look::Bad };
        add(format!("Requires {} ({})", p.name, p.skill), String::new(), look);
    }
    if let Some(s) = &item.requires_standing {
        let look = if s.ready { Look::Plain } else { Look::Bad };
        add(format!("Requires {}", s.text), String::new(), look);
    }
    let [left, most] = item.durability;
    if most > 0 {
        let look = if left > 0 { Look::Plain } else { Look::Bad };
        add(format!("Durability {left} / {most}"), String::new(), look);
    }
    let used = !item.slot.is_empty() || !item.r#use.is_empty() || item.makes || item.enchant.is_some();
    if used && item.required_level > 1 {
        let look = if item.required_level > level {
            Look::Bad
        } else {
            Look::Plain
        };
        add(
            format!("Requires Level {}", item.required_level),
            String::new(),
            look,
        );
    }
    if item.item_level > 0 && (!item.slot.is_empty() || item.item_level > 1) {
        add(
            format!("Item Level {}", item.item_level),
            String::new(),
            Look::Plain,
        );
    }
    if !item.description.is_empty() {
        add(format!("\"{}\"", item.description), String::new(), Look::Flavor);
    }
    if item.sell_price > 0 {
        add(
            format!(
                "Sells for {}",
                crate::mail::coin_words(item.sell_price * item.count.max(1))
            ),
            String::new(),
            Look::Money,
        );
    }
    if !follows.is_empty() {
        // What it'd give the class's other specializations, as it follows the wearer's.
        let others: Vec<String> = item
            .other_primaries
            .iter()
            .map(|o| format!("{} {}", item.following.round(), stat_name(o)))
            .collect();
        if let Some(line) = lines.iter_mut().find(|l| l.left == follows) {
            line.aside = format!("({})", others.join(", "));
        }
    }
    lines
}

/// How worn an item is: broken at no durability left, worn under a quarter, or neither.
pub fn wear_of(item: &ShownItem) -> &'static str {
    let [left, most] = item.durability;
    if most <= 0 {
        ""
    } else if left <= 0 {
        "broken"
    } else if left * 4 < most {
        "worn"
    } else {
        ""
    }
}

/// An item's quality's color, as tooltips and slots show it.
/// What a broken item's drawn in.
pub const BROKEN: egui::Color32 = egui::Color32::from_rgb(0xe0, 0x50, 0x40);

/// The colours `item`'s icon is drawn in: red when it's broken, else its own, else white, or grey
/// for a poor item.
pub fn icon_tint(item: &ShownItem) -> crate::icons::Tint {
    if wear_of(item) == "broken" {
        return BROKEN.into();
    }
    crate::icons::Tint::of(&item.icon_colors).unwrap_or_else(|| match item.quality.as_str() {
        "poor" => quality_color("poor").into(),
        _ => egui::Color32::WHITE.into(),
    })
}

pub fn quality_color(quality: &str) -> egui::Color32 {
    match quality {
        "poor" => egui::Color32::from_rgb(0x9d, 0x9d, 0x9d),
        "uncommon" => egui::Color32::from_rgb(0x1e, 0xff, 0x00),
        "rare" => egui::Color32::from_rgb(0x00, 0x70, 0xdd),
        "epic" => egui::Color32::from_rgb(0xa3, 0x35, 0xee),
        "legendary" => egui::Color32::from_rgb(0xff, 0x80, 0x00),
        _ => egui::Color32::from_rgb(0xff, 0xff, 0xff),
    }
}
