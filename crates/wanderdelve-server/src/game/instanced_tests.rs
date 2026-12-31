//! Copies of an instanced Land, in the test fen (`testing::fen_world`): flat ground at 20 ft with
//! three goblins on it, beside the World's continent.

use std::sync::Arc;

use wanderdelve_source::testing::{self, FEN};
use wanderdelve_world::World;
use wanderdelve_world::dungeons::{place_of, test_copy};

use super::Game;
use super::copies::Owner;
use super::tests::{FROST, put_records};

/// A game of the test fen's World, with the folder it's in, kept as long as it's played.
struct Fen {
    game: Game,
    _dir: tempfile::TempDir,
}

fn fen() -> Fen {
    fen_changed(|_| {})
}

/// The fen, its World changed by `change` before it's read.
fn fen_changed(change: impl FnOnce(&mut wanderdelve_source::Package)) -> Fen {
    let mut package = testing::fen_world();
    let spawns = &mut package.lands.get_mut(FEN).unwrap().records;
    let leash =
        serde_json::json!({"corners": [[100, 80], [200, 80], [200, 160], [100, 160]], "heights": [10, 30]});
    let mut goblin = spawns.get("spawns", "goblin0").unwrap().clone();
    goblin.insert("leash".into(), leash);
    spawns.insert("spawns", "goblin0", goblin).unwrap();
    put_records(
        &mut package,
        &[
            (
                "world",
                "settings",
                r#"{"levelCap": 20, "origins": [{"origin": "stock-gameplay:human", "arrivals": ["start"]}]}"#,
            ),
            ("classes", "frst0001", FROST),
            ("main/arrivals", "start", r#"{"id": "start", "at": [300, 300]}"#),
        ],
    );
    change(&mut package);
    let (dir, _, set) = testing::set_with(&mut package);
    let world = World::read_package(set, &package.manifest.slug).unwrap();
    Fen {
        game: Game::new(Arc::new(world), None),
        _dir: dir,
    }
}

/// The mobs in a place, in order.
fn mobs(game: &Game, key: &str) -> Vec<i64> {
    let mut ids = game.combat.mob_ids();
    ids.retain(|m| game.combat.get(*m).is_some_and(|u| u.body.continent == key));
    ids.sort_unstable();
    ids
}

#[test]
fn each_copy_of_an_instanced_land_has_its_ground_and_its_own_mobs_and_the_land_itself_has_none() {
    let mut fen = fen();
    let game = &mut fen.game;
    assert!(mobs(game, FEN).is_empty(), "nothing stands on the Land itself");
    let one = game.make_copy(FEN, Owner::People([1].into())).unwrap();
    let two = game.make_copy(FEN, Owner::People([2].into())).unwrap();
    assert_ne!(one, two);
    assert_eq!((place_of(&one), place_of(&two)), (FEN, FEN));
    let (in_one, in_two) = (mobs(game, &one), mobs(game, &two));
    assert_eq!((in_one.len(), in_two.len()), (3, 3));
    assert!(in_one.iter().all(|m| !in_two.contains(m)));
    let grounds = &game.combat.state.grounds;
    assert!(
        Arc::ptr_eq(&grounds[&one], &grounds[&two]),
        "every copy shares its ground"
    );
    let height = grounds[&one].height_at(100.0, 100.0).unwrap();
    assert_eq!(height, Some(20.0), "the Land's own ground");
}

#[test]
fn one_in_an_instanced_lands_test_copy_stands_on_its_ground_in_its_zone_with_the_solo_buffs() {
    use wanderdelve_protocol::rails::Position;
    let mut fen = fen();
    let game = &mut fen.game;
    let key = test_copy(FEN);
    let at = [100.0, 20.0, 100.0];
    let mut c = super::tests::character(1, "Tester");
    c.class = Some("frst0001".into());
    c.position = Some(Position {
        continent: key.clone(),
        at,
        yaw: 0.0,
    });
    let (entered, _conn) = super::tests::enter(game, c);
    entered.unwrap();
    game.settle();
    game.tick();
    let p = game.player(1).unwrap();
    assert_eq!((p.continent.as_str(), p.at), (key.as_str(), at));
    assert_eq!(p.zone, FEN);
    assert_eq!(mobs(game, &key).len(), 3);
    let held = &game.combat.get(1).unwrap().statuses;
    assert!(
        held.keys().any(|k| k.id.starts_with("solo")),
        "a lone player's buffs"
    );
}

#[test]
fn an_instanced_land_is_no_place_to_arrive() {
    let fen = fen();
    let continents: Vec<&str> = fen.game.world.continents.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(continents, ["main"]);
}

#[test]
fn a_kill_in_a_copy_of_an_instanced_land_counts_in_its_zone() {
    use super::achievements::Deed;
    use wanderdelve_combat::CombatState;
    let mut fen = fen();
    let game = &mut fen.game;
    let key = game.make_copy(FEN, Owner::People([1].into())).unwrap();
    let goblin = game.world.creature("stock-gameplay:goblin").unwrap().clone();
    let state = &mut game.combat.state;
    state.counted_kill(&[1], &goblin, &key, [100.0, 20.0, 100.0]);
    let zones: Vec<&str> = state
        .achievers
        .deeds
        .iter()
        .filter_map(|d| match d {
            Deed::Kill { zone, .. } => Some(zone.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(zones, [FEN]);
}

#[test]
fn the_library_titles_an_instanced_lands_zone_by_its_name() {
    let fen = fen();
    assert_eq!(fen.game.zone_title(FEN), "The Fen");
    assert_eq!(fen.game.zone_title("nowhere"), "");
}

#[test]
fn a_mob_in_a_copy_of_an_instanced_land_keeps_its_spawns_leash() {
    let mut fen = fen();
    let game = &mut fen.game;
    let key = game.make_copy(FEN, Owner::People([1].into())).unwrap();
    let leashes: Vec<_> = mobs(game, &key)
        .iter()
        .filter_map(|m| game.combat.get(*m)?.mob.as_ref()?.placing.leash.clone())
        .collect();
    assert_eq!(leashes.len(), 1, "only goblin0 has a leash");
    assert_eq!(leashes[0].heights, Some([10.0, 30.0]));
}

#[test]
fn a_mob_in_a_copy_of_an_instanced_land_chases_anywhere() {
    let mut fen = fen();
    let game = &mut fen.game;
    let key = game.make_copy(FEN, Owner::People([1].into())).unwrap();
    let ms = mobs(game, &key);
    assert!(!ms.is_empty());
    for m in ms {
        let p = &game.combat.get(m).unwrap().mob.as_ref().unwrap().placing;
        assert!(p.chases_anywhere, "{} doesn't", p.id);
    }
}

#[test]
fn a_copys_mobs_stay_dead_as_long_as_its_instanced_land_says_unless_their_own_placing_says() {
    let respawns = |said: Option<f64>, own: Option<f64>| {
        let mut fen = fen_changed(|package| {
            let land = package.lands.get_mut(FEN).unwrap();
            if let Some(said) = said {
                land.settings["instanced"]["respawn"] = said.into();
            }
            let records = &mut land.records;
            let ids: Vec<String> = records.of("spawns").map(|(id, _)| id.to_string()).collect();
            for id in ids {
                let mut spawn = records.get("spawns", &id).unwrap().clone();
                match own {
                    Some(s) => spawn.insert("respawn".into(), s.into()),
                    None => spawn.remove("respawn"),
                };
                records.insert("spawns", &id, spawn).unwrap();
            }
        });
        let game = &mut fen.game;
        let copy = game.make_copy(FEN, Owner::People([1].into())).unwrap();
        let placing = |m: &i64| game.combat.get(*m).unwrap().mob.as_ref().unwrap().placing.respawn;
        mobs(game, &copy).iter().map(placing).collect::<Vec<f64>>()
    };
    assert_eq!(respawns(None, None), [wanderdelve_world::dungeons::RESPAWN; 3]);
    assert_eq!(respawns(Some(900.0), None), [900.0; 3]);
    assert_eq!(respawns(Some(900.0), Some(60.0)), [60.0; 3]);
}

#[test]
fn a_copy_keeps_its_switches_and_brings_in_who_waits_for_one_as_it_turns_on() {
    use wanderdelve_protocol::rails::Position;
    let mut fen = fen_changed(|package| {
        let records = &mut package.lands.get_mut(FEN).unwrap().records;
        let mut late = records.get("spawns", "goblin2").unwrap().clone();
        late.insert("appears".into(), serde_json::json!("gate"));
        records.insert("spawns", "goblin2", late).unwrap();
        let gate = serde_json::json!({"when": {"entered": [[90, 90], [110, 90], [110, 110], [90, 110]]}});
        records
            .insert("switches", "gate", gate.as_object().unwrap().clone())
            .unwrap();
    });
    let game = &mut fen.game;
    let key = test_copy(FEN);
    let mut c = super::tests::character(1, "Tester");
    c.class = Some("frst0001".into());
    c.position = Some(Position {
        continent: key.clone(),
        at: [150.0, 20.0, 150.0],
        yaw: 0.0,
    });
    let (entered, _conn) = super::tests::enter(game, c);
    entered.unwrap();
    game.settle();
    assert_eq!(mobs(game, &key).len(), 2, "one waits for the gate");
    assert!(!game.combat.switch_on(&key, "gate"));
    game.combat.get_mut(1).unwrap().body.at = [100.0, 20.0, 100.0];
    game.combat.entered_areas(1);
    assert!(game.combat.switch_on(&key, "gate"));
    assert!(game.combat.flags(1).contains("@gate"));
    assert_eq!(mobs(game, &key).len(), 3, "it comes in");
}
