//! Walking through the test dungeon's portal: its end in the world is 4 ft south of the cellar's
//! door, and its end inside 2 ft north of it.

use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use wanderdelve_protocol::rails::Position;
use wanderdelve_source::testing::DUNGEON;
use wanderdelve_world::dungeons::place_of;

use super::copies_tests::{Cellar, cellar_changed, join, place};
use super::tests::{Conn, character, client, enter};
use super::{Clock, Event};

/// A game whose players walk as the test says.
struct Walks {
    cellar: Cellar,
    clock: Arc<Mutex<f64>>,
}

struct Walker {
    id: i64,
    session: u64,
    conn: Conn,
}

/// Where you come out of the portal, outside and in.
const OUT: [f64; 3] = [116.0, 10.0, 140.0];
const IN: [f64; 3] = [116.0, 10.0, 126.0];

impl Walks {
    fn new() -> Walks {
        Walks::changed(|_| {})
    }

    /// The same, with the World changed by `change` before it's read.
    fn changed(change: impl FnOnce(&mut wanderdelve_source::Package)) -> Walks {
        let clock = Arc::new(Mutex::new(1_800_000_000.0));
        let read = clock.clone();
        let now: Clock = Arc::new(move || UNIX_EPOCH + Duration::from_secs_f64(*read.lock().unwrap()));
        Walks {
            cellar: cellar_changed(Some(now), change),
            clock,
        }
    }

    /// A player standing outside, 4 ft in front of the portal.
    fn play(&mut self, id: i64, name: &str) -> Walker {
        let mut c = character(id, name);
        c.class = Some("frst0001".into());
        c.position = Some(Position {
            continent: "main".into(),
            at: OUT,
            yaw: 3.0,
        });
        let (session, conn) = enter(&mut self.cellar.game, c);
        Walker {
            id,
            session: session.unwrap(),
            conn,
        }
    }

    /// A player's app reporting it at `z`, a tenth of a second on.
    fn step(&mut self, w: &Walker, z: f64) {
        *self.clock.lock().unwrap() += 0.1;
        self.late(w, z);
    }

    /// The same with no time passing, as a report already on its way.
    fn late(&mut self, w: &Walker, z: f64) {
        let t = *self.clock.lock().unwrap() * 1000.0;
        let m = format!(
            r#"{{"type":"move","t":{t},"at":[116,10,{z}],"yaw":3,"move":{{"forward":1,"gait":"run"}}}}"#
        );
        self.cellar.game.handle(Event::Message {
            id: w.id,
            session: w.session,
            message: client(&m),
        });
        self.cellar.game.settle();
    }

    /// A player's app sending message `m`.
    fn says(&mut self, w: &Walker, m: serde_json::Value) {
        self.cellar.game.handle(Event::Message {
            id: w.id,
            session: w.session,
            message: client(&m.to_string()),
        });
        self.cellar.game.settle();
    }

    fn at(&self, w: &Walker) -> (String, [f64; 3]) {
        let key = place(&self.cellar.game, w.id);
        (
            place_of(&key).to_string(),
            self.cellar.game.player(w.id).unwrap().at,
        )
    }
}

fn errors(heard: &[serde_json::Value]) -> Vec<String> {
    let errors = heard
        .iter()
        .filter(|m| m["kind"] == "error" || m["type"] == "error");
    errors.map(|m| m.to_string()).collect()
}

/// Why each portal an app's been told is shut won't have its player.
fn reasons(heard: &[serde_json::Value]) -> Vec<String> {
    let told = heard.iter().filter(|m| m["type"] == "portals");
    told.flat_map(|m| m["shut"].as_array().unwrap())
        .map(|p| p["why"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn walking_into_a_portal_brings_you_out_at_its_other_end_and_back() {
    let mut walks = Walks::new();
    let mut ada = walks.play(1, "Ada");
    walks.step(&ada, 140.0);
    walks.step(&ada, 138.5);
    assert_eq!(
        walks.at(&ada),
        ("main".into(), [116.0, 10.0, 138.5]),
        "short of it"
    );
    ada.conn.heard();
    walks.step(&ada, 136.5);
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN), "through it");
    let heard = ada.conn.heard();
    let moved = heard.iter().find(|m| m["type"] == "teleport").unwrap();
    assert_eq!(moved["at"], serde_json::json!(IN));
    assert!((moved["yaw"].as_f64().unwrap() - std::f64::consts::PI).abs() < 1e-9);
    // What its app sent before it heard is let go by, though it's behind the end inside.
    walks.late(&ada, 135.0);
    walks.late(&ada, 133.0);
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN));
    // Standing where it came out, it stays there, and can walk on in.
    for z in [126.0, 125.0, 124.0, 126.0, 128.0] {
        walks.step(&ada, z);
        assert_eq!(walks.at(&ada).1[2], z);
    }
    walks.step(&ada, 130.5);
    assert_eq!(walks.at(&ada), ("main".into(), OUT), "and back out");
    assert_eq!(errors(&ada.conn.heard()), Vec::<String>::new());
    // In again by the same copy.
    walks.step(&ada, 140.0);
    walks.step(&ada, 138.0);
    walks.step(&ada, 136.0);
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN));
    assert_eq!(walks.cellar.game.copies.list.len(), 1);
}

#[test]
fn a_portal_that_wont_have_you_stops_you_at_its_surface_and_tells_your_app_why() {
    let mut walks = Walks::new();
    let (ada, mut bo) = (walks.play(1, "Ada"), walks.play(2, "Bo"));
    join(&mut walks.cellar.game, 1, 2);
    for w in [&ada, &bo] {
        walks.step(w, 140.0);
        walks.step(w, 138.0);
    }
    walks.step(&ada, 136.0);
    bo.conn.heard();
    walks.step(&bo, 136.0);
    walks.late(&bo, 135.0);
    walks.late(&bo, 134.0);
    assert_eq!(walks.at(&bo), ("main".into(), [116.0, 10.0, 138.0]));
    let heard = bo.conn.heard();
    assert!(
        heard
            .iter()
            .any(|m| m["type"] == "correct" && m["at"][2] == 138.0),
        "its app is told: {heard:?}"
    );
    let why = reasons(&heard);
    assert!(
        why.len() == 1 && why[0].contains("Ada is in your party's copy"),
        "{why:?}"
    );
}

#[test]
fn an_open_end_nothing_is_joined_to_stops_you_at_its_surface_and_goes_nowhere() {
    let mut walks = Walks::changed(|package| {
        let land = package.lands.get_mut("main").unwrap();
        let door = land.records.get_mut("portals", "door").unwrap();
        door.insert("name".into(), "slot".into());
        door.insert("open".into(), true.into());
    });
    assert_eq!(walks.cellar.game.world.dormant.len(), 1);
    let mut ada = walks.play(1, "Ada");
    walks.step(&ada, 140.0);
    walks.step(&ada, 138.0);
    ada.conn.heard();
    walks.step(&ada, 136.0);
    assert_eq!(walks.at(&ada), ("main".into(), [116.0, 10.0, 138.0]));
    let heard = ada.conn.heard();
    let back = |m: &serde_json::Value| m["type"] == "correct" && m["at"][2] == 138.0;
    assert!(heard.iter().any(back), "its app is told: {heard:?}");
}

#[test]
fn you_have_to_be_the_dungeons_lowest_level_to_go_in() {
    let mut walks = Walks::new();
    let mut ada = walks.play(1, "Ada");
    walks.cellar.game.player_mut(1).unwrap().level = 1;
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    assert_eq!(walks.at(&ada), ("main".into(), [116.0, 10.0, 138.0]));
    let why = reasons(&ada.conn.heard());
    assert!(
        why.len() == 1 && why[0].contains("You need to be level 2 to enter The Cellar."),
        "{why:?}"
    );
    assert!(walks.cellar.game.copies.list.is_empty(), "no copy's made for it");
    walks.cellar.game.player_mut(1).unwrap().level = 2;
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN));
}

/// Has a player fall dead where it stands and let go of its body.
fn die(walks: &mut Walks, w: &Walker) {
    let game = &mut walks.cellar.game;
    let dead = wanderdelve_protocol::rails::Kept {
        death: Some(wanderdelve_protocol::rails::Death {
            state: "dead".into(),
            died_at: "2027-01-15T08:00:00Z".into(),
            corpse: None,
        }),
        ..Default::default()
    };
    game.restore(w.id, "", 0, 0.0, false, &dead);
    game.release_for(w.id);
    game.settle();
}

fn body(walks: &Walks, w: &Walker) -> (String, [f64; 3]) {
    let p = walks.cellar.game.player(w.id).unwrap();
    let c = p.corpse.clone().expect("a body");
    (place_of(&c.continent).to_string(), c.at)
}

#[test]
fn dying_inside_you_run_back_from_the_graveyard_nearest_the_door_and_come_back_to_life_there() {
    let mut walks = Walks::new();
    let (mut ada, bo) = (walks.play(1, "Ada"), walks.play(2, "Bo"));
    join(&mut walks.cellar.game, 1, 2);
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    walks.step(&ada, 126.0);
    walks.step(&ada, 125.0);
    ada.conn.heard();
    die(&mut walks, &ada);
    let (land, at) = walks.at(&ada);
    let from = (at[0] - 200.0).hypot(at[2] - 200.0);
    assert!(land == "main" && from < 20.0, "at the Glen: {land} {at:?}");
    assert_eq!(body(&walks, &ada), (DUNGEON.into(), [116.0, 10.0, 125.0]));
    let heard = ada.conn.heard();
    let death = heard.iter().rfind(|m| m["type"] == "death").unwrap();
    assert!(
        death["state"] == "ghost" && death["corpse"]["continent"] != "main",
        "{death}"
    );
    assert!(
        heard.iter().any(|m| m["type"] == "graveyards"),
        "it's told the Land's"
    );
    // Its place is kept while it runs back.
    for z in [140.0, 138.0, 136.0] {
        walks.step(&bo, z);
    }
    assert_eq!(walks.at(&bo).0, "main");
    let game = &mut walks.cellar.game;
    game.put(1, "main", OUT, 0.0);
    game.settle();
    *walks.clock.lock().unwrap() += 5.0;
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN), "a ghost goes in too");
    assert!(
        !walks.cellar.game.combat.fallen(1),
        "and comes back to life at the door"
    );
}

#[test]
fn a_ghosts_body_is_brought_to_the_door_when_the_copy_isnt_its_any_more() {
    let mut walks = Walks::new();
    let (mut ada, _bo, _cy) = (walks.play(1, "Ada"), walks.play(2, "Bo"), walks.play(3, "Cy"));
    join(&mut walks.cellar.game, 2, 1);
    join(&mut walks.cellar.game, 2, 3);
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    die(&mut walks, &ada);
    walks.cellar.game.tick();
    assert_eq!(body(&walks, &ada).0, DUNGEON);
    ada.conn.heard();
    walks.cellar.game.leave_party(1, &[]).unwrap();
    *walks.clock.lock().unwrap() += 1.0;
    walks.cellar.game.tick();
    assert_eq!(body(&walks, &ada), ("main".into(), OUT));
    let heard = ada.conn.heard();
    assert!(
        heard
            .iter()
            .any(|m| m.to_string().contains("brought out of the dungeon")),
        "{heard:?}"
    );
}

#[test]
fn each_app_is_told_which_portals_wont_have_its_player_as_that_changes() {
    let mut walks = Walks::new();
    let (ada, mut bo) = (walks.play(1, "Ada"), walks.play(2, "Bo"));
    join(&mut walks.cellar.game, 1, 2);
    let told = |walks: &mut Walks, bo: &mut Walker| -> Vec<serde_json::Value> {
        *walks.clock.lock().unwrap() += 1.0;
        walks.cellar.game.tick();
        let mut heard = bo.conn.heard();
        heard.retain(|m| m["type"] == "portals");
        heard
    };
    assert!(
        told(&mut walks, &mut bo).is_empty(),
        "all open, as its app has them"
    );
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    let shut = told(&mut walks, &mut bo);
    assert_eq!(shut.len(), 1);
    let one = &shut[0]["shut"][0];
    assert!(one["dungeon"] == DUNGEON && one["portal"] == "door", "{one}");
    assert!(one["why"].as_str().unwrap().contains("Ada is in"), "{one}");
    assert!(told(&mut walks, &mut bo).is_empty(), "once");
    // Open again as Ada comes out, and shut to one below its level.
    walks.step(&ada, 126.0);
    walks.step(&ada, 130.5);
    assert_eq!(told(&mut walks, &mut bo)[0]["shut"], serde_json::json!([]));
    walks.cellar.game.player_mut(2).unwrap().level = 1;
    let shut = told(&mut walks, &mut bo);
    let why = shut[0]["shut"][0]["why"].as_str().unwrap();
    assert!(why.contains("level 2"), "{why}");
}

#[test]
fn a_ghost_walking_into_the_dungeon_its_body_lies_in_comes_back_to_life_at_the_door() {
    let mut walks = Walks::new();
    let ada = walks.play(1, "Ada");
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    walks.step(&ada, 126.0);
    walks.step(&ada, 125.0);
    assert_eq!(walks.at(&ada).0, DUNGEON, "in");
    die(&mut walks, &ada);
    assert_eq!(walks.at(&ada).0, "main", "out at a graveyard");
    let game = &mut walks.cellar.game;
    game.put(1, "main", OUT, 0.0);
    game.settle();
    *walks.clock.lock().unwrap() += 5.0;
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN), "at the door, inside");
    let game = &walks.cellar.game;
    assert!(!game.combat.fallen(1), "alive again");
    assert!(
        game.player(1).unwrap().corpse.is_none(),
        "with no body left lying"
    );
}

#[test]
fn a_stone_goes_to_the_portal_end_its_joined_to_and_walking_out_by_it_brings_you_to_the_stone() {
    let town = [116.0, 10.0, 150.0];
    let mut walks = Walks::changed(|package| {
        let mut world = package
            .records
            .get("world", "settings")
            .cloned()
            .unwrap_or_default();
        world.insert("joins".into(), serde_json::json!([["gate", "town"]]));
        package.records.insert("world", "settings", world).unwrap();
        let stone = serde_json::json!({"id": "town", "name": "town", "at": town, "open": true});
        let land = package.lands.get_mut("main").unwrap();
        land.records.remove("portals", "door");
        land.records
            .insert("linkstones", "town", stone.as_object().unwrap().clone())
            .unwrap();
        let inside = package.dungeons.get_mut(DUNGEON).unwrap();
        let door = inside.records.get_mut("portals", "door").unwrap();
        door.insert("name".into(), "gate".into());
        door.insert("open".into(), true.into());
    });
    let cellar = walks.cellar.game.world.dungeons[DUNGEON].name.clone();
    let mut ada = walks.play(1, "Ada");
    walks.cellar.game.player_mut(1).unwrap().level = 3;
    ada.conn.heard();
    walks.says(
        &ada,
        serde_json::json!({"type": "useObject", "key": "linkstone:town"}),
    );
    let heard = ada.conn.heard();
    let list = heard
        .iter()
        .find(|m| m["type"] == "linkstone")
        .unwrap_or_else(|| panic!("no list: {heard:?}"));
    assert_eq!(list["places"][0]["key"], "portal:gate");
    assert_eq!(list["places"][0]["name"], cellar.as_str());
    walks.says(
        &ada,
        serde_json::json!({"type": "travel", "from": "linkstone:town", "to": "portal:gate"}),
    );
    assert_eq!(errors(&ada.conn.heard()), Vec::<String>::new());
    assert_eq!(
        walks.at(&ada),
        (DUNGEON.into(), IN),
        "in front of the end, as if walked through"
    );

    for z in [126.0, 128.0, 130.5] {
        walks.step(&ada, z);
    }
    let (place, at) = walks.at(&ada);
    assert_eq!(place, "main", "out by the stone");
    assert!(
        (at[0] - town[0]).hypot(at[2] - town[2]) < 6.0,
        "beside it: {at:?}"
    );
    let door = walks.cellar.game.combat.state.door_of(1).expect("a way out");
    assert_eq!(door.continent, "main");
    assert!(
        (door.at[0] - town[0]).hypot(door.at[2] - town[2]) < 6.0,
        "the copy's door is the stone"
    );
}

/// The cellar made an instanced Land of the same key, its rooms on ground at their floor's height.
fn walks_into_a_land() -> Walks {
    Walks::changed(|package| wanderdelve_source::testing::as_instanced_land(package, DUNGEON))
}

#[test]
fn walking_into_an_instanced_lands_portal_brings_you_into_your_copy_of_it_and_back_out() {
    let mut walks = walks_into_a_land();
    assert!(walks.cellar.game.world.dungeons[DUNGEON].land);
    let mut ada = walks.play(1, "Ada");
    for z in [140.0, 138.5, 136.5] {
        walks.step(&ada, z);
    }
    assert_eq!(walks.at(&ada), (DUNGEON.into(), IN), "through it");
    let key = place(&walks.cellar.game, 1);
    assert_ne!(key, DUNGEON, "in a copy, not the Land itself");
    walks.step(&ada, 128.0);
    walks.step(&ada, 130.5);
    assert_eq!(walks.at(&ada), ("main".into(), OUT), "and back out");
    assert_eq!(errors(&ada.conn.heard()), Vec::<String>::new());
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    assert_eq!(place(&walks.cellar.game, 1), key, "in again by the same copy");
}

#[test]
fn dying_in_an_instanced_land_you_go_to_the_graveyard_nearest_its_door_outside() {
    let mut walks = walks_into_a_land();
    let ada = walks.play(1, "Ada");
    for z in [140.0, 138.0, 136.0] {
        walks.step(&ada, z);
    }
    walks.step(&ada, 125.0);
    die(&mut walks, &ada);
    let (land, at) = walks.at(&ada);
    let from = (at[0] - 200.0).hypot(at[2] - 200.0);
    assert!(land == "main" && from < 20.0, "at the Glen: {land} {at:?}");
    assert_eq!(body(&walks, &ada), (DUNGEON.into(), [116.0, 10.0, 125.0]));
}
