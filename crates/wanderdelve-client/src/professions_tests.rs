//! Your professions as the server says them, and the rules their windows go by.

use wanderdelve_protocol::messages::{
    CraftRecipe, CraftingFromServer, DialogueEndFromServer, FishingFromServer, GatherNode, NodesFromServer,
    ObjectUsingFromServer, ProfessionsFromServer, ServerMessage, ShownProfession, SkinnableFromServer,
    TrainerFromServer,
};

use crate::professions::{Crafts, can_create, inspiration_words, station_words, trainer_shows};

fn node(key: &str, at: [f64; 2], revealed: bool) -> GatherNode {
    GatherNode {
        key: key.into(),
        name: key.into(),
        at,
        reach: 8.0,
        revealed,
        ..Default::default()
    }
}

#[test]
fn it_keeps_what_the_server_says() {
    let mut c = Crafts::default();
    c.hear(
        &ServerMessage::Professions(ProfessionsFromServer {
            professions: vec![ShownProfession {
                id: "mining".into(),
                ..Default::default()
            }],
        }),
        0.0,
    );
    c.hear(
        &ServerMessage::Crafting(CraftingFromServer {
            profession: "mining".into(),
            ..Default::default()
        }),
        0.0,
    );
    assert!(c.crafting.is_some());
    c.hear(&ServerMessage::Professions(ProfessionsFromServer::default()), 0.0);
    assert!(c.crafting.is_none(), "a profession given up closes its window");

    c.hear(
        &ServerMessage::Trainer(TrainerFromServer {
            npc: 4,
            ..Default::default()
        }),
        0.0,
    );
    c.hear(&ServerMessage::DialogueEnd(DialogueEndFromServer { npc: 4 }), 0.0);
    assert!(c.trainer.is_none());

    c.hear(
        &ServerMessage::Fishing(FishingFromServer {
            at: Some([1.0, 0.0, 1.0]),
            bite: true,
        }),
        0.0,
    );
    assert!(c.fishing.as_ref().unwrap().bite);
    c.hear(&ServerMessage::Fishing(FishingFromServer::default()), 0.0);
    assert!(c.fishing.is_none());

    c.hear(
        &ServerMessage::Skinnable(SkinnableFromServer { id: 9, has: true }),
        0.0,
    );
    assert!(c.skinnable.contains(&9));
    c.hear(
        &ServerMessage::Skinnable(SkinnableFromServer { id: 9, has: false }),
        0.0,
    );
    assert!(c.skinnable.is_empty());
}

#[test]
fn what_youre_making_fills_a_bar_till_its_done() {
    let mut c = Crafts::default();
    let using = |time| {
        ServerMessage::ObjectUsing(ObjectUsingFromServer {
            label: "Mining".into(),
            time,
        })
    };
    c.hear(&using(2.0), 10.0);
    assert_eq!(c.using_at(11.0), Some(("Mining", 0.5)));
    assert_eq!(c.using_at(12.0), None);
    c.hear(&using(2.0), 10.0);
    c.hear(&using(0.0), 10.5);
    assert_eq!(c.using_at(11.0), None, "stopped");
}

#[test]
fn the_nearest_node_in_reach_is_gathered() {
    let mut c = Crafts::default();
    c.hear(
        &ServerMessage::Nodes(NodesFromServer {
            nodes: vec![
                node("far", [20.0, 0.0], false),
                node("near", [5.0, 0.0], false),
                node("nearer", [3.0, 0.0], false),
                node("shown", [1.0, 0.0], true),
            ],
        }),
        0.0,
    );
    assert_eq!(c.node_in_reach([0.0, 0.0, 0.0]).unwrap().key, "nearer");
    assert!(c.node_in_reach([40.0, 0.0, 40.0]).is_none());
}

#[test]
fn trainers_list_what_you_could_learn() {
    assert!(trainer_shows(false, "", false));
    assert!(trainer_shows(false, "level", false));
    assert!(trainer_shows(false, "cost", false));
    assert!(!trainer_shows(true, "", true), "never what you know");
    assert!(!trainer_shows(false, "rank", false));
    assert!(trainer_shows(false, "rank", true));
}

#[test]
fn recipes_read_as_they_should() {
    let mut r = CraftRecipe {
        can: 2,
        ..Default::default()
    };
    assert!(can_create(&r));
    r.station = "stone-forge".into();
    assert!(!can_create(&r));
    r.station_near = true;
    r.tool = "Mining pick".into();
    assert!(!can_create(&r));
    r.tool_have = true;
    assert!(can_create(&r));
    r.can = 0;
    assert!(!can_create(&r));
    assert_eq!(station_words("stone-forge"), "Stone forge");

    let mut c = CraftingFromServer {
        inspiration: 1,
        inspiration_max: 3,
        ..Default::default()
    };
    assert_eq!(inspiration_words(&c), "Inspiration 1 / 3");
    c.next_inspiration = 90.0;
    assert_eq!(inspiration_words(&c), "Inspiration 1 / 3, the next in 2 minutes");
    c.next_inspiration = 3700.0;
    assert_eq!(inspiration_words(&c), "Inspiration 1 / 3, the next in 1 hour");
}
