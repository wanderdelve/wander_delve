//! achievements_test.go's tests: counting, checking and granting, catching up, the panel's views,
//! titles and the items achievements mail.

use std::sync::Arc;

use serde_json::Value;
use wanderdelve_protocol::rails::{AchievementProgress, Character};
use wanderdelve_saves::{People, Person};
use wanderdelve_world::achievements::{Achievement, Count, KillCount, resolve_achievements};
use wanderdelve_world::quests::QuestItem;

use super::Game;
use super::achievements::Deed;
use super::tests::{Conn, character, enter, test_world};

fn coin(id: &str, count: i64) -> Achievement {
    Achievement {
        id: id.into(),
        name: format!("Coin {count}"),
        category: "Wealth".into(),
        coin: Some(Count { count }),
        ..Achievement::default()
    }
}

/// A game whose world has these achievements, and Ada playing, of account 100, whose other
/// character Bo is kept but away and earned "rats" long ago.
fn achieving(list: Vec<Achievement>, ada: Character) -> (Game, Conn) {
    let mut world = test_world();
    let w = Arc::get_mut(&mut world).expect("a fresh world");
    w.achievements = resolve_achievements(w, list);
    let bo = Person {
        id: 2,
        name: "Bo".into(),
        user_id: 100,
        ..Person::default()
    };
    let people = People {
        characters: vec![bo],
        ..People::default()
    };
    let long_ago = AchievementProgress {
        id: "rats".into(),
        count: 10,
        earned_at: Some("2026-01-01T00:00:00Z".into()),
        ..AchievementProgress::default()
    };
    let mut game = Game::new(world, None)
        .without_ground()
        .with_people(people)
        .with_achievements(vec![(2, long_ago)]);
    let (_, mut a) = enter(&mut game, Character { user_id: 100, ..ada });
    a.heard();
    (game, a)
}

fn of_type(heard: &[Value], t: &str) -> Vec<Value> {
    heard.iter().filter(|m| m["type"] == t).cloned().collect()
}

fn rats() -> Achievement {
    Achievement {
        id: "rats".into(),
        name: "Ratcatcher".into(),
        category: "Combat".into(),
        title: "the Ratcatcher".into(),
        kill: Some(KillCount {
            creature: "rat".into(),
            count: 2,
            ..KillCount::default()
        }),
        ..Achievement::default()
    }
}

fn kill(game: &mut Game, creature: &str) {
    game.combat.state.achievers.deeds.push(Deed::Kill {
        id: 1,
        creature: creature.into(),
        classification: "beast".into(),
        rare: false,
        zone: String::new(),
    });
    game.count_deeds();
}

#[test]
fn kills_count_toward_an_achievement_till_its_earned_and_its_title_can_be_picked() {
    let (mut game, mut a) = achieving(vec![rats()], character(1, "Ada"));
    kill(&mut game, "rat");
    kill(&mut game, "wolf");
    assert!(a.heard().is_empty(), "one rat isn't two");
    game.pick_title(1, "rats");
    assert_eq!(
        of_type(&a.heard(), "log")[0]["text"],
        "You haven't earned that title."
    );
    kill(&mut game, "rat");
    assert_eq!(of_type(&a.heard(), "achievement")[0]["name"], "Ratcatcher");
    game.pick_title(1, "rats");
    let panel = &of_type(&a.heard(), "achievements")[0];
    assert_eq!(panel["title"], "rats");
    assert_eq!(
        (
            &panel["achievements"][0]["have"],
            &panel["achievements"][0]["goal"]
        ),
        (&Value::from(2), &Value::from(2))
    );
    assert!(
        panel["achievements"][0]["by"].as_str().unwrap_or("").is_empty(),
        "only the account view says who"
    );
    kill(&mut game, "rat");
    assert!(a.heard().is_empty(), "it's earned once");
}

#[test]
fn the_account_view_shows_who_earned_each_first_and_the_aggregate_they_complete() {
    let both = Achievement {
        id: "both".into(),
        name: "Both".into(),
        scope: "account".into(),
        achievements: Some(vec!["rats".into(), "purse".into()]),
        ..Achievement::default()
    };
    let (mut game, mut a) = achieving(vec![rats(), coin("purse", 5), both], character(1, "Ada"));
    game.ask_achievements(1, "character");
    let shown = &of_type(&a.heard(), "achievements")[0]["achievements"];
    assert_eq!(
        shown.as_array().unwrap().len(),
        2,
        "an account's only shows in its view"
    );
    game.combat.state.achievers.deeds.push(Deed::Coin(1, 9));
    game.count_deeds();
    let toasts = of_type(&a.heard(), "achievement");
    let names: Vec<&str> = toasts.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Coin 5", "Both"], "Ada's purse completes what Bo started");
    game.ask_achievements(1, "account");
    let shown = &of_type(&a.heard(), "achievements")[0]["achievements"];
    assert_eq!(
        (&shown[0]["by"], &shown[1]["by"], &shown[2]["by"]),
        (&Value::from("Bo"), &Value::from("Ada"), &Value::from("Ada"))
    );
    game.ask_achievements(1, "recent");
    let recent = &of_type(&a.heard(), "achievements")[0]["achievements"];
    assert_eq!(recent[2]["id"], "rats", "newest first");
}

#[test]
fn a_character_with_an_old_version_catches_up_quietly_and_gets_its_items_by_mail() {
    let level = Achievement {
        id: "lvl".into(),
        name: "Level 2".into(),
        level: Some(wanderdelve_world::achievements::LevelReached {
            level: 2,
            ..Default::default()
        }),
        items: vec![QuestItem {
            item: "stock-gameplay:linen-cloth".into(),
            count: 2,
        }],
        ..Achievement::default()
    };
    let ada = Character {
        class: Some("frst0001".into()),
        ..character(1, "Ada")
    };
    let (mut game, mut a) = achieving(vec![level], ada);
    game.catch_up_achievements();
    let heard = a.heard();
    assert!(of_type(&heard, "achievement").is_empty(), "catching up is quiet");
    assert_eq!(of_type(&heard, "achievementsCaughtUp")[0]["count"], 1);
    let letter = game.combat.state.mail.letters.values().find(|l| l.recipient == 1);
    let letter = letter.expect("the level's items come by mail");
    assert_eq!(
        (letter.subject.as_str(), letter.from_name.as_str()),
        ("Achievement: Level 2", "The Chronicler")
    );
    game.catch_up_achievements();
    assert!(a.heard().is_empty(), "it's checked once");
}

#[test]
fn one_earned_that_the_world_no_longer_has_is_let_be() {
    let (mut game, mut a) = achieving(vec![rats()], character(1, "Ada"));
    let gone = AchievementProgress {
        id: "stock/chain/fox00001".into(),
        earned_at: Some("2026-12-16T20:00:00Z".into()),
        ..AchievementProgress::default()
    };
    game.start_achievements(1, &[gone], "old");
    game.catch_up_achievements();
    for view in ["character", "account", "recent"] {
        game.ask_achievements(1, view);
        let heard = a.heard();
        let shown = of_type(&heard, "achievements")[0]["achievements"].to_string();
        assert!(!shown.contains("stock/chain"), "{view}: {shown}");
        assert!(of_type(&heard, "error").is_empty());
    }
}
