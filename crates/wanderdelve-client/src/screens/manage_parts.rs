//! The pieces Manage draws the same way for a Game here and a remote one.

use egui::{RichText, Vec2};

use crate::theme;

/// What went wrong last, under what was tried, if anything did.
pub fn problem(ui: &mut egui::Ui, problem: &Option<String>) {
    if let Some(problem) = problem {
        ui.add_space(8.0);
        ui.label(theme::muted(problem));
    }
}

/// A Game in Manage's list: its name, and how it stands at the right, marked while it's picked.
pub fn game_button(ui: &mut egui::Ui, name: &str, summary: String, picked: bool) -> egui::Response {
    let mut text = RichText::new(name).size(16.0);
    if picked {
        text = text.color(theme::ACCENT);
    }
    let mut button = egui::Button::new(text)
        .right_text(theme::muted(summary))
        .min_size(Vec2::new(ui.available_width(), 48.0));
    if picked {
        button = button
            .fill(theme::SELECTED)
            .stroke(egui::Stroke::new(1.0, theme::ACCENT));
    }
    ui.add(button)
}

/// A package a Game pins, by its slug and version, its World's called so, with a newer version of
/// the World that's installed.
pub fn package(ui: &mut egui::Ui, pin: &wanderdelve_game::Pin, world: bool, newer: Option<&str>) {
    if !world {
        ui.label(format!("{} {}", pin.slug, pin.version));
        return;
    }
    ui.label(format!("World {} {}", pin.slug, pin.version));
    if let Some(newer) = newer {
        ui.label(RichText::new(format!("{newer} is installed")).color(theme::ACCENT));
    }
}
