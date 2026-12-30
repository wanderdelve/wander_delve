use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    ClientMessage, HireFromClient, PartyFromServer, PartyMember, ServerMessage, TavernFromServer,
    TavernHireling,
};

use wanderdelve_rules::combat::SPEC_LEVEL;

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

/// The window, the party you, 1, are in, your level, and what you've asked.
struct Shown {
    window: TavernWindow,
    party: Option<PartyFromServer>,
    level: i64,
    asked: Vec<ClientMessage>,
}

fn harness(window: TavernWindow) -> Harness<'static, Shown> {
    in_party(window, None)
}

fn in_party(window: TavernWindow, party: Option<PartyFromServer>) -> Harness<'static, Shown> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(600.0, 600.0))
        .build_ui_state(
            |ui, s: &mut Shown| {
                crate::theme::install(ui.ctx());
                s.asked
                    .extend(s.window.show(ui.ctx(), s.party.as_ref(), 1, s.level));
            },
            Shown {
                window,
                party,
                level: SPEC_LEVEL,
                asked: Vec::new(),
            },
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

#[test]
fn you_hire_from_the_tavern_unless_someone_else_leads_your_party() {
    let mut window = TavernWindow::default();
    window.hear(&roster(vec![hireling(4, "damage", "Wren Marsh")]));
    let mut h = harness(window);
    h.get_by_label("Hire").click();
    h.run();
    assert_eq!(
        h.state().asked,
        [ClientMessage::Hire(HireFromClient { npc: -5, place: 4 })]
    );

    let mut window = TavernWindow::default();
    window.hear(&roster(vec![hireling(4, "damage", "Wren Marsh")]));
    let party = PartyFromServer {
        leader: 2,
        members: vec![
            PartyMember {
                id: 1,
                ..PartyMember::default()
            },
            PartyMember {
                id: 2,
                ..PartyMember::default()
            },
        ],
        ..PartyFromServer::default()
    };
    let mut h = in_party(window, Some(party));
    h.get_by_label("Hire").click();
    h.run();
    assert!(h.state().asked.is_empty(), "only the leader hires");
}

#[test]
fn no_one_hires_below_the_level_specializations_open() {
    let mut window = TavernWindow::default();
    window.hear(&roster(vec![hireling(4, "damage", "Wren Marsh")]));
    let mut h = harness(window);
    h.state_mut().level = SPEC_LEVEL - 1;
    h.run();
    h.get_by_label("Hire").click();
    h.run();
    assert!(h.state().asked.is_empty(), "hired too early");
}
