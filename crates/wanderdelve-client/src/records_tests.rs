//! Your records as the server says them, and how they read.

use wanderdelve_protocol::messages::{
    AchievementFromServer, RestartingFromServer, ServerMessage, ShownAchievement, ShownStanding,
    StandingFromServer, StandingsFromServer,
};

use crate::records::{
    Records, TOAST_S, bar_words, categories, grouped, progress_words, restart_words, titles,
};

fn achievement(id: &str, category: &str, earned: bool, title: &str) -> ShownAchievement {
    ShownAchievement {
        id: id.into(),
        name: id.into(),
        category: category.into(),
        earned_at: if earned {
            "2026-12-01T10:00:00Z".into()
        } else {
            String::new()
        },
        title: title.into(),
        have: 3,
        goal: 10,
        by: "Ada".into(),
        ..Default::default()
    }
}

fn standing(id: &str, group: &str, inactive: bool) -> ShownStanding {
    ShownStanding {
        id: id.into(),
        name: id.into(),
        group: group.into(),
        inactive,
        ..Default::default()
    }
}

#[test]
fn toasts_show_one_at_a_time() {
    let mut r = Records::default();
    for name in ["First", "Second"] {
        r.hear(
            &ServerMessage::Achievement(AchievementFromServer {
                name: name.into(),
                ..Default::default()
            }),
            0.0,
        );
    }
    assert_eq!(r.toast_at(0.0).unwrap().name, "First");
    assert_eq!(r.toast_at(TOAST_S - 0.1).unwrap().name, "First");
    assert_eq!(r.toast_at(TOAST_S).unwrap().name, "Second");
    assert!(r.toast_at(TOAST_S * 2.0).is_none());
}

#[test]
fn the_restart_counts_down_from_when_it_was_said() {
    let mut r = Records::default();
    assert_eq!(r.restarts_in(0.0), None);
    r.hear(
        &ServerMessage::Restarting(RestartingFromServer { r#in: 30 }),
        100.0,
    );
    assert_eq!(r.restarts_in(110.0), Some(20));
    assert_eq!(r.restarts_in(200.0), Some(0));
    assert_eq!(restart_words(1), "The server restarts in 1 second.");
    assert_eq!(restart_words(20), "The server restarts in 20 seconds.");
    assert_eq!(restart_words(60), "The server restarts in 1 minute.");
    assert_eq!(restart_words(120), "The server restarts in 2 minutes.");
    assert_eq!(restart_words(90), "The server restarts in 90 seconds.");
}

#[test]
fn a_standing_change_updates_or_adds_its_faction() {
    let mut r = Records::default();
    r.hear(
        &ServerMessage::Standings(StandingsFromServer {
            standings: vec![standing("a", "", false)],
        }),
        0.0,
    );
    let mut changed = standing("a", "", false);
    changed.points = 500;
    r.hear(
        &ServerMessage::Standing(StandingFromServer {
            standing: changed,
            gained: 500,
            reached: String::new(),
        }),
        0.0,
    );
    r.hear(
        &ServerMessage::Standing(StandingFromServer {
            standing: standing("b", "", false),
            ..Default::default()
        }),
        0.0,
    );
    assert_eq!(r.standings.len(), 2);
    assert_eq!(r.standings[0].points, 500);
}

#[test]
fn achievements_read_by_category_with_titles_and_progress() {
    let list = [
        achievement("a", "Quests", true, "the Bold"),
        achievement("b", "Exploring", false, ""),
        achievement("c", "Quests", false, "the Wise"),
        achievement("d", "", true, ""),
    ];
    let cats: Vec<(String, usize, usize)> = categories(&list)
        .into_iter()
        .map(|(c, earned, items)| (c, earned, items.len()))
        .collect();
    assert_eq!(
        cats,
        [
            ("Quests".to_string(), 1, 2),
            ("Exploring".to_string(), 0, 1),
            ("General".to_string(), 1, 1)
        ]
    );
    assert_eq!(titles(&list), [("a".to_string(), "the Bold".to_string())]);
    assert_eq!(progress_words(&list[0], false), "Earned 2026-12-01");
    assert_eq!(progress_words(&list[0], true), "Earned 2026-12-01 by Ada");
    assert_eq!(progress_words(&list[1], false), "3 / 10");
}

#[test]
fn factions_group_with_other_and_inactive_last() {
    let list = [
        standing("x", "", false),
        standing("y", "Coast", false),
        standing("z", "", true),
        standing("w", "Coast", false),
    ];
    let heads: Vec<(String, Vec<&str>)> = grouped(&list)
        .into_iter()
        .map(|(h, v)| (h, v.iter().map(|s| s.id.as_str()).collect()))
        .collect();
    assert_eq!(
        heads,
        [
            ("Coast".to_string(), vec!["y", "w"]),
            ("Other".to_string(), vec!["x"]),
            ("Inactive".to_string(), vec!["z"])
        ]
    );
    assert_eq!(bar_words(0), "Neutral 0 / 3000");
    assert_eq!(bar_words(-6000), "Hostile 0 / 3000");
    assert_eq!(bar_words(42500), "Exalted 500 / 999");
}
