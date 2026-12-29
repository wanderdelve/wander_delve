use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{ServerMessage, TavernFromServer, TavernHireling};

use crate::tavern_view::{TavernWindow, about};

fn hireling(place: i64, role: &str, name: &str) -> TavernHireling {
    TavernHireling {
        place,
        role: role.into(),
        name: name.into(),
        origin: "Human".into(),
        class: "Warrior".into(),
        specialization: "Protector".into(),
    }
}

fn harness(window: TavernWindow) -> Harness<'static, TavernWindow> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(600.0, 600.0))
        .build_ui_state(
            |ui, window: &mut TavernWindow| {
                crate::theme::install(ui.ctx());
                window.show(ui.ctx());
            },
            window,
        );
    harness.run();
    harness
}

fn roster(hirelings: Vec<TavernHireling>) -> ServerMessage {
    ServerMessage::Tavern(TavernFromServer {
        npc: -5,
        name: "Mara".into(),
        hirelings,
    })
}

#[test]
fn a_hireling_is_its_origin_specialization_and_class() {
    assert_eq!(about(&hireling(0, "tank", "Bram")), "Human Protector Warrior");
    let bare = TavernHireling {
        class: "Warrior".into(),
        ..TavernHireling::default()
    };
    assert_eq!(about(&bare), "Warrior");
}

#[test]
fn a_tavern_opens_on_its_roster_by_role() {
    let mut window = TavernWindow::default();
    window.hear(&roster(vec![
        hireling(0, "tank", "Bram Hale"),
        hireling(4, "damage", "Wren Marsh"),
    ]));
    assert!(window.open);
    let h = harness(window);
    assert!(h.query_by_label("Hirelings at Mara's").is_some());
    for label in ["Tanks", "Damage", "Bram Hale", "Wren Marsh"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    assert!(
        h.query_by_label("Healers").is_none(),
        "a role with no one isn't headed"
    );
    assert_eq!(h.query_all_by_label("Human Protector Warrior").count(), 2);
}

#[test]
fn a_tavern_with_no_one_says_so_and_a_welcome_closes_it() {
    let mut window = TavernWindow::default();
    window.hear(&roster(vec![]));
    let h = harness(window);
    assert!(h.query_by_label("No one's looking for work here.").is_some());
    let mut window = TavernWindow::default();
    window.hear(&roster(vec![]));
    window.hear(&ServerMessage::Welcome(Default::default()));
    assert!(!window.open);
}
