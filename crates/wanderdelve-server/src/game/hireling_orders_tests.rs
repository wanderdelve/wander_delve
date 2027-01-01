//! The leader's orders to a hireling, in the test cellar (`hireling_play_tests`): whom to attack,
//! to stop, where to go, what to hold, and reviving it.

use std::sync::{Arc, Mutex};
use wanderdelve_bots::{Log, Order};
use wanderdelve_combat::death::KeptDeath;
use wanderdelve_protocol::messages::HirelingFromClient;

use super::Game;
use super::hireling_play_tests::{hit, party, pull, run};
use super::hiring::Hired;

fn order(
    game: &mut Game,
    by: i64,
    id: i64,
    order: &str,
    f: impl FnOnce(&mut HirelingFromClient),
) -> Result<(), String> {
    let mut m = HirelingFromClient {
        id,
        order: order.into(),
        ..HirelingFromClient::default()
    };
    f(&mut m);
    game.order_hireling(by, &m)
}

fn hired(game: &Game, id: i64) -> Hired {
    game.party(1)
        .unwrap()
        .hirelings
        .iter()
        .find(|h| h.id == id)
        .unwrap()
        .clone()
}

/// What hireling `id`'s bot has as its order and whom it's to attack.
fn bot(game: &mut Game, id: i64) -> (Order, Option<i64>) {
    let h = game
        .bodies
        .get_mut(&id)
        .and_then(|b| b.runner.strategy.hireling())
        .unwrap();
    (h.order.clone(), h.attack)
}

#[test]
fn told_whom_to_attack_its_bot_takes_that_target_till_the_target_goes() {
    let (mut cellar, clock, wren, goblins) = party();
    let game = &mut cellar.game;
    order(game, 1, wren, "attack", |m| m.target = goblins[0]).unwrap();
    run(game, &clock, 0.2);
    assert_eq!(hired(game, wren).attack, goblins[0]);
    assert_eq!(bot(game, wren).1, Some(goblins[0]));
    assert!(
        order(game, 1, wren, "attack", |m| m.target = 1).is_err(),
        "only a mob"
    );
    game.combat.remove(goblins[0]);
    run(game, &clock, 0.2);
    assert_eq!(hired(game, wren).attack, 0, "its target is gone");
    assert_eq!(bot(game, wren).1, None);
    order(game, 1, wren, "attack", |m| m.target = goblins[1]).unwrap();
    order(game, 1, wren, "attack", |_| {}).unwrap();
    assert_eq!(hired(game, wren).attack, 0, "called off");
}

#[test]
fn stopped_a_hireling_fights_nothing_till_it_follows_again() {
    let (mut cellar, clock, wren, goblins) = party();
    let game = &mut cellar.game;
    game.mark(1, goblins[0], "attack");
    order(game, 1, wren, "stop", |_| {}).unwrap();
    pull(game);
    run(game, &clock, 5.0);
    assert!(
        goblins.iter().all(|g| !hit(game, *g, wren)),
        "it holds out of the fight"
    );
    assert_eq!(bot(game, wren).0, Order::Stop);
    order(game, 1, wren, "follow", |_| {}).unwrap();
    run(game, &clock, 5.0);
    assert!(hit(game, goblins[0], wren), "let go, it fights");
}

#[test]
fn sent_somewhere_or_to_use_something_its_bot_has_it_and_the_party_sees_which() {
    let (mut cellar, clock, wren, _) = party();
    let game = &mut cellar.game;
    order(game, 1, wren, "goThere", |m| m.spot = [580.0, 10.0, 590.0]).unwrap();
    run(game, &clock, 0.2);
    assert_eq!(bot(game, wren).0, Order::Spot([580.0, 10.0, 590.0]));
    assert_eq!(hired(game, wren).order, Order::Spot([580.0, 10.0, 590.0]));
    order(game, 1, wren, "use", |m| {
        m.key = "lever".into();
        m.spot = [500.0, 10.0, 500.0];
    })
    .unwrap();
    run(game, &clock, 0.2);
    let used = Order::Use {
        key: "lever".into(),
        at: [500.0, 10.0, 500.0],
    };
    assert_eq!(bot(game, wren).0, used);
    assert!(
        order(game, 1, wren, "use", |m| m.spot = [1.0; 3]).is_err(),
        "use what?"
    );
}

#[test]
fn cc_that_puts_the_hirelings_symbol_over_its_target() {
    let (mut cellar, _clock, wren, goblins) = party();
    let game = &mut cellar.game;
    let holds = hired(game, wren).holds;
    order(game, 1, wren, "cc", |m| m.target = goblins[2]).unwrap();
    let n = game.party_number(1).unwrap();
    assert_eq!(game.party_marks(n).get(&holds), Some(&goblins[2]));
    assert!(
        order(game, 1, wren, "cc", |m| m.target = 1).is_err(),
        "only a mob"
    );
}

#[test]
fn only_the_leader_orders_and_only_their_own_hirelings() {
    let (mut cellar, _clock, wren, _) = party();
    let game = &mut cellar.game;
    assert!(order(game, 2, wren, "stop", |_| {}).is_err());
    assert!(order(game, 1, wren + 1, "stop", |_| {}).is_err());
    assert!(order(game, 1, wren, "dance", |_| {}).is_err());
}

#[test]
fn a_dead_hireling_is_revived_where_it_lies_for_what_a_death_costs_in_repairs() {
    let (mut cellar, clock, wren, _) = party();
    let game = &mut cellar.game;
    assert!(order(game, 1, wren, "revive", |_| {}).is_err(), "it isn't dead");
    let now = game.time();
    let dead = KeptDeath {
        state: "dead".into(),
        died_at: now,
        corpse: None,
    };
    game.combat.restore_death(wren, Some(&dead), now);
    run(game, &clock, 0.2);
    assert!(hired(game, wren).dead);
    let cost = game.hireling_revive_cost(wren);
    assert!(cost > 0);
    assert!(order(game, 1, wren, "revive", |_| {}).is_err(), "Ada has no coin");
    game.combat.add_gold(1, cost + 5);
    order(game, 1, wren, "revive", |_| {}).unwrap();
    assert!(!game.combat.fallen(wren));
    assert_eq!(game.combat.bags(1).gold, 5);
    run(game, &clock, 0.2);
    assert!(!hired(game, wren).dead);
}

#[test]
fn told_to_attack_a_goblin_round_a_doorway_a_hireling_goes_till_it_sees_it_and_hits_it() {
    let (mut cellar, clock, wren, goblins) = party();
    let game = &mut cellar.game;
    pull(game);
    let z = |g: &i64| (game.combat.get(*g).unwrap().body.at[2] - 124.0).abs();
    let goblin = *goblins.iter().min_by(|a, b| z(a).total_cmp(&z(b))).unwrap();
    let said = tape(game, wren);
    order(game, 1, wren, "attack", |m| m.target = goblin).unwrap();
    // Checked as it goes: once the goblin dies, its threat, which shows the hit, is gone.
    let mut seen = vec![where_all(game, wren, goblin, &goblins)];
    let mut hit_it = false;
    for _ in 0..20 {
        run(game, &clock, 0.5);
        seen.push(where_all(game, wren, goblin, &goblins));
        hit_it = hit(game, goblin, wren);
        if hit_it {
            break;
        }
    }
    assert!(
        hit_it,
        "it never hit its goblin {goblin}. Every half second:\n{}\nWhat its bot heard:\n{}",
        seen.join("\n"),
        String::from_utf8_lossy(&said.lock().unwrap())
    );
}

/// What a hireling's bot logs from now on, at its most detailed, kept to show when a test fails.
fn tape(game: &mut Game, id: i64) -> Arc<Mutex<Vec<u8>>> {
    struct Tape(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Tape {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let kept = Arc::new(Mutex::new(Vec::new()));
    let body = game.bodies.get_mut(&id).expect("the hireling has a body");
    body.runner.log = Log::new(Box::new(Tape(kept.clone())), 2);
    kept
}

/// Where hireling `by`, its goblin `target` and the others stand, and what each is at, in a line.
fn where_all(game: &Game, by: i64, target: i64, goblins: &[i64]) -> String {
    let at = |id: i64| {
        game.combat
            .get(id)
            .map_or("gone".to_string(), |u| format!("{:.0?}", u.body.at))
    };
    let bot = game.bodies.get(&by).map_or("no body".to_string(), |b| {
        format!(
            "bot at {:.0?}, attacking {:?}, unseen {:?}",
            b.runner.controls.at, b.runner.state.attacking, b.runner.state.unseen
        )
    });
    let others: Vec<String> = goblins
        .iter()
        .map(|g| {
            let threat = game.combat.get(*g).and_then(|u| u.mob.as_ref()).map(|d| {
                let mut t: Vec<_> = d.mind.threat.iter().map(|(k, v)| format!("{k}:{v:.0}")).collect();
                t.sort();
                t.join(" ")
            });
            let mark = if *g == target { "*" } else { "" };
            format!("{mark}{g} at {} threat [{}]", at(*g), threat.unwrap_or_default())
        })
        .collect();
    format!(
        "t={:.1} ada at {} wren at {} ({bot}) | {}",
        game.seconds(),
        at(1),
        at(by),
        others.join(" | ")
    )
}
