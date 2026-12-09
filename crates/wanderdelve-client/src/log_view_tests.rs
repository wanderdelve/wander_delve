use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::log::Log;
use crate::log_view::place;

#[test]
fn the_log_sits_beside_the_bars_or_over_them_when_theres_no_room() {
    let view = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0));
    assert_eq!(place(view, 400.0, 700.0), (12.0, 784.0, 380.0));
    assert_eq!(place(view, 1000.0, 700.0), (12.0, 784.0, 440.0));
    assert_eq!(place(view, 200.0, 700.0), (12.0, 692.0, 220.0));
}

#[test]
fn clicking_a_tab_shows_its_lines_and_reads_them() {
    let mut log = Log::default();
    log.add("Bob says: hi", "say", "Bob");
    log.add("Ann: lfg", "zone", "Ann");
    let mut harness = Harness::new_ui_state(
        |ui, log: &mut Log| {
            crate::theme::install(ui.ctx());
            crate::log_view::show(ui, log, 300.0)
        },
        log,
    );
    harness.run();
    assert!(harness.query_by_label("Bob says: hi").is_some());
    assert!(harness.query_by_label("Zone •").is_some());
    harness.get_by_label("Zone •").click();
    harness.run();
    assert!(harness.query_by_label("Ann: lfg").is_some());
    assert!(harness.query_by_label("Bob says: hi").is_none());
    assert!(!harness.state().tabs[2].unread);
}
