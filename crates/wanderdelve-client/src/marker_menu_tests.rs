use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{MarkerMenu, Pick, offered};

#[test]
fn only_a_leader_is_offered_the_attack_order() {
    assert!(offered(true).contains(&"attack"));
    assert!(!offered(false).contains(&"attack"));
    assert_eq!(offered(false).len(), 15);
    assert_eq!(offered(true)[..3], ["1", "2", "3"]);
}

fn picked(leader: bool, label: &str) -> Vec<(Option<Pick>, bool)> {
    let menu = MarkerMenu {
        target: -9,
        at: egui::pos2(40.0, 40.0),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(600.0, 500.0))
        .build_ui_state(
            move |ui, got: &mut Vec<(Option<Pick>, bool)>| {
                crate::theme::install(ui.ctx());
                got.push(menu.show(ui.ctx(), leader, Some("2")));
            },
            Vec::new(),
        );
    h.run();
    h.get_by_label(label).click();
    h.run();
    h.state().clone()
}

#[test]
fn a_mark_picked_shuts_the_menu() {
    let got = picked(true, "Skull");
    assert!(got.contains(&(Some(Pick::Set("skull".into())), false)));
    assert!(got.contains(&(None, true)), "it stays open till then");
    let got = picked(true, "Attack");
    assert!(got.contains(&(Some(Pick::Set("attack".into())), false)));
}

#[test]
fn clearing_one_or_all_is_picked_from_it() {
    assert!(picked(false, "Clear").contains(&(Some(Pick::Clear), false)));
    assert!(picked(false, "Clear all").contains(&(Some(Pick::ClearAll), false)));
}
