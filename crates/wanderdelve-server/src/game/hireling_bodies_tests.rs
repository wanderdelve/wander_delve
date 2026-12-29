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
    let frost = FROST.replacen(
        r#""primaryStats": ["intellect"],"#,
        r#""primaryStats": ["intellect"], "specializations": [
            {"id": "ward", "name": "Ward", "role": "tank"},
            {"id": "rime", "name": "Rime", "role": "damage"}],"#,
        1,
    );
    cellar_changed(None, |p| {
        testing::cellar_settings(p).insert("players".into(), players.into());
        put_records(p, &[("classes", "frst0001", &frost)]);
    })
}

/// Has player `id` hire a frost caster called `name`, as a Tavern would give it.
fn hire(game: &mut Game, id: i64, place: usize, name: &str) -> i64 {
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
