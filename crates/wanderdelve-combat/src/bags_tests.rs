//! bags_test.go's, bagslots_test.go's and bagsort_test.go's tests of bags, and gear_test.go's of
//! wearing what's in them. Giving by command (/give) is the server's, so these give directly.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_rules::combat::Class;
use wanderdelve_rules::items::{
    ARMOR_TYPES, Entry, Item, LOST, Library, OFF_HANDS, ONE_HANDED, Rolled, TWO_HANDED, Template,
};

use crate::bags::{BACKPACK_SLOTS, BAG_SLOTS, Bag, Bags};
use crate::harness::{Fight, class_of};
use crate::{Held, StatusKey};

fn item(v: Value) -> Item {
    serde_json::from_value(v).expect("an item")
}

/// gearWorld's items: things to wear and carry, and a template to roll a sword from.
fn gear_library() -> Library {
    let mut l = Library::default();
    l.add_items(
        "test",
        vec![
            item(
                json!({"id": "helm0001", "name": "Leather Cap", "quality": "common", "itemLevel": 25, "slot": "head", "armorType": "leather"}),
            ),
            item(
                json!({"id": "plat0001", "name": "Plate Chest", "quality": "common", "itemLevel": 25, "slot": "chest", "armorType": "plate"}),
            ),
            item(
                json!({"id": "swrd0001", "name": "Sword", "quality": "common", "itemLevel": 25, "slot": "oneHand", "weaponType": "sword"}),
            ),
            item(
                json!({"id": "gswd0001", "name": "Greatsword", "quality": "common", "itemLevel": 25, "slot": "twoHand", "weaponType": "greatsword"}),
            ),
            item(
                json!({"id": "shld0001", "name": "Shield", "quality": "common", "itemLevel": 25, "slot": "offHand", "weaponType": "shield"}),
            ),
            item(json!({"id": "ring0001", "name": "Old Ring", "quality": "epic", "itemLevel": 300, "slot": "finger"})),
            item(
                json!({"id": "tank0001", "name": "Stout Tunic", "quality": "uncommon", "itemLevel": 60, "slot": "chest", "armorType": "leather", "stats": {"stamina": 40, "strength": 7}}),
            ),
            item(json!({"id": "pelt0001", "name": "Pelt", "quality": "poor", "itemLevel": 5, "stack": 5})),
            item(
                json!({"id": "sack0006", "name": "Small Sack", "quality": "common", "itemLevel": 25, "slots": 6, "price": 100}),
            ),
            item(json!({"id": "sack0010", "name": "Big Sack", "quality": "common", "itemLevel": 50, "slots": 10})),
        ],
    );
    l.add_templates(
        "test",
        vec![Template {
            id: "tswd0001".into(),
            names: vec!["Militia Sword".into()],
            slot: "oneHand".into(),
            weapon_type: "sword".into(),
            levels: [1, 10],
            qualities: BTreeMap::from([("common".to_string(), 1.0)]),
            stats: BTreeMap::from([("primary".to_string(), 1.0)]),
            ..Template::default()
        }],
    );
    l
}

/// A class that wears leather, plate from level 40, and holds swords and shields.
fn warrior_class() -> Arc<Class> {
    class_of(json!({
        "id": "wrrr0001", "name": "Warrior", "primaryStats": ["strength"],
        "resources": [{"key": "rage", "kind": "rage"}],
        "armor": [{"type": "leather", "level": 1}, {"type": "plate", "level": 40}],
        "weapons": ["sword", "greatsword"], "offhands": ["shield", "sword"],
    }))
}

/// A level 10 warrior entering with what was kept for it.
fn warrior(kept: Bags) -> (Fight, i64) {
    warrior_in(gear_library(), kept, 10)
}

fn warrior_in(lib: Library, kept: Bags, level: i64) -> (Fight, i64) {
    let mut f = Fight::new();
    f.cm.set_items(Arc::new(lib));
    f.cm.set_bags(1, kept);
    let p = f.enter(1, Some(warrior_class()), level);
    (f, p)
}

fn written(id: &str) -> Option<Entry> {
    Some(Entry {
        item: id.into(),
        ..Entry::default()
    })
}

fn stack(id: &str, count: i64) -> Option<Entry> {
    Some(Entry {
        item: id.into(),
        count,
        ..Entry::default()
    })
}

/// Bags with these things in the backpack's first slots.
fn carrying(list: Vec<Option<Entry>>) -> Bags {
    let mut b = Bags::default();
    for (i, e) in list.into_iter().enumerate() {
        b.backpack[i] = e;
    }
    b
}

/// Bags with these worn.
fn wearing(list: &[(&str, &str)]) -> Bags {
    let mut b = Bags::default();
    for (slot, id) in list {
        b.worn.insert(slot.to_string(), written(id).unwrap());
    }
    b
}

/// What a player is shown it has now: what's where, by place, with how many, and its gold.
fn inventory(f: &mut Fight, p: i64) -> (BTreeMap<String, String>, i64) {
    f.cm.send_bags(p);
    let got = f.heard(p, &["inventory"]);
    let last = got.last().expect("an inventory");
    let mut out = BTreeMap::new();
    for it in last["items"].as_array().unwrap() {
        let mut name = it["name"].as_str().unwrap().to_string();
        let n = it["count"].as_i64().unwrap();
        if n > 1 {
            name += &format!(" x{n}");
        }
        out.insert(it["at"].as_str().unwrap().to_string(), name);
    }
    (out, last["gold"].as_i64().unwrap())
}

fn at<'a>(got: &'a BTreeMap<String, String>, place: &str) -> &'a str {
    got.get(place).map_or("", String::as_str)
}

/// The last thing in its log, as "kind: text".
fn last_log(f: &mut Fight, p: i64) -> String {
    let got = f.heard(p, &["log"]);
    let m = got.last().expect("something in the log");
    format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap())
}

fn move_item(f: &mut Fight, p: i64, from: &str, to: &str) {
    f.cm.move_item(p, from, to, 0);
}

fn give(f: &mut Fight, p: i64, id: &str, count: i64) -> Result<(), String> {
    let e = Entry {
        item: f.cm.loot.items.item_id(id).to_string(),
        ..Entry::default()
    };
    f.cm.give(p, &e, count)
}

fn look(f: &Fight, p: i64) -> Value {
    f.cm.get(p).unwrap().fighter.as_ref().unwrap().look.clone()
}

fn max_health(f: &Fight, p: i64) -> f64 {
    f.cm.get(p).unwrap().max_health
}

fn weapon_speeds(f: &Fight, p: i64) -> (f64, f64) {
    let u = f.cm.get(p).unwrap();
    (u.base.weapon.speed, u.base.offhand.speed)
}

fn worn_count(f: &Fight, p: i64) -> usize {
    f.cm.get(p).unwrap().fighter.as_ref().unwrap().gear.len()
}

fn armor(f: &Fight, p: i64) -> f64 {
    crate::gear::geared(f.cm.get(p).unwrap()).other("armor")
}

/// Puts p in a fight: a dummy out of the way has just been hit by it.
pub(crate) fn in_a_fight(f: &mut Fight, p: i64) {
    f.cm.add_dummy(-99, "elsewhere", [0.0, 0.0, 0.0]);
    let now = f.now();
    f.cm.get_mut(-99)
        .unwrap()
        .mob
        .as_mut()
        .unwrap()
        .hit_by
        .insert(p, now);
    f.cm.faces(p, -99);
}

#[test]
fn giving_fills_stacks_then_slots() {
    let (mut f, p) = warrior(Bags::default());
    give(&mut f, p, "pelt0001", 7).unwrap();
    let (got, _) = inventory(&mut f, p);
    assert_eq!((at(&got, "bag:0"), at(&got, "bag:1")), ("Pelt x5", "Pelt x2"));
    give(&mut f, p, "pelt0001", 4).unwrap();
    let (got, _) = inventory(&mut f, p);
    assert_eq!((at(&got, "bag:1"), at(&got, "bag:2")), ("Pelt x5", "Pelt"));
    f.cm.add_gold(p, 250);
    assert_eq!(inventory(&mut f, p).1, 250);
    // A full backpack takes none of what won't fit.
    give(&mut f, p, "helm0001", 17).unwrap();
    give(&mut f, p, "pelt0001", 4).unwrap();
    assert_eq!(
        give(&mut f, p, "helm0001", 1),
        Err("Your bags are full.".to_string())
    );
    let b = f.cm.bags(p);
    assert_eq!(b.backpack.len(), BACKPACK_SLOTS);
    assert_eq!(b.backpack[0].as_ref().unwrap().count, 5);
    assert!(b.backpack[15].is_some() && b.gold == 250);
    assert_eq!(f.cm.state.carried, 5, "each change is kept");
}

#[test]
fn wearing_gear() {
    let (mut f, p) = warrior(carrying(vec![
        written("helm0001"),
        written("swrd0001"),
        written("shld0001"),
        written("gswd0001"),
        written("plat0001"),
        written("ring0001"),
    ]));
    let (got, _) = inventory(&mut f, p);
    assert_eq!(
        (at(&got, "bag:0"), at(&got, "bag:3")),
        ("Leather Cap", "Greatsword")
    );
    move_item(&mut f, p, "bag:0", "head");
    move_item(&mut f, p, "bag:1", "mainHand");
    move_item(&mut f, p, "bag:2", "offHand");
    let (got, _) = inventory(&mut f, p);
    assert_eq!(
        (
            at(&got, "head"),
            at(&got, "mainHand"),
            at(&got, "offHand"),
            at(&got, "bag:0")
        ),
        ("Leather Cap", "Sword", "Shield", "")
    );
    // A two-handed weapon takes the main hand's place, and the off hand goes to the backpack.
    move_item(&mut f, p, "bag:3", "mainHand");
    let (got, _) = inventory(&mut f, p);
    assert_eq!(
        (
            at(&got, "mainHand"),
            at(&got, "bag:3"),
            at(&got, "offHand"),
            at(&got, "bag:0")
        ),
        ("Greatsword", "Sword", "", "Shield")
    );
    // And an off hand takes a two-handed weapon off.
    move_item(&mut f, p, "bag:0", "offHand");
    let (got, _) = inventory(&mut f, p);
    assert_eq!(
        (at(&got, "offHand"), at(&got, "mainHand"), at(&got, "bag:0")),
        ("Shield", "", "Greatsword")
    );
    for (from, to, want) in [
        ("bag:4", "chest", "error: You can't wear plate armor."),
        (
            "bag:5",
            "finger1",
            "error: You need to be level 55 to wear Old Ring.",
        ),
        ("bag:3", "head", "error: Sword doesn't go there."),
        ("bag:9", "head", "error: There's nothing there."),
        ("bag:3", "nowhere", "error: That can't go there."),
        // The cap can't swap into the sword's place.
        ("head", "bag:3", "error: Sword can't go where Leather Cap was."),
    ] {
        move_item(&mut f, p, from, to);
        assert_eq!(last_log(&mut f, p), want, "{from} to {to}");
    }
    // Taking it off, and destroying it.
    move_item(&mut f, p, "head", "bag:9");
    f.cm.destroy_item(p, "bag:9");
    let (got, _) = inventory(&mut f, p);
    assert_eq!((at(&got, "head"), at(&got, "bag:9")), ("", ""));
}

#[test]
fn stacks_move_and_split() {
    let (mut f, p) = warrior(carrying(vec![stack("pelt0001", 4), stack("pelt0001", 3)]));
    move_item(&mut f, p, "bag:1", "bag:0");
    let (got, _) = inventory(&mut f, p);
    assert_eq!((at(&got, "bag:0"), at(&got, "bag:1")), ("Pelt x5", "Pelt x2"));
    f.cm.move_item(p, "bag:0", "bag:5", 2);
    let (got, _) = inventory(&mut f, p);
    assert_eq!((at(&got, "bag:0"), at(&got, "bag:5")), ("Pelt x3", "Pelt x2"));
    f.cm.move_item(p, "bag:0", "head", 1);
    assert_eq!(
        last_log(&mut f, p),
        "error: Split a stack into an empty backpack slot."
    );
}

#[test]
fn rolled_and_lost_items() {
    let rolled = Entry {
        rolled: Some(Rolled {
            template: "tswd0001".into(),
            item_level: 50,
            quality: "uncommon".into(),
            stats: vec!["strength".into()],
            ..Rolled::default()
        }),
        ..Entry::default()
    };
    let (mut f, p) = warrior(carrying(vec![Some(rolled), written("gone0001")]));
    f.cm.send_bags(p);
    let got = f.heard(p, &["inventory"]);
    let shown = got.last().unwrap()["items"].as_array().unwrap().clone();
    let (sword, lost) = (&shown[0], &shown[1]);
    assert_eq!(sword["name"], "Militia Sword");
    assert!(sword["stats"]["strength"].as_f64().unwrap() > 0.0 && sword["damage"][1].as_f64().unwrap() > 0.0);
    assert_eq!((&lost["name"], &lost["lost"]), (&json!(LOST), &json!(true)));
    move_item(&mut f, p, "bag:0", "mainHand");
    assert_eq!(at(&inventory(&mut f, p).0, "mainHand"), "Militia Sword");
}

#[test]
fn worn_gear_counts() {
    let (mut f, p) = warrior(carrying(vec![
        written("tank0001"),
        written("swrd0001"),
        written("swrd0001"),
        written("gswd0001"),
        written("shld0001"),
    ]));
    let base = max_health(&f, p);
    assert_eq!(weapon_speeds(&f, p).0, 0.0);
    assert_eq!(look(&f, p)["weapon"], "none");

    // Stamina raises its most health and its health in step, and armor and stats count.
    f.cm.get_mut(p).unwrap().health = base / 2.0;
    f.heard(p, &[]);
    move_item(&mut f, p, "bag:0", "chest");
    let most = max_health(&f, p);
    assert!(most > base, "most {most}, was {base}");
    assert_eq!(f.cm.get(p).unwrap().health, most / 2.0);
    let told = f.heard(p, &["health"]);
    assert_eq!(told.last().unwrap()["maxHealth"].as_f64().unwrap(), most);
    assert!(armor(&f, p) > 0.0);

    // A weapon swings and shows, one in the off hand swings as one, and a two-hander takes both.
    move_item(&mut f, p, "bag:1", "mainHand");
    move_item(&mut f, p, "bag:2", "offHand");
    let (main, off) = weapon_speeds(&f, p);
    assert!(main > 0.0 && off > 0.0, "speeds {main} {off}");
    assert_eq!(
        (&look(&f, p)["weapon"], &look(&f, p)["offhand"]),
        (&json!("sword"), &json!("sword"))
    );
    assert!(
        !f.heard(p, &["gear"]).is_empty(),
        "nobody was told of the new weapons"
    );
    move_item(&mut f, p, "bag:3", "mainHand");
    assert_eq!(weapon_speeds(&f, p).1, 0.0);
    assert_eq!(
        (&look(&f, p)["weapon"], &look(&f, p)["offhand"]),
        (&json!("greatsword"), &json!("none"))
    );

    // Taking it off takes it all away.
    move_item(&mut f, p, "chest", "bag:6");
    assert_eq!((max_health(&f, p), armor(&f, p)), (base, 0.0));
    f.cm.destroy_item(p, "mainHand");
    assert_eq!(weapon_speeds(&f, p).0, 0.0);
    assert_eq!(look(&f, p)["weapon"], "none");
}

#[test]
fn entering_counts_what_it_wears() {
    let (f, p) = warrior(wearing(&[
        ("chest", "tank0001"),
        ("mainHand", "swrd0001"),
        ("finger1", "ring0001"), // too high a level for it
        ("head", "gone0001"),    // the world has no such thing
    ]));
    let u = f.cm.get(p).unwrap();
    let plain = u.fighter.as_ref().unwrap().stats.max_health;
    assert_eq!(worn_count(&f, p), 2);
    assert!(u.max_health > plain && u.health == u.max_health);
    assert_eq!(look(&f, p)["weapon"], "sword");
}

#[test]
fn only_whats_held_changes_in_combat() {
    let mut kept = wearing(&[("chest", "tank0001")]);
    kept.backpack[0] = written("helm0001");
    kept.backpack[1] = written("swrd0001");
    kept.backpack[2] = written("pelt0001");
    let (mut f, p) = warrior(kept);
    in_a_fight(&mut f, p);
    assert!(f.cm.in_combat(p, f.now()));
    for (from, to) in [("bag:0", "head"), ("chest", "bag:9")] {
        move_item(&mut f, p, from, to);
        assert_eq!(last_log(&mut f, p), "error: You can't change that in combat.");
    }
    f.cm.destroy_item(p, "chest");
    assert_eq!(last_log(&mut f, p), "error: You can't change that in combat.");
    move_item(&mut f, p, "bag:1", "mainHand");
    move_item(&mut f, p, "bag:2", "bag:8");
    let (got, _) = inventory(&mut f, p);
    assert_eq!(
        (
            at(&got, "mainHand"),
            at(&got, "bag:8"),
            at(&got, "chest"),
            at(&got, "head")
        ),
        ("Sword", "Pelt", "Stout Tunic", "")
    );
}

#[test]
fn the_dead_change_nothing_they_wear() {
    let (mut f, p) = warrior(carrying(vec![written("helm0001")]));
    f.cm.restore_death(
        p,
        Some(&crate::death::KeptDeath {
            state: "dead".into(),
            died_at: f.now(),
            corpse: None,
        }),
        f.now(),
    );
    move_item(&mut f, p, "bag:0", "head");
    assert_eq!(
        last_log(&mut f, p),
        "error: You can't change what you wear while you're dead."
    );
}

#[test]
fn a_gear_status_widens_what_you_can_wear() {
    let (mut f, p) = warrior(carrying(vec![written("plat0001")]));
    move_item(&mut f, p, "bag:0", "chest");
    assert_eq!(last_log(&mut f, p), "error: You can't wear plate armor.");
    let def =
        serde_json::from_value(json!({"id": "plate", "effects": [{"type": "gear", "allows": ["plate"]}]}))
            .unwrap();
    let key = StatusKey::new("plate", p);
    let now = f.now();
    f.cm.add_status(p, key.clone(), Held::new(Arc::new(def), "", None, now), now);
    move_item(&mut f, p, "bag:0", "chest");
    assert_eq!(worn_count(&f, p), 1);
    assert!(armor(&f, p) > 0.0);
    f.cm.remove_status(p, &key);
    assert_eq!((worn_count(&f, p), armor(&f, p)), (0, 0.0));
}

#[test]
fn a_bag_in_a_bag_slot_adds_its_slots() {
    let (mut f, p) = warrior(carrying(vec![written("sack0006")]));
    move_item(&mut f, p, "bag:0", "bags:0");
    let (got, _) = inventory(&mut f, p);
    assert_eq!((at(&got, "bags:0"), at(&got, "bag:0")), ("Small Sack", ""));
    give(&mut f, p, "helm0001", 26).unwrap();
    assert_eq!(at(&inventory(&mut f, p).0, "bag:25"), "Leather Cap");
    assert_eq!(
        give(&mut f, p, "helm0001", 1),
        Err("Your bags are full.".to_string())
    );
    let b = f.cm.bags(p);
    let bag = b.bags[0].as_ref().unwrap();
    assert_eq!(b.bags.len(), BAG_SLOTS);
    assert_eq!((bag.item.item.as_str(), bag.slots.len()), ("test/sack0006", 6));
    assert!(bag.slots[5].is_some());
}

#[test]
fn only_a_bag_goes_in_a_bag_slot() {
    let (mut f, p) = warrior(carrying(vec![written("helm0001")]));
    move_item(&mut f, p, "bag:0", "bags:1");
    assert_eq!(last_log(&mut f, p), "error: Only a bag can go there.");
    move_item(&mut f, p, "head", "bags:1");
    assert_eq!(last_log(&mut f, p), "error: There's nothing there.");
}

#[test]
fn a_bag_has_to_be_empty_to_come_out_and_cant_go_inside_itself() {
    let (mut f, p) = warrior(carrying(vec![written("sack0006"), written("helm0001")]));
    move_item(&mut f, p, "bag:0", "bags:0");
    move_item(&mut f, p, "bag:1", "bag:22");
    move_item(&mut f, p, "bags:0", "bag:5");
    assert_eq!(last_log(&mut f, p), "error: Empty the bag first.");
    f.cm.destroy_item(p, "bags:0");
    assert_eq!(last_log(&mut f, p), "error: Empty the bag first.");
    move_item(&mut f, p, "bag:22", "bag:1");
    move_item(&mut f, p, "bags:0", "bag:20");
    assert_eq!(last_log(&mut f, p), "error: A bag can't go inside itself.");
    move_item(&mut f, p, "bags:0", "head");
    assert_eq!(last_log(&mut f, p), "error: A bag can't be worn.");
    move_item(&mut f, p, "bags:0", "bag:5");
    let (got, _) = inventory(&mut f, p);
    assert_eq!((at(&got, "bag:5"), at(&got, "bags:0")), ("Small Sack", ""));
}

#[test]
fn a_bag_comes_out_into_a_later_bag() {
    let (mut f, p) = warrior(carrying(vec![written("sack0006"), written("sack0010")]));
    move_item(&mut f, p, "bag:0", "bags:0");
    move_item(&mut f, p, "bag:1", "bags:1");
    // bag:27 is the big sack's second slot, and the 21st once the small one's out.
    move_item(&mut f, p, "bags:0", "bag:27");
    let b = f.cm.bags(p);
    assert!(b.bags[0].is_none());
    assert_eq!(
        b.bags[1].as_ref().unwrap().slots[1].as_ref().unwrap().item,
        "test/sack0006"
    );
    let (got, _) = inventory(&mut f, p);
    assert_eq!(at(&got, "bag:21"), "Small Sack");
    // Bag slots swap.
    move_item(&mut f, p, "bags:1", "bags:3");
    assert!(f.cm.bags(p).bags[3].is_some());
}

#[test]
fn a_bigger_bag_swaps_in_taking_whats_in_the_old_one() {
    let (mut f, p) = warrior(carrying(vec![
        written("sack0006"),
        written("helm0001"),
        written("sack0010"),
    ]));
    move_item(&mut f, p, "bag:0", "bags:0");
    move_item(&mut f, p, "bag:1", "bag:22");
    move_item(&mut f, p, "bag:2", "bags:0");
    let (got, _) = inventory(&mut f, p);
    assert_eq!(
        (at(&got, "bags:0"), at(&got, "bag:2"), at(&got, "bag:22")),
        ("Big Sack", "Small Sack", "Leather Cap")
    );
    // Seven things won't fit back in the small one: 19 fill the backpack, 6 more go in the bag.
    give(&mut f, p, "helm0001", 25).unwrap();
    move_item(&mut f, p, "bag:2", "bags:0");
    assert_eq!(
        last_log(&mut f, p),
        "error: Small Sack is too small for what's in your bag."
    );
}

#[test]
fn bags_come_back_as_they_were_kept() {
    let cap = written("helm0001");
    let mut kept = Bags::default();
    kept.bags[1] = Some(Bag {
        item: written("sack0006").unwrap(),
        slots: vec![None, cap.clone(), None, None, None, None, None, cap],
    });
    let (mut f, p) = warrior(kept);
    let (got, _) = inventory(&mut f, p);
    // Its 8th slot is past what the bag holds now, so what was there moves to the first free slot.
    assert_eq!(
        (at(&got, "bags:1"), at(&got, "bag:21"), at(&got, "bag:0")),
        ("Small Sack", "Leather Cap", "Leather Cap")
    );
}

#[test]
fn sorting_bags_joins_stacks_and_orders_by_kind_quality_and_level() {
    let mut kept = Bags::default();
    kept.backpack[0] = stack("pelt0001", 2);
    kept.backpack[3] = written("helm0001");
    kept.backpack[5] = stack("pelt0001", 4);
    kept.backpack[7] = written("ring0001");
    let (mut f, p) = warrior(kept);
    f.cm.state.carried = 0;
    f.cm.sort_bags(p);
    let b = f.cm.bags(p);
    let got: Vec<String> = b.backpack[..5]
        .iter()
        .map(|e| {
            e.as_ref().map_or("-".to_string(), |e| {
                format!("{}x{}", e.item.trim_start_matches("test/"), e.counted())
            })
        })
        .collect();
    assert_eq!(got, ["ring0001x1", "helm0001x1", "pelt0001x5", "pelt0001x1", "-"]);
    assert_eq!(f.cm.state.carried, 1, "sorting is one change");
    f.cm.send_bags(p);
    let inv = f.heard(p, &["inventory"]);
    let kinds: BTreeMap<String, Value> = inv[0]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|it| (it["at"].as_str().unwrap().to_string(), it["kind"].clone()))
        .collect();
    assert_eq!(
        (&kinds["bag:0"], &kinds["bag:2"]),
        (&json!("gear"), &json!("junk"))
    );
}

#[test]
fn kind_of_goes_by_the_worlds_quests_and_recipes() {
    let mut f = Fight::new();
    f.cm.loot.quest_items.insert("idol".into());
    f.cm.loot
        .materials
        .extend(["ore".to_string(), "potion".to_string()]);
    for (id, it, want) in [
        ("idol", json!({"quality": "poor"}), "quest"),
        ("idol", json!({"kind": "junk"}), "junk"),
        ("sack", json!({"slots": 8, "kind": "sack"}), "bag"),
        ("rag", json!({"quality": "poor"}), "junk"),
        ("pick", json!({"gatherTool": {}}), "tool"),
        ("helm", json!({"slot": "head"}), "gear"),
        ("plans", json!({"teaches": "smithing/blade"}), "recipe"),
        ("potion", json!({"use": "heal"}), "consumable"),
        ("ore", json!({"quality": "common"}), "material"),
        ("trinket", json!({"quality": "common"}), "other"),
    ] {
        let e = written(id).unwrap();
        assert_eq!(f.cm.kind_of(&item(it), &e), want, "{id}");
    }
}

/// The stock items, as a World sees them: `stock-gameplay:<id>`.
pub(crate) fn stock_items() -> Vec<Item> {
    let p = wanderdelve_source::Package::read(
        &wanderdelve_source::testing::stock_folder().join("stock-gameplay"),
    )
    .unwrap();
    p.records
        .of("items")
        .map(|(id, r)| {
            let mut it: Item = serde_json::from_value(serde_json::Value::Object(r.clone())).unwrap();
            it.id = format!("stock-gameplay:{id}");
            it
        })
        .collect()
}

/// gearWorld with the stock items.
fn starter_library() -> Library {
    let mut l = gear_library();
    l.add_others(stock_items());
    l
}

fn starter(class: Option<Arc<Class>>, kept: Bags) -> (Fight, i64) {
    let mut f = Fight::new();
    f.cm.set_items(Arc::new(starter_library()));
    f.cm.set_bags(1, kept);
    let build = Default::default();
    f.cm.give_starting(1, class.as_deref(), &build, 1);
    let p = f.enter(1, class, 1);
    (f, p)
}

#[test]
fn starting_gear_comes_once() {
    let (mut f, p) = starter(Some(warrior_class()), Bags::default());
    let (got, _) = inventory(&mut f, p);
    let want: BTreeMap<String, String> = [
        ("chest", "Trainee's Leather Vest"),
        ("legs", "Trainee's Leather Breeches"),
        ("feet", "Trainee's Leather Boots"),
        ("mainHand", "Trainee's Sword"),
        ("offHand", "Trainee's Shield"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    assert_eq!(got, want);
    // Worn from the start.
    assert!(weapon_speeds(&f, p).0 > 0.0 && armor(&f, p) > 0.0);
    assert_eq!(
        (&look(&f, p)["weapon"], &look(&f, p)["offhand"]),
        (&json!("sword"), &json!("shield"))
    );
    let kept = f.cm.bags(p);
    assert!(kept.starting_given);
    assert_eq!(kept.worn["chest"].item, "stock-gameplay:trainee-leather-chest");

    // Destroying it doesn't bring it back.
    let gone = Bags {
        starting_given: true,
        ..Bags::default()
    };
    let (f, p) = starter(Some(warrior_class()), gone);
    assert!(f.cm.bags(p).worn.is_empty());
}

#[test]
fn starting_gear_fits_around_what_it_has() {
    let (mut f, p) = starter(
        Some(warrior_class()),
        wearing(&[("chest", "tank0001"), ("offHand", "shld0001")]),
    );
    let (got, _) = inventory(&mut f, p);
    assert_eq!(
        (
            at(&got, "chest"),
            at(&got, "bag:0"),
            at(&got, "offHand"),
            at(&got, "bag:1"),
            at(&got, "legs")
        ),
        (
            "Stout Tunic",
            "Trainee's Leather Vest",
            "Shield",
            "Trainee's Shield",
            "Trainee's Leather Breeches"
        )
    );
}

#[test]
fn a_character_with_no_class_waits_for_its_starting_gear() {
    let (f, p) = starter(None, Bags::default());
    let b = f.cm.bags(p);
    assert!(!b.starting_given && b.empty());
}

#[test]
fn theres_a_trainee_item_for_every_armor_and_held_type() {
    let stock: BTreeMap<String, Item> = stock_items().into_iter().map(|it| (it.id.clone(), it)).collect();
    for armor in ARMOR_TYPES {
        for part in ["chest", "legs", "feet"] {
            let it = &stock[&format!("stock-gameplay:trainee-{armor}-{part}")];
            assert_eq!((it.slot.as_str(), it.armor_type.as_str()), (part, *armor));
        }
    }
    for kind in ONE_HANDED.iter().chain(TWO_HANDED).chain(OFF_HANDS) {
        if *kind == "none" {
            continue;
        }
        let it = stock.get(&format!("stock-gameplay:trainee-{kind}")).expect(kind);
        assert_eq!(it.weapon_type, *kind);
        assert_eq!(
            TWO_HANDED.contains(kind),
            it.slot == "twoHand",
            "{kind} fits {}",
            it.slot
        );
    }
    let trainee = stock
        .keys()
        .filter(|id| id.starts_with("stock-gameplay:trainee-"))
        .count();
    assert_eq!(trainee, 28);
}

#[test]
fn worn_gear_shows_on_the_character() {
    let (mut f, p) = starter(Some(warrior_class()), Bags::default());
    let armor = look(&f, p)["armor"].clone();
    assert_eq!(armor.as_object().unwrap().len(), 3);
    assert_eq!(
        (&armor["chest"]["type"], &armor["chest"]["colors"][0]),
        (&json!("leather"), &json!("#6b4a2e"))
    );
    f.heard(p, &[]);
    move_item(&mut f, p, "chest", "bag:5");
    let got = f.heard(p, &["gear"]);
    assert_eq!(got.len(), 1);
    assert!(got[0]["look"]["armor"].get("chest").is_none());
}

#[test]
fn a_wearer_primary_stat_becomes_the_wearers_own() {
    let mut lib = gear_library();
    lib.add_items(
        "test",
        vec![item(
            json!({"id": "wear0001", "name": "Shifting Wrap", "quality": "rare", "itemLevel": 25, "stats": {"primary": 4}}),
        )],
    );
    let (f, p) = warrior_in(lib, Bags::default(), 10);
    let shown = f.cm.shown_item(p, "bag:0", &written("wear0001").unwrap());
    assert_eq!(shown.stats.get("strength"), Some(&4.0));
    assert!(!shown.stats.contains_key("primary"));
}

#[test]
fn a_caster_weapon_shows_spell_power_and_no_damage() {
    let mut lib = gear_library();
    lib.add_items(
        "test",
        vec![
            item(
                json!({"id": "wand0001", "name": "Ash Wand", "quality": "uncommon", "itemLevel": 50, "slot": "mainHand", "weaponType": "wand", "caster": true}),
            ),
            item(
                json!({"id": "wand0002", "name": "Odd Wand", "quality": "uncommon", "itemLevel": 50, "slot": "mainHand", "weaponType": "wand", "caster": true, "stats": {"intellect": 2}}),
            ),
        ],
    );
    let (f, p) = warrior_in(lib, Bags::default(), 10);
    let shown = f.cm.shown_item(p, "bag:0", &written("wand0001").unwrap());
    assert!(shown.stats["spellPower"] > 0.0);
    assert_eq!((shown.damage, shown.speed), ([0.0, 0.0], 0.0));
    let other = f.cm.shown_item(p, "bag:0", &written("wand0002").unwrap());
    assert_eq!(
        (other.stats["intellect"], other.stats["spellPower"]),
        (2.0, shown.stats["spellPower"])
    );
    assert!(
        !f.cm
            .loot
            .items
            .item("wand0002")
            .unwrap()
            .stats
            .contains_key("spellPower")
    );
}

#[test]
fn what_needs_a_skill_or_standing_waits_for_it() {
    let mut lib = gear_library();
    lib.add_items(
        "test",
        vec![
            item(
                json!({"id": "glov0001", "name": "Smithing Gloves", "quality": "common", "itemLevel": 5, "slot": "hands", "requiresProfession": {"profession": "smithing", "skill": 50}}),
            ),
            item(
                json!({"id": "cape0001", "name": "Guard Cape", "quality": "common", "itemLevel": 5, "slot": "back", "requiresStanding": {"faction": "guard", "standing": "honored"}}),
            ),
        ],
    );
    let (mut f, p) = warrior_in(lib, carrying(vec![written("glov0001"), written("cape0001")]), 10);
    move_item(&mut f, p, "bag:0", "hands");
    assert_eq!(
        last_log(&mut f, p),
        "error: You need 50 smithing to wear Smithing Gloves."
    );
    move_item(&mut f, p, "bag:1", "back");
    assert_eq!(
        last_log(&mut f, p),
        "error: You need to be Honored with guard to wear Guard Cape."
    );
    let shown = f.cm.shown_item(p, "bag:0", &written("glov0001").unwrap());
    assert!(!shown.requires_profession.unwrap().ready);
}

#[test]
fn an_item_is_shown_with_its_icon_and_the_colours_it_is_drawn_in() {
    let mut lib = gear_library();
    lib.add_items(
        "test",
        vec![
            item(json!({"id": "ore00001", "name": "Copper Ore", "quality": "common", "itemLevel": 5, "icon": "ore", "iconColors": ["#c87533", "#8a4f22"]})),
            item(json!({"id": "ore00002", "name": "Tin Ore", "quality": "common", "itemLevel": 5, "icon": "ore"})),
        ],
    );
    let (f, p) = warrior_in(lib, Bags::default(), 10);
    let copper = f.cm.shown_item(p, "bag:0", &written("ore00001").unwrap());
    assert_eq!(
        (copper.icon.as_str(), copper.icon_colors.as_slice()),
        ("ore", &["#c87533".to_string(), "#8a4f22".to_string()][..])
    );
    let tin = f.cm.shown_item(p, "bag:0", &written("ore00002").unwrap());
    assert!(
        tin.icon_colors.is_empty(),
        "the usual colour, the client's to pick"
    );
}

/// A template for gear at levels 1 to 20 in a slot, of an armor or weapon type.
fn template(id: &str, slot: &str, armor: &str, weapon: &str) -> Template {
    Template {
        id: id.into(),
        names: vec![format!("Rolled {id}")],
        slot: slot.into(),
        armor_type: armor.into(),
        weapon_type: weapon.into(),
        levels: [1, 20],
        qualities: BTreeMap::from([("common".to_string(), 1.0)]),
        stats: BTreeMap::from([("primary".to_string(), 1.0)]),
        ..Template::default()
    }
}

#[test]
fn a_suit_dresses_each_slot_in_the_class_s_armor_and_weapons_keeping_what_s_better() {
    let mut lib = gear_library();
    lib.add_templates(
        "test",
        vec![
            template("headlthr", "head", "leather", ""),
            template("headplat", "head", "plate", ""),
            template("chstlthr", "chest", "leather", ""),
            template("ringring", "finger", "", ""),
            template("swrdswrd", "oneHand", "", "sword"),
            template("gswdgswd", "twoHand", "", "greatsword"),
            template("shldshld", "offHand", "", "shield"),
        ],
    );
    let kept = wearing(&[("head", "helm0001"), ("finger1", "ring0001")]);
    let (mut f, p) = warrior_in(lib, kept, 10);
    let suit = f.cm.give_suit(p, 10).unwrap();
    let mut worn: BTreeMap<&str, &str> = suit
        .worn
        .iter()
        .map(|(place, name, _)| (place.as_str(), name.as_str()))
        .collect();
    let sword = worn.remove("mainHand");
    assert!(
        matches!(sword, Some("Militia Sword" | "Rolled swrdswrd")),
        "a sword of either sword template: {sword:?}"
    );
    assert_eq!(
        worn,
        BTreeMap::from([
            ("head", "Rolled headlthr"),
            ("chest", "Rolled chstlthr"),
            ("finger1", "Old Ring"),
            ("finger2", "Rolled ringring"),
            ("offHand", "Rolled shldshld"),
        ]),
        "leather at 10, a sword and shield, and the better ring kept"
    );
    assert!(suit.unfit.is_empty());
    let (has, _) = inventory(&mut f, p);
    assert!(
        has.values().any(|v| v.contains("Leather Cap")),
        "what it took off is in the bags: {has:?}"
    );
}

#[test]
fn a_suit_with_a_two_hander_takes_off_what_was_in_the_off_hand() {
    let mut lib = gear_library();
    lib.add_templates("test", vec![template("gswdgswd", "twoHand", "", "greatsword")]);
    let mut f = Fight::new();
    f.cm.set_items(Arc::new(lib));
    f.cm.set_bags(1, wearing(&[("mainHand", "swrd0001"), ("offHand", "shld0001")]));
    let great = class_of(json!({
        "id": "grtw0001", "name": "Greatswordsman", "primaryStats": ["strength"],
        "armor": [{"type": "plate", "level": 1}], "weapons": ["greatsword"],
    }));
    let p = f.enter(1, Some(great), 10);
    let suit = f.cm.give_suit(p, 10).unwrap();
    let places: Vec<&str> = suit.worn.iter().map(|(place, _, _)| place.as_str()).collect();
    assert_eq!(places, ["mainHand"], "{suit:?}");
    let (has, _) = inventory(&mut f, p);
    for old in ["Sword", "Shield"] {
        assert!(
            has.values().any(|v| v.contains(old)),
            "{old} in the bags: {has:?}"
        );
    }
}

/// Gear's primary becomes the stat the wearer's specialization uses, and its item says what it
/// would be for the class's others.
#[test]
fn gear_gives_the_primary_stat_of_the_wearers_specialization() {
    let mut lib = gear_library();
    lib.add_items(
        "test",
        vec![item(
            json!({"id": "hide0001", "name": "Hide Vest", "quality": "uncommon", "itemLevel": 20, "slot": "chest", "armorType": "leather", "stats": {"primary": 30, "stamina": 20}}),
        )],
    );
    let druid = class_of(json!({
        "id": "drui0001", "name": "Druid", "primaryStats": ["agility", "intellect"],
        "armor": [{"type": "leather", "level": 1}],
        "specializations": [{"id": "fang", "name": "Fang"}, {"id": "life", "name": "Life", "primaryStat": "intellect"}]
    }));
    let mut f = Fight::new();
    f.cm.set_items(Arc::new(lib));
    let p = f.enter(1, Some(druid), 20);
    give(&mut f, p, "hide0001", 1).unwrap();
    move_item(&mut f, p, "bag:0", "chest");
    let build = |spec: &str| wanderdelve_rules::combat::Build {
        specialization: spec.into(),
        ..Default::default()
    };
    let now = f.now();
    f.cm.apply_build(p, &build("life"), now);
    let worn = f.cm.bags(p).worn["chest"].clone();
    let shown = f.cm.shown_item(p, "chest", &worn);
    assert_eq!(shown.stats.get("intellect"), Some(&30.0), "{:?}", shown.stats);
    assert_eq!((shown.follows_as.as_str(), shown.following), ("intellect", 30.0));
    assert_eq!(shown.other_primaries, ["agility"]);
    let intellect = f.cm.stats_of(p, None, now).intellect;
    f.cm.apply_build(p, &build("fang"), now);
    let shown = f.cm.shown_item(p, "chest", &worn);
    assert_eq!(shown.stats.get("agility"), Some(&30.0), "{:?}", shown.stats);
    assert_eq!(shown.other_primaries, ["intellect"]);
    assert_eq!(
        f.cm.stats_of(p, None, now).intellect,
        intellect - 30.0,
        "switching took it off intellect"
    );
}
