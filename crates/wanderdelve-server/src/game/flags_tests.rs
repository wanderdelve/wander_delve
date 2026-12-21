//! What's there for a character by its flags: a door in its way, and objects it can use.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_protocol::rails::Character;
use wanderdelve_source::placements::Placement;
use wanderdelve_source::testing::{bare, own_kind, own_object, set_starts, set_with};
use wanderdelve_source::{Chunk, Package};
use wanderdelve_world::World;

use super::Game;
use super::tests::{Conn, at, character, enter, put_records};
use crate::motion::Report;

fn object(world: &mut Package, kind: &str, id: &str, [x, z]: [f64; 2], settings: Value) {
    let mut p = Placement::new(kind, x, z);
    (p.by_hand, p.id) = (true, Some(id.into()));
    p.settings = settings.as_object().cloned();
    let land = world.lands.get_mut("main").unwrap();
    land.placements.add(p).unwrap();
}

/// Ada on flat ground 3 ft north of a door that's there till she has the flag `cellar`, beside a
/// note, a chest and a mailbox that are there once she has.
fn cellar() -> (Game, Conn, tempfile::TempDir) {
    let mut world = bare();
    let land = world.lands.get_mut("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    let piece = |size: [f64; 3]| {
        json!({"footprint": {"rect": [size[0], size[2]]}, "height": size[1], "sink": 0,
            "solid": {"pieces": [{"type": "box", "size": size, "at": [0, size[1] / 2.0, 0], "turn": [0, 0, 0]}]}})
    };
    own_kind(&mut world, "door0001", piece([12.0, 10.0, 1.0]));
    own_kind(&mut world, "note0001", piece([1.0, 1.0, 1.0]));
    let tags = json!({"name": "Mailbox", "tags": ["mailbox"]});
    own_object(&mut world, "post0001", tags, piece([1.0, 4.0, 1.0]));
    object(
        &mut world,
        "door0001",
        "objdoor1",
        [100.0, 103.0],
        json!({"present": {"unless": ["cellar"]}}),
    );
    let once = json!({"if": ["cellar"]});
    object(
        &mut world,
        "note0001",
        "objnote1",
        [96.0, 100.0],
        json!({"text": "Mind the rats.", "present": once}),
    );
    let loot = json!({"items": [{"item": "stock-gameplay:oat-cake"}]});
    object(
        &mut world,
        "note0001",
        "objches1",
        [104.0, 100.0],
        json!({"loot": loot, "present": once}),
    );
    object(
        &mut world,
        "post0001",
        "objpost1",
        [100.0, 96.0],
        json!({"present": once}),
    );
    put_records(
        &mut world,
        &[("flags", "cellar", r#"{"id": "cellar", "name": "The cellar"}"#)],
    );
    set_starts(&mut world, "stock-gameplay:human", &[("main", [100.0, 100.0])]);
    let (dir, _, set) = set_with(&mut world);
    let world = Arc::new(World::read_package(set, &world.manifest.slug).unwrap());
    let mut game = Game::new(world, None);
    let (entered, mut ada) = enter(
        &mut game,
        Character {
            position: at("main", 100.0, 100.0),
            ..character(1, "Ada")
        },
    );
    entered.unwrap();
    ada.heard();
    (game, ada, dir)
}

fn logged(conn: &mut Conn) -> Vec<String> {
    let heard = conn.heard();
    let logs = heard.iter().filter(|m| m["type"] == "log");
    logs.map(|m| m["text"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_door_lets_by_only_those_its_gone_for() {
    let (mut game, mut ada, _dir) = cellar();
    // A first report isn't checked against what's in the way, and after a correction one from
    // where it was put back comes first. The step south is short enough that only the door stops it.
    let mut step_south = |game: &mut Game, t: f64| {
        for (t, z) in [(t, 101.0), (t + 0.3, 104.5)] {
            let at = [100.0, 10.0, z];
            game.moved(1, Report { t, at, mv: None }, 0.0);
        }
        (ada.types(), game.player(1).unwrap().at[2])
    };
    let (heard, z) = step_south(&mut game, 1.0);
    assert!(
        heard.contains(&"correct".to_string()) && z == 101.0,
        "the door's shut"
    );
    game.combat.set_flag(1, "cellar", true);
    let (heard, z) = step_south(&mut game, 1.3);
    assert!(!heard.contains(&"correct".to_string()) && z == 104.5, "and gone");
}

#[test]
fn you_use_only_whats_there_for_you() {
    let (mut game, mut ada, _dir) = cellar();
    let try_all = |game: &mut Game| {
        game.read_object(1, "read:objnote1");
        game.combat.open_loot(1, 0, "loot:objches1");
        game.use_mailbox(1, "mailbox:0");
    };
    try_all(&mut game);
    assert_eq!(
        logged(&mut ada),
        [
            "You can't read that.",
            "There's nothing to loot.",
            "You can't use that."
        ]
    );
    game.combat.set_flag(1, "cellar", true);
    try_all(&mut game);
    let types = ada.types();
    for t in ["readText", "loot", "mail"] {
        assert!(types.contains(&t.to_string()), "no {t} in {types:?}");
    }
}
