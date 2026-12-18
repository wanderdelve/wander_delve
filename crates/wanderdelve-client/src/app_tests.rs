use egui_kittest::kittest::Queryable;

use crate::screens::start::Start;
use crate::testing::{fileless, harness};
use crate::{App, Nav, Screen, Shared};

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

#[test]
fn screens_open_over_each_other_and_back_returns() {
    let mut harness = harness(App::new(Deeper(0), fileless()));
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
    let mut harness = harness(App::new(Deeper(0), fileless()));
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
    let mut harness = harness(App::new(Start::default(), fileless()));
    assert!(harness.query_by_label("WanderDelve").is_some());
    assert!(!harness.state().wants_quit());

    harness.get_by_label("Quit").click();
    harness.run();
    assert!(harness.state().wants_quit());
}

/// A screen that fills the window, keeping where it was given to draw.
struct Filling(std::rc::Rc<std::cell::Cell<Option<egui::Rect>>>);

impl Screen for Filling {
    fn title(&self) -> &str {
        "filling"
    }

    fn has_header(&self) -> bool {
        false
    }

    fn fills_window(&self) -> bool {
        true
    }

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        self.0.set(Some(ui.max_rect()));
        Nav::Stay
    }
}

#[test]
fn a_screen_that_fills_the_window_has_no_margin() {
    let drawn = std::rc::Rc::new(std::cell::Cell::new(None));
    let mut app = App::new(Filling(drawn.clone()), fileless());
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 400.0),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        app.ui(ui);
    });
    out.textures_delta.clear();
    assert_eq!(drawn.get(), Some(ctx.content_rect()));
}

/// A screen keeping where the touch controls' corner is.
struct Corner(std::rc::Rc<std::cell::Cell<Option<egui::Pos2>>>);

impl Screen for Corner {
    fn title(&self) -> &str {
        "corner"
    }

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        self.0.set(Some(crate::touch::Layout::in_window(ui.ctx()).corner));
        Nav::Stay
    }
}

#[test]
fn the_controls_keep_clear_of_the_screen_s_cutouts() {
    let corner = std::rc::Rc::new(std::cell::Cell::new(None));
    let mut shared = fileless();
    shared.cutouts = vec![[740.0, 0.0, 800.0, 60.0]];
    let mut app = App::new(Corner(corner.clone()), shared);
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 400.0),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| app.ui(ui));
    out.textures_delta.clear();
    let at = corner.get().expect("it drew");
    assert!(at.x < 800.0, "the corner moved left of the cutout: {at:?}");
}
