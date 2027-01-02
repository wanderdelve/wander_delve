//! Dungeons' copies, in the test dungeon (`testing::dungeon_world`): a cellar of two rooms with
//! three goblins.

use std::sync::Arc;

use wanderdelve_protocol::rails::Position;
use wanderdelve_source::testing::{self, DUNGEON};
use wanderdelve_world::World;
use wanderdelve_world::dungeons::{place_of, test_copy};

use super::copies::{KEPT_EMPTY, Owner, in_any_copy};
use super::tests::{Conn, FROST, character, enter, put_records};
use super::{Clock, Game};
use wanderdelve_world::dungeons::RESPAWN;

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
    cellar_changed(clock, |_| {})
}

/// The cellar, its World changed by `change`, after the test's settings and classes, before it's read.
pub(super) fn cellar_changed(
    clock: Option<Clock>,
    change: impl FnOnce(&mut wanderdelve_source::Package),
) -> Cellar {
    let mut package = testing::dungeon_world();
    testing::cellar_settings(&mut package).insert("levels".into(), serde_json::json!([2, 3]));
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
            (
                "main/graveyards",
                "g1",
                r#"{"id": "g1", "name": "Glen", "at": [200, 200]}"#,
            ),
        ],
    );
    change(&mut package);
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

/// A game whose clock the test moves on, in seconds.
pub(super) fn timed() -> (Cellar, Arc<std::sync::atomic::AtomicU64>) {
    use std::sync::atomic::{AtomicU64, Ordering};
    let secs = Arc::new(AtomicU64::new(1_800_000_000));
    let read = secs.clone();
    let clock: Clock = Arc::new(move || {
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(read.load(Ordering::Relaxed))
    });
    (cellar_with(Some(clock)), secs)
}

/// Moves the clock on and steps the game.
pub(super) fn pass(game: &mut Game, clock: &std::sync::atomic::AtomicU64, secs: u64) {
    clock.fetch_add(secs, std::sync::atomic::Ordering::Relaxed);
    game.tick();
}

fn alone(id: i64) -> Owner {
    Owner::People([id].into())
}

/// Puts `other` in `leader`'s party.
pub(super) fn join(game: &mut Game, leader: i64, other: i64) {
    let name = game.player(other).unwrap().name.clone();
    game.invite(leader, &[&name]).unwrap();
    game.answer_invite(other, true).unwrap();
}

/// Where a player is: the place's key.
pub(super) fn place(game: &Game, id: i64) -> String {
    game.player(id).unwrap().continent.clone()
}

/// Brings a player in by the cellar's door, settled.
pub(super) fn go_in(game: &mut Game, id: i64) -> Result<(), String> {
    let done = game.enter_dungeon(id, DUNGEON, "door");
    game.settle();
    done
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
    let one = game.make_copy(DUNGEON, alone(1)).unwrap();
    let two = game.make_copy(DUNGEON, alone(2)).unwrap();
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
fn a_copy_stands_on_its_dungeon_s_ground() {
    let mut cellar = cellar();
    let key = cellar.game.make_copy(DUNGEON, alone(1)).unwrap();
    let placed = |key: &str| -> Vec<String> {
        let ground = &cellar.game.grounds()[key];
        let placed = ground.plate_structures(0, 0).unwrap();
        placed.into_iter().map(|(p, _)| p.id).collect()
    };
    assert_eq!(placed(&key), ["rooms"]);
    assert!(placed("main").is_empty());
    assert!(cellar.game.make_copy("nothing", alone(1)).is_none());
}

#[test]
fn a_party_has_one_copy_and_one_alone_has_its_own_with_room_for_as_many_as_it_holds() {
    let mut cellar = cellar();
    let game = &mut cellar.game;
    let _conns = [play(game, 1, "Ada"), play(game, 2, "Bo"), play(game, 3, "Cy")];
    join(game, 1, 2);
    go_in(game, 1).unwrap();
    go_in(game, 3).unwrap();
    assert_ne!(place(game, 1), place(game, 3));
    let p = game.player(1).unwrap();
    assert_eq!((p.at, p.zone.as_str()), (INSIDE, DUNGEON));
    drop(p);

    // It holds one, so the other in the party stays outside, till that one's out.
    let why = go_in(game, 2).unwrap_err();
    assert_eq!(
        why,
        "Ada is in your party's copy of The Cellar, which holds 1. Leave the party to have a copy of your own."
    );
    assert_eq!(place(game, 2), "main");
    let theirs = place(game, 1);
    game.put(1, "main", OUTSIDE, 0.0);
    go_in(game, 2).unwrap();
    assert_eq!(place(game, 2), theirs, "the same copy");
    assert_eq!(game.copies.list.len(), 2);

    // Out of the party, the first has a copy of its own.
    assert!(go_in(game, 1).is_err());
    game.leave_party(1, &[]).unwrap();
    go_in(game, 1).unwrap();
    assert!(place(game, 1) != theirs && game.copies.list.len() == 3);
    assert!(game.enter_dungeon(1, DUNGEON, "window").is_err());
    assert!(game.enter_dungeon(1, "nothing", "door").is_err());
}

#[test]
fn coming_back_you_are_where_you_left_or_begin_again_or_at_the_door_when_you_cant_go_in() {
    let mut cellar = cellar();
    let game = &mut cellar.game;
    let (_ada, _bo) = (play(game, 1, "Ada"), play(game, 2, "Bo"));
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    let mut back = character(1, "Ada");
    let left = |key: &str| {
        Some(Position {
            continent: key.into(),
            at: [150.0, 10.0, 110.0],
            yaw: 2.0,
        })
    };
    back.position = left(&key);
    game.remove(1);
    assert_eq!(game.left_at(&back), back.position);
    let begun = |key: &str| {
        Some(Position {
            continent: key.into(),
            at: [116.0, 10.0, 126.0],
            yaw: std::f64::consts::PI,
        })
    };
    for other in ["cellar~1", "cellar~2"] {
        back.position = left(other);
        assert_eq!(game.left_at(&back), begun(&key), "its own, for one that's gone");
    }
    // Someone else's copy, or a place there never was.
    go_in(game, 2).unwrap();
    let bos = place(game, 2);
    game.remove(2);
    let mut bo = back.clone();
    (bo.id, bo.position) = (2, left(&key));
    assert_eq!(game.left_at(&bo), begun(&bos));
    // It's for higher levels now.
    let mut world = (*game.world).clone();
    world.dungeons.get_mut("cellar").unwrap().levels = [5, 6];
    game.world = std::sync::Arc::new(world);
    let door = Position {
        continent: "main".into(),
        at: OUTSIDE,
        yaw: 0.0,
    };
    assert_eq!(game.left_at(&bo), Some(door));
    bo.position = left("nowhere");
    assert_eq!(game.left_at(&bo), None);
}

#[test]
fn a_copy_goes_with_its_party_as_it_starts_changes_leader_and_ends() {
    let mut cellar = cellar();
    let game = &mut cellar.game;
    let _conns = [play(game, 1, "Ada"), play(game, 2, "Bo"), play(game, 3, "Cy")];
    let mine = |game: &Game, id: i64| game.copy_of(id, DUNGEON);
    go_in(game, 1).unwrap();
    go_in(game, 2).unwrap();
    let (adas, bos) = (mine(game, 1), mine(game, 2));
    assert!(adas.is_some() && adas != bos);
    // The leader brings theirs, and who joins gives up their own.
    join(game, 1, 2);
    join(game, 1, 3);
    assert_eq!(
        [mine(game, 1), mine(game, 2), mine(game, 3)],
        [adas.clone(), adas.clone(), adas.clone()]
    );
    game.promote(1, &["Bo"]).unwrap();
    assert_eq!([mine(game, 1), mine(game, 2)], [adas.clone(), adas.clone()]);
    game.kick(2, &["Ada"]).unwrap();
    assert_eq!(mine(game, 1), None);
    // The last one left keeps it.
    game.leave_party(2, &[]).unwrap();
    assert_eq!([mine(game, 2), mine(game, 3)], [None, adas]);
}

#[test]
fn everyone_in_a_party_that_went_away_can_still_go_back_to_its_copy() {
    let mut cellar = cellar();
    let game = &mut cellar.game;
    let _conns = [play(game, 1, "Ada"), play(game, 2, "Bo")];
    join(game, 1, 2);
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    game.remove(1);
    game.remove(2);
    assert!(!game.in_party(1), "it ended as the last of them went");
    for id in [1, 2] {
        assert_eq!(game.copy_of(id, DUNGEON).as_ref(), Some(&key));
    }
    // It holds one, so whoever's second back has a copy of their own.
    let _conns = [play(game, 1, "Ada"), play(game, 2, "Bo")];
    go_in(game, 2).unwrap();
    assert_eq!(place(game, 2), key);
    go_in(game, 1).unwrap();
    assert_ne!(place(game, 1), key);
    assert_eq!(game.copy_of(1, DUNGEON), Some(place(game, 1)));
}

#[test]
fn an_empty_copy_is_cleared_after_half_an_hour_with_all_thats_in_it() {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let mut ada = play(game, 1, "Ada");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    let inside = mobs(game, &key);
    let half = KEPT_EMPTY as u64;
    pass(game, &clock, 2 * half);
    assert!(game.copies.list.contains_key(&key), "someone's in it");
    game.put(1, "main", OUTSIDE, 0.0);
    pass(game, &clock, 1);
    pass(game, &clock, half - 1);
    go_in(game, 1).unwrap();
    assert_eq!(place(game, 1), key, "back in time, it's the same copy");
    game.put(1, "main", OUTSIDE, 0.0);
    pass(game, &clock, 1);
    pass(game, &clock, half);
    assert!(game.copies.list.is_empty() && !game.grounds().contains_key(&key));
    assert!(inside.len() == 3 && inside.iter().all(|m| game.combat.get(*m).is_none()));
    ada.heard();
    go_in(game, 1).unwrap();
    assert_ne!(place(game, 1), key);
}

#[test]
fn a_copy_is_cleared_once_everyone_who_was_in_it_is_in_a_newer_one() {
    let mut cellar = cellar();
    let game = &mut cellar.game;
    let _conns = [play(game, 1, "Ada"), play(game, 2, "Bo"), play(game, 3, "Cy")];
    join(game, 1, 2);
    join(game, 1, 3);
    for id in [1, 2] {
        go_in(game, id).unwrap();
        game.put(id, "main", OUTSIDE, 0.0);
    }
    let old = game.copy_of(1, DUNGEON).unwrap();
    game.leave_party(1, &[]).unwrap();
    go_in(game, 1).unwrap();
    assert!(game.copies.list.contains_key(&old), "Bo hasn't been in another");
    game.leave_party(2, &[]).unwrap();
    go_in(game, 2).unwrap();
    assert!(!game.copies.list.contains_key(&old));
}

#[test]
fn a_body_left_in_a_copy_thats_cleared_is_at_the_door() {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    let corpse = |continent: &str, at| wanderdelve_protocol::rails::Corpse {
        continent: continent.into(),
        at,
    };
    let died = |c| wanderdelve_protocol::rails::Kept {
        death: Some(wanderdelve_protocol::rails::Death {
            state: "ghost".into(),
            died_at: "2027-01-15T08:00:00Z".into(),
            corpse: Some(c),
        }),
        ..Default::default()
    };
    game.restore(1, "", 0, 0.0, false, &died(corpse(&key, INSIDE)));
    game.put(1, "main", [200.0, 10.0, 200.0], 0.0);
    pass(game, &clock, 1);
    let body = |game: &Game| game.player(1).unwrap().corpse.clone().unwrap();
    assert_eq!(body(game).continent, key);
    pass(game, &clock, KEPT_EMPTY as u64);
    let now = body(game);
    assert_eq!((now.continent.as_str(), now.at), ("main", OUTSIDE));

    // So it is for one who comes back after.
    let back = character(1, "Ada");
    let mut kept = died(corpse(&key, INSIDE));
    game.find_corpse(&back, &mut kept);
    assert_eq!(kept.death.unwrap().corpse, Some(corpse("main", OUTSIDE)));
}

#[test]
fn a_player_can_start_as_many_new_copies_as_they_like() {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let _conn = play(game, 1, "Ada");
    let mut keys = Vec::new();
    for _ in 0..8 {
        go_in(game, 1).unwrap();
        let key = place(game, 1);
        game.put(1, "main", OUTSIDE, 0.0);
        game.settle();
        game.clear_copy(&key);
        keys.push(key);
        pass(game, &clock, 60);
    }
    keys.dedup();
    assert_eq!(keys.len(), 8, "a new copy each time: {keys:?}");
}

/// The seconds each cooldown Homeward was said to have, and what the log said.
fn told(conn: &mut Conn) -> (Vec<f64>, Vec<String>) {
    let heard = conn.heard();
    let of = |t: &str| {
        heard
            .iter()
            .filter(|m| m["type"] == t)
            .cloned()
            .collect::<Vec<_>>()
    };
    let cooldowns = of("cooldown");
    let homewards = cooldowns.iter().filter(|m| m["ability"] == "homeward");
    let seconds = homewards.map(|m| m["seconds"].as_f64().unwrap()).collect();
    let said = of("log")
        .iter()
        .map(|m| m["text"].as_str().unwrap().to_string())
        .collect();
    (seconds, said)
}

const WARNED: &str =
    "This dungeon isn't yours any more. Get out within 60 seconds, or Homeward will take you.";

#[test]
fn leaving_the_party_inside_gives_you_a_minute_then_homeward_on_cooldown_or_not() {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let (mut ada, _bo) = (play(game, 1, "Ada"), play(game, 2, "Bo"));
    join(game, 1, 2);
    go_in(game, 1).unwrap();
    pass(game, &clock, 1);
    game.combat.start_cooldown(1, "homeward");
    pass(game, &clock, 600);
    ada.heard();
    game.leave_party(1, &[]).unwrap();
    pass(game, &clock, 1);
    let key = place(game, 1);
    assert!(told(&mut ada).1.contains(&WARNED.to_string()));
    pass(game, &clock, 59);
    assert_eq!(place(game, 1), key);
    let (cooldowns, said) = told(&mut ada);
    assert!(cooldowns.is_empty() && said.is_empty(), "warned once: {said:?}");
    pass(game, &clock, 1);
    assert_eq!(place(game, 1), "main");
    let (cooldowns, said) = told(&mut ada);
    assert_eq!(cooldowns, [1200.0], "started over");
    assert_eq!(said, ["You're back at where you first came into the world."]);
    pass(game, &clock, 120);
    assert!(told(&mut ada).1.is_empty());
}

#[test]
fn getting_out_or_back_into_the_party_in_time_calls_it_off() {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let (mut ada, _bo, _cy) = (play(game, 1, "Ada"), play(game, 2, "Bo"), play(game, 3, "Cy"));
    join(game, 2, 1);
    join(game, 2, 3);
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    game.kick(2, &["Ada"]).unwrap();
    pass(game, &clock, 30);
    join(game, 2, 1);
    ada.heard();
    pass(game, &clock, 20);
    assert_eq!(told(&mut ada).1, ["You can stay in the dungeon after all."]);
    pass(game, &clock, 120);
    assert_eq!(place(game, 1), key);
    // A new minute each time, and none once it's out.
    game.leave_party(1, &[]).unwrap();
    pass(game, &clock, 59);
    game.put(1, "main", OUTSIDE, 0.0);
    ada.heard();
    pass(game, &clock, 120);
    assert_eq!(game.player(1).unwrap().at, OUTSIDE);
    assert_eq!(told(&mut ada), (vec![], vec![]));
}

#[test]
fn joining_anothers_party_inside_your_own_copy_sends_you_out_of_it_dead_or_not() {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let (_ada, _bo) = (play(game, 1, "Ada"), play(game, 2, "Bo"));
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    let kept = wanderdelve_protocol::rails::Kept {
        death: Some(wanderdelve_protocol::rails::Death {
            state: "ghost".into(),
            died_at: "2027-01-15T08:00:00Z".into(),
            corpse: Some(wanderdelve_protocol::rails::Corpse {
                continent: key.clone(),
                at: INSIDE,
            }),
        }),
        ..Default::default()
    };
    game.restore(1, "", 0, 0.0, false, &kept);
    join(game, 2, 1);
    pass(game, &clock, 1);
    assert_eq!(place(game, 1), key);
    pass(game, &clock, 60);
    let p = game.player(1).unwrap();
    let body = p.corpse.clone().unwrap();
    assert!(p.ghost, "still a ghost");
    assert_eq!(
        (p.continent.as_str(), body.continent.as_str(), body.at),
        ("main", "main", p.at)
    );
}

#[test]
fn a_copys_dead_stay_dead_for_hours_and_a_new_copys_chests_are_full() {
    use wanderdelve_combat::{CombatState, lootables::looted_key};
    let mut cellar = cellar();
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    for m in &mobs(game, &key) {
        assert_eq!(
            game.combat.get(*m).unwrap().mob.as_ref().unwrap().placing.respawn,
            RESPAWN
        );
    }
    assert_eq!(in_any_copy("object:cellar~17:chest"), "object:cellar:chest");
    assert_eq!(in_any_copy("object:main:chest"), "object:main:chest");
    let chest = |secret| wanderdelve_world::Lootable {
        id: if secret { "secret".into() } else { "chest".into() },
        secret,
        ..Default::default()
    };
    let now = game.time();
    let state = &mut game.combat.state;
    for secret in [false, true] {
        state.opened(1, &key, &chest(secret), now);
    }
    let looted =
        |game: &Game, key: &str, id: &str| game.combat.state.looted_at(1, &looted_key(key, id)).is_some();
    assert!(looted(game, &key, "chest") && looted(game, &key, "secret"));
    let other = game.make_copy(DUNGEON, alone(2)).unwrap();
    assert!(!looted(game, &other, "chest"));
    assert!(looted(game, &other, "secret"), "a secret is found once");
    game.put(1, "main", OUTSIDE, 0.0);
    game.clear_copy(&key);
    assert!(!looted(game, &key, "chest"));
}

#[test]
fn one_left_in_the_test_copy_has_it_made_for_it_and_it_alone() {
    let mut cellar = cellar();
    let game = &mut cellar.game;
    let key = test_copy(DUNGEON);
    let at = [150.0, 10.0, 110.0];
    let mut c = character(1, "Tester");
    c.class = Some("frst0001".into());
    c.position = Some(Position {
        continent: key.clone(),
        at,
        yaw: 1.0,
    });
    let (entered, _conn) = enter(game, c);
    entered.unwrap();
    let here = game.player(1).map(|p| (p.continent.clone(), p.at));
    assert_eq!(here, Some((key.clone(), at)));
    assert_eq!(mobs(game, &key).len(), 3);
    assert_eq!(game.copy_of(1, DUNGEON), Some(key));
    assert_eq!(game.copy_of(2, DUNGEON), None);
}

#[test]
fn in_a_copy_of_a_dungeon_for_one_a_player_holds_the_solo_buffs_and_loses_them_outside() {
    let (mut cellar, _clock) = timed();
    let game = &mut cellar.game;
    let _conn = play(game, 1, "Ada");
    let solo = |game: &Game| {
        let mut held: Vec<String> = game
            .combat
            .get(1)
            .unwrap()
            .statuses
            .keys()
            .filter(|k| k.id.starts_with("solo"))
            .map(|k| k.id.clone())
            .collect();
        held.sort();
        held
    };
    game.tick();
    assert!(solo(game).is_empty(), "solo buffs outside");
    go_in(game, 1).unwrap();
    game.tick();
    assert_eq!(solo(game), ["soloHealing", "soloToughness"], "a damage dealer's");
    game.put(1, "main", OUTSIDE, 0.0);
    game.settle();
    game.tick();
    assert!(solo(game).is_empty(), "kept them outside");
}

#[test]
fn a_copys_mobs_are_built_for_the_group_its_dungeon_is_for_unless_placed_for_their_own() {
    use wanderdelve_combat::{class_damage, class_health, creature_health};
    let mut cellar = cellar_changed(None, |package| {
        testing::cellar_settings(package).insert("sizes".into(), serde_json::json!([5]));
        let cellar = package.lands.get_mut(DUNGEON).unwrap();
        for (id, extra) in [
            ("goblin0", serde_json::json!({})),
            ("goblin1", serde_json::json!({"groupSize": 1})),
        ] {
            let mut spawn = cellar.records.get("spawns", id).unwrap().clone();
            spawn.insert("creature".into(), serde_json::json!("brute"));
            spawn.extend(extra.as_object().unwrap().clone());
            cellar.records.insert("spawns", id, spawn).unwrap();
        }
        let brute = serde_json::json!({"id": "brute", "name": "Brute", "reaction": "hostile", "classification": "elite"});
        package
            .records
            .insert("creatures", "brute", brute.as_object().unwrap().clone())
            .unwrap();
    });
    let game = &mut cellar.game;
    let _conn = play(game, 1, "Ada");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    let brutes: Vec<_> = mobs(game, &key)
        .into_iter()
        .filter_map(|m| game.combat.get(m))
        .filter(|u| u.body.name == "Brute")
        .collect();
    assert_eq!(brutes.len(), 2);
    let c = brutes[0].mob.as_ref().unwrap().creature.clone().unwrap();
    let mut got: Vec<(i64, f64)> = brutes
        .iter()
        .map(|u| {
            (
                u.mob.as_ref().unwrap().built,
                u.max_health / creature_health(&c, u.body.level, 1),
            )
        })
        .collect();
    got.sort_by_key(|g| g.0);
    assert_eq!(got[0].0, 1, "the one placed for its own group");
    assert_eq!(got[1].0, 5, "the one built for the dungeon's");
    // Health is a whole number, so the share comes within a little of it.
    let five = class_health(&c, 5) / class_health(&c, 1);
    assert!(
        (got[1].1 / five - 1.0).abs() < 0.02 && (got[0].1 - 1.0).abs() < 0.01,
        "{got:?}"
    );
    assert!(class_damage(&c, 5) > class_damage(&c, 1));
}

#[test]
fn a_mob_that_sees_through_stealth_is_shown_as_one() {
    let mut cellar = cellar_changed(None, |package| {
        let cellar = package.lands.get_mut(DUNGEON).unwrap();
        let mut spawn = cellar.records.get("spawns", "goblin0").unwrap().clone();
        spawn.insert("creature".into(), serde_json::json!("seer"));
        cellar.records.insert("spawns", "goblin0", spawn).unwrap();
        let seer =
            serde_json::json!({"id": "seer", "name": "Seer", "reaction": "hostile", "seesStealth": true});
        package
            .records
            .insert("creatures", "seer", seer.as_object().unwrap().clone())
            .unwrap();
    });
    let game = &mut cellar.game;
    let _conn = play(game, 1, "Ada");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    let shown: Vec<_> = mobs(game, &key)
        .into_iter()
        .filter_map(|m| game.mob_shown(m))
        .map(|c| (c.name, c.sees_stealth))
        .collect();
    assert!(shown.contains(&("Seer".into(), true)), "{shown:?}");
    assert!(shown.iter().any(|(n, s)| n != "Seer" && !s), "{shown:?}");
}

/// The copies a player's told of, as `copies` lists them.
fn copies_told(conn: &mut Conn) -> Vec<serde_json::Value> {
    let heard = conn.heard();
    let told: Vec<&serde_json::Value> = heard.iter().filter(|m| m["type"] == "copies").collect();
    assert_eq!(told.len(), 1, "{heard:?}");
    told[0]["copies"].as_array().unwrap().clone()
}

/// What a player's told as an error or a status, last.
fn said(heard: &[serde_json::Value]) -> String {
    let mut lines = heard.iter().filter(|m| m["type"] == "log");
    lines
        .next_back()
        .map_or_else(String::new, |m| m["text"].as_str().unwrap().into())
}

#[test]
fn a_player_sees_their_copies_with_their_timers_and_resets_one_no_one_is_in() {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let mut ada = play(game, 1, "Ada");
    game.send_copies(1);
    assert!(copies_told(&mut ada).is_empty());
    game.reset_copy(1, DUNGEON);
    assert!(said(&ada.heard()).starts_with("You have no copy of"));
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    ada.heard();
    game.send_copies(1);
    let name = game.world.dungeons[DUNGEON].name.clone();
    assert_eq!(
        copies_told(&mut ada),
        [
            serde_json::json!({"dungeon": DUNGEON, "name": name, "occupied": true, "expires": 0.0,
            "resettable": true})
        ]
    );
    game.reset_copy(1, DUNGEON);
    assert!(said(&ada.heard()).starts_with("Someone's in your copy"));
    assert!(game.copies.list.contains_key(&key));

    game.put(1, "main", OUTSIDE, 0.0);
    pass(game, &clock, 1);
    pass(game, &clock, 600);
    ada.heard();
    game.send_copies(1);
    let shown = copies_told(&mut ada);
    assert_eq!(shown[0]["occupied"], false);
    assert_eq!(shown[0]["expires"], KEPT_EMPTY - 600.0);
    game.reset_copy(1, DUNGEON);
    let heard = ada.heard();
    assert!(said(&heard).ends_with("has been reset."), "{heard:?}");
    assert!(!game.copies.list.contains_key(&key));
    let after: Vec<_> = heard.iter().filter(|m| m["type"] == "copies").collect();
    assert_eq!(after[0]["copies"], serde_json::json!([]), "told again");
    go_in(game, 1).unwrap();
    assert_ne!(place(game, 1), key, "a fresh one");
}

#[test]
fn a_copy_isnt_reset_where_its_dungeon_says_so_or_theres_none() {
    let mut cellar = cellar_changed(None, |package| {
        testing::cellar_settings(package).insert("resettable".into(), false.into());
    });
    let game = &mut cellar.game;
    let mut ada = play(game, 1, "Ada");
    go_in(game, 1).unwrap();
    game.put(1, "main", OUTSIDE, 0.0);
    let key = game.copy_of(1, DUNGEON).unwrap();
    game.send_copies(1);
    assert_eq!(copies_told(&mut ada)[0]["resettable"], false);
    game.reset_copy(1, DUNGEON);
    assert!(said(&ada.heard()).ends_with("can't be reset."));
    assert!(game.copies.list.contains_key(&key));
    game.reset_copy(1, "nowhere");
    assert_eq!(said(&ada.heard()), "There's no such dungeon.");
}

#[test]
fn a_copys_boss_stays_dead_for_the_copys_life_and_its_trash_comes_back() {
    let mut cellar = cellar_changed(None, |package| {
        let land = package.lands.get_mut(DUNGEON).expect("the cellar");
        let mut spawn = land.records.get("spawns", "goblin0").expect("a goblin").clone();
        spawn.insert("classification".into(), "boss".into());
        land.records.insert("spawns", "goblin0", spawn).unwrap();
    });
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    let placings: Vec<_> = mobs(game, &key)
        .iter()
        .map(|m| game.combat.get(*m).unwrap().mob.as_ref().unwrap().placing.clone())
        .collect();
    let stays: Vec<_> = placings.iter().map(|p| (p.id.as_str(), p.stays_dead)).collect();
    assert_eq!(stays.len(), 3);
    assert!(stays.contains(&("goblin0", true)), "{stays:?}");
    assert!(
        stays.contains(&("goblin1", false)) && stays.contains(&("goblin2", false)),
        "{stays:?}"
    );
    assert!(
        placings.iter().all(|p| p.respawn == RESPAWN),
        "the trash keeps the dungeon's respawn"
    );
}

#[test]
fn a_copy_of_one_size_has_only_that_sizes_units_built_for_it_and_holds_that_many() {
    let mut cellar = cellar_changed(None, |package| {
        testing::cellar_settings(package).insert("sizes".into(), serde_json::json!([1, 3]));
        let cellar = package.lands.get_mut(DUNGEON).unwrap();
        let mut spawn = cellar.records.get("spawns", "goblin2").unwrap().clone();
        spawn.insert("size".into(), serde_json::json!(3));
        cellar.records.insert("spawns", "goblin2", spawn).unwrap();
    });
    let game = &mut cellar.game;
    let placed = |game: &Game, key: &str| {
        let mut ids: Vec<(String, i64)> = mobs(game, key)
            .into_iter()
            .filter_map(|m| game.combat.get(m))
            .map(|u| {
                let d = u.mob.as_ref().unwrap();
                (d.placing.id.clone(), d.built)
            })
            .collect();
        ids.sort();
        ids
    };
    let one = game.make_copy(DUNGEON, Owner::People([1].into())).unwrap();
    assert_eq!(
        placed(game, &one),
        [("goblin0".to_string(), 1), ("goblin1".to_string(), 1)],
        "the smallest, with the units given no size"
    );
    let three = game
        .make_copy_sized(DUNGEON, Owner::People([2].into()), 3)
        .unwrap();
    assert_eq!(placed(game, &three), [("goblin2".to_string(), 3)]);
    assert_eq!(game.copies.list[&three].size, 3);
    assert_eq!(game.combat.state.copy_sizes[&three], 3);
    assert_eq!(game.combat.state.copy_sizes[&one], 1);
}
