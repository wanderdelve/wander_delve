//! The app's screens as a stack, drawn a frame at a time.

use egui::{Key, Margin};

use crate::screen::{Nav, Screen};
use crate::{Shared, theme};

/// The app: a stack of screens over what they share. The window calls [`App::ui`] each frame.
pub struct App {
    stack: Vec<Box<dyn Screen>>,
    shared: Shared,
    quit: bool,
}

impl App {
    /// An app showing `first`, which Back never leaves.
    pub fn new(first: impl Screen + 'static, shared: Shared) -> Self {
        App {
            stack: vec![Box::new(first)],
            shared,
            quit: false,
        }
    }

    /// Draws the top screen, and goes where it says. Escape is Back on every screen but the first.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // A screen asks for the world's view afresh each frame it shows it.
        self.shared.view = None;
        let can_go_back = self.stack.len() > 1;
        let screen = self.stack.last_mut().expect("the first screen stays");
        self.shared.audio.set_volumes(&self.shared.options.audio);
        crate::ui_scale::apply(ui.ctx(), screen.ui_share(&self.shared));

        let mut nav = Nav::Stay;
        if screen.has_header() {
            egui::Panel::top("header")
                .frame(
                    egui::Frame::new()
                        .fill(theme::BACKGROUND)
                        .inner_margin(Margin::symmetric(32, 14)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if can_go_back && ui.button("‹ Back").clicked() {
                            nav = Nav::Back;
                        }
                        ui.add_space(12.0);
                        ui.label(theme::heading(screen.title(), 26.0).extra_letter_spacing(2.0));
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(theme::body_frame())
            .show(ui, |ui| {
                let asked = screen.ui(ui, &mut self.shared);
                if !matches!(asked, Nav::Stay) {
                    nav = asked;
                }
            });
        if can_go_back
            && matches!(nav, Nav::Stay)
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            nav = Nav::Back;
        }
        self.go(nav, ui.ctx());
    }

    fn go(&mut self, nav: Nav, ctx: &egui::Context) {
        match nav {
            Nav::Stay => return,
            Nav::Open(screen) => self.stack.push(screen),
            Nav::Back => self.back_by(1),
            Nav::BackBy(n) => self.back_by(n),
            Nav::Quit => self.quit = true,
        }
        ctx.request_repaint();
    }

    /// Closes `n` screens, never the first, and tells the one left on top.
    fn back_by(&mut self, n: usize) {
        let n = n.min(self.stack.len() - 1);
        if n == 0 {
            return;
        }
        self.stack.truncate(self.stack.len() - n);
        if let Some(top) = self.stack.last_mut() {
            top.returned(&mut self.shared);
        }
    }

    /// Whether a screen asked to close the app.
    pub fn wants_quit(&self) -> bool {
        self.quit
    }

    /// The titles of the screens open, the first one first.
    pub fn titles(&self) -> Vec<&str> {
        self.stack.iter().map(|screen| screen.title()).collect()
    }

    /// What the screens share.
    pub fn shared(&self) -> &Shared {
        &self.shared
    }

    /// What the screens share, to change.
    pub fn shared_mut(&mut self) -> &mut Shared {
        &mut self.shared
    }
}
