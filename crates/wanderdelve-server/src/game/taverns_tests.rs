//! A Tavern shows its roster, made once and kept.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;
use wanderdelve_world::World;
use wanderdelve_world::creatures::{Placed, Spot};

use super::Game;
use super::tests::{character, enter, package_world};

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

fn shown(heard: &[Value]) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == "tavern").cloned().collect()
}

#[test]
fn a_tavern_shows_its_roster_made_once_and_kept() {
    let mut game = Game::new(world(), None)
        .without_ground()
        .with_taverns(7, BTreeMap::new());
    let (_, mut a) = enter(&mut game, character(1, "Ada"));
    a.heard();
    game.show_tavern(1, -5, "Mara", &tavern());
    let first = shown(&a.heard());
    assert_eq!(
        (first[0]["npc"].as_i64(), first[0]["name"].as_str()),
        (Some(-5), Some("Mara"))
    );
    let hirelings = first[0]["hirelings"].as_array().unwrap();
    let roles: Vec<&str> = hirelings.iter().map(|h| h["role"].as_str().unwrap()).collect();
    assert_eq!(
        roles,
        [
            "tank", "tank", "healer", "healer", "damage", "damage", "damage", "damage"
        ]
    );
    assert_eq!(hirelings[0]["origin"], "Human");
    assert!(
        hirelings
            .iter()
            .all(|h| h["class"] != "" && h["specialization"] != "")
    );
    let kept = game.combat.state.taverns.kept["main/inn"].clone();
    assert_eq!(kept.len(), 8);

    game.show_tavern(1, -5, "Mara", &tavern());
    assert_eq!(shown(&a.heard()), first, "the same roster again");

    // A Game whose seed would make another keeps the one it made.
    let mut other = Game::new(world(), None)
        .without_ground()
        .with_taverns(99, BTreeMap::new());
    other.combat.state.taverns.kept.insert("main/inn".into(), kept);
    let (_, mut b) = enter(&mut other, character(2, "Bea"));
    b.heard();
    other.show_tavern(2, -5, "Mara", &tavern());
    assert_eq!(shown(&b.heard()), first);
}
