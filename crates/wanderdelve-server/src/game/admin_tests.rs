//! commands_test.go's and inspect_test.go's tests of /inspect, /spar and the admin commands.

use serde_json::Value;
use wanderdelve_protocol::rails::Character;

use super::Game;
use super::tests::{Conn, at, character, enter, test_world};

fn logs(heard: &[Value]) -> Vec<String> {
    heard
        .iter()
        .filter(|m| m["type"] == "log")
        .map(|m| m["text"].as_str().unwrap_or("").to_string())
        .collect()
}

fn frost(id: i64, name: &str, admin: bool) -> Character {
    Character {
        class: Some("frst0001".into()),
        system_admin: admin,
        ..character(id, name)
    }
}

fn two() -> (Game, Conn, Conn) {
    let mut game = Game::new(test_world(), None).without_ground();
    let (_, mut a) = enter(&mut game, frost(1, "Ada", true));
    let (_, mut b) = enter(&mut game, frost(2, "Bob", false));
    a.heard();
    b.heard();
    (game, a, b)
}

#[test]
fn only_admins_use_admin_commands_or_see_them_in_help() {
    let (mut game, mut a, mut b) = two();
    game.command(2, "/level 10");
    assert_eq!(logs(&b.heard()), ["You can't use /level."]);
    game.command(2, "/help");
    let bobs = logs(&b.heard());
    game.command(1, "/help");
    let adas = logs(&a.heard());
    assert!(!bobs.iter().any(|l| l.starts_with("/level")));
    assert!(adas.iter().any(|l| l.starts_with("/level")));
    assert_eq!(adas.len(), bobs.len() + 7);
    game.command(1, "/combatdebug");
    assert_eq!(logs(&a.heard()), ["Combat debug is on."]);
    assert!(game.player(1).unwrap().combat_debug);
}

#[test]
fn an_admin_sets_its_level_gives_itself_things_and_teleports() {
    let (mut game, mut a, _) = two();
    game.command(1, "/level 12");
    assert!(logs(&a.heard()).contains(&"You're level 12 now, in this world.".to_string()));
    assert_eq!(game.combat.get(1).unwrap().fighter.as_ref().unwrap().level, 12);
    game.command(1, "/give stock-gameplay:linen-cloth 3");
    game.command(1, "/give gold 50");
    game.command(1, "/give nothing");
    let heard = logs(&a.heard());
    assert!(
        heard.contains(&"You have 50 copper more.".to_string()),
        "{heard:?}"
    );
    assert!(heard.contains(&"The world has no item nothing.".to_string()));
    game.command(1, "/give rolled 10 chest");
    game.command(1, "/give rolled 9999");
    game.command(1, "/give rolled none");
    let heard = logs(&a.heard());
    assert!(
        heard[0].starts_with("You have ") && heard[0].contains("item level"),
        "{heard:?}"
    );
    assert_eq!(heard[1], "The world has no gear for level 9999 there.");
    assert!(heard[2].starts_with("Use /give"), "{heard:?}");
    assert_eq!(game.combat.bags(1).gold, 50);
    game.command(1, "/give suit");
    game.command(1, "/give suit high");
    let heard = logs(&a.heard());
    assert!(
        heard[0].starts_with("You wear, by item level, for level 12: ") && heard[0].contains("Chest: "),
        "{heard:?}"
    );
    assert!(heard[1].starts_with("Use /give"), "{heard:?}");
    game.command(1, "/teleport 10 20 isle");
    game.command(1, "/teleport 10 20 nowhere");
    let heard = logs(&a.heard());
    assert_eq!(
        heard,
        [
            "Teleported to 10, 20 on isle.",
            "This world has no continent \"nowhere\"."
        ]
    );
    let p = game.player(1).unwrap();
    assert_eq!((p.continent.as_str(), p.at[0], p.at[2]), ("isle", 10.0, 20.0));
}

#[test]
fn you_inspect_someone_near_and_spar_with_dummies() {
    let (mut game, mut a, _) = two();
    game.command(1, "/inspect bob");
    let heard = a.heard();
    let shown = heard
        .iter()
        .find(|m| m["type"] == "inspected")
        .expect("Bob inspected");
    assert_eq!(
        (&shown["name"], &shown["class"]),
        (&Value::from("Bob"), &Value::from("Frost"))
    );
    game.command(1, "/inspect ada");
    game.command(1, "/inspect cy");
    assert_eq!(
        logs(&a.heard()),
        [
            "That's you: your character window shows what you wear.",
            "No one called cy is near you."
        ]
    );
    let (_, _far) = enter(
        &mut game,
        Character {
            position: at("isle", 0.0, 0.0),
            ..frost(3, "Cy", false)
        },
    );
    a.heard();
    game.command(1, "/inspect cy");
    assert_eq!(logs(&a.heard()), ["Cy is too far away to inspect."]);
    game.command(1, "/spar");
    assert!(game.combat.get(1).unwrap().fighter.as_ref().unwrap().sparring);
    game.command(1, "/spar off");
    assert!(!game.combat.get(1).unwrap().fighter.as_ref().unwrap().sparring);
}

#[test]
fn an_admin_lists_gives_and_takes_flags() {
    let mut world = test_world();
    let flag = wanderdelve_world::flags::Flag {
        id: "cellar".into(),
        name: "Cellar opened".into(),
    };
    std::sync::Arc::get_mut(&mut world)
        .expect("the test's own world")
        .flags
        .insert("cellar".into(), flag);
    let mut game = Game::new(world, None).without_ground();
    let (_, mut a) = enter(&mut game, frost(1, "Ada", true));
    let bob = Character {
        flags: vec!["gone".into()],
        ..frost(2, "Bob", false)
    };
    let (_, mut b) = enter(&mut game, bob);
    a.heard();
    b.heard();
    let mut said = |line: &str| {
        game.command(1, line);
        logs(&a.heard()).join(" ")
    };
    assert_eq!(said("/flag"), "Ada has no flags.");
    assert_eq!(said("/flag cellar on"), "Ada has cellar now.");
    assert_eq!(said("/flag cellar on"), "Ada has cellar already.");
    assert_eq!(said("/flag attic on"), "This world has no flag attic.");
    assert_eq!(said("/flag cellar on bob"), "Bob has cellar now.");
    assert_eq!(said("/flag bob"), "Bob has: cellar, gone.");
    assert_eq!(said("/flag gone off bob"), "Bob no longer has gone.");
    assert_eq!(said("/flag gone off bob"), "Bob doesn't have gone.");
    assert_eq!(said("/flag cellar off"), "Ada no longer has cellar.");
    assert_eq!(said("/flag nobody"), "No one called nobody is playing.");
    assert!(said("/flag cellar perhaps").starts_with("Use /flag"));
    game.command(2, "/flag");
    assert_eq!(logs(&b.heard()), ["You can't use /flag."]);
}
