//! Travelling between Linkstones on the test World's Land, flat at 10 ft.

use std::f64::consts::PI;
use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_protocol::rails::Position;
use wanderdelve_source::testing::{self, DUNGEON};
use wanderdelve_world::World;
use wanderdelve_world::linkstones::LINKSTONES;

use super::Event;
use super::Game;
use super::tests::{Conn, FROST, character, client, enter, put_records};

struct Stones {
    game: Game,
    session: u64,
    ada: Conn,
    _dir: tempfile::TempDir,
}

/// Ada playing at `at` on a Land with `stones`, facing `yaw`, with a hut of solid walls near (200, 200).
fn stones(stones: &[Value], at: [f64; 3], yaw: f64) -> Stones {
    stones_in(stones, at, yaw, false)
}

/// The same, the cellar an instanced Land of the same key where `instanced`.
fn stones_in(stones: &[Value], at: [f64; 3], yaw: f64, instanced: bool) -> Stones {
    let mut package = testing::dungeon_world();
    let settings =
        r#"{"levelCap": 20, "origins": [{"origin": "stock-gameplay:human", "arrivals": ["start"]}]}"#;
    put_records(
        &mut package,
        &[
            ("world", "settings", settings),
            ("classes", "frst0001", FROST),
            ("main/arrivals", "start", r#"{"id": "start", "at": [300, 300]}"#),
        ],
    );
    let land = package.lands.get_mut("main").unwrap();
    let hut = json!({"id": "hut", "structure": "cellar", "at": [200, 10, 200], "turn": 0});
    let hut = hut.as_object().unwrap().clone();
    land.records.insert("placed-structures", "hut", hut).unwrap();
    for s in stones {
        let (id, mut s) = (s["id"].as_str().unwrap(), s.as_object().unwrap().clone());
        match s.remove("inside").is_some() {
            true => package
                .dungeons
                .get_mut(DUNGEON)
                .unwrap()
                .records
                .insert(LINKSTONES, id, s),
            false => package
                .lands
                .get_mut("main")
                .unwrap()
                .records
                .insert(LINKSTONES, id, s),
        }
        .unwrap();
    }
    if instanced {
        testing::as_instanced_land(&mut package, DUNGEON);
    }
    let (dir, _, set) = testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    let mut game = Game::new(Arc::new(world), None);
    let mut c = character(1, "Ada");
    c.class = Some("frst0001".into());
    c.position = Some(Position {
        continent: "main".into(),
        at,
        yaw,
    });
    let (session, ada) = enter(&mut game, c);
    Stones {
        game,
        session: session.unwrap(),
        ada,
        _dir: dir,
    }
}

impl Stones {
    /// Ada's app sending a message: what it hears.
    fn says(&mut self, m: Value) -> Vec<Value> {
        self.ada.heard();
        self.game.handle(Event::Message {
            id: 1,
            session: self.session,
            message: client(&m.to_string()),
        });
        self.game.settle();
        self.ada.heard()
    }

    /// The list she's shown on using a stone.
    fn uses(&mut self, name: &str) -> Value {
        let heard = self.says(json!({"type": "useObject", "key": format!("linkstone:{name}")}));
        let list = heard.iter().find(|m| m["type"] == "linkstone");
        list.unwrap_or_else(|| panic!("no list: {heard:?}")).clone()
    }

    fn goes(&mut self, from: &str, to: &str) -> String {
        let key = |name| format!("linkstone:{name}");
        let heard = self.says(json!({"type": "travel", "from": key(from), "to": key(to)}));
        let why = heard.iter().find(|m| m["kind"] == "error");
        why.map_or(String::new(), |m| m["text"].as_str().unwrap().into())
    }

    /// Where she is and the way she faces, to a tenth.
    fn at(&self) -> ([f64; 3], f64) {
        let p = self.game.player(1).unwrap();
        let tenth = |v: f64| (v * 10.0).round() / 10.0;
        (p.at.map(tenth), tenth(p.yaw))
    }
}

/// `town`, connected to the others, with Ada 6 ft south of it and facing it.
fn town(links: &[&str]) -> Value {
    json!({"id": "town", "name": "town", "at": [40, 10, 40], "links": links})
}
const BY_TOWN: [f64; 3] = [40.0, 10.0, 46.0];

#[test]
fn a_stone_lists_where_it_goes_and_takes_you_there_as_you_stood_by_it() {
    let hill = json!({"id": "hill", "name": "hill", "at": [100, 10, 40], "title": "The Hill"});
    let east = json!({"id": "east", "name": "east", "at": [40, 10, 100], "arrive": PI / 2.0});
    let alone = json!({"id": "alone", "name": "alone", "at": [46, 10, 46]});
    let mut s = stones(&[town(&["hill", "east", "gone"]), hill, east, alone], BY_TOWN, PI);
    let list = s.uses("town");
    let named: Vec<(&str, &str)> = list["places"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["key"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();
    assert_eq!(named.len(), 2, "only those there are: {list}");
    assert!(named.contains(&("linkstone:hill", "The Hill")));
    let land = s.game.world.continents[0].name.clone();
    assert!(
        named.contains(&("linkstone:east", land.as_str())),
        "its Land's name: {named:?}"
    );
    assert_eq!(list["why"], "");
    assert_eq!(s.uses("alone")["places"], json!([]), "connected to nothing");

    assert_eq!(s.goes("town", "alone"), "That Linkstone doesn't go there.");
    assert_eq!(s.at(), (BY_TOWN, 3.1));
    assert_eq!(s.goes("town", "hill"), "");
    assert_eq!(s.at(), ([100.0, 10.0, 46.0], 3.1), "as she stood by the other");
    assert_eq!(s.goes("hill", "town"), "", "and back");
    assert_eq!(s.at(), (BY_TOWN, 3.1));
    assert_eq!(s.goes("town", "east"), "");
    assert_eq!(
        s.at(),
        ([34.0, 10.0, 100.0], 1.6),
        "turned, with the stone still in front of her"
    );
}

#[test]
fn an_open_stone_connected_to_nothing_cant_be_used() {
    let mut dark = town(&[]);
    dark["open"] = true.into();
    let mut s = stones(&[dark], BY_TOWN, PI);
    let heard = s.says(json!({"type": "useObject", "key": "linkstone:town"}));
    assert!(heard.iter().all(|m| m["type"] != "linkstone"), "{heard:?}");
    let why = heard.iter().find(|m| m["kind"] == "error").unwrap();
    assert_eq!(why["text"], "You can't use that.");
}

#[test]
fn you_cant_travel_from_far_off_or_as_a_ghost() {
    let hill = json!({"id": "hill", "name": "hill", "at": [100, 10, 40]});
    let mut s = stones(&[town(&["hill"]), hill.clone()], [40.0, 10.0, 70.0], PI);
    assert_eq!(s.goes("town", "hill"), "You're too far away.");
    assert_eq!(s.goes("nowhere", "hill"), "You can't use that.");
    assert_eq!(s.at().0, [40.0, 10.0, 70.0]);

    let mut s = stones(&[town(&["hill"]), hill], BY_TOWN, PI);
    let dead = wanderdelve_protocol::rails::Kept {
        death: Some(wanderdelve_protocol::rails::Death {
            state: "dead".into(),
            died_at: "2027-01-15T08:00:00Z".into(),
            corpse: None,
        }),
        ..Default::default()
    };
    s.game.restore(1, "", 0, 0.0, false, &dead);
    s.game.settle();
    let why = s.uses("town")["why"].as_str().unwrap().to_string();
    assert!(why.contains("dead"), "the list says why: {why}");
    assert_eq!(s.goes("town", "hill"), why);
    assert_eq!(s.at().0, BY_TOWN);
}

#[test]
fn you_come_out_clear_of_walls_and_where_you_can_walk_to_the_stone() {
    // 6 ft inside the hut's south wall, whose inner face is nearly at z 232.
    let hut = json!({"id": "hut", "name": "hut", "at": [248, 10, 226]});
    let from = [40.0, 10.0, 54.0];
    let mut s = stones(&[town(&["hut"]), hut], from, PI);
    assert_eq!(s.goes("town", "hut"), "");
    let ([x, y, z], _) = s.at();
    assert_eq!((x, y), (248.0, 10.0));
    assert!((230.0..232.0).contains(&z), "14 ft off would be outside: {z}");
}

/// Two stones in the cellar, the first 6 ft from a wall and facing those who arrive south.
fn deep(levels: &[&str]) -> [Value; 2] {
    [
        json!({"id": "deep", "name": "deep", "at": [116, 10, 112], "arrive": 0, "inside": true, "links": levels}),
        json!({"id": "far", "name": "far", "at": [108, 10, 124], "inside": true, "links": ["deep"], "title": "Back"}),
    ]
}

#[test]
fn a_stone_takes_you_into_a_dungeon_about_in_it_and_out() {
    let [a, b] = deep(&["town"]);
    let mut s = stones(&[town(&[]), a, b], BY_TOWN, PI);
    let list = s.uses("town");
    assert_eq!(
        list["places"],
        json!([{"key": "linkstone:deep", "name": "The Cellar", "about": "Levels 1 to 3, solo", "why": ""}])
    );
    assert_eq!(s.goes("town", "deep"), "");
    let copy = s.game.player(1).unwrap().continent.clone();
    assert!(copy.starts_with(DUNGEON) && copy != DUNGEON, "{copy}");
    assert_eq!(
        s.at(),
        ([116.0, 10.0, 106.0], 0.0),
        "facing in, the stone in front of her"
    );
    let door = s.game.combat.state.door_of(1).unwrap();
    assert_eq!(
        (&*door.continent, door.at),
        ("main", [40.0, 10.0, 44.0]),
        "by her return stone"
    );

    assert_eq!(s.uses("deep")["places"].as_array().unwrap().len(), 2);
    assert_eq!(s.goes("deep", "far"), "");
    assert_eq!(s.game.player(1).unwrap().continent, copy, "the same copy");
    assert_eq!(s.at().0, [108.0, 10.0, 118.0]);
    assert_eq!(s.goes("far", "deep"), "");
    assert_eq!(s.goes("deep", "town"), "");
    assert_eq!(s.game.player(1).unwrap().continent, "main");
    assert_eq!(
        s.at(),
        ([40.0, 10.0, 34.0], 0.0),
        "as she stood by the one inside"
    );
}

#[test]
fn a_dungeon_that_wont_have_you_says_why_in_the_list_and_keeps_you_out() {
    let [a, b] = deep(&["town"]);
    let mut s = stones(&[town(&[]), a, b], BY_TOWN, PI);
    let mut world = (*s.game.world).clone();
    world.dungeons.get_mut(DUNGEON).unwrap().levels = [5, 6];
    s.game.world = Arc::new(world);
    let why = "You need to be level 5 to enter The Cellar.";
    assert_eq!(s.uses("town")["places"][0]["why"], why);
    assert_eq!(s.goes("town", "deep"), why);
    assert_eq!(s.at().0, BY_TOWN);
    assert!(s.game.combat.state.return_stones.is_empty());
}

#[test]
fn dying_in_a_dungeon_you_came_into_by_a_stone_you_come_back_alive_by_it() {
    let [a, b] = deep(&["town"]);
    let mut s = stones(&[town(&[]), a, b], BY_TOWN, PI);
    assert_eq!(s.goes("town", "deep"), "");
    let copy = s.game.player(1).unwrap().continent.clone();
    assert_eq!(s.goes("deep", "far"), "");
    let dead = wanderdelve_protocol::rails::Kept {
        death: Some(wanderdelve_protocol::rails::Death {
            state: "dead".into(),
            died_at: "2027-01-15T08:00:00Z".into(),
            corpse: None,
        }),
        ..Default::default()
    };
    s.game.restore(1, "", 0, 0.0, false, &dead);
    s.says(json!({"type": "release"}));
    let p = s.game.player(1).unwrap();
    assert!(!p.dead && !p.ghost && p.corpse.is_none());
    assert_eq!(p.continent, copy);
    drop(p);
    assert_eq!(s.at(), ([116.0, 10.0, 108.0], 0.0), "by the one she came in by");
}

#[test]
fn coming_back_once_your_copys_gone_you_begin_a_new_one_where_you_came_in() {
    let [a, b] = deep(&["town"]);
    let mut s = stones(&[town(&[]), a, b], BY_TOWN, PI);
    let mut back = character(2, "Bo");
    back.class = Some("frst0001".into());
    back.level = 1;
    let came_in = wanderdelve_saves::CameIn {
        dungeon: DUNGEON.into(),
        way: "deep".into(),
        stone: true,
    };
    let state = &mut s.game.combat.state;
    state.came_in.insert(2, came_in);
    state.return_stones.insert(2, "town".into());
    back.position = Some(Position {
        continent: format!("{DUNGEON}{}1", wanderdelve_world::dungeons::COPY_MARK),
        at: [108.0, 10.0, 108.0],
        yaw: 0.0,
    });
    let began = s.game.left_at(&back).unwrap();
    assert_eq!(began.at, [116.0, 10.0, 108.0]);
    let (entered, _bo) = enter(&mut s.game, back.clone());
    entered.unwrap();
    assert_eq!(
        s.game.player(2).unwrap().continent,
        began.continent,
        "one new copy"
    );
    assert!(began.continent != back.position.as_ref().unwrap().continent);

    back.id = 3;
    back.level = 0;
    let state = &mut s.game.combat.state;
    let came_in = state.came_in[&2].clone();
    state.came_in.insert(3, came_in);
    state.return_stones.insert(3, "town".into());
    let mut world = (*s.game.world).clone();
    world.dungeons.get_mut(DUNGEON).unwrap().levels = [5, 6];
    s.game.world = Arc::new(world);
    let outside = s.game.left_at(&back).unwrap();
    assert_eq!(
        (&*outside.continent, outside.at),
        ("main", [40.0, 10.0, 44.0]),
        "by its return stone"
    );
}

#[test]
fn a_stone_takes_you_into_a_copy_of_an_instanced_land_and_out() {
    let [a, b] = deep(&["town"]);
    let mut s = stones_in(&[town(&[]), a, b], BY_TOWN, PI, true);
    let list = s.uses("town");
    assert_eq!(list["places"][0]["name"], "The Cellar");
    assert_eq!(s.goes("town", "deep"), "");
    let copy = s.game.player(1).unwrap().continent.clone();
    assert!(copy.starts_with(DUNGEON) && copy != DUNGEON, "{copy}");
    assert_eq!(s.goes("deep", "far"), "");
    assert_eq!(s.game.player(1).unwrap().continent, copy, "the same copy");
    assert_eq!(s.goes("far", "deep"), "");
    assert_eq!(s.goes("deep", "town"), "");
    assert_eq!(s.game.player(1).unwrap().continent, "main");
}
