//! stats_test.go's tests of stats, modifies, periodics, triggers and sparring.

use serde_json::{Value, json};
use wanderdelve_rules::combat::{Resource, health_per_stamina, rating_per_point};

use crate::amounts_tests::with_effects;
use crate::fighter::shown_resource;
use crate::harness::{Fight, frost_with, status_fight};
use crate::time::secs;
use crate::triggers::Event;
use crate::{DUMMY_FORGETS, QUEUE_LASTS, StatusKey};

/// What `hit` does to the dummy, to a millionth (stats_test.go's hitFor).
fn hit_for(f: &mut Fight, p: i64) -> f64 {
    let before = f.damage(-1);
    f.set_dice(0.5);
    f.use_(p, "hit");
    f.pass(0.5);
    ((f.damage(-1) - before) * 1e6).round() / 1e6
}

/// Puts p in a fight, so health doesn't come back by itself (game_test.go's inAFight): a dummy
/// out of the way has just been hit by it.
fn in_a_fight(f: &mut Fight, p: i64) {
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

fn resource(key: &str, max: i64) -> Value {
    json!({"key": key, "kind": "points", "max": max})
}

/// Gives `hit` this cost.
fn hit_costs(f: &mut Fight, p: i64, cost: Value) {
    for a in f.class_mut(p).abilities.iter_mut() {
        if a.id == "hit" {
            a.cost = vec![serde_json::from_value(cost.clone()).unwrap()];
        }
    }
}

#[test]
fn damage_done_and_taken_multiply() {
    let (mut f, p) = status_fight(&[
        ("more", r#"[{"type":"stat","stat":"damageDone","multiply":1.5}]"#),
        (
            "holy",
            r#"[{"type":"stat","stat":"damageDone","multiply":2,"school":"holy"}]"#,
        ),
        (
            "frost",
            r#"[{"type":"stat","stat":"damageDone","multiply":10,"school":"frost"}]"#,
        ),
        (
            "frail",
            r#"[{"type":"stat","stat":"damageTaken","multiply":1.25}]"#,
        ),
    ]);
    assert_eq!(hit_for(&mut f, p), 100.0, "plain hit");
    for id in ["more", "holy", "frost"] {
        f.use_(p, id);
    }
    f.use_(p, "markfrail");
    f.pass(0.5);
    assert_eq!(hit_for(&mut f, p), 375.0, "want 100 x 1.5 x 2 x 1.25");
}

#[test]
fn caster_only_counts_only_that_caster() {
    let (mut f, p) = status_fight(&[(
        "cond",
        r#"[{"type":"stat","stat":"damageTaken","multiply":2,"casterOnly":true}]"#,
    )]);
    let class = f.cm.get(p).unwrap().fighter.as_ref().unwrap().class.clone();
    let other = f.enter(2, class, 1);
    f.pass(0.1);
    f.use_(other, "markcond");
    f.pass(0.5);
    assert_eq!(hit_for(&mut f, p), 100.0, "another's changed my hit");
    f.use_(p, "markcond");
    f.pass(0.5);
    assert_eq!(hit_for(&mut f, p), 200.0, "my own");
}

#[test]
fn crit_stats() {
    let (mut f, p) = status_fight(&[(
        "sharp",
        r#"[{"type":"stat","stat":"critChance","add":100},{"type":"stat","stat":"critDamage","add":100}]"#,
    )]);
    f.use_(p, "sharp");
    f.pass(0.5);
    assert_eq!(hit_for(&mut f, p), 300.0, "a sure crit at +100");
}

#[test]
fn crit_taken_adds_to_who_hits_it() {
    let (mut f, p) = status_fight(&[("bare", r#"[{"type":"stat","stat":"critTaken","add":100}]"#)]);
    f.use_(p, "markbare");
    f.pass(0.5);
    assert_eq!(hit_for(&mut f, p), 200.0);
}

#[test]
fn leech_heals_from_damage_done() {
    let (mut f, p) = status_fight(&[("sip", r#"[{"type":"stat","stat":"leech","add":10}]"#)]);
    f.use_(p, "sip");
    f.use_(p, "ouch");
    f.pass(0.5);
    let was = f.health(p);
    hit_for(&mut f, p);
    assert_eq!(f.health(p) - was, 10.0);
}

#[test]
fn healing_stats() {
    let (mut f, p) = status_fight(&[(
        "warm",
        r#"[{"type":"stat","stat":"healingDone","multiply":2},{"type":"stat","stat":"healingTaken","multiply":0.75}]"#,
    )]);
    in_a_fight(&mut f, p);
    f.use_(p, "ouch");
    f.use_(p, "warm");
    f.pass(0.5);
    let was = f.health(p);
    f.use_(p, "soothe");
    f.pass(0.5);
    assert_eq!(f.health(p) - was, 15.0);
}

#[test]
fn max_health_follows_statuses_and_keeps_the_share() {
    let (mut f, p) = status_fight(&[("big", r#"[{"type":"stat","stat":"stamina","multiply":2}]"#)]);
    let u = f.cm.get_mut(p).unwrap();
    let base = u.max_health;
    let more = base + (health_per_stamina(1) * u.base.stamina).round(); // its stamina again
    u.health = base / 2.0;
    f.heard(p, &[]);
    f.use_(p, "big");
    f.pass(0.5);
    let u = f.cm.get(p).unwrap();
    assert!(
        u.max_health == more && (u.health - more / 2.0).abs() <= 0.001,
        "health {} / {}, from half of {base}",
        u.health,
        u.max_health
    );
    let got = f.heard(p, &["health"]);
    assert!(
        got.len() == 1 && got[0]["maxHealth"] == more,
        "health messages = {got:?}"
    );
    f.cm.get_mut(p)
        .unwrap()
        .statuses
        .remove(&StatusKey::new("big", p));
    f.pass(0.5);
    assert_eq!(f.cm.get(p).unwrap().max_health, base, "it came off");
}

#[test]
fn attack_speed_shortens_swings() {
    let (mut f, p) = status_fight(&[("fast", r#"[{"type":"stat","stat":"attackSpeed","add":100}]"#)]);
    f.use_(p, "fast");
    f.pass(0.5);
    let at = f.cm.get(-1).unwrap().body.at;
    f.cm.get_mut(p).unwrap().body.at = at;
    f.heard(p, &[]);
    f.cm.attack(p, -1);
    f.pass(2.5);
    assert_eq!(f.heard(p, &["swung"]).len(), 3, "swings in 2.5 s at 1 s each");
}

/// The part of movement_test.go's TestMovementSpeedReachesTheClientAndTheLimits combat owns: the
/// player hears its speed.
#[test]
fn movement_speed_reaches_the_client() {
    let (mut f, p) = status_fight(&[("gust", r#"[{"type":"stat","stat":"movementSpeed","multiply":2}]"#)]);
    f.heard(p, &[]);
    f.use_(p, "gust");
    f.pass(0.2);
    let got = f.heard(p, &["speed"]);
    assert!(
        got.len() == 1 && got[0]["movementSpeed"] == 200.0,
        "speed = {got:?}"
    );
}

#[test]
fn a_stats_conditions_are_checked() {
    let (mut f, p) = status_fight(&[(
        "rally",
        r#"[{"type":"stat","stat":"damageDone","multiply":2,"when":[{"health":"self","below":50}]}]"#,
    )]);
    f.use_(p, "rally");
    f.pass(0.5);
    assert_eq!(hit_for(&mut f, p), 100.0, "at full health");
    f.cm.get_mut(p).unwrap().health = 1.0;
    assert_eq!(hit_for(&mut f, p), 200.0, "at low health");
}

fn pool_max(f: &Fight, p: i64, r: &Value) -> f64 {
    let r: Resource = serde_json::from_value(r.clone()).unwrap();
    f.cm.pool(p, &r).max
}

/// Resource stats move the most you can hold, how fast it comes back and what abilities give.
#[test]
fn resource_stats() {
    let (mut f, p) = status_fight(&[(
        "vow",
        r#"[{"type":"stat","stat":"resourceRegen","resource":"grit","multiply":2},{"type":"stat","stat":"resourceMax","resource":"grit","add":-4},{"type":"stat","stat":"resourceGain","resource":"grit","multiply":3}]"#,
    )]);
    let grit = json!({"key": "grit", "kind": "points", "max": 10, "regen": 1});
    f.add_resource(p, grit.clone());
    f.set_resource(p, "grit", 8.0);
    f.pass(0.1);
    assert_eq!(pool_max(&f, p, &grit), 10.0);
    f.heard(p, &[]);
    f.use_(p, "vow");
    f.pass(0.6);
    assert_eq!((f.resource(p, "grit"), pool_max(&f, p, &grit)), (6.0, 6.0));
    let got = f.heard(p, &["resources"]);
    let last = got.last().expect("no resources message");
    assert!(
        last["resources"]["grit"] == 6.0 && last["max"]["grit"] == 6.0,
        "told {last:?}"
    );
    f.set_resource(p, "grit", 1.0);
    f.pass(1.0);
    let gained = f.resource(p, "grit") - 1.0;
    assert!(
        (1.9..=2.1).contains(&gained),
        "gained {gained} in a second, want about 2"
    );
    f.set_resource(p, "grit", 1.0);
    let given = f.cm.add_resource(p, "grit", 1.0);
    assert!(
        given == Some(3.0) && f.resource(p, "grit") == 4.0,
        "given {given:?}"
    );
    assert_eq!(
        f.cm.add_resource(p, "grit", -1.0),
        Some(-1.0),
        "resourceGain changed a loss"
    );
}

/// A stat that asks about a resource doesn't loop, and sees the maximum as it stands.
#[test]
fn resource_stat_with_a_condition_on_a_resource() {
    let (mut f, p) = status_fight(&[(
        "vow",
        r#"[{"type":"stat","stat":"resourceMax","resource":"grit","add":5,"when":[{"resource":"grit","above":50,"percent":true}]}]"#,
    )]);
    let grit = resource("grit", 10);
    f.add_resource(p, grit.clone());
    f.set_resource(p, "grit", 8.0);
    f.use_(p, "vow");
    f.pass(0.6);
    assert_eq!(pool_max(&f, p, &grit), 15.0);
}

/// Decay waits for combat to end, and a part-earned point doesn't show as a whole one.
#[test]
fn decay_and_whole_points() {
    let (mut f, p) = status_fight(&[]);
    let grit = json!({"key": "grit", "kind": "points", "max": 10, "decay": 2});
    f.add_resource(p, grit.clone());
    f.set_resource(p, "grit", 8.0);
    in_a_fight(&mut f, p);
    f.pass(1.0);
    assert_eq!(f.resource(p, "grit"), 8.0, "in combat");
    f.pass(secs(DUMMY_FORGETS));
    assert!(f.resource(p, "grit") < 8.0, "out of combat");
    let grit: Resource = serde_json::from_value(grit).unwrap();
    assert_eq!(shown_resource(&grit, 2.9), 2.0);
    let mana: Resource = serde_json::from_value(json!({"key": "mana", "kind": "mana"})).unwrap();
    assert_eq!(shown_resource(&mana, 2.9), 3.0);
}

/// A class's passives and mastery are held from their levels on, for good, and count as stats.
#[test]
fn passives_and_mastery() {
    let (mut f, p) = status_fight(&[]);
    let mut class =
        f.cm.get(p)
            .unwrap()
            .fighter
            .as_ref()
            .unwrap()
            .class
            .as_deref()
            .unwrap()
            .clone();
    for s in [
        json!({"id": "second", "effects": [{"type": "stat", "stat": "resourceMax", "resource": "grit", "add": 1}]}),
        json!({"id": "third", "effects": [{"type": "stat", "stat": "resourceMax", "resource": "grit", "add": 1}]}),
        json!({"id": "focus", "effects": [{"type": "stat", "stat": "mastery", "add": 10}, {"type": "stat", "stat": "damageDone", "mastery": 1}]}),
    ] {
        class.statuses.push(serde_json::from_value(s).unwrap());
    }
    class.passives =
        serde_json::from_value(json!([{"status": "second", "level": 10}, {"status": "third", "level": 20}]))
            .unwrap();
    class.mastery = serde_json::from_value(json!({"status": "focus"})).unwrap();
    let grit = resource("grit", 1);
    class
        .resources
        .push(serde_json::from_value(grit.clone()).unwrap());
    let class = std::sync::Arc::new(class);
    // Entering again at a level, as the Go test's enterFight.
    f.cm.remove(p);
    f.enter(p, Some(class.clone()), 10);
    f.pass(60.0);
    assert_eq!(pool_max(&f, p, &grit), 2.0, "at level 10");
    assert_eq!(hit_for(&mut f, p), 110.0);
    f.cm.remove(p);
    f.enter(p, Some(class), 20);
    f.pass(0.1);
    assert_eq!(pool_max(&f, p, &grit), 3.0, "at level 20");
}

/// What you hold changes what your abilities cost and do, and the server says so as you use them.
#[test]
fn modify_changes_abilities() {
    let (mut f, p) = status_fight(&[
        (
            "zeal",
            r#"[{"type":"modify","abilities":["hit"],"change":"damage","multiply":2},{"type":"modify","abilities":["hit"],"change":"cost","add":3},{"type":"modify","abilities":["hit"],"change":"cooldown","add":5},{"type":"modify","abilities":["hit"],"change":"castTime","add":1},{"type":"modify","abilities":["hit"],"change":"critChance","add":100}]"#,
        ),
        (
            "steep",
            r#"[{"type":"modify","abilities":["hit"],"change":"cost","add":1000}]"#,
        ),
    ]);
    f.add_resource(p, resource("grit", 10));
    f.set_resource(p, "grit", 5.0);
    hit_costs(&mut f, p, json!({"resource": "grit", "amount": 1}));
    f.use_(p, "zeal");
    f.pass(2.0);
    f.heard(p, &[]);
    let before = f.damage(-1);
    f.use_(p, "hit");
    let got = f.heard(p, &["used", "cooldown"]);
    assert!(got.len() == 1 && got[0]["castTime"] == 1.0, "heard {got:?}");
    f.pass(1.5);
    assert_eq!(f.resource(p, "grit"), 1.0, "after spending 4");
    assert_eq!(f.damage(-1) - before, 400.0, "want 100 x 2 x a crit");
    let got = f.heard(p, &["cooldown"]);
    assert!(got.len() == 1 && got[0]["seconds"] == 5.0, "cooldown {got:?}");
    let class = f.class_mut(p);
    let base = class.ability("hit").unwrap();
    assert!(
        base.cast_time == 0.0 && base.cost[0].amount == 1.0,
        "changed the class's ability"
    );
    f.pass(6.0);
    f.use_(p, "steep");
    f.pass(2.0);
    f.heard(p, &[]);
    f.use_(p, "hit");
    f.pass(secs(QUEUE_LASTS) + 0.05); // it waits for what it costs first
    assert_eq!(f.heard(p, &["refused"]).len(), 1, "not refused");
}

/// A modify of statuses changes how long the statuses you apply last.
#[test]
fn modify_changes_statuses() {
    let (mut f, p) = status_fight(&[(
        "long",
        r#"[{"type":"modify","statuses":["brand"],"change":"duration","add":4}]"#,
    )]);
    f.add_statuses(p, json!([{"id": "brand", "name": "Brand", "duration": 2}]));
    f.add_abilities(
        p,
        json!([{"id": "brand", "name": "brand", "target": "self", "gcd": 0,
        "effects": [{"type": "status", "affects": "self", "status": "brand"}]}]),
    );
    f.use_(p, "long");
    f.pass(2.0);
    f.heard(p, &[]);
    f.use_(p, "brand");
    f.pass(0.1);
    let got = f.heard(p, &["hit"]);
    assert_eq!(got.last().unwrap()["lasts"], 6.0);
}

/// A modify can let an ability past its cooldown and requires, add to what it does and change its
/// school.
#[test]
fn modify_changes_what_abilities_are() {
    let (mut f, p) = status_fight(&[
        (
            "free",
            r#"[{"type":"modify","abilities":["hit"],"ignores":["cooldown","requires"]}]"#,
        ),
        (
            "more",
            r#"[{"type":"modify","abilities":["hit"],"overrides":{"school":"frost"},"addEffects":[{"type":"damage","affects":"target","amount":7}]}]"#,
        ),
    ]);
    for a in f.class_mut(p).abilities.iter_mut() {
        if a.id == "hit" {
            a.cooldown = 100.0;
            a.requires = vec![serde_json::from_value(json!({"status": "never", "on": "self"})).unwrap()];
        }
    }
    f.heard(p, &[]);
    f.use_(p, "hit");
    f.pass(secs(QUEUE_LASTS) + 0.05);
    assert_eq!(f.heard(p, &["refused"]).len(), 1, "not refused");
    f.use_(p, "free");
    f.pass(0.1);
    assert_eq!(hit_for(&mut f, p), 100.0);
    assert_eq!(hit_for(&mut f, p), 100.0, "second hit, through the cooldown");
    f.use_(p, "more");
    f.pass(0.1);
    f.heard(p, &[]);
    assert_eq!(hit_for(&mut f, p), 107.0, "want 100 and the added 7");
    let used = f.heard(p, &["used"]);
    assert!(used.len() == 1 && used[0]["school"] == "frost", "used {used:?}");
}

fn self_buff(id: &str, effects: Value) -> Value {
    json!({"id": id, "name": id, "target": "self", "gcd": 0, "effects": effects})
}

fn gaining(id: &str) -> Value {
    json!([{"type": "status", "affects": "self", "status": id}])
}

fn on_dummy(id: &str, effects: Value) -> Value {
    json!({"id": id, "name": id, "target": "enemy", "gcd": 0, "range": 100, "effects": effects})
}

fn ouch(id: &str, n: f64) -> Value {
    self_buff(id, json!([{"type": "damage", "affects": "self", "amount": n}]))
}

/// A periodic effect ticks while held, from the one who applied it, and its stats and stacks count.
#[test]
fn periodic_ticks() {
    let (mut f, p) = status_fight(&[]);
    f.add_statuses(
        p,
        json!([
            {"id": "bleed", "name": "Bleed", "duration": 6, "stacking": "stack", "effects": [
                {"type": "periodic", "every": 2, "does": "damage", "amount": 10, "school": "physical", "category": "bleed", "drain": 0.5}]},
            {"id": "more", "name": "More", "effects": [{"type": "stat", "stat": "damageDone", "multiply": 2, "statuses": ["bleed"]}]},
            {"id": "quick", "name": "Quick", "effects": [{"type": "modify", "statuses": ["bleed"], "change": "tickRate", "multiply": 2}]}
        ]),
    );
    f.add_abilities(
        p,
        json!([
            on_dummy(
                "cut",
                json!([{"type": "status", "affects": "target", "status": "bleed"}])
            ),
            self_buff("more", gaining("more")),
            self_buff("quick", gaining("quick")),
            ouch("ouch2", 50.0)
        ]),
    );
    f.heard(p, &[]);
    in_a_fight(&mut f, p);
    f.use_(p, "ouch2");
    f.pass(0.1);
    let was = f.damage(-1);
    let was_health = f.health(p);
    f.use_(p, "cut");
    f.pass(7.0);
    assert_eq!(f.damage(-1) - was, 30.0, "want 3 ticks of 10");
    assert_eq!(f.health(p) - was_health, 15.0, "drained");
    let mut ticks = 0;
    for m in f.heard(p, &["hit"]) {
        if m["ticked"] == "bleed" {
            ticks += 1;
            assert_eq!(m["class"], "frst0001", "a tick doesn't say its class: {m:?}");
            assert!(m.get("ability").is_none(), "a tick says it's an ability: {m:?}");
        }
    }
    assert_eq!(ticks, 3);
    assert!(f.cm.get(-1).unwrap().statuses.is_empty(), "still held");

    // Twice as often, twice as hard, and twice for two stacks.
    f.use_(p, "more");
    f.use_(p, "quick");
    f.pass(0.1);
    f.use_(p, "cut");
    f.use_(p, "cut");
    f.pass(0.05);
    let was = f.damage(-1);
    f.pass(1.1);
    assert_eq!(f.damage(-1) - was, 40.0, "want 10 x 2 stacks x 2");
}

/// Putting a periodic on again doesn't start its ticks over.
#[test]
fn refresh_keeps_the_tick_schedule() {
    let (mut f, p) = status_fight(&[]);
    f.add_statuses(
        p,
        json!([{"id": "bleed", "name": "Bleed", "duration": 20, "stacking": "refresh",
            "effects": [{"type": "periodic", "every": 2, "does": "damage", "amount": 10}]}]),
    );
    f.add_abilities(
        p,
        json!([on_dummy(
            "cut",
            json!([{"type": "status", "affects": "target", "status": "bleed"}])
        )]),
    );
    let was = f.damage(-1);
    f.use_(p, "cut");
    for n in 0..4 {
        f.pass(0.5);
        if n == 2 {
            f.use_(p, "cut");
        }
    }
    f.pass(0.2);
    assert_eq!(f.damage(-1) - was, 10.0, "by 2.2 s, want one tick");
}

/// A periodic can hit an effect area, share past its soft cap, heal, and give resources.
#[test]
fn periodic_kinds() {
    let (mut f, p) = status_fight(&[]);
    f.add_resource(p, resource("grit", 10));
    f.add_statuses(
        p,
        json!([
            {"id": "warm", "name": "Warm", "effects": [
                {"type": "periodic", "every": 1, "does": "heal", "amount": {"maxHealth": 0.1}},
                {"type": "periodic", "every": 1, "does": "resource", "resource": "grit", "amount": 1}]},
            {"id": "burn", "name": "Burn", "effects": [
                {"type": "periodic", "every": 1, "does": "damage", "amount": 10, "affects": "enemies", "radius": 100000, "softCap": 1}]}
        ]),
    );
    f.add_abilities(
        p,
        json!([
            self_buff("warm", gaining("warm")),
            self_buff("burn", gaining("burn")),
            ouch("ouch3", 50.0)
        ]),
    );
    in_a_fight(&mut f, p);
    f.use_(p, "ouch3");
    f.pass(0.1);
    let was = f.health(p);
    f.use_(p, "warm");
    f.pass(1.1);
    let most = f.cm.get(p).unwrap().max_health;
    assert_eq!(f.health(p) - was, most * 0.1, "healed");
    assert_eq!(f.resource(p, "grit"), 1.0);
    let before = f.damage(-1);
    f.use_(p, "burn");
    f.pass(1.1);
    assert_eq!(f.damage(-1) - before, 10.0, "burned with one dummy");
}

/// An ability's drain heals you by a share of what it did, and `slowed` follows your speed.
#[test]
fn drain_and_slowed() {
    let (mut f, p) = status_fight(&[(
        "mire",
        r#"[{"type":"stat","stat":"movementSpeed","multiply":0.5}]"#,
    )]);
    f.add_abilities(
        p,
        json!([
            on_dummy(
                "sap",
                json!([{"type": "damage", "affects": "target", "amount": 40, "drain": 0.25}])
            ),
            ouch("ouch4", 50.0)
        ]),
    );
    f.use_(p, "ouch4");
    f.pass(0.1);
    let was = f.health(p);
    f.use_(p, "sap");
    f.pass(0.5);
    assert_eq!(f.health(p) - was, 10.0, "drained");
    let now = f.now();
    assert!(
        !f.cm.fighter_state(p, now).iter().any(|s| s == "slowed"),
        "slowed with nothing on"
    );
    f.use_(p, "mire");
    f.pass(0.1);
    let now = f.now();
    assert!(
        f.cm.fighter_state(p, now).iter().any(|s| s == "slowed"),
        "not slowed"
    );
}

const GIVE_GRIT: &str = r#""effect":{"type":"resource","affects":"self","resource":"grit","amount":1}"#;

/// A fight holding `watch`, with `hit` for 100 on the dummy (stats_test.go's triggered). The
/// Go test takes the character's gear off; these characters enter with none.
pub(crate) fn triggered(watch: &str) -> (Fight, i64) {
    let (mut f, p) = status_fight(&[("watch", watch)]);
    f.add_resource(p, resource("grit", 100));
    f.use_(p, "watch");
    f.pass(0.1);
    (f, p)
}

fn watching(trigger: &str) -> String {
    format!("[{trigger}]")
}

#[test]
fn triggers_on_hits() {
    let give = GIVE_GRIT;
    for (name, watch, want) in [
        (
            "deal damage",
            format!(r#"{{"type":"trigger","on":"dealDamage",{give}}}"#),
            1.0,
        ),
        (
            "a crit only on a crit",
            format!(r#"{{"type":"trigger","on":"crit",{give}}}"#),
            0.0,
        ),
        (
            "not a crit",
            format!(r#"{{"type":"trigger","on":"nonCrit",{give}}}"#),
            1.0,
        ),
        (
            "narrowed to its school",
            format!(r#"{{"type":"trigger","on":"dealDamage","school":"holy",{give}}}"#),
            1.0,
        ),
        (
            "narrowed away",
            format!(r#"{{"type":"trigger","on":"dealDamage","school":"frost",{give}}}"#),
            0.0,
        ),
        (
            "narrowed to the ability",
            format!(r#"{{"type":"trigger","on":"dealDamage","abilities":["hit"],{give}}}"#),
            1.0,
        ),
        (
            "a chance that fails",
            format!(r#"{{"type":"trigger","on":"dealDamage","chance":0.25,{give}}}"#),
            0.0,
        ),
        (
            "a chance that lands",
            format!(r#"{{"type":"trigger","on":"dealDamage","chance":0.75,{give}}}"#),
            1.0,
        ),
        (
            "a cast",
            format!(r#"{{"type":"trigger","on":"cast","abilities":["hit"],{give}}}"#),
            1.0,
        ),
        (
            "a chance from mastery alone that fails",
            format!(
                r#"{{"type":"trigger","on":"dealDamage","mastery":1,{give}}},{{"type":"stat","stat":"mastery","add":40}}"#
            ),
            0.0,
        ),
        (
            "a chance from mastery alone that lands",
            format!(
                r#"{{"type":"trigger","on":"dealDamage","mastery":1,{give}}},{{"type":"stat","stat":"mastery","add":60}}"#
            ),
            1.0,
        ),
        (
            "takes damage only when it does",
            format!(r#"{{"type":"trigger","on":"takeDamage",{give}}}"#),
            0.0,
        ),
    ] {
        let (mut f, p) = triggered(&watching(&watch));
        hit_for(&mut f, p);
        assert_eq!(f.resource(p, "grit"), want, "{name}");
    }
}

#[test]
fn trigger_shares_what_set_it_off_and_cant_loop() {
    let (mut f, p) = triggered(
        r#"[{"type":"trigger","on":"dealDamage","effect":{"type":"damage","affects":"target","amount":{"shareOfTrigger":0.5}}}]"#,
    );
    // 100, then half of each hit it sets off until the chain stops: 50, 25, 12.5 and 6.25.
    assert_eq!(hit_for(&mut f, p), 193.75);
}

#[test]
fn trigger_limits() {
    let give = GIVE_GRIT;
    // cooldown
    let (mut f, p) = triggered(&format!(
        r#"[{{"type":"trigger","on":"dealDamage","cooldown":10,{give}}}]"#
    ));
    hit_for(&mut f, p);
    hit_for(&mut f, p);
    assert_eq!(f.resource(p, "grit"), 1.0, "cooldown");
    f.pass(11.0);
    hit_for(&mut f, p);
    assert_eq!(f.resource(p, "grit"), 2.0, "cooldown over");

    // A pseudo-random chance: at 0.5 the step is about 0.302, so a roll of 0.5 misses the first
    // try and takes the second.
    let (mut f, p) = triggered(&format!(
        r#"[{{"type":"trigger","on":"dealDamage","chance":0.5,"pseudoRandom":true,{give}}}]"#
    ));
    let mut got = Vec::new();
    for _ in 0..4 {
        hit_for(&mut f, p);
        got.push(f.resource(p, "grit"));
    }
    assert_eq!(got, [0.0, 1.0, 1.0, 2.0], "pseudo-random");

    // every
    let (mut f, p) = triggered(&format!(
        r#"[{{"type":"trigger","on":"dealDamage","every":2,{give}}}]"#
    ));
    hit_for(&mut f, p);
    assert_eq!(f.resource(p, "grit"), 0.0, "fired on the first");
    hit_for(&mut f, p);
    assert_eq!(f.resource(p, "grit"), 1.0, "didn't fire on the second");

    // resetOn
    let (mut f, p) = triggered(&format!(
        r#"[{{"type":"trigger","on":"crit","every":2,"resetOn":"nonCrit",{give}}}]"#
    ));
    let now = f.now();
    for on in ["crit", "nonCrit", "crit"] {
        f.cm.fire(Event::new(on, p, -1), now);
    }
    assert_eq!(f.resource(p, "grit"), 0.0, "fired with no two in a row");
    f.cm.fire(Event::new("crit", p, -1), now);
    assert_eq!(f.resource(p, "grit"), 1.0, "didn't fire on two in a row");

    // spendsStack
    let (mut f, p) = triggered(&format!(
        r#"[{{"type":"trigger","on":"dealDamage","spendsStack":true,{give}}}]"#
    ));
    hit_for(&mut f, p);
    assert!(
        !f.holds(p, "watch", p) && f.resource(p, "grit") == 1.0,
        "still held"
    );
    hit_for(&mut f, p);
    assert_eq!(f.resource(p, "grit"), 1.0, "fired after it was gone");
}

#[test]
fn triggers_on_a_status_life() {
    let give = GIVE_GRIT;
    // gained, once, at its stacks
    let (mut f, p) = status_fight(&[]);
    f.add_resource(p, resource("grit", 100));
    let effects: Value = serde_json::from_str(&format!(
        r#"[{{"type":"trigger","on":"statusGained",{give}}},{{"type":"trigger","on":"statusGained","atMax":true,"resets":true,"effect":{{"type":"resource","affects":"self","resource":"grit","amount":10}}}}]"#
    ))
    .unwrap();
    f.add_statuses(
        p,
        json!([{"id": "pile", "name": "Pile", "stacking": "stack", "maxStacks": 3, "effects": effects}]),
    );
    f.add_abilities(p, json!([self_buff("pile", gaining("pile"))]));
    for _ in 0..2 {
        f.use_(p, "pile");
        f.pass(0.1);
    }
    assert_eq!(f.resource(p, "grit"), 2.0, "one each");
    f.use_(p, "pile");
    f.pass(0.1);
    assert!(
        f.resource(p, "grit") == 13.0 && !f.holds(p, "pile", p),
        "grit = {}",
        f.resource(p, "grit")
    );

    // ends
    let (mut f, p) = status_fight(&[]);
    f.add_resource(p, resource("grit", 100));
    let effects: Value =
        serde_json::from_str(&format!(r#"[{{"type":"trigger","on":"statusEnds",{give}}}]"#)).unwrap();
    f.add_statuses(
        p,
        json!([{"id": "brief", "name": "Brief", "duration": 1, "effects": effects}]),
    );
    f.add_abilities(p, json!([self_buff("brief", gaining("brief"))]));
    f.use_(p, "brief");
    f.pass(0.5);
    assert_eq!(f.resource(p, "grit"), 0.0, "fired early");
    f.pass(1.0);
    assert_eq!(f.resource(p, "grit"), 1.0);

    // expires: only when it runs its full time, not when it's taken off before
    let (mut f, p) = status_fight(&[]);
    f.add_resource(p, resource("grit", 100));
    let effects: Value =
        serde_json::from_str(&format!(r#"[{{"type":"trigger","on":"statusExpires",{give}}}]"#)).unwrap();
    f.add_statuses(
        p,
        json!([{"id": "brief", "name": "Brief", "duration": 1, "effects": effects}]),
    );
    f.add_abilities(p, json!([self_buff("brief", gaining("brief"))]));
    f.use_(p, "brief");
    f.pass(0.5);
    f.cm.take_off(p, &crate::unit::StatusKey::new("brief", p));
    f.pass(1.0);
    assert_eq!(f.resource(p, "grit"), 0.0, "fired as it was taken off");
    f.use_(p, "brief");
    f.pass(1.5);
    assert_eq!(f.resource(p, "grit"), 1.0, "ran out");
}

#[test]
fn trigger_on_health_and_heals() {
    let give = GIVE_GRIT;
    let (mut f, p) = triggered(&format!(
        r#"[{{"type":"trigger","on":"healthBelow","threshold":70,{give}}},{{"type":"trigger","on":"healed",{give}}},{{"type":"trigger","on":"overheal","effect":{{"type":"resource","affects":"self","resource":"grit","amount":{{"shareOfTrigger":1}}}}}}]"#
    ));
    f.use_(p, "ouch");
    f.pass(0.5);
    // Falling past 70% fires once, and staying under doesn't again.
    assert_eq!(f.resource(p, "grit"), 1.0);
    f.use_(p, "ouch");
    f.pass(0.5);
    assert_eq!(f.resource(p, "grit"), 1.0, "still 1");
    f.use_(p, "soothe");
    f.pass(0.5);
    assert_eq!(f.resource(p, "grit"), 2.0, "after a heal");
    let u = f.cm.get_mut(p).unwrap();
    u.health = u.max_health - 4.0;
    f.use_(p, "soothe");
    f.pass(0.5);
    assert_eq!(
        f.resource(p, "grit"),
        9.0,
        "1 for the heal and 6 for what's past full"
    );
}

#[test]
fn trigger_watching_the_caster() {
    let give = GIVE_GRIT;
    let (mut f, p) = status_fight(&[]);
    f.add_resource(p, resource("grit", 100));
    let effects: Value = serde_json::from_str(&format!(
        r#"[{{"type":"trigger","of":"caster","on":"dealDamage",{give}}}]"#
    ))
    .unwrap();
    f.add_statuses(p, json!([{"id": "mark", "name": "Mark", "effects": effects}]));
    f.add_abilities(
        p,
        json!([on_dummy(
            "mark",
            json!([{"type": "status", "affects": "target", "status": "mark"}])
        )]),
    );
    f.use_(p, "mark");
    f.pass(0.1);
    hit_for(&mut f, p);
    // It lands on its holder, a dummy, who has no grit: the caster did it, and nothing's given.
    let fired = f.held(-1, "mark", p).map(|h| h.fired.len());
    assert!(fired.is_some_and(|n| n > 0), "didn't fire: {fired:?}");
}

#[test]
fn sparring_and_the_attack_table() {
    let give = GIVE_GRIT;
    for (stat, on, roll, took, more) in [
        ("dodge", "dodge", 0.1, 0.0, 0.0),
        ("parry", "parry", 0.1, 0.0, 0.0),
        ("block", "block", 0.5, 2.75 * 0.7, 0.0),
        // blockShare adds points to what a block stops.
        ("block", "block", 0.5, 2.75 * 0.5, 20.0),
    ] {
        let (mut f, p) = triggered(&format!(
            r#"[{{"type":"stat","stat":"dodge","add":-3}},{{"type":"stat","stat":"parry","add":-3}},{{"type":"stat","stat":"{stat}","add":100}},{{"type":"stat","stat":"blockShare","add":{more}}},{{"type":"trigger","on":"{on}",{give}}}]"#
        ));
        let at = f.cm.get(-1).unwrap().body.at;
        let u = f.cm.get_mut(p).unwrap();
        u.fighter.as_mut().unwrap().sparring = true;
        u.body.at = [at[0], at[1], at[2] - 5.0];
        u.body.yaw = 0.0;
        f.set_dice(roll);
        f.heard(p, &[]);
        let was = f.health(p);
        f.pass(0.4); // it swings, and lands 0.3 s on
        let got = was - f.health(p);
        assert!((got - took).abs() <= 1e-9, "{stat}: took {got}, want {took}");
        assert_eq!(f.resource(p, "grit"), 1.0, "{stat}: from the trigger");
        let hits = f.heard(p, &["hit"]);
        let last = hits.last().expect("no hit");
        assert!(
            if stat == "block" {
                last["blocked"] == true
            } else {
                last["avoided"] == stat
            },
            "{stat}: hit {last:?}"
        );
        let noted =
            f.cm.get(p)
                .unwrap()
                .fighter
                .as_ref()
                .unwrap()
                .since
                .contains_key(stat);
        assert_eq!(noted, stat != "block", "since {stat} noted");
    }
}

/// From behind you can't parry or block, though you can still dodge.
#[test]
fn behind_cant_be_parried() {
    let (mut f, p) =
        triggered(r#"[{"type":"stat","stat":"dodge","add":-3},{"type":"stat","stat":"parry","add":100}]"#);
    let at = f.cm.get(-1).unwrap().body.at;
    let u = f.cm.get_mut(p).unwrap();
    u.fighter.as_mut().unwrap().sparring = true;
    u.body.at = [at[0], at[1], at[2] + 5.0];
    u.body.yaw = 0.0; // facing away from the dummy, which is on the -z side
    let was = f.health(p);
    f.pass(0.4); // it swings, and lands 0.3 s on
    assert_eq!(was - f.health(p), 2.75);
}

#[test]
fn spar_never_kills() {
    let (mut f, p) = status_fight(&[]);
    let at = f.cm.get(-1).unwrap().body.at;
    let u = f.cm.get_mut(p).unwrap();
    u.fighter.as_mut().unwrap().sparring = true;
    u.body.at = at;
    u.health = 2.0;
    f.pass(10.0);
    assert_eq!(f.health(p), 1.0);
}

#[test]
fn haste_speeds_casts_and_ticks() {
    let per = rating_per_point(1);
    let quick = format!(r#"[{{"type":"stat","stat":"hasteRating","add":{}}}]"#, 25.0 * per);
    let (mut f, p) = status_fight(&[("quick", &quick)]);
    f.add_abilities(
        p,
        json!([{"id": "slow", "name": "slow", "target": "self", "gcd": 0, "castTime": 2}]),
    );
    f.use_(p, "quick");
    f.pass(0.1);
    f.heard(p, &[]);
    f.use_(p, "slow");
    let got = f.heard(p, &["used"]);
    assert!(got.len() == 1 && got[0]["castTime"] == 1.6, "used {got:?}");
}

/// A modify with perCount counts once for each point of a resource you have.
#[test]
fn modify_counts_a_resource() {
    let (mut f, p) = status_fight(&[(
        "strained",
        r#"[{"type":"modify","abilities":["hit"],"change":"cost","resource":"grit","add":2,"perCount":{"resource":"strain"}}]"#,
    )]);
    f.add_resource(p, resource("grit", 20));
    f.add_resource(p, resource("strain", 10));
    f.set_resource(p, "grit", 20.0);
    f.set_resource(p, "strain", 3.0);
    hit_costs(&mut f, p, json!({"resource": "grit", "amount": 1}));
    f.use_(p, "strained");
    f.pass(2.0);
    f.heard(p, &[]);
    f.use_(p, "hit");
    f.pass(1.5);
    assert_eq!(
        f.resource(p, "grit"),
        13.0,
        "after spending 1 and 2 for each of 3 strain"
    );
}

/// A resource effect with a negative amount takes the resource away, down to none.
#[test]
fn a_resource_effect_can_take_away() {
    let (mut f, p) = status_fight(&[]);
    f.add_resource(p, resource("strain", 10));
    f.set_resource(p, "strain", 7.0);
    f.add_abilities(
        p,
        json!([with_effects(
            "breathe",
            json!([{"type": "resource", "affects": "self", "resource": "strain", "amount": -5}])
        )]),
    );
    f.use_(p, "breathe");
    f.pass(0.5);
    assert_eq!(f.resource(p, "strain"), 2.0);
    f.pass(1.5);
    f.use_(p, "breathe");
    f.pass(2.0);
    assert_eq!(f.resource(p, "strain"), 0.0);
}

#[test]
fn dispel_sets_off_its_triggers() {
    let (mut f, p) = triggered(&format!(r#"[{{"type":"trigger","on":"dispel",{GIVE_GRIT}}}]"#));
    f.add_statuses(
        p,
        json!([{"id": "bad", "name": "Bad", "kind": "debuff", "dispel": "magic"}]),
    );
    f.add_abilities(
        p,
        json!([
            self_buff(
                "foul",
                json!([{"type": "status", "affects": "self", "status": "bad"}])
            ),
            self_buff(
                "clean",
                json!([{"type": "dispel", "affects": "self", "dispels": ["magic"]}])
            )
        ]),
    );
    f.use_(p, "foul");
    f.pass(0.05);
    let was = f.resource(p, "grit");
    f.use_(p, "clean");
    f.pass(0.05);
    assert_eq!(f.resource(p, "grit") - was, 1.0);
}

#[test]
fn a_triggers_consume_lands_each_stacks_effect_on_the_events_target() {
    let spend = json!({"type": "trigger", "on": "dealDamage", "abilities": ["hit"],
        "effect": {"type": "consume", "affects": "self", "status": "pile",
            "perStack": {"type": "damage", "affects": "target", "amount": 10}}});
    let class = frost_with(
        json!([
            {"id": "pile", "name": "Pile", "stacking": "stack", "maxStacks": 3, "effects": []},
            {"id": "watch", "name": "Watch", "effects": [spend]},
        ]),
        json!([
            {"id": "pile", "name": "pile", "target": "self", "gcd": 0,
                "effects": [{"type": "status", "affects": "self", "status": "pile"}]},
            {"id": "watch", "name": "watch", "target": "self", "gcd": 0,
                "effects": [{"type": "status", "affects": "self", "status": "watch"}]},
            {"id": "hit", "name": "hit", "target": "enemy", "gcd": 0, "range": 100,
                "effects": [{"type": "damage", "affects": "target", "school": "holy", "amount": 100}]},
        ]),
    );
    let (mut f, p) = Fight::fighting_as(class);
    f.roomy(p);
    for id in ["watch", "pile", "pile"] {
        f.use_(p, id);
        f.pass(0.1);
    }
    // 100 from the hit, and 10 for each of the two stacks it uses up, on the dummy it hit.
    assert_eq!(hit_for(&mut f, p), 120.0);
}

/// A share of weaponSpeed gives as much more as the main hand weapon is slower, so what a swing
/// gives a second evens out across weapons.
#[test]
fn a_share_of_weapon_speed_follows_the_main_hand() {
    for speed in [2.0, 3.5] {
        let (mut f, p) = triggered(
            r#"[{"type":"trigger","on":"dealDamage","effect":{"type":"resource","affects":"self","resource":"grit","amount":{"shareOf":{"of":"weaponSpeed","share":4}}}}]"#,
        );
        f.cm.get_mut(p).unwrap().base.weapon.speed = speed;
        hit_for(&mut f, p);
        assert_eq!(f.resource(p, "grit"), 4.0 * speed, "at {speed} s");
    }
}

/// A stat's or a modify's multiplyByLevel reads its multiplier off the holder's level.
#[test]
fn a_multiplier_can_follow_the_holders_level() {
    let (mut f, p) = triggered("[]");
    let plain = hit_for(&mut f, p);
    let level = f.cm.get(p).unwrap().base.level;
    let curve = json!([[level, 1.5], [level + 10, 3.0]]);
    for watch in [
        json!([{"type": "stat", "stat": "damageDone", "multiplyByLevel": curve}]),
        json!([{"type": "modify", "change": "damage", "multiplyByLevel": curve}]),
    ] {
        let (mut f, p) = triggered(&watch.to_string());
        let got = hit_for(&mut f, p);
        assert!((got - plain * 1.5).abs() < 1e-6, "{watch}: {got} for {plain}");
        f.cm.get_mut(p).unwrap().base.level = level + 10;
        let got = hit_for(&mut f, p);
        assert!(got > plain * 2.0, "{watch}: {got} ten levels on");
    }
}

/// A mob's swing goes through its own damageDone and fires dealDamage, so a status on it can
/// weaken its swings and hear of them.
#[test]
fn a_mobs_swing_counts_its_statuses() {
    let swing = |on_mob: &str| {
        let (mut f, p) =
            triggered(r#"[{"type":"stat","stat":"dodge","add":-3},{"type":"stat","stat":"parry","add":-3}]"#);
        f.add_statuses(
            p,
            serde_json::from_str(&format!(r#"[{{"id":"weak","name":"Weak","effects":{on_mob}}}]"#)).unwrap(),
        );
        f.put_on(-1, "weak", p);
        let at = f.cm.get(-1).unwrap().body.at;
        let u = f.cm.get_mut(p).unwrap();
        u.fighter.as_mut().unwrap().sparring = true;
        u.body.at = [at[0], at[1], at[2] - 5.0];
        u.body.yaw = 0.0;
        f.set_dice(0.5);
        let was = f.health(p);
        f.pass(0.4);
        (was - f.health(p), f.resource(p, "grit"))
    };
    let (plain, _) = swing("[]");
    assert!(plain > 0.0, "it didn't swing");
    let (weak, grit) = swing(&format!(
        r#"[{{"type":"stat","stat":"damageDone","multiply":0.5}},{{"type":"trigger","on":"dealDamage",{GIVE_GRIT}}}]"#
    ));
    assert!((weak - plain / 2.0).abs() < 1e-6, "took {weak} of {plain}");
    assert_eq!(grit, 1.0, "its dealDamage fired");
    for (other_is, want) in [("caster", 1.0), ("notCaster", 0.0)] {
        let (_, grit) = swing(&format!(
            r#"[{{"type":"trigger","on":"dealDamage","otherIs":"{other_is}",{GIVE_GRIT}}}]"#
        ));
        assert_eq!(grit, want, "otherIs {other_is}, when it hits whoever put it on");
    }
}
