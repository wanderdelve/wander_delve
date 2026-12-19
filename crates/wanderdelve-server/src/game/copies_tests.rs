//! Dungeons' copies, in the test dungeon (`testing::dungeon_world`): a cellar of two rooms with
//! three goblins.

use std::sync::Arc;

use wanderdelve_source::testing::{self, DUNGEON};
use wanderdelve_world::World;

use super::copies::place_of;
use super::tests::{Conn, FROST, character, enter, put_records};
use super::{Clock, Game};

/// Just inside the cellar's door, and just outside it.
const INSIDE: [f64; 3] = [116.0, 10.0, 126.0];
const OUTSIDE: [f64; 3] = [116.0, 10.0, 140.0];

/// A game of the test dungeon's World, with the folder it's in, kept as long as it's played.
pub(super) struct Cellar {
    pub game: Game,
    _dir: tempfile::TempDir,
}

pub(super) fn cellar() -> Cellar {
    cellar_with(None)
}

pub(super) fn cellar_with(clock: Option<Clock>) -> Cellar {
    let mut package = testing::dungeon_world();
    put_records(
        &mut package,
        &[
            (
                "world",
                "settings",
                r#"{"levelCap": 20, "origins": [{"origin": "stock-system:human", "arrivals": ["start"]}]}"#,
            ),
            ("classes", "frst0001", FROST),
            ("main/arrivals", "start", r#"{"id": "start", "at": [300, 300]}"#),
            (
                "main/graveyards",
                "g1",
                r#"{"id": "g1", "name": "Glen", "at": [200, 200]}"#,
            ),
        ],
    );
    let (dir, _, set) = testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    let mut game = Game::new(Arc::new(world), None);
    if let Some(clock) = clock {
        game = game.with_clock(clock);
    }
    Cellar { game, _dir: dir }
}

pub(super) fn play(game: &mut Game, id: i64, name: &str) -> Conn {
    let mut c = character(id, name);
    c.class = Some("frst0001".into());
    let (entered, conn) = enter(game, c);
    entered.unwrap();
    conn
}

/// The mobs in a place, in order.
fn mobs(game: &Game, key: &str) -> Vec<i64> {
    let mut ids = game.combat.mob_ids();
    ids.retain(|m| game.combat.get(*m).is_some_and(|u| u.body.continent == key));
    ids.sort_unstable();
    ids
}

fn appeared(heard: &[serde_json::Value]) -> Vec<i64> {
    heard
        .iter()
        .filter(|m| m["type"] == "appear")
        .map(|m| m["character"]["id"].as_i64().unwrap())
        .collect()
}

#[test]
fn each_copy_has_its_own_mobs_and_those_in_one_see_nothing_of_another() {
    let mut cellar = cellar();
    let game = &mut cellar.game;
    let (mut ada, mut bo) = (play(game, 1, "Ada"), play(game, 2, "Bo"));
    let one = game.make_copy(DUNGEON).unwrap();
    let two = game.make_copy(DUNGEON).unwrap();
    assert_ne!(one, two);
    assert_eq!((place_of(&one), place_of("main")), (DUNGEON, "main"));
    assert_eq!((mobs(game, &one).len(), mobs(game, &two).len()), (3, 3));
    ada.heard();
    bo.heard();
    game.put(1, &one, INSIDE, 1.5);
    game.put(2, &two, INSIDE, 0.0);
    game.settle();
    {
        let p = game.player(1).unwrap();
        assert_eq!((p.continent.as_str(), p.at, p.yaw), (one.as_str(), INSIDE, 1.5));
    }
    let (heard, others) = (ada.heard(), bo.heard());
    let sorted = |mut ids: Vec<i64>| {
        ids.sort_unstable();
        ids
    };
    assert_eq!(sorted(appeared(&heard)), mobs(game, &one));
    assert_eq!(sorted(appeared(&others)), mobs(game, &two));
    assert_eq!(game.player(1).unwrap().zone, DUNGEON);
    let yards: Vec<_> = heard.iter().filter(|m| m["type"] == "graveyards").collect();
    assert_eq!(
        yards[0]["graveyards"],
        serde_json::json!([]),
        "none of the Land's in it"
    );

    // In one copy they see each other, and back outside, neither the copy's mobs.
    game.put(2, &one, INSIDE, 0.0);
    game.settle();
    assert!(appeared(&ada.heard()).contains(&2));
    assert!(appeared(&bo.heard()).contains(&1));
    game.put(1, "main", OUTSIDE, 0.0);
    game.settle();
    let gone: Vec<i64> = ada
        .heard()
        .iter()
        .filter(|m| m["type"] == "vanish")
        .map(|m| m["id"].as_i64().unwrap())
        .collect();
    assert!(
        mobs(game, &one).iter().chain([&2]).all(|id| gone.contains(id)),
        "{gone:?}"
    );
}

#[test]
fn a_copy_s_walls_keep_those_in_it_in() {
    let mut cellar = cellar();
    let key = cellar.game.make_copy(DUNGEON).unwrap();
    let enters = |key: &str| cellar.game.grounds()[key].enters(INSIDE, OUTSIDE).unwrap();
    assert!(enters(&key).is_some());
    assert!(enters("main").is_none());
    assert!(cellar.game.make_copy("nothing").is_none());
}
