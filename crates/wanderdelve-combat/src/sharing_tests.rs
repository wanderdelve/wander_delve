//! sharing_test.go's tests of a party's shared bag: its gold split, round-robin turns, and
//! need-or-greed rolls under group loot.

use std::sync::Arc;

use serde_json::Value;
use wanderdelve_rules::items::{Entry, Item, Library};

use crate::harness::{Fight, class_of, frost, goblin};
use crate::loot::{Holder, ROLLING};
use crate::sharing::ROLL_FOR;

const MEAN: i64 = -2;

fn library() -> Library {
    let mut l = Library::default();
    let item = |id: &str, name: &str, quality: &str| Item {
        id: id.into(),
        name: name.into(),
        quality: quality.into(),
        ..Item::default()
    };
    l.add_items(
        "stock",
        vec![
            item("junk-bone-shard", "Bone Shard", "poor"),
            item("junk-cracked-skull", "Cracked Skull", "poor"),
            Item {
                slot: "head".into(),
                armor_type: "plate".into(),
                ..item("plat0001", "Plate Helm", "uncommon")
            },
        ],
    );
    l
}

/// Three level 1 frost mages beside the goblin, the first two in a party that loots by `rule`,
/// rolling for `threshold` and better, and the goblin killed by the first, its dice dropping
/// junk.
fn shared(rule: &str, threshold: &str) -> (Fight, Vec<i64>) {
    let mut f = Fight::goblins_alone(0.99, goblin("gobl0001", "Goblin", "hostile"));
    let ps: Vec<i64> = (1..=3).map(|i| f.enter(i, Some(class_of(frost())), 1)).collect();
    f.pass(0.1);
    f.cm.set_items(Arc::new(library()));
    let at = f.at(MEAN);
    for &q in &ps {
        f.cm.get_mut(q).unwrap().body.at = at;
    }
    f.cm.state.parties = vec![ps[..2].to_vec()];
    f.cm.state.loot_rule = (rule.into(), threshold.into());
    f.set_dice(0.04);
    let now = f.now();
    f.cm.harm(Some(ps[0]), MEAN, 1e6, &mut Default::default(), None, now);
    for &q in &ps {
        f.heard(q, &[]);
    }
    (f, ps)
}

fn bag(f: &Fight, p: i64) -> Option<crate::loot::LootBag> {
    f.cm.bag_of(&Holder::Body(MEAN), p).cloned()
}

fn last_log(f: &mut Fight, p: i64) -> String {
    let got = f.heard(p, &["log"]);
    let m = got.last().expect("something in the log");
    format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap())
}

#[test]
fn a_partys_bag_is_shared_and_its_gold_split() {
    let (mut f, ps) = shared("free", "");
    let b = bag(&f, ps[0]).expect("a bag");
    assert_eq!(b.group, ps[..2]);
    assert_eq!(bag(&f, ps[1]), Some(b.clone()));
    assert!(bag(&f, ps[2]).is_none(), "C3 isn't in the party");
    assert!(b.gold > 0 && b.owners.iter().all(|o| *o == 0));
    f.cm.take_loot(ps[1], MEAN, "", "gold");
    let (g0, g1) = (f.cm.bags(ps[0]).gold, f.cm.bags(ps[1]).gold);
    assert_eq!((g0 + g1, g0), (b.gold, b.gold / 2));
    assert_eq!(bag(&f, ps[0]).map(|b| b.gold), Some(0));
}

#[test]
fn round_robin_gives_the_items_to_whose_turn_it_is() {
    let (mut f, ps) = shared("round", "");
    let b = bag(&f, ps[0]).expect("a bag");
    assert!(
        !b.items.is_empty() && b.owners.iter().all(|o| *o == ps[0]),
        "{b:?}"
    );
    f.cm.take_loot(ps[1], MEAN, "", "loot:0");
    assert_eq!(last_log(&mut f, ps[1]), "error: That isn't yours to loot.");
    f.cm.take_loot(ps[0], MEAN, "", "loot:0");
    assert_eq!(
        bag(&f, ps[1]).unwrap().items[0],
        None,
        "the others' copies follow"
    );
}

#[test]
fn group_loot_rolls_and_the_winner_gets_it() {
    let (mut f, ps) = shared("group", "poor");
    assert_eq!(bag(&f, ps[0]).unwrap().owners[0], ROLLING);
    assert!(
        f.heard(ps[1], &["lootRoll"]).is_empty(),
        "no rolls before anyone opens it"
    );
    f.cm.open_loot(ps[0], MEAN, "");
    let rolls = f.heard(ps[1], &["lootRoll"]);
    assert!(!rolls.is_empty() && f.heard(ps[2], &["lootRoll"]).is_empty());
    let n = rolls[0]["roll"].as_i64().unwrap();
    let item = bag(&f, ps[0]).unwrap().items[0].clone().unwrap().item;
    f.cm.answer_roll(ps[0], n, "greed");
    f.cm.answer_roll(ps[1], n, "need");
    assert_eq!(f.cm.bags(ps[1]).holding(&item), 1, "C2's need won it");
    assert_eq!(f.heard(ps[0], &["lootRollEnd"]).len(), 1);
    f.cm.answer_roll(ps[0], n, "need");
    assert_eq!(last_log(&mut f, ps[0]), "error: That roll is over.");
}

#[test]
fn a_roll_runs_out_with_everyone_passing() {
    let (mut f, ps) = shared("group", "poor");
    f.pass(ROLL_FOR);
    assert_eq!(
        bag(&f, ps[0]).unwrap().owners[0],
        ROLLING,
        "unopened, nothing runs out"
    );
    f.cm.open_loot(ps[1], MEAN, "");
    f.pass(ROLL_FOR + 0.1);
    assert_eq!(bag(&f, ps[0]).unwrap().owners[0], 0);
    let logs: Vec<Value> = f.heard(ps[1], &["log"]);
    assert!(
        logs.iter()
            .any(|m| m["text"].as_str().unwrap().starts_with("Everyone passed on"))
    );
}

#[test]
fn no_need_on_gear_you_cant_wear() {
    let (mut f, ps) = shared("group", "poor");
    for &p in &ps[..2] {
        if let Some(Some(e)) =
            f.cm.get_mut(MEAN)
                .unwrap()
                .mob
                .as_mut()
                .unwrap()
                .loot
                .get_mut(&p)
                .map(|b| &mut b.items[0])
        {
            *e = Entry {
                item: "stock/plat0001".into(),
                ..Entry::default()
            };
        }
    }
    f.cm.open_loot(ps[0], MEAN, "");
    let rolls = f.heard(ps[1], &["lootRoll"]);
    let roll = rolls
        .iter()
        .find(|r| r["item"]["name"] == "Plate Helm")
        .expect("a roll for the helm");
    assert_eq!(roll["need"], false);
    let n = roll["roll"].as_i64().unwrap();
    f.cm.answer_roll(ps[1], n, "need");
    assert_eq!(
        last_log(&mut f, ps[1]),
        "error: You can't equip that, so you can't roll need on it."
    );
    f.cm.answer_roll(ps[1], n, "greed");
    assert!(f.heard(ps[1], &["log"]).iter().all(|m| m["kind"] != "error"));
}
