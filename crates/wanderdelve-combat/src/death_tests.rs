//! death_test.go's tests of players dying, lying dead, releasing, coming back and being raised,
//! with mobMinds_test.go's of a player killed by a mob, and mobs_test.go's of mobs dying and
//! coming back. What's shown of a ghost's body and checking movement are the server's.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_rules::combat::{Class, GHOST_ID, WEAKNESS_ID};
use wanderdelve_world::{Creature, Levels, PLACE_SPREAD_FT, Placed, SPAWN_SPREAD_FT, Spot};

use crate::death::{Graveyard, KeptDeath, Life, OFFER_LASTS, RELEASE_AFTER, corpse_id};
use crate::harness::{Fight, frost, goblin};
use crate::time::{MINUTE, secs};
use crate::{Duration, Held, StatusKey};

const MEAN: i64 = -2;

/// Frost with what every class has, as graveyardWorld gives its classes.
pub(crate) fn frost_builtins() -> Arc<Class> {
    let mut c: Class = serde_json::from_value(frost()).expect("a class");
    c.with_builtins();
    Arc::new(c)
}

/// graveyardWorld: fightingWorld with a graveyard far from its mobs, and another farther.
pub(crate) fn graveyard_world() -> Fight {
    let mut f = Fight::goblins_alone(0.5, goblin("gobl0001", "Goblin", "hostile"));
    f.cm.state.graveyards = vec![
        Graveyard {
            id: "hill".into(),
            name: "Hill Graveyard".into(),
            at: [2300.0, 0.0, 2300.0],
        },
        Graveyard {
            id: "far".into(),
            name: "Far Graveyard".into(),
            at: [9000.0, 0.0, 9000.0],
        },
    ];
    f
}

/// Lays a player down dead at (2000, 0, 2000).
pub(crate) fn kill_at_2000(f: &mut Fight, p: i64) {
    f.cm.teleport(p, "main", [2000.0, 0.0, 2000.0]);
    f.cm.set_health(p, 0.0);
    let now = f.now();
    f.cm.fall_dead(p, now);
}

/// dying: a character with a class, at a level, far from the mobs, killed.
fn dying(level: i64) -> (Fight, i64) {
    let mut f = graveyard_world();
    let p = f.enter(1, Some(frost_builtins()), level);
    kill_at_2000(&mut f, p);
    (f, p)
}

fn life(f: &Fight, p: i64) -> Life {
    f.cm.death(p).unwrap().state
}

/// The errors a player's log has had since it last heard.
fn errors_heard(f: &mut Fight, p: i64) -> Vec<String> {
    f.heard(p, &["log"])
        .into_iter()
        .filter(|m| m["kind"] == "error")
        .map(|m| m["text"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_dead_player_lies_still_and_cant_act() {
    let (mut f, p) = dying(5);
    assert!(
        life(&f, p) == Life::Dead && f.cm.dead(p) && f.cm.fallen(p),
        "death {:?}",
        f.cm.death(p)
    );
    assert_eq!(f.cm.state.deaths[&p].state, Life::Dead, "the server wasn't told");
    assert_eq!(f.cm.dead_message(p), "You can't do that while you're dead.");
    let heard = f.heard(p, &["log", "died", "death"]);
    let types: Vec<&str> = heard.iter().map(|m| m["type"].as_str().unwrap()).collect();
    assert!(
        heard[0]["text"] == "You died." && types[1..] == ["died", "death"] && heard[2]["releaseIn"] == 360.0,
        "it heard {heard:?}"
    );
    assert_eq!(f.cm.state.fell, [p]);
}

#[test]
fn releasing_makes_a_ghost_at_the_nearest_graveyard() {
    let (mut f, p) = dying(5);
    f.heard(p, &[]);
    f.cm.release_for(p);
    assert_eq!(life(&f, p), Life::Ghost);
    assert_eq!(f.cm.dead_message(p), "You can't do that while you're a ghost.");
    assert_eq!(f.at(p), [2300.0, 0.0, 2300.0], "the ghost is at {:?}", f.at(p));
    let corpse = f.cm.death(p).unwrap().corpse.clone();
    assert!(
        corpse.as_ref().is_some_and(|c| c.at == [2000.0, 0.0, 2000.0]),
        "the body is at {corpse:?}"
    );
    assert!(f.holds(p, GHOST_ID, p), "it isn't a ghost");
    let m = f.heard(p, &["death"]);
    assert!(
        m.len() == 1 && m[0]["state"] == "ghost" && m[0]["corpse"]["at"][0] == 2000.0,
        "it heard {m:?}"
    );
    assert_eq!(f.cm.state.deaths[&p].state, Life::Ghost, "the server wasn't told");
    assert_eq!(
        f.cm.state.arrivals,
        [("main".to_string(), [2300.0, 0.0, 2300.0], PLACE_SPREAD_FT)],
        "it doesn't arrive within a graveyard's spread"
    );
}

#[test]
fn a_ghost_sent_to_the_spawn_arrives_within_a_spawn_s_spread() {
    let (mut f, p) = dying(5);
    f.cm.state.graveyards = vec![Graveyard {
        id: Graveyard::SPAWN.into(),
        name: String::new(),
        at: [2300.0, 0.0, 2300.0],
    }];
    f.cm.release_for(p);
    assert_eq!(
        f.cm.state.arrivals,
        [("main".to_string(), [2300.0, 0.0, 2300.0], SPAWN_SPREAD_FT)]
    );
}

#[test]
fn a_dead_player_releases_after_six_minutes() {
    let (mut f, p) = dying(5);
    f.pass(0.1);
    assert_eq!(life(&f, p), Life::Dead, "it released at once");
    f.wait(secs(RELEASE_AFTER));
    f.tick();
    assert_eq!(life(&f, p), Life::Ghost, "after six minutes");
}

#[test]
fn a_ghost_comes_back_where_it_stands_near_its_body() {
    let (mut f, p) = dying(5);
    f.cm.release_for(p);
    f.heard(p, &[]);
    f.cm.resurrect_for(p, false);
    assert!(
        life(&f, p) == Life::Ghost && errors_heard(&mut f, p).len() == 1,
        "it came back far from its body"
    );
    // 100 ft from its body, which lies at (2000, 0, 2000).
    f.cm.teleport(p, "main", [2100.0, 0.0, 2000.0]);
    f.cm.resurrect_for(p, false);
    let d = f.cm.death(p).unwrap();
    assert!(
        d.state == Life::Alive && !f.cm.dead(p) && d.corpse.is_none(),
        "death {d:?}"
    );
    let u = f.cm.get(p).unwrap();
    assert!(
        u.body.at == [2100.0, 0.0, 2000.0] && u.health == u.max_health / 2.0,
        "at {:?} with {} of {} health",
        u.body.at,
        u.health,
        u.max_health
    );
    assert!(
        !f.holds(p, GHOST_ID, p) && !f.holds(p, WEAKNESS_ID, p),
        "it still holds the ghost or weakness"
    );
}

#[test]
fn the_spirit_healer_leaves_you_weak_from_level_11() {
    for (level, lasts) in [(10, 0), (11, MINUTE), (15, 5 * MINUTE), (20, 10 * MINUTE)] {
        let (mut f, p) = dying(level);
        f.cm.release_for(p);
        f.cm.resurrect_for(p, true);
        assert_eq!(life(&f, p), Life::Alive, "level {level}");
        let now = f.now();
        let held: Option<Duration> = f.held(p, WEAKNESS_ID, p).map(|h| h.until.sub(now));
        match held {
            Some(_) if lasts == 0 => panic!("level {level}: it's weak"),
            Some(d) if d != lasts => panic!("level {level}: weakness for {d}, want {lasts}"),
            None if lasts > 0 => panic!("level {level}: it isn't weak"),
            _ => {}
        }
    }
}

#[test]
fn the_spirit_healer_is_only_at_a_graveyard() {
    let (mut f, p) = dying(5);
    f.cm.release_for(p);
    f.cm.teleport(p, "main", [2500.0, 0.0, 2300.0]);
    f.heard(p, &[]);
    f.cm.resurrect_for(p, true);
    assert!(
        life(&f, p) == Life::Ghost && errors_heard(&mut f, p).len() == 1,
        "it came back away from the graveyard"
    );
}

#[test]
fn mobs_leave_ghosts_alone() {
    let (mut f, p) = dying(5);
    f.cm.release_for(p);
    f.cm.teleport(p, "main", [100.0, 0.0, 130.0]); // by the mean goblin
    f.pass(0.5);
    assert_ne!(
        f.mind(MEAN).mode,
        "fight",
        "the goblin is fighting {}",
        f.mind(MEAN).target
    );
}

#[test]
fn death_is_kept_across_visits() {
    let (mut f, p) = dying(5);
    f.cm.release_for(p);
    let k = f.cm.death_kept(p);
    assert!(
        k.as_ref()
            .is_some_and(|k| k.state == "ghost" && k.corpse.is_some()),
        "kept {k:?}"
    );

    let mut f = graveyard_world();
    let back = f.enter(1, Some(frost_builtins()), 1);
    f.cm.teleport(back, "main", [2300.0, 0.0, 2300.0]);
    let now = f.now();
    f.cm.restore_death(back, k.as_ref(), now);
    f.cm.send_death(back, now);
    let d = f.cm.death(back).unwrap();
    assert!(
        d.state == Life::Ghost && d.corpse.as_ref().is_some_and(|c| c.at == [2000.0, 0.0, 2000.0]),
        "it came back {d:?}"
    );
    assert!(f.holds(back, GHOST_ID, back), "it isn't a ghost");
    let m = f.heard(back, &["death"]);
    assert!(m.len() == 1 && m[0]["state"] == "ghost", "it heard {m:?}");

    // One kept lying dead comes back dead, with no body yet.
    let mut f = graveyard_world();
    let dead = f.enter(1, Some(frost_builtins()), 1);
    let kept = KeptDeath {
        state: "dead".into(),
        died_at: now,
        corpse: None,
    };
    f.cm.restore_death(dead, Some(&kept), now);
    let d = f.cm.death(dead).unwrap();
    assert!(
        d.state == Life::Dead && d.corpse.is_none() && f.health(dead) == 0.0,
        "it came back {d:?}"
    );
}

#[test]
fn a_ghosts_body_stays_for_others_to_see() {
    let mut f = graveyard_world();
    let p = f.enter(1, Some(frost_builtins()), 1);
    let friend = f.enter(2, Some(frost_builtins()), 1);
    f.cm.teleport(friend, "main", [2050.0, 0.0, 2000.0]);
    kill_at_2000(&mut f, p);
    let now = f.now();
    assert!(!f.cm.untargetable(p, now), "a player lying dead can't be picked");
    f.cm.release_for(p);
    let body = corpse_id(p);
    assert_eq!(f.cm.state.bodies, [(p, false)], "the body wasn't shown");
    assert_eq!(f.cm.body_of(body), Some(p), "the body isn't the ghost's");
    assert_eq!(f.cm.body_of(corpse_id(friend)), None, "the living have bodies");

    f.cm.teleport(p, "main", [2010.0, 0.0, 2000.0]);
    f.cm.resurrect_for(p, false);
    assert!(
        f.cm.state.bodies == [(p, false), (p, true)] && f.cm.body_of(body).is_none(),
        "the body stayed after it came back"
    );
}

/// raising: a healer with a Raise ability by a player lying dead.
fn raising() -> (Fight, i64, i64) {
    let mut f = graveyard_world();
    let p = f.enter(1, Some(frost_builtins()), 1);
    let healer = f.enter(2, Some(frost_builtins()), 1);
    f.cm.teleport(healer, "main", [2030.0, 0.0, 2000.0]);
    f.add_abilities(
        healer,
        json!([{"id": "raise", "name": "Raise", "target": "ally", "gcd": 0, "range": 40,
            "effects": [{"type": "resurrect", "affects": "target", "health": 35}]}]),
    );
    kill_at_2000(&mut f, p);
    (f, p, healer)
}

#[test]
fn raising_a_player_lying_dead_asks_it_and_brings_it_back() {
    let (mut f, p, healer) = raising();
    f.heard(p, &[]);
    f.use_on(healer, "raise", p);
    f.pass(0.2);
    let m = f.heard(p, &["resurrectOffer"]);
    assert!(
        m.len() == 1 && m[0]["from"] == healer && m[0]["name"] == "C2",
        "it heard {m:?}"
    );
    assert_eq!(life(&f, p), Life::Dead, "it came back before it accepted");
    f.cm.accept_for(p, true);
    let u = f.cm.get(p).unwrap();
    assert!(
        life(&f, p) == Life::Alive
            && u.body.at == [2000.0, 0.0, 2000.0]
            && (u.health == (u.max_health * 0.35).round() || u.health == u.max_health * 0.35),
        "death {:?} at {:?} with {} of {}",
        life(&f, p),
        u.body.at,
        u.health,
        u.max_health
    );
    assert!(!f.holds(p, WEAKNESS_ID, p), "it came back weak");
}

#[test]
fn raising_a_ghosts_body_brings_it_back_there() {
    let (mut f, p, healer) = raising();
    f.cm.release_for(p);
    f.heard(p, &[]);
    f.use_on(healer, "raise", corpse_id(p));
    f.pass(0.2);
    assert_eq!(f.heard(p, &["resurrectOffer"]).len(), 1, "the ghost wasn't asked");
    f.cm.accept_for(p, false);
    assert!(
        life(&f, p) == Life::Ghost && f.cm.death(p).unwrap().offer.is_none(),
        "turning it down brought it back"
    );
    f.use_on(healer, "raise", corpse_id(p));
    f.pass(0.2);
    f.wait(secs(OFFER_LASTS) + 1.0);
    f.cm.accept_for(p, true);
    assert_eq!(life(&f, p), Life::Ghost, "it accepted after the offer ran out");
    f.use_on(healer, "raise", corpse_id(p));
    f.pass(0.2);
    f.cm.accept_for(p, true);
    assert!(
        life(&f, p) == Life::Alive && f.at(p) == [2000.0, 0.0, 2000.0],
        "it's {:?} at {:?}",
        life(&f, p),
        f.at(p)
    );
}

#[test]
fn raising_needs_someone_dead() {
    let (mut f, p, healer) = raising();
    let (now, at) = (f.now(), f.at(p));
    f.cm.resurrect(p, "main", at, 1.0, false, now);
    f.heard(healer, &[]);
    f.use_on(healer, "raise", p);
    f.pass(0.2);
    f.refusal(healer, "you need a dead ally targeted");
}

#[test]
fn a_status_kept_through_death_stays_on_when_you_die() {
    let mut f = graveyard_world();
    let p = f.enter(1, Some(frost_builtins()), 5);
    let now = f.now();
    for (id, kept, lasts) in [("flask", true, 7200.0), ("elixir", false, 3600.0)] {
        let def: wanderdelve_rules::combat::Status = serde_json::from_value(json!({
            "id": id, "name": id, "kind": "buff", "duration": lasts, "keptThroughDeath": kept
        }))
        .expect("a status");
        let mut held = Held::new(Arc::new(def), "", None, now);
        held.until = now.add(crate::time::seconds(lasts));
        held.serial = f.cm.serial();
        f.cm.get_mut(p)
            .unwrap()
            .statuses
            .insert(StatusKey::new(id, p), held);
    }
    f.cm.set_health(p, 0.0);
    f.cm.fall_dead(p, now);
    assert!(
        f.holds(p, "flask", p) && !f.holds(p, "elixir", p),
        "after dying it holds {:?}",
        f.cm.get(p).unwrap().statuses.keys().collect::<Vec<_>>()
    );
}

/// mobMinds_test.go's: a mob's blows kill a player, which lies where it fell, after hearing the
/// blow that killed it, and the mob goes home.
#[test]
fn a_player_killed_by_a_mob_lies_where_it_fell() {
    let mean = Creature {
        damage: 1000.0,
        ..goblin("gobl0001", "Goblin", "hostile")
    };
    let (mut f, p) = Fight::goblins_as(0.99, mean); // nothing's avoided
    f.teleport(p, "main", [100.0, 0.0, 130.0]);
    f.heard(p, &[]);
    let mut heard: Vec<Value> = Vec::new();
    for _ in 0..60 {
        if f.cm.fallen(p) {
            break;
        }
        f.pass(0.05);
        heard.extend(f.heard(p, &["log", "hit"]));
    }
    assert!(
        life(&f, p) == Life::Dead && f.health(p) == 0.0 && f.at(p) == [100.0, 0.0, 130.0],
        "after dying: health {} at {:?}",
        f.health(p),
        f.at(p)
    );
    let mind = f.mind(MEAN);
    assert!(mind.mode != "fight" && mind.target == 0, "the goblin is {mind:?}");
    // It hears the blow that killed it, and then that it died.
    let last_hit = heard.iter().rposition(|m| m["type"] == "hit");
    let died = heard.iter().position(|m| m["text"] == "You died.");
    assert!(
        last_hit.is_some() && died.is_some() && last_hit < died,
        "the last hit came at {last_hit:?}, and dying at {died:?}"
    );
}

/// mobs_test.go's goblin: half a normal mob's health.
fn half_goblin() -> Creature {
    Creature {
        id: "gobl0001".into(),
        name: "Goblin".into(),
        look: json!({"body": "goblin"}),
        health: 0.5,
        ..Creature::default()
    }
}

/// mobWorld's goblin at level 3, facing +x, and a player with Frost.
fn mob_world(respawn: f64) -> (Fight, i64, i64) {
    let mut f = Fight::new();
    f.set_dice(0.5);
    let gob = -2;
    let placed = Placed {
        id: "p1".into(),
        creature: "gobl0001".into(),
        continent: "main".into(),
        at: Spot([100.0, 50.0, 110.0]),
        yaw: 90.0,
        levels: Some(Levels([3, 3])),
        respawn,
        ..Placed::default()
    };
    f.cm.add_placed(gob, &placed, Arc::new(half_goblin()), None);
    let p = f.enter(1, Some(crate::harness::class_of(frost())), 1);
    (f, p, gob)
}

/// mobs_test.go's: at no health a mob dies, can't be targeted, and comes back where it was
/// after its respawn time.
#[test]
fn a_mob_dies_and_comes_back_after_its_respawn() {
    let (mut f, p, gob) = mob_world(30.0);
    f.heard(p, &[]);
    let now = f.now();
    f.cm.harm(Some(p), gob, 1000.0, &mut Default::default(), None, now);
    let u = f.cm.get(gob).unwrap();
    let damage = u.mob.as_ref().unwrap().damage;
    assert!(
        u.health == 0.0 && u.body.dead && f.cm.untargetable(gob, now) && damage == 0.0,
        "health {}, dead {}, tally {damage}",
        u.health,
        u.body.dead
    );
    let died = f.heard(p, &["died"]);
    assert!(died.len() == 1 && died[0]["id"] == gob, "died = {died:?}");
    // What was on its way when it died doesn't land on the body.
    let zap: wanderdelve_rules::combat::Effect =
        serde_json::from_value(json!({"type": "damage", "affects": "target", "amount": 5})).unwrap();
    f.cm.land(p, 0, &zap, gob, 1, now);
    let hits = f.heard(p, &["hit"]);
    assert!(
        hits.is_empty() && f.health(gob) == 0.0,
        "hits on the body = {hits:?}"
    );
    f.cm.get_mut(gob).unwrap().body.at[0] = 500.0; // where it fell
    f.pass(29.0);
    assert!(f.cm.get(gob).unwrap().body.dead, "came back early");
    f.pass(1.1);
    let back = f.cm.get(gob).unwrap();
    assert!(
        !back.body.dead && back.health == 36.0 && back.body.at[0] == 100.0 && back.body.level == 3,
        "came back as {:?}, health {}",
        back.body,
        back.health
    );
    let came = &f.cm.state.came_back;
    assert!(
        came.len() == 1 && came[0].1[0] == 100.0 && came[0].2[0] == 500.0,
        "came back {came:?}"
    );
}

/// mobs_test.go's: a mob killed on the move stops where it falls, and those near hear it stop.
#[test]
fn a_mob_killed_on_the_move_stops_where_it_falls() {
    let (mut f, p) = Fight::goblins(0.5);
    f.pass(0.05);
    f.cm.get_mut(MEAN).unwrap().body.mv = wanderdelve_protocol::messages::Move {
        forward: 1,
        gait: "run".into(),
        ..Default::default()
    };
    f.heard(p, &[]);
    let (now, n) = (f.now(), f.health(MEAN) + 1.0);
    f.cm.harm(Some(p), MEAN, n, &mut Default::default(), None, now);
    let still = wanderdelve_protocol::messages::Move {
        gait: "run".into(),
        ..Default::default()
    };
    let u = f.cm.get(MEAN).unwrap();
    assert!(
        u.body.dead && u.body.mv == still,
        "dead {}, moving {:?}",
        u.body.dead,
        u.body.mv
    );
    let stopped = f
        .heard(p, &["moved"])
        .iter()
        .any(|m| m["id"] == MEAN && m["move"]["forward"] == 0);
    assert!(stopped, "no one was told it stopped");
}

#[test]
fn corpse_ids_lie_past_every_mob() {
    assert_eq!(corpse_id(1), -(1 << 40) - 1);
}
