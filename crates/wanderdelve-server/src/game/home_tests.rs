//! home_test.go's tests: an innkeeper makes its place your home, and going home takes you there,
//! or where you first came into the world without one.

use std::sync::Arc;

use serde_json::Value;
use wanderdelve_world::creatures::{Placed, Spot};

use super::Game;
use super::tests::{character, enter, test_world};

fn of_type(heard: &[Value], t: &str) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == t).cloned().collect()
}

#[test]
fn an_innkeeper_makes_your_home_and_going_home_takes_you_there() {
    let mut world = test_world();
    Arc::get_mut(&mut world).unwrap().placed.push(Placed {
        id: "inn".into(),
        innkeeper: true,
        continent: "isle".into(),
        at: Spot([50.0, 0.0, 60.0]),
        ..Placed::default()
    });
    let mut game = Game::new(world, None).without_ground();
    let (_, mut a) = enter(&mut game, character(1, "Ada"));
    a.heard();
    game.go_home(1);
    assert_eq!(
        of_type(&a.heard(), "log")[0]["text"],
        "You're back at where you first came into the world."
    );
    game.make_home(1, "nope");
    assert_eq!(
        of_type(&a.heard(), "log")[0]["text"],
        "They can't give you a home."
    );
    game.make_home(1, "inn");
    let heard = a.heard();
    assert_eq!(of_type(&heard, "home")[0]["home"], "inn");
    assert_eq!(of_type(&heard, "log")[0]["text"], "Welcome home.");
    game.go_home(1);
    let p = game.player(1).unwrap();
    assert_eq!((p.continent.as_str(), p.at[0], p.at[2]), ("isle", 50.0, 60.0));
}
