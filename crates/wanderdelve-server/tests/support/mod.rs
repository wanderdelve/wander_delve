//! Games in a data folder, for the tests of Manage and its commands.
// Each test file uses only some of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// Makes a Game called `name` in `root/games/<folder>`, of a small World release it installs in
/// `root/packages/`, and gives the World's release.
pub fn game_in(root: &Path, folder: &str, name: &str) -> PathBuf {
    wanderdelve_game::testing::small_game(root, folder, name, None)
}

/// Gives a Game in `game` characters, each a player's.
pub fn players_in(game: &Path, players: &[(&str, &str)]) {
    let saves = wanderdelve_saves::Saves::open(game.join("save.sqlite")).unwrap();
    for (player, class) in players {
        saves
            .create_character(&wanderdelve_protocol::create::NewCharacter {
                player: (*player).into(),
                origin: "stock-system:human".into(),
                class: (*class).into(),
                ..Default::default()
            })
            .unwrap();
    }
}

/// A package World of these settings, as world.json had them without its version and continents,
/// these Lands, empty but for their records, and these records, as `put_records` puts them: the
/// temp dir it's written in, which goes when it's dropped, and the World, read.
pub fn package_world(
    settings: &str,
    lands: &[&str],
    records: &[(&str, &str, &str)],
) -> (tempfile::TempDir, std::sync::Arc<wanderdelve_world::World>) {
    let mut world = wanderdelve_source::testing::bare();
    world.lands.clear();
    world
        .records
        .insert("world", "settings", json_map(settings))
        .unwrap();
    for key in lands {
        let land = wanderdelve_source::Land::new(key).unwrap();
        world.lands.insert(key.to_string(), land);
    }
    put_records(&mut world, records);
    played(&mut world)
}

/// The fixture World (`wanderdelve_source::testing::fixture`), changed by `edit`, as
/// `package_world` gives it.
pub fn fixture_with(
    edit: impl FnOnce(&mut wanderdelve_source::Package),
) -> (tempfile::TempDir, std::sync::Arc<wanderdelve_world::World>) {
    let mut world = wanderdelve_source::testing::fixture();
    edit(&mut world);
    played(&mut world)
}

/// World `world` written into a temp dir among the test set's other packages, and read.
fn played(
    world: &mut wanderdelve_source::Package,
) -> (tempfile::TempDir, std::sync::Arc<wanderdelve_world::World>) {
    let (dir, _, set) = wanderdelve_source::testing::set_with(world);
    let read = wanderdelve_world::World::read_package(set, &world.manifest.slug).unwrap();
    (dir, std::sync::Arc::new(read))
}

/// Puts these records in World `world`, each its kind, id and JSON. A kind `<land>/<kind>` is
/// Land `<land>`'s, such as `main/spawns`.
pub fn put_records(world: &mut wanderdelve_source::Package, records: &[(&str, &str, &str)]) {
    for (kind, id, json) in records {
        let record = json_map(json);
        match kind.split_once('/') {
            Some((land, kind)) => {
                let land = world.lands.get_mut(land).expect("the record's Land");
                land.records.insert(kind, id, record).unwrap();
            }
            None => world.records.insert(kind, id, record).unwrap(),
        }
    }
}

/// Takes out every record of kind `kind` in World `world`'s Land `land`.
pub fn clear(world: &mut wanderdelve_source::Package, land: &str, kind: &str) {
    let records = &mut world.lands.get_mut(land).expect("the Land").records;
    let ids: Vec<String> = records.of(kind).map(|(id, _)| id.to_string()).collect();
    for id in ids {
        records.remove(kind, &id);
    }
}

/// Right on the fixture World's spawn, where a character saved there comes back, rather than
/// anywhere arrivals there land: for tests that start beside something placed by it.
pub fn on_the_fixture_spawn() -> Option<wanderdelve_protocol::rails::Position> {
    Some(wanderdelve_protocol::rails::Position {
        continent: "main".into(),
        at: [256.0, 44.15, 51.2],
        yaw: 0.0,
    })
}

/// A JSON object, read.
fn json_map(json: &str) -> serde_json::Map<String, serde_json::Value> {
    match serde_json::from_str(json) {
        Ok(serde_json::Value::Object(map)) => map,
        _ => panic!("{json} isn't a JSON object"),
    }
}
