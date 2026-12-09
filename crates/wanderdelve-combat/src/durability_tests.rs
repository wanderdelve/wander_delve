//! durability_test.go's tests of gear wearing down and being mended. Repairing at a vendor comes
//! with vendors.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_rules::items::{Entry, Item, Library};

use crate::bags::Bags;
use crate::death::Life;
use crate::death_tests::{frost_builtins, graveyard_world, kill_at_2000};
use crate::harness::Fight;
use crate::hits::{AVOID_WEAR_CHANCE, WEAR_CHANCE};

fn library(robe: serde_json::Value) -> Library {
    let mut l = Library::default();
    let it = |v| serde_json::from_value::<Item>(v).unwrap();
    l.add_items(
        "test",
        vec![
            it(robe),
            it(json!({"id": "ring0001", "name": "Ring", "quality": "common", "itemLevel": 25, "slot": "finger"})),
        ],
    );
    l
}

fn plain_robe() -> serde_json::Value {
    json!({"id": "robe0001", "name": "Robe", "quality": "common", "itemLevel": 25, "slot": "chest", "armorType": "cloth"})
}

fn entry(id: &str) -> Entry {
    Entry {
        item: id.into(),
        ..Entry::default()
    }
}

/// A level 5 frost mage wearing a robe and a ring, with another robe in its backpack, at
/// (2000, 0, 2000), dead or not.
fn geared(robe: serde_json::Value, dead: bool) -> (Fight, i64) {
    let mut f = graveyard_world();
    f.cm.set_items(Arc::new(library(robe)));
    let mut kept = Bags::default();
    kept.worn.insert("chest".into(), entry("robe0001"));
    kept.worn.insert("finger1".into(), entry("ring0001"));
    kept.backpack[0] = Some(entry("robe0001"));
    f.cm.set_bags(1, kept);
    let p = f.enter(1, Some(frost_builtins()), 5);
    if dead {
        kill_at_2000(&mut f, p);
    }
    (f, p)
}

fn worn(f: &Fight, p: i64, slot: &str) -> i64 {
    f.cm.bags(p).worn[slot].worn
}

#[test]
fn dying_wears_a_tenth_and_the_spirit_healer_a_quarter_more() {
    let (mut f, p) = geared(plain_robe(), true);
    assert_eq!(worn(&f, p, "chest"), 12, "dying wore the 115 robe");
    let b = f.cm.bags(p);
    assert_eq!(
        (worn(&f, p, "finger1"), b.backpack[0].as_ref().unwrap().worn),
        (0, 0)
    );
    f.cm.release_for(p);
    f.cm.resurrect_for(p, true);
    assert_eq!(f.cm.death(p).unwrap().state, Life::Alive);
    assert_eq!(worn(&f, p, "chest"), 12 + 29, "the healer's wear");
    assert_eq!(f.cm.bags(p).backpack[0].as_ref().unwrap().worn, 0);
}

#[test]
fn broken_gear_stops_counting_till_mended() {
    let mut robe = plain_robe();
    robe["stats"] = json!({"stamina": 10});
    let (mut f, p) = geared(robe, false);
    let most = |f: &Fight| f.cm.get(p).unwrap().max_health;
    let whole = most(&f);
    f.cm.wear_down(p, &["chest"], |it, e| wanderdelve_rules::items::wear(it, e, 999));
    assert!(most(&f) < whole, "max health {} broken, {whole} whole", most(&f));
    f.cm.add_gold(p, 1000);
    // 115 points at level 5: 75*(5/70)^2.5 a point, rounded up.
    assert_eq!(f.cm.mend(p, "", 1.0), Ok(12));
    assert_eq!((f.cm.bags(p).gold, worn(&f, p, "chest")), (1000 - 12, 0));
    assert_eq!(most(&f), whole);
    assert_eq!(f.cm.mend(p, "", 1.0), Ok(0), "mending whole gear");
}

#[test]
fn mending_what_you_cant_afford_mends_nothing() {
    let (mut f, p) = geared(plain_robe(), true);
    assert_eq!(f.cm.mend(p, "chest", 1.0), Err(2), "12 points cost 2");
    assert_eq!(worn(&f, p, "chest"), 12);
    f.cm.add_gold(p, 100);
    assert_eq!(f.cm.mend(p, "finger1", 1.0), Ok(0), "the ring's whole");
    assert_eq!(f.cm.mend(p, "chest", 0.5), Ok(1), "at half the cost");
    assert_eq!(f.cm.worn_out(p).len(), 0);
}

#[test]
fn fighting_wears_gear_now_and_then() {
    let (mut f, p) = geared(plain_robe(), false);
    f.cm.set_wear_rolls(Box::new(|| 0.0));
    f.cm.wear_in(Some(p), "hurt", WEAR_CHANCE);
    assert_eq!(
        worn(&f, p, "chest"),
        1,
        "only the robe wears, the ring has no durability"
    );
    f.cm.set_wear_rolls(Box::new(|| WEAR_CHANCE));
    f.cm.wear_in(Some(p), "hurt", WEAR_CHANCE);
    f.cm.wear_in(Some(p), "blocked", AVOID_WEAR_CHANCE);
    assert_eq!(worn(&f, p, "chest"), 1, "a roll of the chance wears nothing");
    // Nothing in the hands, nothing to wear there.
    f.cm.set_wear_rolls(Box::new(|| 0.0));
    f.cm.wear_in(Some(p), "hit", WEAR_CHANCE);
    assert!(!f.cm.bags(p).worn.contains_key("mainHand"));
}
