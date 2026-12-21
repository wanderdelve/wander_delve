//! The simulator's tests, as Go's sim_test.go has them.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_rules::combat::{Class, base_line, unarmed};
use wanderdelve_rules::rotation::{self, Rotation};

use super::*;
use crate::harness::frost;

/// The Frost class the combat tests fight with, as a class with what every class has.
fn frost_class(more: impl FnOnce(&mut Value)) -> Arc<Class> {
    let mut v = frost();
    more(&mut v);
    let mut c: Class = serde_json::from_value(v).expect("a class");
    c.with_builtins();
    Arc::new(c)
}

fn setup_with(more: impl FnOnce(&mut Value)) -> SimSetup {
    SimSetup {
        class: frost_class(more),
        level: 1,
        gear: Some(Vec::new()),
        ..SimSetup::default()
    }
}

fn sim_setup() -> SimSetup {
    setup_with(|_| {})
}

fn add(v: &mut Value, key: &str, more: Value) {
    v[key]
        .as_array_mut()
        .expect("a list")
        .extend(more.as_array().cloned().unwrap_or_default());
}

fn strategy(kind: &str, abilities: &[&str], auto: Option<bool>) -> SimStrategy {
    SimStrategy {
        r#type: kind.to_string(),
        abilities: abilities.iter().map(|s| s.to_string()).collect(),
        auto_attack: auto,
        ..SimStrategy::default()
    }
}

fn get(m: &BTreeMap<String, f64>, k: &str) -> f64 {
    m.get(k).copied().unwrap_or(0.0)
}

fn uses(r: &SimResult, k: &str) -> i64 {
    r.uses.get(k).copied().unwrap_or(0)
}

/// The first rotation of a rotations file's text.
fn rotation_of(name: &str, text: &str) -> Rotation {
    let path = std::env::temp_dir().join(format!("wanderdelve-sim-{}-{name}.json", std::process::id()));
    std::fs::write(&path, text).expect("written");
    let f = rotation::read(&path).expect("a rotations file");
    let _ = std::fs::remove_file(&path);
    f.rotations[0].clone()
}

#[test]
fn the_sim_swings() {
    let r = simulate(&sim_setup(), &strategy("priority", &[], None), 60.0, 1);
    // A bare-handed swing, and a few points of attack power's point and a half or so, every 2 s,
    // give or take misses and crits.
    let bare = unarmed(1).min + 1.5;
    assert!(
        r.damage >= 30.0 * bare * 0.75 && r.damage <= 30.0 * bare * 1.25,
        "swings did {}: {:?}",
        r.damage,
        r.by_ability
    );
    assert_eq!(get(&r.by_ability, "attack"), r.damage);
    assert!((r.dps() - r.damage / 60.0).abs() < 1e-9);
    let off = simulate(&sim_setup(), &strategy("priority", &[], Some(false)), 60.0, 1);
    assert_eq!(off.damage, 0.0, "with auto-attack off");
}

#[test]
fn the_sim_runs_out_of_mana() {
    let r = simulate(
        &sim_setup(),
        &strategy("priority", &["zap"], Some(false)),
        60.0,
        1,
    );
    // 1102 mana to start at level 1 and a fiftieth of that a second back: 24 zaps of 100, where
    // the global cooldown allows 40.
    let n = uses(&r, "zap");
    assert!((23..=25).contains(&n), "zapped {n} times");
    assert!(get(&r.idle, "zap: not enough mana") >= 20.0, "idle {:?}", r.idle);
    assert!(
        get(&r.by_ability, "zap") == r.damage && r.damage >= 200.0,
        "damage {} by {:?}",
        r.damage,
        r.by_ability
    );
}

#[test]
fn the_sims_rotation_waits_its_turn() {
    let r = simulate(
        &sim_setup(),
        &strategy("rotation", &["bolt", "jab"], Some(false)),
        60.0,
        1,
    );
    // The bolt's 8 s cooldown sets the pace, and the jab follows each.
    let (bolts, jabs) = (uses(&r, "bolt"), uses(&r, "jab"));
    assert!(
        (7..=8).contains(&bolts) && jabs >= bolts - 1 && jabs <= bolts,
        "{bolts} bolts, {jabs} jabs"
    );
    assert!(get(&r.idle, "bolt: not ready yet") > 0.0, "idle {:?}", r.idle);
    // A priority instead passes over the bolt to jab while it's cooling down.
    let p = simulate(
        &sim_setup(),
        &strategy("priority", &["bolt", "jab"], Some(false)),
        60.0,
        1,
    );
    assert!(
        uses(&p, "jab") >= 3 * jabs,
        "a priority jabbed {} times",
        uses(&p, "jab")
    );
}

#[test]
fn the_sims_dice_go_by_seed() {
    let s = strategy("priority", &["zap"], None);
    let (a, b, c) = (
        simulate(&sim_setup(), &s, 120.0, 1),
        simulate(&sim_setup(), &s, 120.0, 1),
        simulate(&sim_setup(), &s, 120.0, 2),
    );
    assert!(
        a.damage == b.damage && a.damage != c.damage,
        "{} {} {}",
        a.damage,
        b.damage,
        c.damage
    );
}

/// A status held for good from the start doesn't tick for all the time before it.
#[test]
fn held_periodics_dont_catch_up() {
    let mut class: Class = serde_json::from_value(json!({"id": "mend", "name": "Mend", "primaryStats": ["strength"],
        "passives": [{"status": "mend", "level": 1}],
        "statuses": [{"id": "mend", "name": "Mend", "effects": [{"type": "periodic", "every": 2, "does": "heal", "amount": 1}]}]}))
    .unwrap();
    class.with_builtins();
    let setup = SimSetup {
        class: Arc::new(class),
        level: 1,
        ..SimSetup::default()
    };
    let r = simulate(&setup, &strategy("priority", &[], None), 10.0, 1);
    assert_eq!(r.seconds, 10.0);
}

#[test]
fn dual_wielding_swings_both_hands() {
    let swings = |off: &str| {
        let mut setup = setup_with(|v| {
            v["offhands"] = json!(["shield", "dagger"]);
            v["primaryStats"] = json!(["strength"]); // an intellect class holds caster weapons
        });
        setup.level = 20;
        setup.gear = None;
        setup.typical = Typical {
            weapon: "sword".to_string(),
            offhand: off.to_string(),
            ..Typical::default()
        };
        simulate(&setup, &strategy("priority", &[], None), 600.0, 1)
    };
    let (alone, shield, dual) = (swings("none"), swings("shield"), swings("dagger"));
    assert!(
        (alone.dps() - shield.dps()).abs() <= alone.dps() * 0.05 && dual.dps() >= alone.dps() * 1.1,
        "a sword alone did {:.1}, with a shield {:.1}, and with a dagger {:.1}",
        alone.dps(),
        shield.dps(),
        dual.dps()
    );
}

/// The sim's setup with zap reaching 150 ft, a pin that roots for 2 s, a mire that halves its
/// target's speed, a stun and a long buff that slows what strikes it, fighting back from `ft` away.
fn pulling(ft: f64) -> SimSetup {
    let mut s = setup_with(|v| {
        for a in v["abilities"].as_array_mut().unwrap() {
            if a["id"] == "zap" {
                a["range"] = json!(150);
            }
        }
        add(
            v,
            "statuses",
            json!([
                {"id": "pinned", "name": "Pinned", "kind": "debuff", "duration": 2, "effects": [{"type": "control", "control": "root"}]},
                {"id": "mired", "name": "Mired", "kind": "debuff", "duration": 60, "effects": [{"type": "stat", "stat": "movementSpeed", "multiply": 0.5}]},
                {"id": "dulled", "name": "Dulled", "kind": "debuff", "duration": 5, "effects": [{"type": "stat", "stat": "attackSpeed", "multiply": 0.9}]},
                {"id": "dulling", "name": "Dulling", "kind": "buff", "duration": 1800, "effects": [{"type": "trigger", "on": "takeDamage", "hit": "melee",
                    "effect": {"type": "status", "affects": "target", "status": "dulled"}}]},
                {"id": "stunned", "name": "Stunned", "kind": "debuff", "duration": 60, "effects": [{"type": "control", "control": "stun"}]}
            ]),
        );
        add(
            v,
            "abilities",
            json!([
                {"id": "pin", "target": "enemy", "range": 150, "cooldown": 60, "effects": [
                    {"type": "damage", "affects": "target", "amount": 1}, {"type": "status", "affects": "target", "status": "pinned"}]},
                {"id": "mire", "target": "enemy", "range": 150, "cooldown": 60, "effects": [
                    {"type": "damage", "affects": "target", "amount": 1}, {"type": "status", "affects": "target", "status": "mired"}]},
                {"id": "dull", "target": "self", "effects": [{"type": "status", "affects": "self", "status": "dulling"}]},
                {"id": "stun", "target": "enemy", "range": 150, "cooldown": 60, "effects": [{"type": "status", "affects": "target", "status": "stunned"}]}
            ]),
        );
    });
    s.fights_back = true;
    s.distance = ft;
    s
}

#[test]
fn a_stunned_target_doesnt_swing() {
    let r = simulate(
        &pulling(5.0),
        &strategy("priority", &["stun"], Some(false)),
        30.0,
        1,
    );
    assert_eq!(r.taken, 0.0, "stunned, it did {}", r.taken);
}

#[test]
fn the_sim_uses_whats_before_the_pull() {
    let zap = strategy("priority", &["zap"], Some(false));
    let plain = simulate(&pulling(5.0), &zap, 120.0, 1);
    let mut before = zap.clone();
    before.before = vec!["dull".to_string()];
    let dulled = simulate(&pulling(5.0), &before, 120.0, 1);
    // What strikes it swings 10% slower, so it takes about a tenth less; the buff's use is free.
    let r = dulled.taken / plain.taken;
    assert!(
        (0.85..=0.95).contains(&r),
        "took {} dulled and {} plain",
        dulled.taken,
        plain.taken
    );
    assert!(uses(&dulled, "dull") == 0 && uses(&dulled, "zap") >= uses(&plain, "zap") - 1);
}

#[test]
fn a_pulled_target_runs_in_before_it_swings() {
    let zap = strategy("priority", &["zap"], Some(false));
    let near = simulate(&pulling(5.0), &zap, 30.0, 1);
    assert!(
        near.run_in == 0.0 && (near.in_reach - 30.0).abs() <= 0.1 && near.taken != 0.0,
        "{near:?}"
    );
    // From 120 ft it runs to its reach, 15 ft, at 21 ft a second: 5 s, from the first zap.
    let far = simulate(&pulling(120.0), &zap, 30.0, 1);
    assert!(
        (far.run_in - 105.0 / RUN_FT).abs() <= 0.15
            && far.in_reach <= 30.0 - far.run_in + 0.1
            && far.in_reach >= 30.0 - far.run_in - 0.5,
        "from 120 ft: ran in for {}, in reach for {}",
        far.run_in,
        far.in_reach
    );
    assert!(far.taken < near.taken);
    // Rooted by the pull, it starts 2 s later.
    let pinned = simulate(
        &pulling(120.0),
        &strategy("priority", &["pin", "zap"], Some(false)),
        30.0,
        1,
    );
    assert!(
        (pinned.run_in - far.run_in - 2.0).abs() <= 0.15,
        "pinned {} against {}",
        pinned.run_in,
        far.run_in
    );
    // Unless told to, a character swings only once a melee ability starts it.
    for ft in [120.0, 5.0] {
        let r = simulate(&pulling(ft), &strategy("priority", &["zap"], None), 30.0, 1);
        assert_eq!(get(&r.by_ability, "attack"), 0.0, "swung from {ft} ft");
    }
    let r = simulate(&pulling(5.0), &strategy("priority", &["jab"], None), 30.0, 1);
    assert!(
        get(&r.by_ability, "attack") > 0.0,
        "jabbing didn't swing: {:?}",
        r.by_ability
    );
    // Slowed to half, it takes twice as long.
    let mired = simulate(
        &pulling(120.0),
        &strategy("priority", &["mire", "zap"], Some(false)),
        30.0,
        1,
    );
    assert!(
        (mired.run_in - 2.0 * far.run_in).abs() <= 0.15,
        "mired {} against {}",
        mired.run_in,
        far.run_in
    );
}

#[test]
fn the_sim_plays_a_rotation_by_its_conditions() {
    // Bolts when ready, jabs while there's mana to spare: what it doesn't name, zap, it never uses.
    let s = SimStrategy {
        auto_attack: Some(false),
        rotation: Some(rotation_of(
            "conditions",
            r#"{"rotations": [{"name": "r", "lists": {"main": [
            {"use": "bolt", "if": "ready(bolt)"},
            {"use": "jab", "if": "mana.percent > 50 && cooldown(bolt) > 1"}
        ]}}]}"#,
        )),
        ..SimStrategy::default()
    };
    let r = simulate(&sim_setup(), &s, 60.0, 1);
    assert_eq!(r.rotation_err, "");
    assert!(
        uses(&r, "bolt") >= 7 && uses(&r, "jab") > 0 && uses(&r, "zap") == 0,
        "uses {:?}",
        r.uses
    );
    assert!(
        get(&r.idle, "nothing in the rotation can be used") > 0.0,
        "idle {:?}",
        r.idle
    );
    // A condition it can't answer is said, not passed over.
    let bad = SimStrategy {
        auto_attack: Some(false),
        rotation: Some(rotation_of(
            "bad",
            r#"{"rotations": [{"name": "r", "lists": {"main": [{"use": "jab", "if": "rage > 1"}]}}]}"#,
        )),
        ..SimStrategy::default()
    };
    let r = simulate(&sim_setup(), &bad, 5.0, 1);
    assert!(!r.rotation_err.is_empty() && uses(&r, "jab") == 0, "{r:?}");
}

/// The sim's setup with a burst that hits every enemy within 8 ft of its target.
fn bursting(pack: i64, zap_ft: f64) -> SimSetup {
    let mut s = setup_with(|v| {
        add(
            v,
            "abilities",
            json!([{"id": "burst", "target": "enemy", "range": 30,
            "effects": [{"type": "damage", "affects": "enemies", "around": "target", "radius": 8, "amount": 7}]}]),
        );
        if zap_ft > 0.0 {
            for a in v["abilities"].as_array_mut().unwrap() {
                if a["id"] == "zap" {
                    a["range"] = json!(zap_ft);
                }
            }
        }
    });
    s.pack = pack;
    s
}

#[test]
fn the_sim_fights_a_pack() {
    let zap = strategy("priority", &["zap"], Some(false));
    let (one, three) = (
        simulate(&bursting(1, 0.0), &zap, 30.0, 1),
        simulate(&bursting(3, 0.0), &zap, 30.0, 1),
    );
    assert!(
        one.damage != 0.0 && three.damage == one.damage,
        "zapping one {} and three {}",
        one.damage,
        three.damage
    );
    let burst = strategy("priority", &["burst"], Some(false));
    let (one, three) = (
        simulate(&bursting(1, 0.0), &burst, 30.0, 1),
        simulate(&bursting(3, 0.0), &burst, 30.0, 1),
    );
    let r = three.damage / one.damage;
    assert!(
        (2.9..=3.1).contains(&r),
        "bursting one did {}, and a pack of 3 {}",
        one.damage,
        three.damage
    );
    // From 120 ft, the pack runs in as one would.
    let far = |pack: i64| {
        let mut s = bursting(pack, 150.0);
        s.distance = 120.0;
        simulate(&s, &zap, 30.0, 1)
    };
    let (one, three) = (far(1), far(3));
    assert!(
        one.run_in != 0.0 && three.run_in == one.run_in,
        "one ran in for {}, three for {}",
        one.run_in,
        three.run_in
    );
}

#[test]
fn a_rotation_counts_the_pack() {
    let r = rotation_of(
        "pack",
        r#"{"rotations": [{"name": "r", "lists": {"main": [
        {"use": "burst", "if": "enemies(8) >= 3"},
        {"use": "zap"}
    ]}}]}"#,
    );
    for (pack, wants) in [(1, "zap"), (2, "zap"), (3, "burst"), (5, "burst")] {
        let s = SimStrategy {
            auto_attack: Some(false),
            rotation: Some(r.clone()),
            ..SimStrategy::default()
        };
        let got = simulate(&bursting(pack, 0.0), &s, 10.0, 1);
        assert!(
            got.rotation_err.is_empty() && got.uses.len() == 1 && uses(&got, wants) > 0,
            "against {pack}, used {:?} ({})",
            got.uses,
            got.rotation_err
        );
    }
}

#[test]
fn the_sim_times_whats_on_the_character() {
    let setup = setup_with(|v| {
        add(
            v,
            "statuses",
            json!([{"id": "rush", "name": "Rush", "duration": 5}]),
        );
        add(
            v,
            "abilities",
            json!([{"id": "hasten", "target": "self", "cooldown": 20,
            "effects": [{"type": "status", "affects": "self", "status": "rush"}]}]),
        );
    });
    let r = simulate(&setup, &strategy("priority", &["hasten"], Some(false)), 60.0, 1);
    // On at 0, 20, 40 and 60 s, for 5 s each but the last, as the fight ends.
    assert!(
        r.gained.get("rush") == Some(&4)
            && uses(&r, "hasten") == 4
            && (get(&r.uptime, "rush") - 15.0).abs() <= 0.5,
        "up {:?}, gained {:?}, used {:?}",
        r.uptime,
        r.gained,
        r.uses
    );
}

/// The sim goes over its character before the target, as Go's sim state lists them: a buff on the
/// character that runs out on the very tick a dot on the target ticks is gone before the dot ticks.
#[test]
fn the_sim_goes_over_its_character_first() {
    // Fury for `fury` seconds and Sore at once, Sore ticking at 1, 2, 3 and 4 s.
    let sore = |fury: f64| {
        let setup = setup_with(|v| {
            add(
                v,
                "statuses",
                json!([
                    {"id": "fury", "name": "Fury", "duration": fury, "noCrit": true,
                     "effects": [{"type": "stat", "stat": "damageDone", "multiply": 2}]},
                    {"id": "sore", "name": "Sore", "duration": 10, "noCrit": true,
                     "effects": [{"type": "periodic", "every": 1, "does": "damage", "school": "nature", "amount": 10}]}
                ]),
            );
            add(
                v,
                "abilities",
                json!([{"id": "both", "target": "enemy", "range": 30, "cooldown": 60, "gcd": 0, "effects": [
                    {"type": "status", "affects": "self", "status": "fury"},
                    {"type": "status", "affects": "target", "status": "sore"}]}]),
            );
        });
        let r = simulate(&setup, &strategy("priority", &["both"], Some(false)), 4.5, 1);
        get(&r.by_ability, "sore")
    };
    let (doubled, plain) = (sore(10.0) / 4.0, sore(0.5) / 4.0);
    assert!(doubled > plain, "doubled ticks {doubled}, plain {plain}");
    // Doubled at 1 and 2 s; at 3 s Fury's gone before Sore ticks.
    assert_eq!(sore(3.0), 2.0 * doubled + 2.0 * plain);
}

/// A normal mob kills a typical character standing still in about the base line's time to live,
/// at every level, past 60 too, and has the health the base line's kill time asks (typical_test.go).
#[test]
fn mobs_hit_as_the_base_line_asks() {
    let mut c: Class = serde_json::from_value(json!({"id": "t", "name": "T", "primaryStats": ["strength"],
        "weapons": ["polearm"], "armor": [{"type": "leather", "level": 1}]}))
    .unwrap();
    c.with_builtins();
    let c = Arc::new(c);
    for level in [1, 10, 20, 40, 60, 80] {
        let setup = SimSetup {
            class: c.clone(),
            level,
            fights_back: true,
            ..SimSetup::default()
        };
        let r = simulate(&setup, &strategy("priority", &[], Some(false)), 1200.0, 1);
        let target = base_line(level);
        let ttl = r.max_health / (r.taken / 1200.0);
        assert!(
            (ttl / target.time_to_live - 1.0).abs() <= 0.05,
            "level {level}: a typical character lives {ttl:.1} s, the base line asks {:.1}",
            target.time_to_live
        );
        assert!((sim_normal_health(level) - target.mob_health()).abs() <= 1.0);
    }
}

/// A stock class's `intended` rotation for a spec, at level 30, over one cmd/sim run of 20 s, does
/// just what the Go server's simulator does on the same dice: the numbers are cmd/sim's, from
/// `--json --runs 1x20s --level 30 --rotation intended`. scripts/sim-compare.py holds every
/// rotation, at more levels, to it.
#[test]
fn stock_rotations_do_what_gos_sim_does() {
    let classes = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../stock/stock-gameplay/records/classes"
    );
    let rotations = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/stock-gameplay/rotations");
    for (class, spec, go) in [
        ("knight", "vastatio", 94.7),
        ("monk", "artist", 157.05),
        ("cleric", "nightmare", 73.7),
    ] {
        let c = read_class(format!("{classes}/{class}.json")).expect("a stock class");
        let strategies = rotation_strategies(format!("{rotations}/{class}.json"), &c, spec, "intended")
            .expect("its rotations");
        let setup = SimSetup {
            class: Arc::new(c),
            level: 30,
            build: Build {
                specialization: spec.to_string(),
                ..Build::default()
            },
            ..SimSetup::default()
        };
        let r = simulate(&setup, &strategies[0], 20.0, run_seed(0, 20.0));
        assert!(
            (r.dps() - go).abs() < 1e-9,
            "{class}/{spec}: {} DPS, Go's sim {go}: {:?}",
            r.dps(),
            r.by_ability
        );
    }
}

fn summoning_sim_class() -> Arc<Class> {
    let v = crate::summons_tests::summoning_class(false);
    let mut c: Class = serde_json::from_value(v).expect("a class");
    c.with_builtins();
    Arc::new(c)
}

/// What a summon does counts, as its unit and the ability: the wolf's swings and bites.
#[test]
fn the_sim_counts_summons_damage() {
    let setup = SimSetup {
        class: summoning_sim_class(),
        level: 1,
        gear: Some(Vec::new()),
        ..SimSetup::default()
    };
    let r = simulate(&setup, &strategy("priority", &["callWolf"], Some(true)), 30.0, 1);
    assert!(get(&r.by_ability, "wolf:attack") > 0.0, "{:?}", r.by_ability);
    assert!(get(&r.by_ability, "wolf:bite") > 0.0, "{:?}", r.by_ability);
    assert_eq!(
        uses(&r, "callWolf"),
        1,
        "the wolf was called {} times",
        uses(&r, "callWolf")
    );
}

/// A summon fights a pack beside its summoner.
#[test]
fn summons_fight_a_pack() {
    let setup = SimSetup {
        class: summoning_sim_class(),
        level: 1,
        gear: Some(Vec::new()),
        pack: 3,
        ..SimSetup::default()
    };
    let r = simulate(&setup, &strategy("priority", &["callWolf"], Some(true)), 30.0, 1);
    assert!(get(&r.by_ability, "wolf:attack") > 0.0, "{:?}", r.by_ability);
    assert!(get(&r.by_ability, "attack") > 0.0, "{:?}", r.by_ability);
}

/// A healer's heals: each one it knows, its cast time, cost and what a cast heals, and its mana.
#[test]
fn the_sim_sizes_heals() {
    let s = setup_with(|v| {
        add(
            v,
            "abilities",
            json!([
                {"id": "bigmend", "name": "Big Mend", "level": 1, "target": "ally", "castTime": 2.5,
                 "cost": [{"resource": "mana", "amount": 50}],
                 "effects": [{"type": "heal", "affects": "target", "amount": 100}]},
                {"id": "dab", "name": "Dab", "level": 1, "target": "ally",
                 "effects": [{"type": "heal", "affects": "target", "amount": 10}]},
                {"id": "later", "name": "Later", "level": 30, "target": "ally",
                 "effects": [{"type": "heal", "affects": "target", "amount": 10}]}
            ]),
        )
    });
    let got = crate::sim_heals::sim_heals(&s, 1);
    assert!(
        got.resource == "mana" && got.max >= 1000.0 && got.regen > 0.0 && got.heals.len() == 3,
        "{got:?}"
    );
    let (mend, dab) = (&got.heals[1], &got.heals[2]);
    // 100 a cast grown by the game's level curve, and a little more for crits, which do double.
    // Go's tests flatten that curve; the sim here plays the game's own.
    let grown = wanderdelve_rules::combat::DEFAULT_LEVEL_CURVE.at(1);
    assert!(
        mend.id == "bigmend"
            && mend.cast_time == 2.5
            && mend.cost == 50.0
            && !mend.instant
            && (100.0 * grown..=125.0 * grown).contains(&mend.average)
            && mend.casts >= 20,
        "{mend:?}"
    );
    assert!(
        dab.id == "dab"
            && dab.instant
            && dab.cast_time == wanderdelve_rules::combat::GCD_SECONDS
            && dab.cost == 0.0
            && (10.0 * grown..=12.5 * grown).contains(&dab.average),
        "{dab:?}"
    );
    assert!(crate::sim_heals::sim_max_health(&s) > 0.0);
}
