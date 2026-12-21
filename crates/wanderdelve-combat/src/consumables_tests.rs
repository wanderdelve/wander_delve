//! consumables_test.go's tests of using items. Eating moves you to stop, and what cooking makes,
//! come with the server and professions.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_rules::combat::Class;
use wanderdelve_rules::items::{Entry, Item, Library};

use crate::bags::Bags;
use crate::bags_tests::in_a_fight;
use crate::harness::{Fight, frost};

/// The stock items, with a scroll for the chest and a robe for it to go on.
fn pantry_library() -> Library {
    let mut l = Library::default();
    l.add_others(crate::bags_tests::stock_items());
    let it = |v| serde_json::from_value::<Item>(v).unwrap();
    l.add_items(
        "test",
        vec![
            it(
                json!({"id": "robe0001", "name": "Robe", "quality": "common", "itemLevel": 5, "slot": "chest", "armorType": "cloth"}),
            ),
            it(
                json!({"id": "scrl0001", "name": "Scroll of Vigor", "quality": "common", "itemLevel": 5, "enchant": {"slot": "chest", "stats": {"stamina": 10}}}),
            ),
        ],
    );
    l
}

/// A class with what every class has and what the items carry.
fn pantry_class(v: Value, lib: &Library) -> Arc<Class> {
    let mut c: Class = serde_json::from_value(v).expect("a class");
    c.with_builtins();
    let carried = wanderdelve_world::items::item_classes(lib);
    c.with_items(&carried.iter().collect::<Vec<_>>());
    Arc::new(c)
}

/// A frost mage at a level with `count` of each item given in its backpack, in order from bag:0.
fn pantry(level: i64, count: i64, give: &[&str]) -> (Fight, i64) {
    pantry_as(frost(), level, count, give)
}

fn pantry_as(class: Value, level: i64, count: i64, give: &[&str]) -> (Fight, i64) {
    let lib = pantry_library();
    let class = pantry_class(class, &lib);
    let mut f = Fight::new();
    f.cm.set_items(Arc::new(lib));
    f.cm.set_bags(1, Bags::default());
    let p = f.enter(1, Some(class), level);
    f.tick();
    f.roomy(p);
    for id in give {
        let e = Entry {
            item: id.to_string(),
            ..Entry::default()
        };
        f.cm.give(p, &e, count).unwrap();
    }
    f.heard(p, &[]);
    (f, p)
}

fn count_at(f: &Fight, p: i64, place: &str) -> i64 {
    f.cm.bags(p).at(place).map_or(0, |e| e.counted())
}

fn errors_to(f: &mut Fight, p: i64) -> Vec<String> {
    f.heard(p, &["log"])
        .into_iter()
        .filter(|m| m["kind"] == "error")
        .map(|m| m["text"].as_str().unwrap().to_string())
        .collect()
}

fn set_health(f: &mut Fight, p: i64, n: f64) {
    f.cm.get_mut(p).unwrap().health = n;
}

#[test]
fn a_potion_heals_is_used_up_and_shares_a_cooldown() {
    let (mut f, p) = pantry(
        12,
        2,
        &[
            "stock-gameplay:large-health-potion",
            "stock-gameplay:small-health-potion",
        ],
    );
    set_health(&mut f, p, 10.0);
    f.set_dice(0.0); // every roll the lowest, which would crit anything that can
    f.cm.use_item(p, "bag:0", 0);
    f.tick();
    assert_eq!(f.health(p) - 10.0, 130.0, "the potion's least without a crit");
    assert_eq!(count_at(&f, p, "bag:0"), 1);
    assert!(f.heard(p, &["cooldown"]).len() >= 2, "the cooldowns weren't told");
    let was = f.health(p);
    f.cm.use_item(p, "bag:1", 0); // another potion shares the cooldown
    f.cm.use_item(p, "bag:0", 0);
    f.tick();
    assert_eq!(f.health(p), was);
    assert_eq!((count_at(&f, p, "bag:0"), count_at(&f, p, "bag:1")), (1, 2));
    assert_eq!(f.heard(p, &["refused"]).len(), 2);
}

#[test]
fn food_is_eaten_and_heals_over_time() {
    let (mut f, p) = pantry(1, 1, &["stock-gameplay:oat-cake"]);
    set_health(&mut f, p, 1.0);
    f.cm.use_item(p, "bag:0", 0);
    assert_eq!(count_at(&f, p, "bag:0"), 0, "the oat cake wasn't eaten");
    let used = f.heard(p, &["used"]);
    assert_eq!(used.len(), 1);
    assert_eq!(
        (&used[0]["class"], &used[0]["ability"]),
        (
            &json!("items/stock-gameplay:oat-cake"),
            &json!("item:stock-gameplay:oat-cake")
        )
    );
    f.tick();
    assert!(f.holds(p, "item:stock-gameplay:oat-cake#eating", p), "not eating");
    f.pass(10.01);
    assert!(
        f.health(p) - 1.0 >= 40.0,
        "healed {} in 10 s of eating",
        f.health(p) - 1.0
    );
}

#[test]
fn drink_gives_mana_and_only_to_those_with_it() {
    let (mut f, p) = pantry(1, 1, &["stock-gameplay:well-water"]);
    f.set_resource(p, "mana", 0.0);
    f.cm.use_item(p, "bag:0", 0);
    f.pass(20.01);
    assert!(
        f.resource(p, "mana") >= 400.0,
        "mana after drinking = {}",
        f.resource(p, "mana")
    );

    let mut rager = frost();
    rager["resources"] = json!([{"key": "rage", "kind": "rage"}]);
    let (mut f, w) = pantry_as(rager, 10, 1, &["stock-gameplay:well-water"]);
    f.cm.use_item(w, "bag:0", 0);
    assert_eq!(count_at(&f, w, "bag:0"), 1, "drank for mana it hasn't got");
    assert_eq!(errors_to(&mut f, w), ["You have no mana."]);
}

#[test]
fn you_cant_eat_in_combat_or_use_whats_above_your_level() {
    let (mut f, p) = pantry(
        1,
        1,
        &["stock-gameplay:oat-cake", "stock-gameplay:strong-health-potion"],
    );
    in_a_fight(&mut f, p);
    f.cm.use_item(p, "bag:0", 0);
    assert_eq!(count_at(&f, p, "bag:0"), 1, "ate in combat");
    assert!(!f.holds(p, "item:stock-gameplay:oat-cake#eating", p));
    f.cm.use_item(p, "bag:1", 0);
    assert_eq!(count_at(&f, p, "bag:1"), 1);
    assert_eq!(
        errors_to(&mut f, p),
        ["You need to be level 18 to use Strong Health Potion."]
    );
}

#[test]
fn an_item_on_a_bar_uses_one_from_the_backpack() {
    let (mut f, p) = pantry(12, 1, &[]);
    set_health(&mut f, p, 10.0);
    let potion = "item:stock-gameplay:large-health-potion";
    f.cm.use_carried(p, potion, 0);
    f.tick();
    assert_eq!(f.health(p), 10.0, "went off with no potion");
    let refused = f.heard(p, &["refused"]);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["why"], "you have none");
    let e = Entry {
        item: "stock-gameplay:large-health-potion".into(),
        ..Entry::default()
    };
    f.cm.give(p, &e, 2).unwrap();
    f.cm.use_carried(p, potion, 0);
    f.tick();
    assert!(f.health(p) > 10.0);
    assert_eq!(count_at(&f, p, "bag:0"), 1);
}

#[test]
fn what_isnt_usable_or_isnt_there_says_so() {
    let (mut f, p) = pantry(5, 1, &["test/robe0001"]);
    f.cm.use_item(p, "bag:0", 0);
    f.cm.use_item(p, "bag:5", 0);
    f.cm.use_item(p, "chest", 0);
    assert_eq!(
        errors_to(&mut f, p),
        [
            "You can't use that.",
            "There's nothing there.",
            "There's nothing there."
        ]
    );
}

#[test]
fn usable_items_say_what_they_do() {
    let (f, p) = pantry(1, 1, &[]);
    let e = Entry {
        item: "stock-gameplay:oat-cake".into(),
        ..Entry::default()
    };
    let s = f.cm.shown_item(p, "bag:0", &e);
    assert_eq!(
        (s.r#use.as_str(), s.consumed, s.required_level),
        ("item:stock-gameplay:oat-cake", true, 1)
    );
    assert!(!s.use_text.is_empty());
}

#[test]
fn a_scroll_enchants_what_you_wear_and_is_used_up() {
    let (mut f, p) = pantry(5, 1, &["test/scrl0001", "test/robe0001"]);
    f.cm.use_item(p, "bag:0", 0);
    assert_eq!(
        errors_to(&mut f, p),
        ["You aren't wearing anything Scroll of Vigor works on."]
    );
    f.cm.move_item(p, "bag:1", "chest", 0);
    let before = f.cm.get(p).unwrap().max_health;
    f.cm.use_item(p, "bag:0", 0);
    let b = f.cm.bags(p);
    assert_eq!(b.worn["chest"].enchant, "test/scrl0001");
    assert_eq!(count_at(&f, p, "bag:0"), 0, "the scroll wasn't used up");
    assert!(
        f.cm.get(p).unwrap().max_health > before,
        "the enchant doesn't count"
    );
}
