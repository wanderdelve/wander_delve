use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{InventoryFromServer, ServerMessage, ShownItem};

use crate::items::{Inventory, Line, Look, item_lines, stat_words, wear_of, wear_slots};

fn item(at: &str, name: &str) -> ShownItem {
    ShownItem {
        at: at.into(),
        name: name.into(),
        ..Default::default()
    }
}

fn inventory(items: Vec<ShownItem>) -> Inventory {
    let mut inv = Inventory::default();
    inv.hear(&ServerMessage::Inventory(InventoryFromServer {
        items,
        gold: 123,
    }));
    inv
}

fn left(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|l| l.left.as_str()).collect()
}

#[test]
fn bags_add_their_slots_after_the_backpacks() {
    let bag = |at: &str, slots| ShownItem {
        slots,
        ..item(at, "Pouch")
    };
    let inv = inventory(vec![bag("bags:0", 6), bag("bags:2", 8)]);
    let (bags, slots) = inv.bags();
    assert_eq!(slots, 34);
    assert_eq!((bags[0].from, bags[0].to), (20, 26));
    assert_eq!(
        (bags[1].place.as_str(), bags[1].from, bags[1].to),
        ("bags:2", 26, 34)
    );
    assert_eq!(inv.gold, 123);
}

#[test]
fn a_quick_move_wears_takes_off_or_bags_it() {
    let ring = |at: &str| ShownItem {
        slot: "finger".into(),
        ..item(at, "Ring")
    };
    let inv = inventory(vec![ring("bag:0"), ring("finger1"), item("bag:1", "Rock")]);
    assert_eq!(inv.quick_move("bag:0").as_deref(), Some("finger2"));
    assert_eq!(inv.quick_move("finger1").as_deref(), Some("bag:2"));
    assert_eq!(inv.quick_move("bag:1"), None, "a rock goes nowhere");
    assert_eq!(inv.empty_slot().as_deref(), Some("bag:2"));
    assert_eq!(wear_slots("twoHand"), ["mainHand"]);
    assert_eq!(wear_slots("chest"), ["chest"]);
    assert!(wear_slots("").is_empty());
}

#[test]
fn a_weapons_tooltip_says_its_slot_damage_stats_and_worth() {
    let sword = ShownItem {
        slot: "twoHand".into(),
        weapon_type: "greatsword".into(),
        damage: [10.0, 20.0],
        speed: 3.0,
        stats: BTreeMap::from([("strength".into(), 5.0), ("hasteRating".into(), 3.0)]),
        durability: [0, 40],
        required_level: 5,
        item_level: 8,
        sell_price: 150,
        count: 1,
        ..item("bag:0", "Big Sword")
    };
    let lines = item_lines(&sword, 3);
    assert_eq!(
        left(&lines),
        [
            "Two-Hand",
            "10 - 20 Damage",
            "(5.0 damage per second)",
            "+5 Strength",
            "+3 Haste",
            "Durability 0 / 40",
            "Requires Level 5",
            "Item Level 8",
            "Sells for 1s 50c",
        ]
    );
    assert_eq!(lines[0].right, "Two-Handed Sword");
    assert_eq!(lines[1].right, "Speed 3.00");
    assert_eq!(lines[4].look, Look::Rating);
    assert_eq!(lines[5].look, Look::Bad, "broken");
    assert_eq!(lines[6].look, Look::Bad, "too low a level");
    assert_eq!(wear_of(&sword), "broken");
}

#[test]
fn a_primary_that_follows_the_wearer_says_what_it_gives_the_other_specializations() {
    let vest = ShownItem {
        slot: "chest".into(),
        stats: BTreeMap::from([("agility".into(), 255.0), ("stamina".into(), 90.0)]),
        following: 255.0,
        follows_as: "agility".into(),
        other_primaries: vec!["intellect".into()],
        count: 1,
        ..item("bag:0", "Hide Vest")
    };
    let lines = item_lines(&vest, 60);
    let agility = lines
        .iter()
        .find(|l| l.left == "+255 Agility")
        .expect("its agility");
    assert_eq!(agility.aside, "(255 Intellect)");
    assert!(
        lines
            .iter()
            .filter(|l| l.left != "+255 Agility")
            .all(|l| l.aside.is_empty())
    );
    let alone = ShownItem {
        other_primaries: Vec::new(),
        ..vest
    };
    assert!(
        item_lines(&alone, 60).iter().all(|l| l.aside.is_empty()),
        "one stat for the class"
    );
}

#[test]
fn a_potions_tooltip_says_what_using_it_does() {
    let potion = ShownItem {
        kind: "consumable".into(),
        r#use: "minor-healing".into(),
        use_text: "Restores 80 health.".into(),
        description: "Tastes of moss.".into(),
        count: 3,
        sell_price: 5,
        ..item("bag:0", "Minor Healing Potion")
    };
    assert_eq!(
        left(&item_lines(&potion, 1)),
        [
            "Consumable",
            "Use: Restores 80 health.",
            "\"Tastes of moss.\"",
            "Sells for 15c"
        ]
    );
    let lost = ShownItem { lost: true, ..potion };
    assert_eq!(
        left(&item_lines(&lost, 1)),
        ["The world no longer has what this was."]
    );
    let stats = BTreeMap::from([
        ("stamina".into(), 5.0),
        ("critRating".into(), 2.0),
        ("agility".into(), 1.0),
    ]);
    assert_eq!(
        stat_words(&stats),
        "+1 Agility, +2 Critical Strike and +5 Stamina"
    );
}

#[test]
fn an_item_on_a_bar_is_used_from_the_first_slot_carrying_it() {
    let potion = |at: &str| ShownItem {
        r#use: "item:stock-gameplay:health-potion".into(),
        ..item(at, "Health Potion")
    };
    let inv = inventory(vec![potion("bag:12"), potion("bag:3"), potion("head")]);
    assert_eq!(
        inv.carrying_use("item:stock-gameplay:health-potion"),
        Some("bag:3")
    );
    assert_eq!(inv.carrying_use("item:stock-gameplay:oat-cake"), None);
    let (first, count) = inv.of_use("item:stock-gameplay:health-potion").unwrap();
    assert_eq!(
        (first.at.as_str(), count),
        ("bag:3", 2),
        "what you wear isn't counted"
    );
    assert!(inv.of_use("item:stock-gameplay:oat-cake").is_none());
    assert!(crate::items::is_item_use("item:stock-gameplay:oat-cake"));
    assert!(!crate::items::is_item_use("fireball"));
}

#[test]
fn an_icon_is_drawn_in_its_own_colours_or_white_or_grey_for_junk_and_red_when_broken() {
    use crate::icons::Tint;
    use egui::Color32;
    let shown = |quality: &str, colors: &[&str]| ShownItem {
        quality: quality.into(),
        icon_colors: colors.iter().map(|c| c.to_string()).collect(),
        ..ShownItem::default()
    };
    assert_eq!(
        crate::items::icon_tint(&shown("common", &[])),
        Tint::from(Color32::WHITE)
    );
    assert_eq!(
        crate::items::icon_tint(&shown("poor", &[])),
        Tint::from(crate::items::quality_color("poor"))
    );
    let copper = Color32::from_rgb(0xc8, 0x75, 0x33);
    assert_eq!(
        crate::items::icon_tint(&shown("poor", &["#c87533"])),
        Tint::from(copper)
    );
    let broken = ShownItem {
        durability: [0, 40],
        ..shown("rare", &["#c87533"])
    };
    assert_eq!(crate::items::icon_tint(&broken), Tint::from(crate::items::BROKEN));
}
