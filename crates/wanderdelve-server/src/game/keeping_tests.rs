//! leaving_test.go's tests of what's kept: all of it for a quick return, and what the save file
//! keeps after that.

use wanderdelve_combat::{SECOND, StatusKey};
use wanderdelve_protocol::rails::{Character, Kept, Status};

use super::keeping::KEEP_FOR;
use super::tests::{character, clocked_on, enter, world_with};
use super::{Event, Game};
use crate::stamps::stamp;

fn frost() -> Character {
    Character {
        class: Some("frst0001".into()),
        level: 5,
        ..character(1, "Ada")
    }
}

fn hurt(game: &Game) -> (f64, f64) {
    let u = game.combat.get(1).unwrap();
    (u.health, u.fighter.as_ref().unwrap().resources["mana"])
}

#[test]
fn a_character_back_soon_has_its_health_mana_and_statuses_as_it_left_them() {
    let (mut game, clock) = clocked_on(world_with("[]"));
    let (session, _a) = enter(&mut game, frost());
    let now = game.time();
    let u = game.combat.get_mut(1).unwrap();
    u.health = 30.0;
    u.fighter.as_mut().unwrap().resources.insert("mana".into(), 12.0);
    u.fighter
        .as_mut()
        .unwrap()
        .cooldowns
        .insert("bolt".into(), vec![now.add(8 * SECOND)]);
    game.combat.add_status(
        1,
        StatusKey::new("heavy001", 1),
        held(&game, "heavy001", now),
        now,
    );
    game.handle(Event::Leave {
        id: 1,
        session: session.unwrap(),
    });
    *clock.lock().unwrap() += 2.0;
    let (_, _a) = enter(&mut game, frost());
    assert_eq!(hurt(&game), (30.0, 12.0));
    let u = game.combat.get(1).unwrap();
    assert!(u.statuses.contains_key(&StatusKey::new("heavy001", 1)));
    assert_eq!(u.fighter.as_ref().unwrap().cooldowns["bolt"].len(), 1);
}

fn held(game: &Game, id: &str, now: wanderdelve_combat::Time) -> wanderdelve_combat::Held {
    let class = game.world.class("frst0001").unwrap().clone();
    let mut h = wanderdelve_combat::Held::new(
        std::sync::Arc::new(class.status(id).unwrap().clone()),
        "frst0001",
        Some(class),
        now,
    );
    h.until = now.add(60 * SECOND);
    h
}

#[test]
fn a_character_back_later_has_what_the_save_file_kept() {
    let (mut game, _) = clocked_on(world_with("[]"));
    let now = game.time();
    let kept = Kept {
        at: stamp(now.add(-KEEP_FOR)),
        health: 25.0,
        cooldowns: [("bolt".to_string(), vec![stamp(now.add(5 * SECOND))])].into(),
        statuses: Some(vec![
            Status {
                id: "heavy001".into(),
                class: "frst0001".into(),
                since: stamp(now.add(-KEEP_FOR)),
                until: Some(stamp(now.add(60 * SECOND))),
                stacks: 1,
                ..Status::default()
            },
            Status {
                id: "chill001".into(),
                class: "frst0001".into(),
                since: stamp(now.add(-KEEP_FOR)),
                until: Some(stamp(now.add(-SECOND))),
                stacks: 1,
                ..Status::default()
            },
        ]),
        ..Kept::default()
    };
    let (_, _a) = enter(
        &mut game,
        Character {
            kept: Some(kept),
            ..frost()
        },
    );
    let u = game.combat.get(1).unwrap();
    assert_eq!(u.health, 25.0);
    assert!(u.statuses.contains_key(&StatusKey::new("heavy001", 1)));
    assert!(
        !u.statuses.contains_key(&StatusKey::new("chill001", 1)),
        "it ran out while it was gone"
    );
    assert_eq!(u.fighter.as_ref().unwrap().cooldowns["bolt"].len(), 1);
}
