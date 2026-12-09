use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::screens::start::Start;
use crate::{App, Folders, Nav, Options, Screen, Shared};

/// A screen with a button that opens another screen, named for how deep it is.
struct Deeper(usize);

impl Screen for Deeper {
    fn title(&self) -> &str {
        ["first", "second", "third"][self.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        if ui.button("Deeper").clicked() {
            return Nav::open(Deeper(self.0 + 1));
        }
        Nav::Stay
    }
}

fn harness(app: App) -> Harness<'static, App> {
    Harness::new_ui_state(
        |ui, app: &mut App| {
            crate::theme::install(ui.ctx());
            app.ui(ui);
        },
        app,
    )
}

#[test]
fn screens_open_over_each_other_and_back_returns() {
    let mut harness = harness(App::new(
        Deeper(0),
        Shared::new(Folders::at("unused"), Options::default()),
    ));
    assert_eq!(harness.state().titles(), ["first"]);

    harness.get_by_label("Deeper").click();
    harness.run();
    harness.get_by_label("Deeper").click();
    harness.run();
    assert_eq!(harness.state().titles(), ["first", "second", "third"]);

    harness.get_by_label("‹ Back").click();
    harness.run();
    assert_eq!(harness.state().titles(), ["first", "second"]);
}

#[test]
fn escape_goes_back_but_never_past_the_first_screen() {
    let mut harness = harness(App::new(
        Deeper(0),
        Shared::new(Folders::at("unused"), Options::default()),
    ));
    assert!(harness.query_by_label("‹ Back").is_none());

    harness.get_by_label("Deeper").click();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().titles(), ["first"]);

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().titles(), ["first"]);
}

#[test]
fn quit_on_the_start_screen_closes_the_app() {
    let mut harness = harness(App::new(
        Start::default(),
        Shared::new(Folders::at("unused"), Options::default()),
    ));
    assert!(harness.query_by_label("WanderDelve").is_some());
    assert!(!harness.state().wants_quit());

    harness.get_by_label("Quit").click();
    harness.run();
    assert!(harness.state().wants_quit());
}
