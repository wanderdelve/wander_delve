use wanderdelve_protocol::messages::{
    AppearFromServer, Character, MovedFromServer, PickClassFromServer, ServerMessage, SnapshotFromServer,
    VanishFromServer, WelcomeFromServer,
};

use crate::scene::Scene;

fn named(id: i64, name: &str) -> Character {
    Character {
        id,
        name: name.into(),
        ..Default::default()
    }
}

fn welcomed() -> Scene {
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::PickClass(PickClassFromServer {
        classes: vec!["warrior".into()],
    }));
    assert_eq!(scene.classes, ["warrior"]);
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: named(1, "Ada"),
        ..Default::default()
    }));
    scene
}

#[test]
fn a_welcome_is_you_and_ends_picking_a_class() {
    let scene = welcomed();
    assert_eq!(scene.you, Some(named(1, "Ada")));
    assert!(scene.classes.is_empty());
}

#[test]
fn others_come_move_and_go_and_you_are_never_among_them() {
    let mut scene = welcomed();
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![named(1, "Ada"), named(2, "Bob")],
    }));
    assert_eq!(scene.near.keys().collect::<Vec<_>>(), [&2]);
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(3, "Cy"),
    }));
    scene.hear(&ServerMessage::Appear(AppearFromServer {
        character: named(1, "Ada"),
    }));
    assert_eq!(scene.near.keys().collect::<Vec<_>>(), [&2, &3]);

    for id in [1, 3] {
        scene.hear(&ServerMessage::Moved(MovedFromServer {
            id,
            at: [1.0, 2.0, 3.0],
            yaw: 0.5,
            ..Default::default()
        }));
    }
    assert_eq!(scene.you.as_ref().unwrap().at, [1.0, 2.0, 3.0]);
    assert_eq!(scene.near[&3].yaw, 0.5);

    scene.hear(&ServerMessage::Vanish(VanishFromServer { id: 2 }));
    assert_eq!(scene.near.keys().collect::<Vec<_>>(), [&3]);
}
