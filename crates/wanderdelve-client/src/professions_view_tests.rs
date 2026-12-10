//! The Professions, Craft and Trainer windows, and the buttons for what's in reach.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::messages::{
    Character, ClientMessage, CraftBreak, CraftReagent, CraftRecipe, CraftingFromServer, FishingFromServer,
    GatherNode, ProfessionsFromServer, ReelFromClient, ServerMessage, ShownProfession, TrainFromClient,
    TrainerFromServer, TrainerRank, TrainerRecipe, UnlearnFromClient, UseObjectFromClient,
};

use crate::objects::Objects;
use crate::objects_view::reach_prompts;
use crate::professions::Crafts;
use crate::professions_view::ProfessionWindows;

type Shown = (ProfessionWindows, Crafts, Option<Character>, Vec<ClientMessage>);

fn harness(crafts: Crafts, target: Option<Character>) -> Harness<'static, Shown> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (windows, crafts, target, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                sent.extend(windows.show(ui.ctx(), crafts));
                sent.extend(reach_prompts(
                    ui.ctx(),
                    crafts,
                    &Objects::default(),
                    target.as_ref(),
                    Some([0.0, 0.0, 0.0]),
                ));
            },
            (ProfessionWindows::default(), crafts, target, Vec::new()),
        );
    harness.run();
    harness
}

fn with(messages: &[ServerMessage]) -> Crafts {
    let mut c = Crafts::default();
    for m in messages {
        c.hear(m, 0.0);
    }
    c
}

fn sent(h: &mut Harness<'static, Shown>) -> Vec<ClientMessage> {
    std::mem::take(&mut h.state_mut().3)
}

#[test]
fn the_professions_window_crafts_and_asks_before_unlearning() {
    let crafts = with(&[ServerMessage::Professions(ProfessionsFromServer {
        professions: vec![ShownProfession {
            id: "smithing".into(),
            name: "Smithing".into(),
            rank: "Apprentice".into(),
            skill: 12,
            max: 75,
            recipes: vec!["copper-bar".into()],
            ..Default::default()
        }],
    })]);
    let mut h = harness(crafts, None);
    h.state_mut().0.open = true;
    h.run();
    h.get_by_label("Apprentice, 12 / 75");
    h.get_by_label("Craft Smithing").click();
    h.run();
    assert!(matches!(&sent(&mut h)[..], [ClientMessage::CraftOpen(c)] if c.profession == "smithing"));
    h.get_by_label("Unlearn Smithing").click();
    h.run();
    h.get_by_label("Keep it").click();
    h.run();
    assert!(sent(&mut h).is_empty());
    h.get_by_label("Unlearn Smithing").click();
    h.run();
    h.get_by_label("Unlearn").click();
    h.run();
    assert_eq!(
        sent(&mut h),
        vec![ClientMessage::Unlearn(UnlearnFromClient {
            profession: "smithing".into()
        })]
    );
}

fn crafting() -> ServerMessage {
    ServerMessage::Crafting(CraftingFromServer {
        profession: "smithing".into(),
        name: "Smithing".into(),
        skill: 12,
        max: 75,
        recipes: vec![
            CraftRecipe {
                id: "bolt".into(),
                name: "Copper bolt".into(),
                color: "grey".into(),
                ..Default::default()
            },
            CraftRecipe {
                id: "bar".into(),
                name: "Copper bar".into(),
                color: "orange".into(),
                can: 3,
                station: "forge".into(),
                station_near: true,
                reagents: vec![CraftReagent {
                    name: "Copper ore".into(),
                    count: 2,
                    have: 6,
                    ..Default::default()
                }],
                ..Default::default()
            },
            CraftRecipe {
                id: "smelt".into(),
                name: "Smelt down".into(),
                breaks_down: true,
                breaks: vec![CraftBreak {
                    at: "bag:3".into(),
                    name: "Rusty sword".into(),
                    ready: true,
                    ..Default::default()
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    })
}

#[test]
fn the_craft_window_picks_what_you_can_make_and_makes_it() {
    let mut h = harness(with(&[crafting()]), None);
    h.get_by_label("Copper bar [3]");
    h.get_by_label("Copper ore  6/2");
    h.get_by_label("Forge");
    h.get_by_label("+").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    h.get_by_label("Create All").click();
    h.run();
    let made: Vec<(String, i64)> = sent(&mut h)
        .into_iter()
        .map(|m| match m {
            ClientMessage::Craft(c) => (c.recipe, c.count),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        made,
        [("smithing/bar".to_string(), 2), ("smithing/bar".to_string(), 3)]
    );

    h.get_by_label("Copper bolt").click();
    h.run();
    assert!(h.get_by_label("Create").accesskit_node().is_disabled());

    h.get_by_label("Smelt down").click();
    h.run();
    h.get_by_label("Break down Rusty sword").click();
    h.run();
    assert!(matches!(&sent(&mut h)[..], [ClientMessage::Craft(c)] if c.slot == "bag:3" && c.count == 1));
}

#[test]
fn the_trainer_teaches_ranks_and_recipes_and_leaves_the_talk_once_closed() {
    let crafts = with(&[ServerMessage::Trainer(TrainerFromServer {
        npc: 4,
        profession: "smithing".into(),
        name: "Smithing".into(),
        ranks: vec![
            TrainerRank {
                name: "Apprentice".into(),
                max: 75,
                level: 5,
                cost: 100,
                ..Default::default()
            },
            TrainerRank {
                name: "Journeyman".into(),
                why: "Learn Apprentice first".into(),
                blocked_by: "rank".into(),
                ..Default::default()
            },
        ],
        recipes: vec![TrainerRecipe {
            id: "bar".into(),
            name: "Copper bar".into(),
            learn: 1,
            ..Default::default()
        }],
        ..Default::default()
    })]);
    let mut h = harness(crafts, None);
    h.get_by_label("You don't know Smithing yet.");
    assert!(h.query_by_label("Journeyman Smithing").is_none());
    h.get_by_label("Learn Apprentice Smithing").click();
    h.run();
    h.get_by_label("Learn Copper bar").click();
    h.run();
    assert_eq!(
        sent(&mut h),
        vec![
            ClientMessage::Train(TrainFromClient {
                id: 4,
                rank: "Apprentice".into(),
                ..Default::default()
            }),
            ClientMessage::Train(TrainFromClient {
                id: 4,
                recipe: "bar".into(),
                ..Default::default()
            }),
        ]
    );
    h.get_by_label("Show unlearnable").click();
    h.run();
    h.get_by_label("Journeyman Smithing");
    h.get_by_label("Learn Apprentice first");
}

#[test]
fn whats_in_reach_is_gathered_skinned_or_reeled_in() {
    let mut crafts = with(&[
        ServerMessage::Nodes(wanderdelve_protocol::messages::NodesFromServer {
            nodes: vec![GatherNode {
                key: "n1".into(),
                name: "Copper vein".into(),
                at: [3.0, 0.0],
                reach: 8.0,
                ..Default::default()
            }],
        }),
        ServerMessage::Fishing(FishingFromServer {
            at: Some([20.0, 0.0, 0.0]),
            bite: true,
        }),
    ]);
    crafts.skinnable.insert(9);
    let wolf = Character {
        id: 9,
        name: "Wolf".into(),
        dead: true,
        at: [4.0, 0.0, 0.0],
        ..Default::default()
    };
    let mut h = harness(crafts, Some(wolf));
    h.get_by_label("Gather Copper vein").click();
    h.run();
    h.get_by_label("Skin Wolf").click();
    h.run();
    h.get_by_label("Reel in: a bite!").click();
    h.run();
    assert_eq!(
        sent(&mut h),
        vec![
            ClientMessage::UseObject(UseObjectFromClient { key: "n1".into() }),
            ClientMessage::UseObject(UseObjectFromClient { key: "skin:9".into() }),
            ClientMessage::Reel(ReelFromClient {}),
        ]
    );
}
