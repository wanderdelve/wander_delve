//! simhub_test.go's tests: a sim plays on its own clock, dice and gear, and reports its units.

use std::sync::Arc;

use super::sim::{SimGame, SimSetup};
use super::tests::{FROST, package_world};
use wanderdelve_combat::Time;
use wanderdelve_protocol::rails::Character;
use wanderdelve_rules::items::Item;
use wanderdelve_world::World;

/// A world with a hostile goblin 20 ft north of the spawn at (100, 200), a calm one 200 ft
/// north, and the Frost class.
fn goblins() -> Arc<World> {
    package_world(
        r#"{"levelCap": 20,
        "origins": [{"origin": "stock-gameplay:human", "arrivals": ["start"]}]}"#,
        &["main"],
        &[
            ("classes", "frst0001", FROST),
            ("main/arrivals", "start", r#"{"id": "start", "at": [100, 200]}"#),
            (
                "creatures",
                "gobl0001",
                r#"{"id": "gobl0001", "name": "Goblin", "look": {"body": "goblin"}, "aggressive": true}"#,
            ),
            (
                "creatures",
                "gobl0002",
                r#"{"id": "gobl0002", "name": "Calm Goblin", "look": {"body": "goblin"}}"#,
            ),
            (
                "main/spawns",
                "p1",
                r#"{"id": "p1", "creature": "gobl0001", "at": [100, 0, 220], "levels": 1}"#,
            ),
            (
                "main/spawns",
                "p2",
                r#"{"id": "p2", "creature": "gobl0002", "at": [100, 0, 400], "levels": 1}"#,
            ),
        ],
    )
}

fn sim() -> SimGame {
    SimGame::new(SimSetup {
        world: goblins(),
        seed: 7,
        ground: None,
        alone: false,
    })
    .without_ground()
}

fn frost(id: i64, name: &str) -> Character {
    Character {
        id,
        name: name.into(),
        origin: Some("stock-gameplay:human".into()),
        class: Some("frst0001".into()),
        level: 1,
        ..Character::default()
    }
}

#[test]
fn a_sim_plays_on_its_own_clock_and_setup() {
    let mut s = sim();
    let sword = Item {
        id: "sword".into(),
        name: "Sword".into(),
        slot: "mainHand".into(),
        ..Item::default()
    };
    s.wear(1, vec![sword]);
    let mut conn = s.enter(frost(1, "Sim")).unwrap();
    let f = s.game().combat.get(1).unwrap().fighter.as_ref().unwrap();
    assert!(f.fixed_gear, "it wears what it was given");
    assert_eq!(f.gear.len(), 1);
    assert_eq!(f.gear[0].id, "sword");
    assert_eq!(s.seconds(), 0.0);
    for _ in 0..100 {
        s.step();
    }
    assert!((s.seconds() - 5.0).abs() < 1e-9, "{}", s.seconds());
    assert!(s.read(&mut conn)[0].contains("\"welcome\""));

    let (players, mobs) = s.units();
    assert_eq!(players.len(), 1);
    assert_eq!(players[0].name, "Sim");
    assert_eq!(mobs.len(), 2);
    let hostile = mobs.iter().find(|m| m.name == "Goblin").unwrap();
    let calm = mobs.iter().find(|m| m.name == "Calm Goblin").unwrap();
    assert!(hostile.fighting && !calm.fighting);
    assert_eq!(hostile.target, 1);
    assert!(hostile.threat.contains_key(&1));
    assert!(calm.threat.is_empty());
    assert!(players[0].most.get("mana").is_some_and(|m| *m > 0.0));

    // A player's summon fights on their side: it isn't one of the mobs to kill.
    let calm = calm.id;
    s.game()
        .combat
        .get_mut(calm)
        .unwrap()
        .mob
        .as_mut()
        .unwrap()
        .summon = Some(Default::default());
    assert_eq!(s.units().1.len(), 1, "a summon was counted among the mobs");

    s.start_short(1, 0.5, 0.25);
    let (players, _) = s.units();
    assert_eq!(players[0].health, players[0].max_health / 2.0);
    assert_eq!(players[0].resources["mana"], players[0].most["mana"] * 0.25);
}

#[test]
fn a_sim_fires_whats_due_at_the_time_its_due() {
    let mut s = sim();
    let start = super::time_of(super::sim::sim_epoch());
    let fired = |s: &mut SimGame| s.game().wakes.lock().unwrap().len();
    s.game()
        .wakes
        .lock()
        .unwrap()
        .extend([(start.add(30_000_000), 9), (start.add(80_000_000), 9)]);
    assert_eq!(s.game().next_wake_at(), Some(start.add(30_000_000)));
    s.step();
    assert_eq!(fired(&mut s), 1, "the first was due within the tick");
    s.step();
    assert_eq!(fired(&mut s), 0);
    assert_eq!(s.game().next_wake_at(), None::<Time>);
}

#[test]
fn a_sim_drops_a_bot_for_what_the_game_cant_read() {
    let mut s = sim();
    let mut conn = s.enter(frost(1, "Sim")).unwrap();
    s.send(&mut conn, r#"{"type": "nonsense"}"#);
    assert!(
        conn.closed
            .as_deref()
            .is_some_and(|w| w.starts_with("bad message"))
    );
    s.read(&mut conn);
    assert!(s.game().player(1).is_none(), "the player was dropped");
}

#[test]
fn the_same_seed_plays_the_same_fight() {
    let run = || {
        let mut s = sim();
        let _conn = s.enter(frost(1, "Sim")).unwrap();
        for _ in 0..200 {
            s.step();
        }
        let (players, mobs) = s.units();
        (
            players[0].health,
            mobs.iter().map(|m| m.health).collect::<Vec<_>>(),
        )
    };
    assert_eq!(run(), run());
}

#[test]
fn a_sim_alone_has_its_player_hold_the_solo_buffs() {
    for alone in [false, true] {
        let mut s = SimGame::new(SimSetup {
            world: goblins(),
            seed: 7,
            ground: None,
            alone,
        })
        .without_ground();
        let _conn = s.enter(frost(1, "Sim")).unwrap();
        s.step();
        let held = s
            .game()
            .combat
            .get(1)
            .unwrap()
            .statuses
            .keys()
            .any(|k| k.id.starts_with("solo"));
        assert_eq!(held, alone, "alone {alone}");
    }
}
