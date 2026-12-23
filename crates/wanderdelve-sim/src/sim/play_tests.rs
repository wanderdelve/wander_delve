//! How a sim's bot plays: from range, kiting, sloppily, with potions, fleeing, by a rotation,
//! and walking by the server's way.

use std::path::PathBuf;
use std::sync::Arc;

use wanderdelve_combat::sim::SimClass;
use wanderdelve_ground::{Result as GroundResult, Sample};
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{ClientMessage, ServerMessage};
use wanderdelve_protocol::rails::{Character, Position};
use wanderdelve_rules::rotation;
use wanderdelve_server::game::sim::{SimConn, SimGame, SimSetup};
use wanderdelve_world::{Arrival, Continent, OfferedOrigin};

use super::tests::{boar, fixture};
use super::*;
use wanderdelve_bots::{Controls, State, Strategy};

#[test]
fn a_bot_engages_from_range() {
    let mut s = boar();
    s.distance = 60.0;
    let r = once(&s, 1).expect("a run");
    assert!(r.won && r.engage >= 1.0, "{r:?}");
}

#[test]
fn the_arena_has_an_edge() {
    let mut s = boar();
    (s.distance, s.arena) = (50.0, 40.0);
    assert!(once(&s, 1).is_err(), "started past the edge");
    let g = Arena { radius: 40.0 };
    let at = |dx: f64| [MIDDLE[0] + dx, 0.0, MIDDLE[2]];
    assert!(
        g.enters(MIDDLE, at(41.0)).expect("a move").is_some(),
        "walked out over the edge"
    );
    assert!(
        g.enters(at(45.0), at(42.0)).expect("a move").is_none(),
        "can't walk back in"
    );
    assert!(
        g.enters(MIDDLE, at(39.0)).expect("a move").is_none(),
        "stopped inside"
    );
    assert!(g.sees(MIDDLE, at(500.0)).expect("a look"));
}

#[test]
fn kiting_keeps_a_ranged_bot_out_of_reach() {
    let archer = |kite: bool| {
        let mut s = boar();
        (s.class, s.distance, s.level, s.creature_level) = ("archer01".into(), 30.0, 3, 5);
        s.bot =
            serde_json::from_value(serde_json::json!({"abilities": ["pin00arc", "shot0arc"], "kite": kite}))
                .expect("a config");
        summarize(&many(&s, 6, 1).expect("runs"))
    };
    let (still, kiting) = (archer(false), archer(true));
    assert_eq!(kiting.wins, 6, "{kiting:?}");
    assert!(
        kiting.damage_taken.median < still.damage_taken.median,
        "kiting took {} to standing's {}",
        kiting.damage_taken.median,
        still.damage_taken.median
    );
}

#[test]
fn a_sloppy_bot_starts_short_of_full() {
    let mut s = boar();
    s.sloppiness = "casual".into();
    let r = once(&s, 2).expect("a run");
    let energy = r.start.get("energy").copied().unwrap_or(0.0);
    assert!((70.0..100.0).contains(&energy), "started with {energy} energy");
    s.sloppiness = "sloppy".into();
    assert!(once(&s, 2).is_err(), "took an unknown sloppiness");
}

/// A boar three levels over a level 6 character, which kills it as often as not.
fn tough() -> Setup {
    let mut s = boar();
    (s.level, s.creature_level) = (6, 9);
    s
}

#[test]
fn potions_from_its_bags_keep_a_bot_alive() {
    let without = summarize(&many(&tough(), 12, 1).expect("runs"));
    let mut s = tough();
    s.bags = [("stock-gameplay:health-potion".to_string(), 2)].into();
    s.bot = serde_json::from_str(r#"{"potion_below": 0.4, "potion": "stock-gameplay:health-potion"}"#)
        .expect("a config");
    let with = summarize(&many(&s, 12, 1).expect("runs"));
    assert!(
        with.deaths < without.deaths,
        "died {} times with potions, {} without",
        with.deaths,
        without.deaths
    );
}

#[test]
fn a_bot_flees_and_the_run_says_so() {
    let mut s = tough();
    s.bot = serde_json::from_str(r#"{"flee_below": 0.35}"#).expect("a config");
    let sum = summarize(&many(&s, 12, 1).expect("runs"));
    assert!(sum.fled > 0 && sum.timed_out == 0, "{sum:?}");
}

const BUILDER: &str = r#"{"class": "adventur", "rotations": [
  {"name": "jab", "spec": "", "about": "jabs only", "lists": {"main": [{"use": "jab00adv"}]}},
  {"name": "spend", "spec": "", "about": "haymakers when they're ready and there's a setup, else jabs", "variables": {"set": "setup >= 1"},
   "lists": {"main": [{"use": "haymkadv", "if": "var.set && ready(haymkadv)"}, {"use": "jab00adv", "if": "energy >= 40"}]}},
  {"name": "broken", "spec": "", "about": "asks what isn't there", "lists": {"main": [{"use": "jab00adv", "if": "mana > 3"}]}}
]}"#;

/// Writes a class's rotations file for a test, and reads it back.
fn rotations(text: &str) -> (rotation::File, PathBuf) {
    let path = std::env::temp_dir().join(format!("wanderdelve-rotations-{}.json", std::process::id()));
    std::fs::write(&path, text).expect("a file");
    (rotation::read(&path).expect("rotations"), path)
}

#[test]
fn a_bot_plays_its_rotation_and_nothing_else() {
    let (f, path) = rotations(BUILDER);
    let mut s = boar();
    s.level = 5;
    let class = s
        .world
        .classes
        .iter()
        .find(|c| c.id == "adventur")
        .expect("the class")
        .clone();
    assert_eq!(
        f.check(&SimClass(&class)).len(),
        1,
        "want the broken rotation's problem"
    );
    let at = path.to_string_lossy().into_owned();
    for (name, uses) in [("jab", vec!["jab00adv"]), ("spend", vec!["jab00adv", "haymkadv"])] {
        s.bot =
            serde_json::from_value(serde_json::json!({"rotation": name, "rotations": at})).expect("a config");
        let r = once(&s, 1).expect(name);
        assert!(r.won, "{name}: {r:?}");
        let me = &r.members[0];
        for ability in me.by_ability.keys() {
            assert!(
                ability == "swing" || uses.contains(&ability.as_str()),
                "{name} used {ability}, which it doesn't name"
            );
        }
        let last = uses[uses.len() - 1];
        assert!(
            me.by_ability.get(last).is_some_and(|n| *n > 0.0),
            "{name} never used {last}"
        );
    }
    // One it can't answer stops the run, rather than measuring a bot that did nothing.
    s.bot =
        serde_json::from_value(serde_json::json!({"rotation": "broken", "rotations": at})).expect("a config");
    assert!(
        once(&s, 1).is_err(),
        "a rotation asking for mana it doesn't have ran"
    );
    let _ = std::fs::remove_file(&path);
}

/// Level ground with a wall across x = 80 from z = -40 to 20, and past it a house from x = 100
/// to 160 and z = -20 to 20, walled but for a door in its west wall from z = -4 to 4.
struct Walled;

impl NavGround for Walled {
    fn at(&self, _: f64, _: f64) -> GroundResult<Option<Sample>> {
        Ok(Some(Sample {
            water: f64::NAN,
            ..Sample::default()
        }))
    }

    fn enters(&self, from: [f64; 3], to: [f64; 3]) -> GroundResult<Option<String>> {
        if (from[0] < 80.0) != (to[0] < 80.0) {
            let z = from[2] + (to[2] - from[2]) * (80.0 - from[0]) / (to[0] - from[0]);
            if z > -40.0 && z < 20.0 {
                return Ok(Some("a wall".into()));
            }
        }
        let inside = |p: [f64; 3]| p[0] >= 100.0 && p[0] <= 160.0 && p[2] >= -20.0 && p[2] <= 20.0;
        let door = |p: [f64; 3]| p[0] < 130.0 && p[2] > -4.0 && p[2] < 4.0;
        if inside(from) != inside(to) && (!door(from) || !door(to)) {
            return Ok(Some("a house's wall".into()));
        }
        Ok(None)
    }

    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> GroundResult<bool> {
        Ok(true)
    }
}

/// Walks the bot to a place by the server's way.
struct WalkTo([f64; 3]);

impl Strategy for WalkTo {
    fn tick(&mut self, _: &mut State, c: &mut Controls, _: f64) {
        c.walk_to(self.0, 1.0);
    }
}

/// A connection that counts the ways the server finds and the moves it corrects.
struct Counting<'a> {
    game: &'a mut SimGame,
    conn: &'a mut SimConn,
    ways: &'a mut usize,
    corrected: &'a mut usize,
}

impl Conn for Counting<'_> {
    fn read(&mut self) -> Vec<ServerMessage> {
        let got: Vec<ServerMessage> = self
            .game
            .read(self.conn)
            .iter()
            .filter_map(|t| serde_json::from_str(t).ok())
            .collect();
        for m in &got {
            match m {
                ServerMessage::Path(p) if p.places.len() > 1 => *self.ways += 1,
                ServerMessage::Correct(_) => *self.corrected += 1,
                _ => {}
            }
        }
        got
    }

    fn send(&mut self, m: ClientMessage) {
        self.game.send_message(self.conn, m);
    }

    fn closed(&self) -> Option<String> {
        self.conn.closed.clone()
    }

    fn close(&mut self) {
        self.game.leave(self.conn);
    }
}

#[test]
fn a_bot_walks_round_a_wall_and_in_by_the_door() {
    let mut w = (*fixture()).clone();
    w.continents = vec![Continent {
        key: ARENA.into(),
        name: "Arena".into(),
    }];
    w.placed.clear();
    w.dummies.clear();
    w.graveyards.clear();
    w.origins = vec![OfferedOrigin {
        origin: "stock-gameplay:human".into(),
        starts: vec![Arrival {
            continent: ARENA.into(),
            at: [60.0, 0.0],
            yaw: 0.0,
            name: String::new(),
        }],
        arrivals: Vec::new(),
        classes: Vec::new(),
    }];
    let ground: Arc<dyn NavGround> = Arc::new(Walled);
    let mut game = SimGame::new(SimSetup {
        world: Arc::new(w),
        seed: 1,
        ground: Some(ground.clone()),
        alone: false,
    });
    let mut conn = game
        .enter(Character {
            id: 1,
            name: "Walker".into(),
            origin: Some("stock-gameplay:human".into()),
            class: Some("adventur".into()),
            level: 1,
            position: Some(Position {
                continent: ARENA.into(),
                at: [60.0, 0.0, 0.0],
                ..Position::default()
            }),
            ..Character::default()
        })
        .expect("a player");
    let inside = [130.0, 0.0, 0.0];
    let mut runner = wanderdelve_bots::Runner::new(Box::new(WalkTo(inside)));
    runner.ground = Box::new(move |_| Some(ground.clone()));
    let (mut ways, mut corrected) = (0, 0);
    let mut at = [0.0; 3];
    for _ in 0..300 {
        game.step();
        let now = game.seconds();
        let mut c = Counting {
            game: &mut game,
            conn: &mut conn,
            ways: &mut ways,
            corrected: &mut corrected,
        };
        runner.step(&mut c, now);
        at = game.units().0[0].at;
        if (at[0] - inside[0]).hypot(at[2] - inside[2]) <= 1.5 {
            break;
        }
    }
    assert!(
        (at[0] - inside[0]).hypot(at[2] - inside[2]) <= 1.5 && ways > 0 && corrected == 0,
        "the server has it at {at:?}, after {ways} ways and {corrected} corrections"
    );
}
