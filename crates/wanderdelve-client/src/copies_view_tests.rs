use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use wanderdelve_protocol::messages::{ClientMessage, CopiesFromServer, ServerMessage, ShownCopy};

use crate::copies_view::{CopiesWindow, left_for};

type State = (CopiesWindow, f64, Vec<ClientMessage>);

fn harness(window: CopiesWindow) -> Harness<'static, State> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(600.0, 500.0))
        .build_ui_state(
            |ui, (window, now, sent): &mut State| {
                crate::theme::install(ui.ctx());
                sent.extend(window.show(ui.ctx(), *now));
            },
            (window, 100.0, Vec::new()),
        );
    harness.run();
    harness
}

fn copy(dungeon: &str, occupied: bool, expires: f64, resettable: bool) -> ShownCopy {
    ShownCopy {
        dungeon: dungeon.into(),
        name: format!("The {dungeon}"),
        occupied,
        expires,
        resettable,
    }
}

#[test]
fn a_timer_says_hours_and_minutes_left() {
    assert_eq!(left_for(30.0), "under a minute");
    assert_eq!(left_for(12.0 * 60.0 + 5.0), "12 min");
    assert_eq!(left_for(3.0 * 3600.0), "3 h");
    assert_eq!(left_for(2.0 * 3600.0 + 5.0 * 60.0), "2 h 5 min");
}

#[test]
fn the_window_asks_as_it_opens_and_lists_copies_counting_down_with_reset_where_it_can() {
    let mut window = CopiesWindow::default();
    assert!(matches!(window.toggle(), Some(ClientMessage::Copies(_))));
    let mut h = harness(window);
    assert!(h.query_by_label("Asking…").is_some());
    let told = ServerMessage::Copies(CopiesFromServer {
        copies: vec![
            copy("cellar", false, 3.0 * 3600.0, true),
            copy("crypt", true, 0.0, true),
            copy("vault", false, 600.0, false),
        ],
    });
    h.state_mut().0.hear(&told, 100.0);
    h.state_mut().1 = 100.0 + 125.0;
    h.run();
    assert!(h.query_by_label("Expires in 2 h 57 min").is_some());
    assert!(h.query_by_label("Someone's in it").is_some());
    assert!(h.query_by_label("Expires in 7 min").is_some());
    let resets: Vec<_> = h.query_all_by_label("Reset").collect();
    assert_eq!(resets.len(), 2, "none by the vault, which can't be");
    assert!(resets[1].accesskit_node().is_disabled(), "someone's in the crypt");
    resets[0].click();
    h.run();
    let sent = &h.state().2;
    assert!(
        matches!(sent.last(), Some(ClientMessage::ResetCopy(m)) if m.dungeon == "cellar"),
        "{sent:?}"
    );
}

#[test]
fn with_no_copies_it_says_how_one_is_made() {
    let mut window = CopiesWindow::default();
    window.toggle();
    window.hear(&ServerMessage::Copies(CopiesFromServer { copies: vec![] }), 0.0);
    let h = harness(window);
    assert!(
        h.query_by_label_contains("You have no copies of dungeons")
            .is_some()
    );
}
