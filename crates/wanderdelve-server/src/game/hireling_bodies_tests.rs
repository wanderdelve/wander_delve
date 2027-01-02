//! Hirelings have bodies only inside dungeons, beside their party's leader, in the test cellar
//! (`copies_tests`).

use wanderdelve_source::testing;
use wanderdelve_world::hirelings::Entry;

use super::Game;
use super::copies_tests::{Cellar, cellar_changed, go_in, place, play};
use super::hireling_bodies::HIRELING_GEAR;
use super::tests::{Conn, FROST, put_records};

/// The cellar, with room for `players`, its frost casters with a tank and a damage
/// specialization.
fn cellar_for(players: i64) -> Cellar {
    cellar_timed(players, None)
}

/// The cellar as `cellar_for` has it, on the clock `clock`.
pub(super) fn cellar_timed(players: i64, clock: Option<super::Clock>) -> Cellar {
    let frost = cellar_frost();
    cellar_changed(clock, |p| {
        testing::cellar_settings(p).insert("sizes".into(), serde_json::json!([players]));
        put_records(p, &[("classes", "frst0001", &frost)]);
    })
}

/// Has player `id` hire a frost caster called `name`, as a Tavern would give it.
pub(super) fn hire(game: &mut Game, id: i64, place: usize, name: &str) -> i64 {
    let entry = Entry {
        place,
        name: name.into(),
        origin: "stock-gameplay:human".into(),
        class: "frst0001".into(),
        specialization: if place < 2 { "ward" } else { "rime" }.into(),
        ..Entry::default()
    };
    game.take_hireling(id, "main/inn", entry).unwrap()
}

fn appeared(conn: &mut Conn) -> Vec<String> {
    conn.heard()
        .iter()
        .filter(|m| m["type"] == "appear")
        .map(|m| m["character"]["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_hireling_comes_into_a_dungeon_beside_its_leader_and_goes_out_with_them() {
    let mut cellar = cellar_for(3);
    let game = &mut cellar.game;
    let mut ada = play(game, 1, "Ada");
    let h = hire(game, 1, 4, "Wren Marsh");
    game.tick();
    assert!(game.player(h).is_none(), "no body outside dungeons");

    go_in(game, 1).unwrap();
    ada.heard();
    game.tick();
    let key = place(game, 1);
    assert_eq!(place(game, h), key);
    {
        let (me, it) = (game.player(1).unwrap(), game.player(h).unwrap());
        let apart = ((me.at[0] - it.at[0]).powi(2) + (me.at[2] - it.at[2]).powi(2)).sqrt();
        assert!(apart <= 8.5, "{apart} ft apart");
        assert_eq!((it.name.as_str(), it.level), ("Wren Marsh", me.level));
    }
    assert!(appeared(&mut ada).contains(&"Wren Marsh".to_string()));
    let worn = &game.combat.get(h).unwrap().fighter.as_ref().unwrap().gear;
    assert!(!worn.is_empty() && worn.iter().all(|i| i.quality == HIRELING_GEAR));
    assert!(!game.social.players.contains_key(&h), "it isn't a player online");

    // Its party frame shows its body now.
    game.tick();
    let frame = game.party_status_of(h).unwrap();
    let wanderdelve_protocol::messages::ServerMessage::PartyStatus(s) = frame else {
        panic!("a frame");
    };
    assert_eq!(s.continent, key);

    game.put(1, "main", [116.0, 10.0, 140.0], 0.0);
    game.settle();
    game.tick();
    assert!(game.player(h).is_none(), "gone with its leader");
}

#[test]
fn a_hireling_takes_a_place_in_the_copy_and_has_none_where_its_full() {
    let mut cellar = cellar_for(2);
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    let one = hire(game, 1, 0, "Bram Hale");
    let two = hire(game, 1, 4, "Wren Marsh");
    go_in(game, 1).unwrap();
    game.tick();
    assert!(game.player(one).is_some());
    assert!(game.player(two).is_none(), "the cellar holds two");

    // Dismissing one takes its body away, and makes room for the other.
    game.dismiss(1, one).unwrap();
    game.tick();
    assert!(game.player(one).is_none());
    assert!(game.player(two).is_some());
}

#[test]
fn a_leader_who_leaves_the_game_mid_dungeon_brings_their_hirelings_back_with_them() {
    let mut cellar = cellar_for(3);
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    hire(game, 1, 4, "Wren Marsh");
    go_in(game, 1).unwrap();
    game.tick();
    let key = place(game, 1);
    let at = game.player(1).unwrap().at;
    game.remove(1);
    game.tick();
    assert!(game.bodies.is_empty());

    let mut c = super::tests::character(1, "Ada");
    c.class = Some("frst0001".into());
    c.position = Some(wanderdelve_protocol::rails::Position {
        continent: key.clone(),
        at,
        yaw: 0.0,
    });
    let (entered, _ada) = super::tests::enter(game, c);
    entered.unwrap();
    game.tick();
    assert_eq!(place(game, 1), key);
    let h = game.party(1).unwrap().hirelings[0].id;
    assert_eq!(place(game, h), key);
}

#[test]
fn hirelings_ids_are_clear_of_characters_and_mobs() {
    assert!(super::is_hireling(super::hiring::HIRELING_IDS + 1));
    assert!(!super::is_hireling(7) && !super::is_hireling(-7));
}

/// How far apart two characters are across the ground, in feet.
fn apart(game: &Game, a: i64, b: i64) -> f64 {
    let (a, b) = (game.player(a).unwrap().at, game.player(b).unwrap().at);
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn a_hireling_follows_its_leader_round_the_dungeon() {
    use std::sync::atomic::{AtomicU64, Ordering};
    let millis = std::sync::Arc::new(AtomicU64::new(1_800_000_000_000));
    let read = millis.clone();
    let clock: super::Clock = std::sync::Arc::new(move || {
        std::time::UNIX_EPOCH + std::time::Duration::from_millis(read.load(Ordering::Relaxed))
    });
    let mut cellar = cellar_timed(3, Some(clock));
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    let h = hire(game, 1, 4, "Wren Marsh");
    go_in(game, 1).unwrap();
    // Out on the copy's ground, out of the goblins' sight.
    let key = place(game, 1);
    let far = game.standing(&key, 600.0, 600.0);
    game.put(1, &key, far, 0.0);
    game.settle();
    game.tick();
    let further = game.standing(&key, 640.0, 610.0);
    game.put(1, &key, further, 0.0);
    game.settle();
    let at = |id| game.player(id).map(|p| p.at);
    assert!(
        apart(game, 1, h) > 15.0,
        "Ada's walked off: she's at {:?}, her hireling at {:?}",
        at(1),
        at(h)
    );
    for _ in 0..100 {
        millis.fetch_add(100, Ordering::Relaxed);
        game.tick();
    }
    let gap = apart(game, 1, h);
    assert!(
        gap <= super::hireling_bodies::FOLLOWS_WITHIN_FT + 3.0,
        "{gap} ft behind"
    );
}

#[test]
#[ignore = "measures what hirelings' bots cost the game's tick, printing it"]
fn measure_what_hirelings_cost() {
    use std::sync::atomic::{AtomicU64, Ordering};
    let millis = std::sync::Arc::new(AtomicU64::new(1_800_000_000_000));
    let read = millis.clone();
    let clock: super::Clock = std::sync::Arc::new(move || {
        std::time::UNIX_EPOCH + std::time::Duration::from_millis(read.load(Ordering::Relaxed))
    });
    let mut cellar = cellar_timed(5, Some(clock));
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    for (i, name) in ["Bram", "Wren", "Tam", "Ivo"].iter().enumerate() {
        hire(game, 1, i * 2, name);
    }
    go_in(game, 1).unwrap();
    game.tick();
    let key = place(game, 1);
    let spots = [[112.0, 10.0, 106.0], [124.0, 10.0, 126.0]];
    let time = |game: &mut Game, f: fn(&mut Game)| {
        let start = std::time::Instant::now();
        f(game);
        start.elapsed()
    };
    let (mut bots, mut ticks) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    for n in 0..600 {
        if n % 100 == 0 {
            game.put(1, &key, spots[n / 100 % 2], 0.0);
        }
        millis.fetch_add(100, Ordering::Relaxed);
        // Their bots play first, so the tick's own turn finds nothing due.
        bots += time(game, Game::play_hirelings);
        ticks += time(game, Game::tick);
    }
    println!(
        "4 hirelings over 600 ticks: {:?} a tick for their bots, and {:?} for the rest of the game",
        ticks / 600,
        bots / 600
    );
}

#[test]
fn a_hireling_never_walks_out_through_a_portal() {
    let mut cellar = cellar_for(3);
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    let h = hire(game, 1, 4, "Wren Marsh");
    go_in(game, 1).unwrap();
    game.tick();
    let key = place(game, 1);
    // Just inside the way out, and a step across it.
    game.put(h, &key, [116.0, 10.0, 128.0], 0.0);
    game.settle();
    assert!(game.walk_through(h, [116.0, 10.0, 134.0]), "it's stopped there");
    assert_eq!(place(game, h), key);
}

/// The cellar in sizes 1, 3 and 5, its frost casters as `cellar_for` has them.
fn cellar_in_sizes() -> Cellar {
    cellar_changed(None, |p| {
        testing::cellar_settings(p).insert("sizes".into(), serde_json::json!([1, 3, 5]));
        let frost = cellar_frost();
        put_records(p, &[("classes", "frst0001", &frost)]);
    })
}

/// The frost caster class with a tank and a damage specialization, each lean rotation jabbing.
fn cellar_frost() -> String {
    FROST.replacen(
        r#""primaryStats": ["intellect"],"#,
        r#""primaryStats": ["intellect"], "specializations": [
            {"id": "ward", "name": "Ward", "role": "tank",
             "rotations": [{"name": "lean", "for": "tanking", "lists": {"main": [{"use": "jab"}]}}]},
            {"id": "rime", "name": "Rime", "role": "damage",
             "rotations": [{"name": "lean", "lists": {"main": [{"use": "jab"}]}}]}],"#,
        1,
    )
}

/// What a player's been told in its log.
fn told(conn: &mut Conn) -> Vec<String> {
    conn.heard()
        .iter()
        .filter(|m| m["type"] == "log")
        .filter_map(|m| m["text"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn a_new_copy_is_the_smallest_size_that_holds_the_party_hirelings_counted_or_the_largest() {
    let mut cellar = cellar_in_sizes();
    let game = &mut cellar.game;
    let mut ada = play(game, 1, "Ada");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    assert_eq!(game.copies.list[&key].size, 1, "alone");
    assert!(told(&mut ada).iter().any(|t| t.ends_with(", for one.")));

    let mut cellar = cellar_in_sizes();
    let game = &mut cellar.game;
    let mut ada = play(game, 1, "Ada");
    hire(game, 1, 0, "Wren Marsh");
    hire(game, 1, 2, "Tam Reed");
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    assert_eq!(game.copies.list[&key].size, 3, "Ada and two hirelings");
    assert!(
        told(&mut ada).iter().any(|t| t.ends_with(", for a party of 3.")),
        "they see which"
    );
    hire(game, 1, 3, "Bel Ash");
    assert_eq!(
        game.copies.list[&key].size, 3,
        "it keeps its size as the party grows"
    );

    let mut cellar = cellar_in_sizes();
    let game = &mut cellar.game;
    let _ada = play(game, 1, "Ada");
    for (place, name) in ["A", "B", "C", "D", "E", "F"].iter().enumerate() {
        hire(game, 1, place, name);
    }
    go_in(game, 1).unwrap();
    let key = place(game, 1);
    assert_eq!(game.copies.list[&key].size, 5, "none holds seven, so the largest");
}
