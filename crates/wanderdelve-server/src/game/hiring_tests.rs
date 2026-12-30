//! A party's leader hires hirelings from a Tavern and dismisses them.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;
use wanderdelve_world::World;
use wanderdelve_world::creatures::{Placed, Spot};

use super::Game;
use super::hiring::HIRELING_IDS;
use super::tests::{Conn, character, enter, package_world};

fn world() -> Arc<World> {
    package_world(
        r#"{"levelCap": 20,
            "classes": ["stock-gameplay:warrior", "stock-gameplay:paladin", "stock-gameplay:druid", "stock-gameplay:mage"],
            "origins": [{"origin": "stock-gameplay:human", "arrivals": ["start"]}]}"#,
        &["main"],
        &[("main/arrivals", "start", r#"{"id": "start", "at": [100, 200]}"#)],
    )
}

fn tavern() -> Placed {
    Placed {
        id: "inn".into(),
        npc: "inn00001".into(),
        continent: "main".into(),
        at: Spot([50.0, 0.0, 60.0]),
        hirelings: Some(Vec::new()),
        ..Placed::default()
    }
}

fn of_type(heard: &[Value], t: &str) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == t).cloned().collect()
}

fn logs(conn: &mut Conn) -> Vec<String> {
    of_type(&conn.heard(), "log")
        .iter()
        .map(|m| format!("{}: {}", m["kind"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .collect()
}

/// A character old enough to hire.
fn hirer(id: i64, name: &str) -> wanderdelve_protocol::rails::Character {
    wanderdelve_protocol::rails::Character {
        level: wanderdelve_rules::combat::SPEC_LEVEL,
        class: Some("stock-gameplay:warrior".into()),
        ..character(id, name)
    }
}

/// The game with Ada and Bob playing.
fn two() -> (Game, Conn, Conn) {
    let mut game = Game::new(world(), None)
        .without_ground()
        .with_taverns(7, BTreeMap::new());
    let (_, mut a) = enter(&mut game, hirer(1, "Ada"));
    let (_, mut b) = enter(&mut game, hirer(2, "Bob"));
    a.heard();
    b.heard();
    (game, a, b)
}

/// The members of the party last sent, as (name, hireling).
fn members(heard: &[Value]) -> Vec<(String, bool)> {
    let party = of_type(heard, "party");
    let last = party.last().expect("a party");
    last["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["name"].as_str().unwrap().to_string(), m["hireling"] == true))
        .collect()
}

#[test]
fn a_player_alone_who_hires_starts_a_party_that_lasts_with_one_player() {
    let (mut game, mut a, _b) = two();
    game.hire(1, -5, 0);
    assert_eq!(logs(&mut a), ["error: They have no one for hire."], "no such NPC");
    game.hire_from(1, &tavern(), 0).unwrap();
    let heard = a.heard();
    let tank = game.combat.state.taverns.kept["main/inn"][0].name.clone();
    assert_eq!(members(&heard), [("Ada".into(), false), (tank.clone(), true)]);
    let pt = game.party(1).expect("a party").clone();
    assert_eq!(pt.leader, 1);
    assert!(pt.hirelings[0].id > HIRELING_IDS);
    assert!(
        of_type(&heard, "log")
            .iter()
            .any(|m| m["text"] == format!("{tank} joins the party."))
    );

    // The same hireling twice is refused, but another from the roster isn't.
    assert_eq!(
        game.hire_from(1, &tavern(), 0),
        Err(format!("{tank} is in your party already."))
    );
    game.hire_from(1, &tavern(), 2).unwrap();
    assert_eq!(game.party(1).unwrap().hirelings.len(), 2);
    assert_eq!(
        game.hire_from(1, &tavern(), 9),
        Err("They have no one like that for hire.".into())
    );
}

#[test]
fn hirelings_show_in_the_party_frames_at_their_leaders_level() {
    let (mut game, mut a, _b) = two();
    game.hire_from(1, &tavern(), 4).unwrap();
    a.heard();
    game.tick();
    let frames = of_type(&a.heard(), "partyStatus");
    let h = &game.party(1).unwrap().hirelings[0];
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0]["id"], h.id);
    assert_eq!(frames[0]["class"], h.entry.class.as_str());
    assert_eq!(frames[0]["level"], game.player(1).unwrap().level);
    game.tick();
    assert!(of_type(&a.heard(), "partyStatus").is_empty(), "nothing's changed");
}

#[test]
fn any_number_of_parties_hire_the_same_hireling_each_its_own() {
    let (mut game, _a, _b) = two();
    game.hire_from(1, &tavern(), 0).unwrap();
    game.hire_from(2, &tavern(), 0).unwrap();
    let (x, y) = (
        &game.party(1).unwrap().hirelings[0],
        &game.party(2).unwrap().hirelings[0],
    );
    assert_eq!(x.entry, y.entry);
    assert_ne!(x.id, y.id);
}

#[test]
fn only_the_leader_hires_and_dismisses() {
    let (mut game, mut a, mut b) = two();
    game.command(1, "/invite Bob");
    game.command(2, "/accept");
    game.hire_from(1, &tavern(), 0).unwrap();
    assert_eq!(
        game.hire_from(2, &tavern(), 2),
        Err("Only your party's leader can hire.".into())
    );
    let h = game.party(1).unwrap().hirelings[0].clone();
    assert_eq!(
        game.dismiss(2, h.id),
        Err("Only your party's leader can dismiss a hireling.".into())
    );
    assert_eq!(game.dismiss(1, 5), Err("They aren't in your party.".into()));
    a.heard();
    b.heard();
    game.dismiss(1, h.id).unwrap();
    assert!(logs(&mut b).contains(&format!("status: {} is dismissed.", h.entry.name)));
    assert_eq!(members(&a.heard()).len(), 2, "Ada and Bob are left");
}

#[test]
fn a_party_of_one_player_ends_when_its_last_hireling_goes_or_it_does() {
    let (mut game, mut a, _b) = two();
    game.hire_from(1, &tavern(), 0).unwrap();
    let h = game.party(1).unwrap().hirelings[0].id;
    game.dismiss(1, h).unwrap();
    assert!(logs(&mut a).contains(&"status: Your party has broken up.".to_string()));
    assert!(game.party(1).is_none());

    game.hire_from(1, &tavern(), 0).unwrap();
    game.command(1, "/leave");
    assert!(game.combat.state.parties.list.is_empty());
}

#[test]
fn hirelings_are_kept_with_their_leader_and_come_back_with_them() {
    let (mut game, _a, _b) = two();
    game.hire_from(1, &tavern(), 0).unwrap();
    game.hire_from(1, &tavern(), 4).unwrap();
    let had: Vec<String> = game
        .party(1)
        .unwrap()
        .hirelings
        .iter()
        .map(|h| h.entry.name.clone())
        .collect();
    assert_eq!(game.combat.state.taverns.hired[&1].len(), 2);

    game.remove(1);
    assert!(
        game.combat.state.parties.list.is_empty(),
        "no player's left in it"
    );
    assert_eq!(game.combat.state.taverns.hired[&1].len(), 2, "still kept");

    let (_, mut a) = enter(&mut game, hirer(1, "Ada"));
    let pt = game.party(1).expect("back in a party").clone();
    assert_eq!(pt.leader, 1);
    let back: Vec<String> = pt.hirelings.iter().map(|h| h.entry.name.clone()).collect();
    assert_eq!(back, had);
    let mut names = vec![("Ada".to_string(), false)];
    names.extend(had.iter().map(|n| (n.clone(), true)));
    assert_eq!(members(&a.heard()), names);
}

#[test]
fn a_new_leader_takes_the_hirelings_over() {
    let (mut game, _a, _b) = two();
    game.command(1, "/invite Bob");
    game.command(2, "/accept");
    game.hire_from(1, &tavern(), 0).unwrap();
    game.command(1, "/promote Bob");
    let hired = &game.combat.state.taverns.hired;
    assert!(!hired.contains_key(&1));
    assert_eq!(hired[&2].len(), 1);

    // The leader going passes them on too.
    game.remove(2);
    assert_eq!(game.party(1).unwrap().leader, 1);
    assert_eq!(game.combat.state.taverns.hired[&1].len(), 1);
    assert!(!game.combat.state.taverns.hired.contains_key(&2));
}

#[test]
fn hirelings_go_with_a_party_its_last_player_leaves() {
    let (mut game, _a, _b) = two();
    game.hire_from(1, &tavern(), 0).unwrap();
    game.command(1, "/leave");
    assert!(game.combat.state.taverns.hired.is_empty());
    game.hire_from(1, &tavern(), 0).unwrap();
    let h = game.party(1).unwrap().hirelings[0].id;
    game.dismiss(1, h).unwrap();
    assert!(game.combat.state.taverns.hired.is_empty());
}

#[test]
fn a_hireling_the_world_can_no_longer_have_doesnt_come_back() {
    let (mut game, _a, _b) = two();
    game.hire_from(1, &tavern(), 0).unwrap();
    game.remove(1);
    for (_, e) in game.combat.state.taverns.hired.get_mut(&1).unwrap() {
        e.specialization = "gone".into();
    }
    let (_, _a) = enter(&mut game, hirer(1, "Ada"));
    assert!(game.party(1).is_none());
    assert!(game.combat.state.taverns.hired.is_empty());
}

#[test]
fn no_one_hires_below_the_level_specializations_open() {
    let mut game = Game::new(world(), None)
        .without_ground()
        .with_taverns(7, BTreeMap::new());
    let young = wanderdelve_protocol::rails::Character {
        level: wanderdelve_rules::combat::SPEC_LEVEL - 1,
        class: Some("stock-gameplay:warrior".into()),
        ..character(1, "Ada")
    };
    let (_, _a) = enter(&mut game, young);
    let why = game.hire_from(1, &tavern(), 0).unwrap_err();
    assert_eq!(why, super::hiring::too_low());
    assert!(game.party(1).is_none(), "no party for it");
}

#[test]
fn hirelings_leave_when_the_lead_passes_to_someone_too_young_to_hire() {
    let young = || wanderdelve_protocol::rails::Character {
        level: wanderdelve_rules::combat::SPEC_LEVEL - 1,
        ..hirer(3, "Cal")
    };
    // Passed on by the leader.
    let (mut game, mut a, _b) = two();
    let (_, mut c) = enter(&mut game, young());
    game.command(1, "/invite Cal");
    game.command(3, "/accept");
    game.hire_from(1, &tavern(), 0).unwrap();
    let name = game.party(1).unwrap().hirelings[0].entry.name.clone();
    a.heard();
    c.heard();
    game.command(1, "/promote Cal");
    assert!(game.party(3).unwrap().hirelings.is_empty());
    assert!(game.combat.state.taverns.hired.is_empty(), "none kept");
    assert!(logs(&mut c).contains(&format!("status: {name} leaves the party.")));

    // Passed on as the leader goes.
    let (mut game, _a, _b) = two();
    let (_, _c) = enter(&mut game, young());
    game.command(1, "/invite Cal");
    game.command(3, "/accept");
    game.hire_from(1, &tavern(), 0).unwrap();
    game.remove(1);
    let pt = game.party(3).expect("Cal's party");
    assert_eq!(pt.leader, 3);
    assert!(pt.hirelings.is_empty());
    assert!(game.combat.state.taverns.hired.is_empty(), "none kept");
}
