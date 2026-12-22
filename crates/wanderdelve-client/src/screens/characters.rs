//! Your characters in a world, as Play and a server you've joined list them: one button each, and
//! Enter to play the one picked.

use egui::Vec2;

use crate::theme;
use crate::worlds::{CharacterEntry, WorldDetails};

/// A button for each character, the one picked lit, which picks the one clicked.
pub fn pick(
    ui: &mut egui::Ui,
    characters: &[CharacterEntry],
    details: &WorldDetails,
    picked: &mut Option<i64>,
) {
    if characters.is_empty() {
        ui.label(theme::muted("You have no characters here yet."));
        return;
    }
    for character in characters {
        let mut button = egui::Button::new(theme::strong(details.describe(character)).size(16.0))
            .min_size(Vec2::new(ui.available_width().min(640.0), 44.0));
        if *picked == Some(character.id) {
            button = button
                .fill(theme::SELECTED)
                .stroke(egui::Stroke::new(1.0, theme::ACCENT));
        }
        if ui.add(button).clicked() {
            *picked = Some(character.id);
        }
    }
}

/// Which of `characters` to have picked to begin with: the one you `last` played, or else the
/// first.
pub fn preselect(characters: &[CharacterEntry], last: Option<i64>) -> Option<i64> {
    let last = last.filter(|&id| characters.iter().any(|c| c.id == id));
    last.or_else(|| characters.first().map(|c| c.id))
}

/// The Enter button, which gives the character picked once it's clicked.
pub fn enter(ui: &mut egui::Ui, characters: &[CharacterEntry], picked: Option<i64>) -> Option<i64> {
    let Some(character) = characters.iter().find(|c| Some(c.id) == picked) else {
        theme::primary_button(ui, "Enter", false).on_disabled_hover_text("Pick a character.");
        return None;
    };
    theme::primary_button(ui, "Enter", true)
        .clicked()
        .then_some(character.id)
}
