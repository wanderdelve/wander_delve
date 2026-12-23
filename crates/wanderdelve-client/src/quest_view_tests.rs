//! The Talk, Quest and Quest log windows: what they show and what they send.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::messages::{
    Character, ClientMessage, NpcQuest, NpcTalk, QuestAbandonFromClient, QuestEntry, QuestFromServer,
    QuestHandInFromClient, QuestLogFromServer, QuestMark, QuestMarksFromServer, QuestObjective,
    QuestOpenFromClient, ServerMessage, ShownItem, TalkFromClient,
};

use crate::quest_view::{QuestWindows, talk_window};
use crate::quests::Quests;
use crate::talk::Talking;

type Shown = (QuestWindows, Option<Talking>, Quests, Vec<ClientMessage>);

fn harness(talking: Option<Talking>, quests: Quests) -> Harness<'static, Shown> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (windows, talking, quests, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                sent.extend(talk_window(ui.ctx(), talking, quests));
                sent.extend(windows.show(ui.ctx(), quests, 1));
            },
            (QuestWindows::default(), talking, quests, Vec::new()),
        );
    harness.run();
    harness
}

fn quest(state: &str, choice: Vec<ShownItem>) -> ServerMessage {
    ServerMessage::Quest(QuestFromServer {
        npc: 7,
        id: "potn0001".into(),
        name: "A Potion".into(),
        state: state.into(),
        text: "Bring me a potion.".into(),
        money: 500,
        xp: 120,
        choice,
        ..Default::default()
    })
}

fn sword() -> Vec<ShownItem> {
    ["Sword", "Shield"]
        .iter()
        .map(|n| ShownItem {
            name: (*n).into(),
            quality: "common".into(),
            ..Default::default()
        })
        .collect()
}

#[test]
fn the_talk_shows_its_quests_and_asks_about_one() {
    let mut quests = Quests::default();
    quests.hear(
        &ServerMessage::QuestMarks(QuestMarksFromServer {
            marks: vec![QuestMark {
                npc: 7,
                mark: "offer".into(),
                quests: vec![NpcQuest {
                    id: "potn0001".into(),
                    name: "A Potion".into(),
                    state: "offer".into(),
                }],
                ..Default::default()
            }],
        }),
        0.0,
    );
    let npc = Character {
        id: 7,
        name: "Captain Hollis".into(),
        talk: Some(NpcTalk {
            says: vec!["Hm?".into()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let (t, _) = Talking::start(&npc, &Default::default(), &quests, |_| 0).unwrap();
    let mut h = harness(Some(t), quests);
    h.get_by_label("Hm?");
    h.get_by_label("A Potion (new)").click();
    h.run();
    assert_eq!(
        h.state().3,
        vec![ClientMessage::QuestOpen(QuestOpenFromClient {
            id: 7,
            quest: "potn0001".into(),
            ..Default::default()
        })]
    );
    h.get_by_label("Goodbye.").click();
    h.run();
    assert!(h.state().1.is_none());
    assert_eq!(
        h.state().3.last(),
        Some(&ClientMessage::Talk(TalkFromClient::default()))
    );
}

#[test]
fn a_quest_with_a_choice_hands_in_once_you_pick_one() {
    let mut quests = Quests::default();
    quests.hear(&quest("ready", sword()), 0.0);
    let mut h = harness(None, quests);
    h.get_by_label("120 experience, 5s");
    assert!(h.get_by_label("Complete").accesskit_node().is_disabled());
    h.get_by_label("Shield").click();
    h.run();
    h.get_by_label("Complete").click();
    h.run();
    assert_eq!(
        h.state().3,
        vec![ClientMessage::QuestHandIn(QuestHandInFromClient {
            id: 7,
            quest: "potn0001".into(),
            choice: 1,
            ..Default::default()
        })]
    );
    assert!(h.state().2.open.is_none(), "the window closes");
}

#[test]
fn an_offered_quest_is_accepted() {
    let mut quests = Quests::default();
    quests.hear(&quest("offer", vec![]), 0.0);
    let mut h = harness(None, quests);
    h.get_by_label("Accept").click();
    h.run();
    assert!(
        matches!(&h.state().3[..], [ClientMessage::QuestAccept(a)] if a.quest == "potn0001" && a.id == 7)
    );
}

#[test]
fn the_log_shows_your_quests_and_asks_before_you_give_one_up() {
    let mut quests = Quests::default();
    quests.hear(
        &ServerMessage::QuestLog(QuestLogFromServer {
            quests: vec![QuestEntry {
                id: "wolf0001".into(),
                name: "Wolves".into(),
                level: 3,
                turn_in: "Captain Hollis".into(),
                objectives: vec![QuestObjective {
                    text: "Wolf pelts".into(),
                    have: 2,
                    need: 5,
                }],
                ..Default::default()
            }],
            finished: vec![],
        }),
        0.0,
    );
    let mut h = harness(None, quests);
    h.state_mut().0.log_open = true;
    h.run();
    h.get_by_label("[3] Wolves");
    h.get_by_label("• Wolf pelts: 2/5");
    h.get_by_label("Hand it in to Captain Hollis.");
    h.get_by_label("Abandon").click();
    h.run();
    h.get_by_label("Keep it").click();
    h.run();
    assert!(h.state().3.is_empty());
    h.get_by_label("Abandon").click();
    h.run();
    h.get_by_label("Give it up").click();
    h.run();
    assert_eq!(
        h.state().3,
        vec![ClientMessage::QuestAbandon(QuestAbandonFromClient {
            quest: "wolf0001".into(),
            ..Default::default()
        })]
    );
}

#[test]
fn the_tracker_hangs_from_its_corner_and_stops_at_the_bars_below() {
    let entry = |n: usize| QuestEntry {
        id: format!("q{n}"),
        name: format!("Quest {n}"),
        objectives: vec![QuestObjective {
            text: "Foxes".into(),
            have: 1,
            need: 6,
        }],
        ..Default::default()
    };
    let shown = |bottom: f32| {
        let mut quests = Quests::default();
        quests.hear(
            &ServerMessage::QuestLog(QuestLogFromServer {
                quests: (0..7).map(entry).collect(),
                finished: vec![],
            }),
            0.0,
        );
        let mut h = Harness::builder()
            .with_size(egui::vec2(1000.0, 800.0))
            .build_ui(move |ui| {
                crate::theme::install(ui.ctx());
                crate::quest_view::tracker(ui.ctx(), egui::pos2(900.0, 200.0), bottom, &quests);
            });
        h.run();
        h
    };
    let h = shown(800.0);
    let names: Vec<_> = h.get_all_by_label_contains("Quest ").collect();
    assert_eq!(names.len(), crate::quest_view::TRACKED);
    for n in &names {
        assert!(
            n.rect().top() >= 200.0 && n.rect().right() <= 900.0,
            "{:?}",
            n.rect()
        );
    }
    assert_eq!(h.get_all_by_label("  Foxes: 1/6").count(), 5);
    let h = shown(300.0);
    let lines: Vec<_> = h.get_all_by_label("  Foxes: 1/6").collect();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|l| l.rect().bottom() <= 300.0));
    // With no room at all, the first still shows.
    assert_eq!(shown(150.0).get_all_by_label_contains("Quest ").count(), 1);
}

#[test]
fn the_talk_has_one_way_to_say_goodbye() {
    let dialogue: wanderdelve_world::dialogues::Dialogue = serde_json::from_value(serde_json::json!({
        "id": "abbess", "start": "hello", "lines": {
            "hello": {"text": "Bless you.", "choices": [
                {"text": "Who are you?", "next": "who"}, {"text": "Farewell.", "do": "close"}]},
            "who": {"text": "The abbess.", "choices": [{"text": "I see.", "next": "hello"}]}}}))
    .unwrap();
    let npc = Character {
        id: 7,
        talk: Some(NpcTalk {
            dialogue: "abbess".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let quests = Quests::default();
    let all = [("abbess".to_string(), dialogue)].into();
    let (t, _) = Talking::start(&npc, &all, &quests, |_| 0).unwrap();
    let mut h = harness(Some(t), quests);
    // Hers, where she has one.
    h.get_by_label("Farewell.");
    assert!(h.query_by_label("Goodbye.").is_none());
    h.get_by_label("Who are you?").click();
    h.run();
    // The window's, on a line that only leads on.
    h.get_by_label("I see.");
    h.get_by_label("Goodbye.");
    h.get_by_label("I see.").click();
    h.run();
    h.get_by_label("Farewell.").click();
    h.run();
    assert!(h.state().1.is_none());
    assert_eq!(
        h.state().3.last(),
        Some(&ClientMessage::Talk(TalkFromClient::default()))
    );
}

#[test]
fn an_offered_quests_rewards_only_show_till_its_handed_in() {
    let mut quests = Quests::default();
    quests.hear(&quest("offer", sword()), 0.0);
    let mut h = harness(None, quests);
    h.get_by_label("You'll choose one:");
    h.get_by_label("Shield").click();
    h.run();
    // Ready with the window still open, nothing's picked.
    h.state_mut().2.hear(&quest("ready", sword()), 0.0);
    h.run();
    h.get_by_label("Choose one:");
    assert!(h.get_by_label("Complete").accesskit_node().is_disabled());
    h.get_by_label("Shield").click();
    h.run();
    assert!(!h.get_by_label("Complete").accesskit_node().is_disabled());
    // Looked at again later, it's yours to pick again.
    h.state_mut().2.open = None;
    h.run();
    h.state_mut().2.hear(&quest("ready", sword()), 0.0);
    h.run();
    assert!(h.get_by_label("Complete").accesskit_node().is_disabled());
}

#[test]
fn rewards_are_a_list_a_row_an_item() {
    let mut quests = Quests::default();
    quests.hear(&quest("ready", sword()), 0.0);
    let h = harness(None, quests);
    let (sword, shield) = (h.get_by_label("Sword").rect(), h.get_by_label("Shield").rect());
    assert!(
        shield.top() >= sword.bottom() && shield.left() == sword.left(),
        "one under the other: {sword:?} {shield:?}"
    );
    assert!(
        sword.width() > 2.0 * crate::items_view::SLOT,
        "room for its name: {sword:?}"
    );
}

#[test]
fn the_logs_rewards_only_show() {
    let mut quests = Quests::default();
    quests.hear(
        &ServerMessage::QuestLog(QuestLogFromServer {
            quests: vec![QuestEntry {
                id: "potn0001".into(),
                name: "A Potion".into(),
                ready: true,
                choice: sword(),
                ..Default::default()
            }],
            finished: vec![],
        }),
        0.0,
    );
    let mut h = harness(None, quests);
    h.state_mut().0.log_open = true;
    h.run();
    h.get_by_label("You'll choose one:");
    h.get_by_label("Shield");
}

#[test]
fn marks_over_heads_show_past_nameplates_shrinking() {
    use crate::quest_view::mark_scale;
    assert_eq!(mark_scale(50.0), Some(1.0));
    assert_eq!(mark_scale(crate::hud::PLATE_FT), Some(1.0));
    let far = mark_scale(400.0).unwrap();
    assert!(far < 1.0 && far > 0.5, "{far}");
    assert_eq!(mark_scale(700.0), None);
}

#[test]
fn marks_go_over_the_heads_of_npcs_ahead_with_something_for_you() {
    use wanderdelve_protocol::messages::Character;
    use wanderdelve_render::passes::marks::Glyph;
    let mut scene = crate::scene::Scene::default();
    let npc = |id, at| Character {
        id,
        at,
        ..Default::default()
    };
    scene.near.insert(2, npc(2, [0.0, 0.0, 40.0]));
    scene.near.insert(3, npc(3, [0.0, 0.0, -40.0]));
    scene.near.insert(4, npc(4, [0.0, 0.0, 2000.0]));
    scene.near.insert(5, npc(5, [10.0, 0.0, 40.0]));
    let mut quests = Quests::default();
    for (npc, mark) in [(2, "ready"), (3, "offer"), (4, "offer"), (5, "none")] {
        let mark = QuestMark {
            npc,
            mark: mark.into(),
            ..Default::default()
        };
        quests.marks.insert(npc, mark);
    }
    let camera = wanderdelve_render::Camera {
        at: glam::Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 2.0,
    };
    let marks = crate::quest_view::marks(400.0, &scene, &quests, &[], &camera);
    assert_eq!(
        marks.len(),
        1,
        "only the one ahead, in reach, with something: {marks:?}"
    );
    let mark = marks[0];
    assert_eq!(mark.glyph, Glyph::Ask);
    assert_eq!(mark.at, glam::Vec3::new(0.0, crate::hud::PLATE_OVER_FT, 40.0));
    assert!(
        mark.color[0] > 0.9 && mark.color[2] < 0.5,
        "yellow, {:?}",
        mark.color
    );
    assert!(mark.lift > mark.height * 0.5 && mark.height > 0.01, "{mark:?}");
}

#[test]
fn an_object_with_a_quest_for_you_shows_its_mark_over_its_top() {
    use crate::clickables::{Clickable, Does, Standing, Stands};
    use wanderdelve_render::passes::marks::Glyph;
    let sign = |mark: Option<&str>, z| Standing {
        clickable: Clickable {
            does: Does::Use("sign".into()),
            pointer: None,
            words: "Read".into(),
            at: [0.0, z],
            stands: Stands::Placed,
            reach: 5.0,
            glows: mark.is_none(),
            mark: mark.map(String::from),
        },
        middle: [0.0, 2.0, z],
        height: 4.0,
    };
    let standing = [sign(Some("offer"), 40.0), sign(None, 30.0)];
    let camera = wanderdelve_render::Camera {
        at: glam::Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 2.0,
    };
    let scene = crate::scene::Scene::default();
    let marks = crate::quest_view::marks(400.0, &scene, &Quests::default(), &standing, &camera);
    assert_eq!(marks.len(), 1, "only the one with a quest: {marks:?}");
    assert_eq!(marks[0].glyph, Glyph::Bang);
    assert_eq!(marks[0].at, glam::Vec3::new(0.0, 5.5, 40.0), "over its top");
}
