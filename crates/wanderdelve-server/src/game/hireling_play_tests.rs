//! Hirelings fight by their role and the party's marks, and start no fights, in the test cellar
//! and its three goblins (`copies_tests`).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::Game;
use super::copies_tests::{Cellar, go_in, place, play};
use super::hireling_bodies_tests::{cellar_timed, hire};

/// The cellar on a clock the test moves, in milliseconds.
fn timed() -> (Cellar, Arc<AtomicU64>) {
    let millis = Arc::new(AtomicU64::new(1_800_000_000_000));
    let read = millis.clone();
    let clock: super::Clock = Arc::new(move || {
        std::time::UNIX_EPOCH + std::time::Duration::from_millis(read.load(Ordering::Relaxed))
    });
    (cellar_timed(3, Some(clock)), millis)
}

/// Steps the game `secs` seconds on, a tenth at a time.
pub(super) fn run(game: &mut Game, clock: &AtomicU64, secs: f64) {
    for _ in 0..(secs * 10.0) as usize {
        clock.fetch_add(100, Ordering::Relaxed);
        game.tick();
    }
}

/// The goblins in a place, in order of id.
fn goblins(game: &Game, key: &str) -> Vec<i64> {
    let mut ids = game.combat.mob_ids();
    ids.retain(|m| game.combat.get(*m).is_some_and(|u| u.body.continent == key));
    ids.sort_unstable();
    ids
}

/// Puts Ada among the goblins, so they come for her and the party's fighting, and her
/// hirelings by the cellar's door.
pub(super) fn pull(game: &mut Game) {
    let key = place(game, 1);
    game.put(1, &key, [140.0, 10.0, 116.0], 0.0);
    let hirelings: Vec<i64> = game.party(1).unwrap().hirelings.iter().map(|h| h.id).collect();
    for h in hirelings {
        game.put(h, &key, [118.0, 10.0, 124.0], 0.0);
    }
    game.settle();
}

/// Whether hireling `by` has hit goblin `id`, as the threat it has on it says.
pub(super) fn hit(game: &Game, id: i64, by: i64) -> bool {
    let threat = game
        .combat
        .get(id)
        .and_then(|u| u.mob.as_ref())
        .map(|d| &d.mind.threat);
    threat.and_then(|t| t.get(&by)).is_some_and(|t| *t > 0.0)
}

/// Ada in the cellar's copy with a damage hireling, both far out on its ground, out of the
/// goblins' sight.
pub(super) fn party() -> (Cellar, Arc<AtomicU64>, i64, Vec<i64>) {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let ada = play(game, 1, "Ada");
    // Her connection lasts as long as the game.
    std::mem::forget(ada);
    let wren = hire(game, 1, 4, "Wren Marsh");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    let far = game.standing(&key, 600.0, 600.0);
    game.put(1, &key, far, 0.0);
    game.settle();
    run(game, &clock, 0.5);
    let goblins = goblins(game, &key);
    assert_eq!(goblins.len(), 3);
    (cellar, clock, wren, goblins)
}

#[test]
fn a_hireling_starts_no_fight_even_on_a_marked_target() {
    let (mut cellar, clock, wren, goblins) = party();
    let game = &mut cellar.game;
    game.mark(1, goblins[0], "1");
    run(game, &clock, 5.0);
    assert!(!hit(game, goblins[0], wren), "nothing's fighting yet");
    assert!(!game.combat.in_combat(wren, game.time()));
}

#[test]
fn once_the_party_fights_a_hireling_takes_the_marks_in_order_and_the_leaders_order_first() {
    let (mut cellar, clock, wren, goblins) = party();
    let game = &mut cellar.game;
    game.mark(1, goblins[1], "2");
    game.mark(1, goblins[2], "1");
    pull(game);
    run(game, &clock, 5.0);
    assert!(hit(game, goblins[2], wren), "mark 1 first");
    assert!(!hit(game, goblins[1], wren), "mark 2 waits for mark 1");

    game.mark(1, goblins[1], "attack");
    run(game, &clock, 5.0);
    assert!(hit(game, goblins[1], wren), "the leader's order beats the marks");
}

#[test]
fn with_no_marks_a_damage_hireling_fights_nothing() {
    let (mut cellar, clock, wren, goblins) = party();
    let game = &mut cellar.game;
    pull(game);
    run(game, &clock, 5.0);
    for g in &goblins {
        assert!(!hit(game, *g, wren), "it picks nothing itself");
    }
}

#[test]
fn the_partys_tanks_are_whoever_plays_a_tanks_specialization_players_and_hirelings_both() {
    let (mut cellar, clock, wren, _goblins) = party();
    let game = &mut cellar.game;
    let warden = hire(game, 1, 0, "Holt Ashby");
    run(game, &clock, 1.0);
    let now = game.time();
    game.combat
        .set_level(1, wanderdelve_rules::combat::SPEC_LEVEL, now);
    let build = wanderdelve_rules::combat::Build {
        specialization: "ward".into(),
        ..Default::default()
    };
    game.choose_build(1, build);
    run(game, &clock, 0.2);
    let tanks = game
        .bodies
        .get_mut(&wren)
        .and_then(|b| b.runner.strategy.hireling())
        .map(|h| h.fight.tanks.clone());
    assert_eq!(tanks, Some(vec![1, warden]));
}

#[test]
fn each_hireling_has_a_symbol_of_its_own_and_a_dismissed_ones_goes_to_the_next_hired() {
    let mut cellar = cellar_timed(5, None);
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    let first = hire(game, 1, 4, "Wren Marsh");
    hire(game, 1, 3, "Holt Ashby");
    let holds = |game: &Game| -> Vec<String> {
        let pt = game.party(1).unwrap();
        pt.hirelings.iter().map(|h| h.holds.clone()).collect()
    };
    assert_eq!(holds(game), ["skull", "cross"]);
    game.dismiss(1, first).unwrap();
    hire(game, 1, 2, "Pell Rook");
    assert_eq!(holds(game), ["cross", "skull"]);
}

#[test]
fn a_hireling_keeps_the_mob_under_its_symbol_held_once_the_party_fights_and_hits_it_no_more() {
    let (mut cellar, clock, wren, goblins) = party();
    let game = &mut cellar.game;
    game.mark(1, goblins[0], "skull");
    game.mark(1, goblins[2], "1");
    pull(game);
    run(game, &clock, 0.3);
    let marked = game
        .bodies
        .get_mut(&wren)
        .and_then(|b| b.runner.strategy.hireling())
        .map(|h| (h.fight.cc, h.fight.marked.clone()));
    assert_eq!(marked, Some((true, vec![goblins[0]])));
}

#[test]
fn each_hireling_keeps_its_own_spot_along_the_leaders_way_by_its_place_in_the_party() {
    let (mut cellar, clock) = timed();
    let game = &mut cellar.game;
    let ada = play(game, 1, "Ada");
    std::mem::forget(ada);
    let first = hire(game, 1, 4, "Wren Marsh");
    let second = hire(game, 1, 3, "Holt Ashby");
    go_in(game, 1).unwrap();
    run(game, &clock, 0.5);
    let mut slot = |id: i64| {
        game.bodies
            .get_mut(&id)
            .and_then(|b| b.runner.strategy.hireling())
            .map(|h| (h.follow.behind, h.follow.side))
    };
    assert_eq!(slot(first), Some((10.0, -2.0)));
    assert_eq!(slot(second), Some((13.0, 2.0)));
}
