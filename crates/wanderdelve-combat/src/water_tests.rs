//! water_test.go's tests of breath and fatigue, and combat_state_test.go's of combat on a state of
//! its own.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;

use crate::harness::Fight;
use crate::time::secs;
use crate::{BREATH_S, COMBAT_TICK, FATIGUE_S, Held, MobPart, StatusKey, Unit};

/// Ground made of a floor and a water surface at each place, as the Go tests' groundOf.
struct Flat(fn(f64, f64) -> (f64, f64, &'static str));

impl NavGround for Flat {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        let (ground, water, water_type) = (self.0)(x, z);
        Ok(Some(Sample {
            ground,
            water,
            water_type,
            ..Sample::default()
        }))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// A lake 55 ft deep everywhere (movement_test.go's deepLake).
fn deep_lake() -> Arc<dyn NavGround> {
    Arc::new(Flat(|_, _| (0.0, 55.0, "lake")))
}

/// Land at 50 west of x = 0, and sea east of it, its bottom at 0 and its surface at 55.
fn coast() -> Arc<dyn NavGround> {
    Arc::new(Flat(|x, _| {
        if x < 0.0 {
            (50.0, f64::NAN, "")
        } else {
            (0.0, 55.0, "sea")
        }
    }))
}

/// A Frost player on this ground (water_test.go's fakeCombat with its ground set).
fn swimming(g: Arc<dyn NavGround>) -> (Fight, i64) {
    let (mut f, p) = Fight::fighting();
    f.cm.state.grounds.insert("main".into(), g);
    // As water_test.go's fakeCombat, whose player hasn't breathed yet: the tick getting the fight
    // going breathed on no ground.
    f.cm.get_mut(p).unwrap().fighter.as_mut().unwrap().air.started = false;
    (f, p)
}

/// Runs a player's breath and fatigue for `s` seconds, a tick at a time, keeping what it heard.
fn breathing(f: &mut Fight, p: i64, s: f64, heard: &mut Vec<Value>) {
    let dt = secs(COMBAT_TICK);
    for _ in 0..(s / dt).round() as i64 {
        f.wait(dt);
        let now = f.now();
        f.cm.breathe(p, dt, now);
    }
    heard.extend(f.heard(p, &["hit", "breath", "fatigue"]));
}

fn drownings(heard: &[Value], environment: &str) -> usize {
    heard
        .iter()
        .filter(|m| m["type"] == "hit" && m["environment"] == environment)
        .count()
}

fn at_y(f: &mut Fight, p: i64, y: f64) {
    f.cm.get_mut(p).unwrap().body.at[1] = y;
}

fn air(f: &Fight, p: i64) -> &crate::Airs {
    &f.cm.get(p).unwrap().fighter.as_ref().unwrap().air
}

#[test]
fn drowning() {
    let (mut f, p) = swimming(deep_lake());
    let most = f.cm.get(p).unwrap().max_health;
    let mut heard = Vec::new();

    // At the surface, its head's out.
    at_y(&mut f, p, 50.5);
    breathing(&mut f, p, 90.0, &mut heard);
    assert!(
        drownings(&heard, "drowning") == 0 && air(&f, p).breath.left == BREATH_S,
        "drowned at the surface"
    );

    // Under, its breath lasts a minute, and then it takes a tenth of its health every 2 s.
    at_y(&mut f, p, 20.0);
    breathing(&mut f, p, 59.0, &mut heard);
    assert_eq!(drownings(&heard, "drowning"), 0, "drowned with breath left");
    breathing(&mut f, p, 5.5, &mut heard);
    assert_eq!(drownings(&heard, "drowning"), 3, "in 4.5 s out of breath");
    let want = most * 0.7;
    assert!(
        (f.health(p) - want).abs() <= 0.01,
        "health = {}, want {want}",
        f.health(p)
    );
    let told: Vec<&Value> = heard.iter().filter(|m| m["type"] == "breath").collect();
    assert!(
        told.len() == 1 && told[0]["rate"] == -1.0 && told[0]["most"] == BREATH_S,
        "told = {told:?}"
    );

    // Back up, it fills ten times as fast, and its bar goes once it's full.
    at_y(&mut f, p, 50.5);
    breathing(&mut f, p, 6.5, &mut heard);
    let b = air(&f, p).breath;
    assert!(
        b.left == BREATH_S && b.told == 0.0,
        "breath = {b:?} after surfacing"
    );
}

/// A status of these effects, held by p from p.
fn hold(f: &mut Fight, p: i64, id: &str, effects: Value) {
    let def = serde_json::from_value(json!({"id": id, "effects": effects})).unwrap();
    let now = f.now();
    let mut held = Held::new(Arc::new(def), "", None, now);
    held.serial = f.cm.serial();
    f.cm.get_mut(p)
        .unwrap()
        .statuses
        .insert(StatusKey::new(id, p), held);
}

#[test]
fn water_breathing() {
    let (mut f, p) = swimming(deep_lake());
    at_y(&mut f, p, 20.0);
    hold(&mut f, p, "gills", json!([{"type": "waterBreathing"}]));
    let mut heard = Vec::new();
    breathing(&mut f, p, 90.0, &mut heard);
    assert!(
        drownings(&heard, "drowning") == 0 && air(&f, p).breath.left == BREATH_S,
        "drowned breathing water"
    );
}

#[test]
fn fatigue() {
    let (mut f, p) = swimming(coast());
    f.cm.get_mut(p).unwrap().body.at = [400.0, 50.5, 0.0];
    let mut heard = Vec::new();
    // Within reach of land, it swims as long as it likes.
    breathing(&mut f, p, 90.0, &mut heard);
    assert!(
        drownings(&heard, "fatigue") == 0 && air(&f, p).fatigue.left == FATIGUE_S,
        "tired near land"
    );
    // Out in the open sea it tires in a minute, at the surface as much as under it.
    f.cm.get_mut(p).unwrap().body.at[0] = 500.0;
    breathing(&mut f, p, 61.5, &mut heard);
    assert!(
        drownings(&heard, "fatigue") == 1 && drownings(&heard, "drowning") == 0,
        "heard = {heard:?}"
    );
}

/// A dead player's bars fill, and go.
#[test]
fn dying_fills_breath() {
    let (mut f, p) = swimming(deep_lake());
    at_y(&mut f, p, 20.0);
    breathing(&mut f, p, 10.0, &mut Vec::new());
    f.cm.unbreathe(p);
    let b = air(&f, p).breath;
    assert!(b.left == BREATH_S && b.told == 0.0, "breath = {b:?}");
}

#[test]
fn more_breath() {
    let (mut f, p) = swimming(deep_lake());
    at_y(&mut f, p, 20.0);
    hold(
        &mut f,
        p,
        "lungs",
        json!([{"type": "stat", "stat": "breath", "add": 120}]),
    );
    let mut heard = Vec::new();
    breathing(&mut f, p, 175.0, &mut heard);
    assert_eq!(
        drownings(&heard, "drowning"),
        0,
        "drowned with 3 minutes of breath"
    );
    breathing(&mut f, p, 10.0, &mut heard);
    assert_ne!(drownings(&heard, "drowning"), 0, "never drowned");
    let told: Vec<&Value> = heard.iter().filter(|m| m["type"] == "breath").collect();
    assert!(
        !told.is_empty() && told[0]["most"] == BREATH_S + 120.0,
        "told = {told:?}"
    );
}

/// A mob that isn't a training dummy keeps the damage, and tallies none; a refusal goes to the
/// player alone; and a heal with no ally targeted goes on the player (combat_state_test.go).
#[test]
fn combat_runs_on_any_state() {
    let (mut f, p) = Fight::fighting();
    f.cm.remove(-1);
    let mut m = Unit::new(
        -1,
        wanderdelve_rules::combat::plain(crate::DUMMY_HEALTH),
        crate::DUMMY_HEALTH,
    );
    m.body.continent = "main".into();
    m.body.at = [100.0, 0.0, 120.0];
    m.mob = Some(MobPart::default());
    f.cm.insert(m);
    f.wait(2.0);
    f.heard(p, &[]);
    f.use_(p, "zap");
    f.tick();
    let hits = f.heard(p, &["used", "hit"]);
    assert!(hits.len() == 2 && hits[0]["type"] == "used", "heard {hits:?}");
    assert!(
        hits[1]["on"] == -1 && hits[1]["amount"] == 10.0 && hits[1].get("dps").is_none(),
        "hit = {:?}",
        hits[1]
    );
    assert_eq!(f.health(-1), crate::DUMMY_HEALTH - 10.0);
    assert_eq!(f.damage(-1), 0.0);

    f.cm.get_mut(-1).unwrap().body.at[2] = 200.0;
    f.wait(2.0);
    f.use_(p, "jab");
    f.refusal(p, "out of range");

    f.cm.get_mut(-1).unwrap().body.at[2] = 120.0;
    let before = f.health(p);
    f.use_(p, "mend");
    f.tick();
    let hits = f.heard(p, &["hit"]);
    let h = hits.last().unwrap();
    assert!(
        h["effect"] == "heal" && h["on"] == p && h["amount"] == 9.0,
        "mending with a dummy targeted: {h:?}"
    );
    let over = h["overhealed"].as_f64().unwrap_or(0.0);
    assert_eq!(9.0 - over, f.health(p) - before);
}

/// A cave under ground at 50, its floor at -39, flooded from -40 to `level`, of `liquid`, under a
/// ceiling at -16.
struct CavePool(f64, wanderdelve_ground::cave_pools::Liquid);

impl NavGround for CavePool {
    fn at(&self, _x: f64, _z: f64) -> Result<Option<Sample>> {
        Ok(Some(Sample {
            ground: 50.0,
            water: f64::NAN,
            floors: vec![-39.0],
            floor_slopes: vec![0.0],
            pools: vec![wanderdelve_ground::cave_pools::Wet {
                bottom: -40.0,
                ceiling: -16.0,
                level: self.0,
                liquid: self.1,
                flow: None,
                pool: 0,
                light: Default::default(),
            }],
            ..Sample::default()
        }))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

#[test]
fn under_a_caves_water_its_breath_runs_out_but_never_in_lava() {
    use wanderdelve_ground::cave_pools::Liquid;
    let (mut f, p) = swimming(Arc::new(CavePool(-30.0, Liquid::Water)));
    let mut heard = Vec::new();
    at_y(&mut f, p, -34.5);
    breathing(&mut f, p, 5.0, &mut heard);
    assert_eq!(air(&f, p).breath.left, BREATH_S, "at its surface, its head's out");
    at_y(&mut f, p, -38.0);
    breathing(&mut f, p, 65.0, &mut heard);
    assert!(drownings(&heard, "drowning") > 0, "drowned under it");

    let (mut f, p) = swimming(Arc::new(CavePool(-20.0, Liquid::Lava)));
    let mut heard = Vec::new();
    at_y(&mut f, p, -38.0);
    breathing(&mut f, p, 65.0, &mut heard);
    assert_eq!(drownings(&heard, "drowning"), 0, "lava doesn't drown");

    // It burns a twentieth of its most health as it touches it and each second it stays.
    let (mut f, p) = swimming(Arc::new(CavePool(-30.0, Liquid::Lava)));
    let most = f.cm.get(p).unwrap().max_health;
    let mut heard = Vec::new();
    at_y(&mut f, p, -33.0);
    breathing(&mut f, p, 3.5, &mut heard);
    assert_eq!(drownings(&heard, "lava"), 4);
    let want = most * 0.8;
    assert!(
        (f.health(p) - want).abs() <= 0.01,
        "health = {}, want {want}",
        f.health(p)
    );
    at_y(&mut f, p, -20.0);
    breathing(&mut f, p, 3.0, &mut heard);
    assert_eq!(drownings(&heard, "lava"), 4, "out of it, it doesn't");
}
