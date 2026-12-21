//! loot_test.go's tests of bodies' loot, and lootables_test.go's of lootable placed objects. A
//! party's shared bags, quest items and a character made again come with parties, quests and the
//! server.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;
use wanderdelve_rules::items::{Entry, Item, Library, Template};
use wanderdelve_world::{
    Creature, DropFrom, FixedLoot, Loot, LootBand, LootItem, LootPool, LootTable, Lootable, ProfessionDrop,
};

use crate::bags::Bags;
use crate::harness::{Fight, class_of, frost, goblin};
use crate::loot::{Holder, LOOT_REACH_FT, LootBag, gold_drop, junk_ids};

const MEAN: i64 = -2;
const CALM: i64 = -3;

fn item(id: &str, name: &str, quality: &str) -> Item {
    Item {
        id: id.into(),
        name: name.into(),
        quality: quality.into(),
        ..Item::default()
    }
}

/// A stand-in for the stock items: two pieces of junk, a sword, and a tunic to roll.
fn stock_library() -> Library {
    let mut l = Library::default();
    l.add_others(vec![
        item("stock-gameplay:junk-bone-shard", "Bone Shard", "poor"),
        item("stock-gameplay:junk-cracked-skull", "Cracked Skull", "poor"),
        item("stock-gameplay:trainee-sword", "Trainee Sword", "common"),
    ]);
    l.add_other_templates(vec![Template {
        id: "stock-gameplay:tunic".into(),
        names: vec!["Tunic".into()],
        slot: "chest".into(),
        levels: [1, 60],
        qualities: BTreeMap::from([("common".to_string(), 1.0)]),
        stats: BTreeMap::from([("stamina".to_string(), 1.0)]),
        ..Template::default()
    }]);
    l
}

/// lootFight: xpFight with the stock items, and the player beside the goblin.
fn loot_fight() -> (Fight, i64) {
    let mut f = Fight::goblins_alone(0.99, goblin("gobl0001", "Goblin", "hostile"));
    let p = f.enter(1, Some(class_of(frost())), 1);
    f.pass(0.1);
    f.cm.set_items(Arc::new(stock_library()));
    let at = f.at(MEAN);
    f.cm.get_mut(p).unwrap().body.at = at;
    f.heard(p, &[]);
    (f, p)
}

/// kill: brings the goblin back if it's dead, on p's table, and has p kill it.
fn kill(f: &mut Fight, p: i64) {
    let now = f.now();
    if f.cm.get(MEAN).unwrap().body.dead {
        f.cm.come_back(MEAN);
        f.cm.add_threat(MEAN, Some(p), 1.0, now);
    }
    f.cm.harm(Some(p), MEAN, 1e6, &mut Default::default(), None, now);
}

fn change_creature(f: &mut Fight, m: i64, change: impl FnOnce(&mut Creature)) {
    let d = f.cm.get_mut(m).unwrap().mob.as_mut().unwrap();
    let mut c = (**d.creature.as_ref().unwrap()).clone();
    change(&mut c);
    d.creature = Some(Arc::new(c));
}

fn bag(f: &Fight, m: i64, p: i64) -> Option<LootBag> {
    f.cm.bag_of(&Holder::Body(m), p).cloned()
}

fn errors_heard(f: &mut Fight, p: i64) -> String {
    f.heard(p, &["log"])
        .iter()
        .filter(|m| m["kind"] == "error")
        .map(|m| m["text"].as_str().unwrap().to_string())
        .collect::<Vec<_>>()
        .join("|")
}

#[test]
fn gold_drop_grows_with_level() {
    assert_eq!(gold_drop(1, 1.0, 0.5), 3);
    let (low, high) = (gold_drop(20, 1.0, 0.0), gold_drop(20, 1.0, 1.0));
    assert!(
        low < high && low >= 80 && high <= 170,
        "level 20 runs from {low} to {high}"
    );
    assert_eq!(gold_drop(20, 0.0, 1.0), 0);
}

#[test]
fn a_body_holds_gold_junk_and_gear_and_you_take_them_all() {
    let (mut f, p) = loot_fight();
    f.set_dice(0.04); // under both default chances
    kill(&mut f, p);
    let got = f.heard(p, &["lootable"]);
    assert!(
        got.len() == 1 && got[0]["id"] == MEAN && got[0]["has"] == true,
        "lootable = {got:?}"
    );
    f.cm.open_loot(p, MEAN, "");
    let shown = f.heard(p, &["loot"]);
    assert!(
        shown.len() == 1
            && shown[0]["gold"].as_i64().unwrap() > 0
            && shown[0]["items"].as_array().unwrap().len() == 2,
        "loot = {shown:?}"
    );
    let first = &shown[0]["items"][0];
    assert!(
        first["at"] == "loot:0" && first["quality"] == "poor",
        "first item = {first:?}"
    );
    f.cm.take_loot(p, MEAN, "", "all");
    let c = f.cm.bags(p);
    assert!(
        c.gold > 0 && c.used() == 2,
        "gold {}, carrying {}",
        c.gold,
        c.used()
    );
    let got = f.heard(p, &["lootable"]);
    assert!(got.len() == 1 && got[0]["has"] == false, "lootable = {got:?}");
}

#[test]
fn a_written_loot_table_decides_the_drops() {
    let (mut f, p) = loot_fight();
    change_creature(&mut f, MEAN, |c| {
        c.loot = Some(Loot {
            gold: Some(0.0),
            items: vec![
                LootItem {
                    item: "stock-gameplay:junk-bone-shard".into(),
                    chance: 1.0,
                },
                LootItem {
                    item: "no-such-item".into(),
                    chance: 1.0,
                },
                LootItem {
                    item: "stock-gameplay:junk-cracked-skull".into(),
                    chance: 0.0,
                },
            ],
            ..Loot::default()
        });
    });
    f.set_dice(0.5);
    kill(&mut f, p);
    let b = bag(&f, MEAN, p).expect("a bag");
    assert!(
        b.gold == 0
            && b.items.len() == 1
            && b.items[0].as_ref().unwrap().item == "stock-gameplay:junk-bone-shard",
        "bag = {b:?}"
    );
}

#[test]
fn each_killer_has_its_own_bag() {
    let (mut f, p) = loot_fight();
    let other = f.enter(2, Some(class_of(frost())), 1);
    f.set_dice(0.5);
    let groups = f.cm.kill_groups(MEAN, &[p, other]);
    f.cm.drop_loot(MEAN, &groups);
    assert!(
        bag(&f, MEAN, p).is_some() && bag(&f, MEAN, other).is_some(),
        "bags = {:?}",
        f.cm.get(MEAN).unwrap().mob.as_ref().unwrap().loot
    );
    let at = f.at(MEAN);
    f.cm.get_mut(other).unwrap().body.at = at;
    f.cm.take_loot(other, MEAN, "", "gold");
    assert!(
        f.cm.bags(other).gold != 0 && f.cm.bags(p).gold == 0 && bag(&f, MEAN, p).unwrap().gold != 0,
        "gold: {} and {}",
        f.cm.bags(other).gold,
        f.cm.bags(p).gold
    );
}

#[test]
fn loot_at_the_level_cap() {
    let (mut f, p) = loot_fight();
    f.cm.get_mut(p).unwrap().fighter.as_mut().unwrap().level = wanderdelve_rules::combat::MAX_LEVEL;
    kill(&mut f, p);
    assert!(bag(&f, MEAN, p).is_some(), "no loot at the cap");
}

#[test]
fn looting_needs_reach_and_life() {
    let (mut f, p) = loot_fight();
    f.set_dice(0.5);
    kill(&mut f, p);
    f.heard(p, &[]);
    f.cm.get_mut(p).unwrap().body.at[0] += LOOT_REACH_FT + 1.0;
    f.cm.open_loot(p, MEAN, "");
    let got = errors_heard(&mut f, p);
    assert!(got.contains("too far"), "errors = {got:?}");
    f.cm.open_loot(p, 999999, "");
    let got = errors_heard(&mut f, p);
    assert!(got.contains("nothing to loot"), "errors = {got:?}");
    f.cm.get_mut(p).unwrap().body.at[0] -= LOOT_REACH_FT + 1.0;
    f.cm.set_health(p, 0.0);
    let now = f.now();
    f.cm.fall_dead(p, now);
    f.heard(p, &[]);
    f.cm.open_loot(p, MEAN, "");
    let got = errors_heard(&mut f, p);
    assert!(got.contains("while you're dead"), "errors = {got:?}");
}

#[test]
fn a_full_backpack_leaves_the_item_on_the_body() {
    let (mut f, p) = loot_fight();
    f.set_dice(0.04);
    kill(&mut f, p);
    let mut full = Bags::default();
    for slot in full.backpack.iter_mut() {
        *slot = Some(Entry {
            item: "stock-gameplay:trainee-sword".into(),
            ..Entry::default()
        });
    }
    f.cm.set_bags(p, full);
    f.heard(p, &[]);
    f.cm.take_loot(p, MEAN, "", "all");
    let got = errors_heard(&mut f, p);
    assert!(got.contains("full"), "errors = {got:?}");
    let b = bag(&f, MEAN, p).expect("a bag");
    assert!(
        b.gold == 0 && b.items[0].is_some() && f.cm.bags(p).gold != 0,
        "bag = {b:?}, gold {}",
        f.cm.bags(p).gold
    );
}

#[test]
fn a_body_that_comes_back_is_not_lootable() {
    let (mut f, p) = loot_fight();
    f.set_dice(0.5);
    kill(&mut f, p);
    f.heard(p, &[]);
    f.cm.come_back(MEAN);
    let got = f.heard(p, &["lootable"]);
    assert!(got.len() == 1 && got[0]["has"] == false, "lootable = {got:?}");
    assert!(
        f.cm.get(MEAN).unwrap().mob.as_ref().unwrap().loot.is_empty(),
        "loot stayed"
    );
}

#[test]
fn you_hear_whats_lootable_as_you_enter() {
    let (mut f, p) = loot_fight();
    f.set_dice(0.5);
    kill(&mut f, p);
    f.heard(p, &[]);
    f.cm.send_lootable(p);
    let got = f.heard(p, &["lootable"]);
    assert!(got.len() == 1 && got[0]["id"] == MEAN, "lootable = {got:?}");
}

#[test]
fn professions_add_their_drops_to_what_fits_them() {
    let (mut f, p) = loot_fight();
    change_creature(&mut f, MEAN, |c| {
        c.loot = Some(Loot {
            gold: Some(0.0),
            ..Loot::default()
        });
        c.creature_type = "humanoid".into();
        c.tags = vec!["miner".into()];
    });
    let mut library = stock_library();
    for (id, name, level) in [("ore-low", "Low Ore", 5), ("ore-high", "High Ore", 495)] {
        library.items.insert(
            id.into(),
            Item {
                item_level: level,
                ..item(id, name, "common")
            },
        );
    }
    f.cm.set_items(Arc::new(library));
    let drop = |id: &str, from: DropFrom, item: &str, chance: f64| ProfessionDrop {
        id: id.into(),
        from,
        item: item.into(),
        chance,
        ..ProfessionDrop::default()
    };
    let by_type = |t: &str| DropFrom {
        r#type: t.into(),
        ..DropFrom::default()
    };
    let ore = ProfessionDrop {
        id: "ore".into(),
        from: DropFrom {
            tag: "miner".into(),
            ..DropFrom::default()
        },
        tiered: vec!["ore-high".into(), "ore-low".into()],
        chance: 1.0,
        count: Some([2, 2]),
        ..ProfessionDrop::default()
    };
    f.cm.set_profession_drops(BTreeMap::from([
        (
            "smithing".to_string(),
            vec![
                drop(
                    "plans",
                    by_type("humanoid"),
                    "stock-gameplay:junk-bone-shard",
                    1.0,
                ),
                ore.clone(),
                drop(
                    "beasts",
                    by_type("beast"),
                    "stock-gameplay:junk-cracked-skull",
                    1.0,
                ),
                drop(
                    "rare",
                    by_type("humanoid"),
                    "stock-gameplay:junk-cracked-skull",
                    0.1,
                ),
                ProfessionDrop {
                    levels: Some([90, 99]),
                    ..drop(
                        "too-high",
                        by_type("humanoid"),
                        "stock-gameplay:junk-cracked-skull",
                        1.0,
                    )
                },
            ],
        ),
        // Shares ore with smithing, so it drops once.
        ("mending".to_string(), vec![ore]),
    ]));
    f.set_dice(0.5);
    kill(&mut f, p);
    let got: Vec<String> = bag(&f, MEAN, p)
        .expect("a bag")
        .items
        .iter()
        .flatten()
        .map(|e| format!("{} x{}", e.item, e.count.max(1)))
        .collect();
    assert_eq!(got.join(", "), "ore-low x2, stock-gameplay:junk-bone-shard x1");
}

#[test]
fn opening_one_body_shows_what_the_bodies_near_it_hold_and_takes_from_them_all() {
    let (mut f, p) = loot_fight();
    f.set_dice(0.04);
    kill(&mut f, p);
    let at = f.at(MEAN);
    let junk = junk_ids(&stock_library())[0].clone();
    let (near, far) = (CALM, -1);
    f.cm.get_mut(near).unwrap().body.at = [at[0] + 30.0, at[1], at[2]];
    f.cm.get_mut(near).unwrap().mob.as_mut().unwrap().loot = BTreeMap::from([(
        p,
        LootBag {
            gold: 5,
            items: vec![Some(Entry {
                item: junk,
                ..Entry::default()
            })],
            ..LootBag::default()
        },
    )]);
    f.cm.get_mut(far).unwrap().body.at = [at[0] + 80.0, at[1], at[2]];
    f.cm.get_mut(far).unwrap().mob.as_mut().unwrap().loot = BTreeMap::from([(
        p,
        LootBag {
            gold: 7,
            ..LootBag::default()
        },
    )]);
    f.heard(p, &[]);
    f.cm.open_loot(p, MEAN, "");
    let shown = f.heard(p, &["loot"]);
    assert!(
        shown.len() == 1 && shown[0]["items"].as_array().unwrap().len() == 3,
        "loot = {shown:?}"
    );
    let gold = shown[0]["gold"].as_i64().unwrap();
    f.cm.take_loot(p, MEAN, "", "loot:2");
    assert!(
        f.cm.bags(p).used() == 1 && bag(&f, near, p).unwrap().items[0].is_none(),
        "taking the near body's item left it there, carrying {}",
        f.cm.bags(p).used()
    );
    f.cm.take_loot(p, MEAN, "", "all");
    assert!(
        bag(&f, MEAN, p).is_none() && bag(&f, near, p).is_none() && f.cm.bags(p).gold == gold,
        "gold {} of {gold}",
        f.cm.bags(p).gold
    );
    assert_eq!(f.heard(p, &["lootable"]).len(), 2);
    assert!(bag(&f, far, p).is_some(), "took from a body too far off");
}

/// lootUser: a player by lootable placed objects: a crate of cakes that fills again after a
/// minute, a chest that fills once, far off, a satchel that's a note too, and a rock a quest
/// points at, holding a cake.
fn loot_user() -> (Fight, i64) {
    let mut f = Fight::new();
    f.set_dice(0.5);
    let p = f.enter(1, Some(class_of(frost())), 1);
    let mut library = stock_library();
    library.items.insert(
        "cake0001".into(),
        Item {
            stack: 20,
            ..item("cake0001", "Cake", "common")
        },
    );
    f.cm.set_items(Arc::new(library));
    let cakes = LootTable {
        id: "object:crat0001".into(),
        bands: vec![LootBand {
            from: 1,
            gold: 1.0,
            pools: vec![LootPool {
                chance: 0.75,
                items: vec!["cake0001".into()],
                count: vec![2, 4],
            }],
            ..LootBand::default()
        }],
        ..LootTable::default()
    };
    let cake = vec![FixedLoot {
        item: "cake0001".into(),
        ..FixedLoot::default()
    }];
    let object = |id: &str, kind: &str, x: f64, z: f64, edge: f64| Lootable {
        id: id.into(),
        r#type: kind.into(),
        x,
        z,
        edge,
        level: 5,
        refill: 60.0,
        ..Lootable::default()
    };
    let list = vec![
        Lootable {
            table: Some(cakes),
            ..object("crat0001", "crate", 104.0, 100.0, 2.0)
        },
        Lootable {
            items: cake.clone(),
            never: true,
            ..object("chst0001", "chest", 160.0, 100.0, 2.0)
        },
        Lootable {
            items: cake.clone(),
            readable: true,
            ..object("stch0001", "satchel", 100.0, 96.0, 1.0)
        },
        Lootable {
            items: cake,
            ..object("rock0001", "boulder", 96.0, 105.0, 2.0)
        },
    ];
    f.cm.set_lootables(BTreeMap::from([(
        "main".to_string(),
        list.into_iter().map(Arc::new).collect(),
    )]));
    (f, p)
}

/// The last line a player's log heard, as "kind: text".
fn last_log(f: &mut Fight, p: i64) -> String {
    let got: Vec<Value> = f.heard(p, &["log"]);
    got.last()
        .map(|m| format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .unwrap_or_default()
}

/// A lootable placed object opens within reach of its edge, rolled for the player as it opens it,
/// and once emptied it's empty for that player till its refill has passed, when when it was
/// opened is kept.
#[test]
fn a_lootable_object_fills_again_after_its_refill() {
    let (mut f, p) = loot_user();
    let spots = serde_json::to_value(f.cm.lootables_for(p).expect("lootables")).unwrap();
    let want: Value = serde_json::from_str(
        r#"[{"key":"loot:crat0001","at":[104.0,100.0]},{"key":"loot:chst0001","at":[160.0,100.0]},
            {"key":"loot:stch0001","at":[100.0,96.0]},{"key":"loot:rock0001","at":[96.0,105.0]}]"#,
    )
    .unwrap();
    assert_eq!(spots["lootables"], want, "lootables to click");
    f.cm.open_loot(p, 0, "loot:chst0001");
    assert_eq!(last_log(&mut f, p), "error: You're too far away to loot that.");
    f.cm.open_loot(p, 0, "loot:gone0001");
    assert_eq!(last_log(&mut f, p), "error: There's nothing to loot.");
    f.cm.open_loot(p, 0, "loot:crat0001");
    let got = f.heard(p, &["loot"]);
    assert!(
        got.len() == 1
            && got[0]["key"] == "loot:crat0001"
            && got[0]["id"] == 0
            && got[0]["gold"] == gold_drop(5, 1.0, 0.5)
            && !got[0]["items"].as_array().unwrap().is_empty(),
        "opening the crate showed {got:?}"
    );
    let opened = f.now();
    let key = (p, "object:main:crat0001".to_string());
    assert_eq!(f.cm.state.looted.get(&key), Some(&opened));
    f.cm.take_loot(p, 0, "loot:crat0001", "all");
    assert_eq!(f.cm.bags(p).holding("cake0001"), 3);
    let got = f.heard(p, &["lootable"]);
    assert!(
        got.len() == 1 && got[0]["key"] == "loot:crat0001" && got[0]["has"] == false,
        "emptying it said {got:?}"
    );
    f.cm.open_loot(p, 0, "loot:crat0001");
    assert_eq!(last_log(&mut f, p), "error: It's empty.");
    f.wait(61.0);
    f.cm.open_loot(p, 0, "loot:crat0001");
    let got = f.heard(p, &["loot"]);
    assert!(
        got.len() == 1 && got[0]["key"] == "loot:crat0001",
        "after its refill, opening it showed {got:?}"
    );
    assert!(f.cm.state.looted[&key].after(opened));
}

/// One that fills once never fills again for that player, and one with nothing in it for the
/// player shows its text, when it has some, and keeps it as read as it opens.
#[test]
fn a_lootable_object_that_fills_once_and_one_to_read() {
    let (mut f, p) = loot_user();
    f.cm.get_mut(p).unwrap().body.at = [150.0, 0.0, 100.0];
    f.cm.open_loot(p, 0, "loot:chst0001");
    f.cm.take_loot(p, 0, "loot:chst0001", "all");
    f.wait(1e6);
    f.cm.open_loot(p, 0, "loot:chst0001");
    assert_eq!(last_log(&mut f, p), "error: It's empty.");
    assert_eq!(f.cm.bags(p).holding("cake0001"), 1);

    f.cm.get_mut(p).unwrap().body.at = [100.0, 0.0, 100.0];
    f.cm.open_loot(p, 0, "loot:stch0001");
    let got = f.heard(p, &["loot"]);
    assert!(
        got.len() == 1 && f.cm.state.reads == [(p, "stch0001".to_string(), false)],
        "opening the satchel showed {got:?} and read {:?}",
        f.cm.state.reads
    );
    f.cm.take_loot(p, 0, "loot:stch0001", "all");
    f.cm.open_loot(p, 0, "loot:stch0001");
    assert_eq!(
        f.cm.state.reads.last(),
        Some(&(p, "stch0001".to_string(), true)),
        "opening the empty satchel didn't show its text"
    );
}

/// One a quest points at opens only for those with that objective unfinished. That opening it
/// uses it for the quest is the server's.
#[test]
fn a_lootable_object_a_quest_points_at_opens_only_on_the_quest() {
    let (mut f, p) = loot_user();
    f.cm.state.closed.insert("rock0001".into());
    f.cm.open_loot(p, 0, "loot:rock0001");
    assert_eq!(last_log(&mut f, p), "error: You can't open that now.");
    f.cm.state.closed.clear();
    f.cm.open_loot(p, 0, "loot:rock0001");
    assert_eq!(
        f.heard(p, &["loot"]).len(),
        1,
        "on the quest, the rock didn't open"
    );
}
