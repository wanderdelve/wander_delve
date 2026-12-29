use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{Pick, UnitMenu, entries};
use crate::log_view::LineAsk;

#[test]
fn a_player_can_be_asked_focused_and_marked_and_a_mob_only_focused_and_marked() {
    let labels = |e: Vec<(&'static str, Pick)>| e.into_iter().map(|(l, _)| l).collect::<Vec<_>>();
    assert_eq!(
        labels(entries(true, false)),
        [
            "Inspect",
            "Whisper",
            "Invite to party",
            "Add as ally",
            "Ignore",
            "Set focus",
            "Mark"
        ]
    );
    assert_eq!(labels(entries(false, true)), ["Clear focus", "Mark"]);
}

#[test]
fn an_entry_picked_shuts_the_menu() {
    let menu = UnitMenu {
        id: 2,
        name: "Bob".into(),
        at: egui::pos2(40.0, 40.0),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(600.0, 400.0))
        .build_ui_state(
            move |ui, got: &mut Vec<(Option<Pick>, bool)>| {
                crate::theme::install(ui.ctx());
                got.push(menu.show(ui.ctx(), &entries(true, false)));
            },
            Vec::new(),
        );
    h.run();
    h.get_by_label("Bob");
    h.get_by_label("Whisper").click();
    h.run();
    assert!(h.state().contains(&(Some(Pick::Ask(LineAsk::Whisper)), false)));
}
