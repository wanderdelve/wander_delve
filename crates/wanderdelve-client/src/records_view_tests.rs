//! The Achievements, Secrets found and Reputation windows.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    AchievementsFromClient, AchievementsFromServer, ClientMessage, FoundEntry, FoundItem,
    FoundSecretsFromServer, FoundZone, KeepStandingFromClient, ServerMessage, ShownAchievement,
    ShownStanding, StandingsFromServer, TitleFromClient,
};

use crate::records::Records;
use crate::records_view::RecordWindows;

type Shown = (RecordWindows, Records, Vec<ClientMessage>);

fn harness(records: Records) -> Harness<'static, Shown> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (windows, records, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                sent.extend(windows.show(ui.ctx(), records));
            },
            (RecordWindows::default(), records, Vec::new()),
        );
    h.run();
    h
}

fn sent(h: &mut Harness<'static, Shown>) -> Vec<ClientMessage> {
    std::mem::take(&mut h.state_mut().2)
}

fn achievements(view: &str) -> ServerMessage {
    ServerMessage::Achievements(AchievementsFromServer {
        view: view.into(),
        achievements: vec![ShownAchievement {
            id: "hero".into(),
            name: "Hero of the Vale".into(),
            category: "Quests".into(),
            earned_at: "2026-12-01".into(),
            title: "the Hero".into(),
            ..Default::default()
        }],
        title: String::new(),
    })
}

#[test]
fn achievements_ask_for_each_view_and_pick_a_title() {
    let mut records = Records::default();
    records.hear(&achievements("character"), 0.0);
    let mut h = harness(records);
    let asked = h.state_mut().0.toggle_achievements();
    assert_eq!(
        asked,
        vec![ClientMessage::Achievements(AchievementsFromClient {
            view: "character".into()
        })]
    );
    h.run();
    h.get_by_label("Quests (1 / 1)");
    h.get_by_label("Hero of the Vale");
    h.get_by_label("Title").click();
    h.run();
    h.get_by_label("the Hero").click();
    h.run();
    assert_eq!(
        sent(&mut h),
        vec![ClientMessage::Title(TitleFromClient {
            achievement: "hero".into()
        })]
    );
    h.get_by_label("Account").click();
    h.run();
    assert_eq!(
        sent(&mut h),
        vec![ClientMessage::Achievements(AchievementsFromClient {
            view: "account".into()
        })]
    );
    h.get_by_label("Asking…");
}

#[test]
fn secrets_found_lists_them_by_zone() {
    let mut records = Records::default();
    records.hear(&achievements("character"), 0.0);
    records.hear(
        &ServerMessage::FoundSecrets(FoundSecretsFromServer {
            zones: vec![FoundZone {
                zone: "Westfold".into(),
                found: 1,
                of: 3,
                secrets: vec![FoundEntry {
                    kind: "old-chest".into(),
                    items: vec![FoundItem {
                        name: "Cake".into(),
                        count: 2,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
            }],
        }),
        0.0,
    );
    let mut h = harness(records);
    let _ = h.state_mut().0.toggle_achievements();
    h.run();
    h.get_by_label("Secrets found").click();
    h.run();
    assert!(matches!(&sent(&mut h)[..], [ClientMessage::FoundSecrets(_)]));
    h.get_by_label("Westfold: found 1 of 3");
    h.get_by_label("Old chest");
    h.get_by_label("  Cake ×2");
}

#[test]
fn reputation_sets_a_faction_at_war() {
    let mut records = Records::default();
    records.hear(
        &ServerMessage::Standings(StandingsFromServer {
            standings: vec![ShownStanding {
                id: "bandits".into(),
                name: "Coast Bandits".into(),
                standing: "neutral".into(),
                points: 100,
                ..Default::default()
            }],
        }),
        0.0,
    );
    let mut h = harness(records);
    h.state_mut().0.reputation_open = true;
    h.run();
    h.get_by_label("Coast Bandits").click();
    h.run();
    h.get_by_label("At war").click();
    h.run();
    assert_eq!(
        sent(&mut h),
        vec![ClientMessage::KeepStanding(KeepStandingFromClient {
            faction: "bandits".into(),
            flag: "atWar".into(),
            on: true
        })]
    );
}
