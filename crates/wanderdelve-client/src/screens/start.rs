//! The first screen.

use crate::screen::{Nav, Screen};
use crate::screens::options::OptionsScreen;
use crate::screens::play::PlayScreen;
use crate::{Shared, theme};

/// The first screen: the game's name, and the way out.
#[derive(Debug, Default)]
pub struct Start;

impl Screen for Start {
    fn title(&self) -> &str {
        "WanderDelve"
    }

    fn has_header(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        let mut nav = Nav::Stay;
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.3);
            ui.label(theme::heading("WanderDelve", 72.0).extra_letter_spacing(6.0));
            ui.add_space(24.0);
            if ui.button("Play").clicked() {
                nav = Nav::open(PlayScreen::default());
            }
            if ui.button("Options").clicked() {
                nav = Nav::open(OptionsScreen::default());
            }
            if ui.button("Quit").clicked() {
                nav = Nav::Quit;
            }
        });
        nav
    }
}
