//! What Build's list and a package's page share: tiles in a grid, and what kinds of things are
//! called.

use egui::{CornerRadius, Frame, Margin, Role, Sense, Stroke, UiBuilder, Vec2, WidgetInfo};
use wanderdelve_source::manifest::{Holds, WORLD};

use crate::theme;

/// Words in the red problems show in.
pub(super) fn red(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).color(egui::Color32::from_rgb(230, 90, 80))
}

/// A kind of thing's name as people read it: `cave-themes` as Cave themes.
pub(super) fn kind_name(kind: &str) -> String {
    match kind {
        WORLD => return "World".to_string(),
        "npcs" => return "NPCs".to_string(),
        _ => {}
    }
    let words = kind.replace(['-', '_'], " ");
    let mut letters = words.chars();
    letters
        .next()
        .map(|c| c.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The kinds of things a package holds, each named once: that it's a World, then its Lands, then
/// the rest in order.
pub(super) fn kinds(holds: &Holds) -> Vec<String> {
    let mut out = Vec::new();
    if holds.records.iter().any(|k| k == WORLD) {
        out.push(kind_name(WORLD));
    }
    match holds.lands.len() {
        0 => {}
        1 => out.push("1 Land".to_string()),
        n => out.push(format!("{n} Lands")),
    }
    let mut rest: Vec<String> = holds
        .records
        .iter()
        .filter(|k| *k != WORLD)
        .chain(&holds.assets)
        .map(|k| kind_name(k))
        .collect();
    rest.sort();
    rest.dedup();
    out.extend(rest);
    out
}

/// How narrow a tile gets before a row holds one fewer.
const TILE_LEAST: f32 = 260.0;
/// The most chips a tile shows before it counts the rest.
const MOST_CHIPS: usize = 4;

/// Draws `items` in rows of tiles as wide as the space allows, `draw` drawing each given how wide.
pub(super) fn tiles<T>(ui: &mut egui::Ui, items: &[T], mut draw: impl FnMut(&mut egui::Ui, f32, &T)) {
    let gap = ui.spacing().item_spacing.x;
    let across = (((ui.available_width() + gap) / (TILE_LEAST + gap)) as usize).clamp(1, 4);
    let width = (ui.available_width() - gap * (across - 1) as f32) / across as f32;
    for row in items.chunks(across) {
        ui.horizontal_top(|ui| {
            for item in row {
                draw(ui, width, item);
            }
        });
    }
}

/// A tile to click: a title with a few words beside it, and what's in it as chips or as a line.
#[derive(Default)]
pub(super) struct Tile {
    pub title: String,
    pub about: String,
    pub chips: Vec<String>,
    pub line: String,
}

impl Tile {
    /// Draws it `size` big, with `more` at its foot, lit under the pointer if it `opens`
    /// something.
    pub fn show(
        self,
        ui: &mut egui::Ui,
        size: Vec2,
        opens: bool,
        more: impl FnOnce(&mut egui::Ui),
    ) -> egui::Response {
        let sense = if opens { Sense::click() } else { Sense::hover() };
        let builder = UiBuilder::new()
            .id_salt(&self.title)
            .max_rect(egui::Rect::from_min_size(ui.cursor().min, size))
            .layout(egui::Layout::top_down(egui::Align::Min))
            .sense(sense);
        let title = self.title.clone();
        let shown = ui.scope_builder(builder, |ui| {
            let over = opens && (ui.response().hovered() || ui.response().has_focus());
            let (fill, edge) = match over {
                true => (theme::PANEL_HOVER, theme::ACCENT),
                false => (theme::PANEL, theme::BORDER),
            };
            Frame::new()
                .fill(fill)
                .stroke(Stroke::new(1.0, edge))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.style_mut().interaction.selectable_labels = false;
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.spacing_mut().interact_size.y = 22.0;
                    self.inside(ui, more);
                });
        });
        let response = shown.response;
        response.widget_info(|| WidgetInfo::labeled(Role::Button, opens, &title));
        response
    }

    fn inside(self, ui: &mut egui::Ui, more: impl FnOnce(&mut egui::Ui)) {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(theme::strong(self.title).size(17.0)).truncate());
            if !self.about.is_empty() {
                ui.label(theme::muted(self.about));
            }
        });
        if !self.line.is_empty() {
            ui.label(theme::muted(self.line));
        }
        if !self.chips.is_empty() {
            let extra = self.chips.len().saturating_sub(MOST_CHIPS);
            let mut names = self.chips;
            names.truncate(MOST_CHIPS);
            if extra > 0 {
                names.push(format!("and {extra} more"));
            }
            ui.add(egui::Label::new(theme::muted(names.join(" · ")).size(13.0)).truncate());
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
            more(ui);
        });
    }
}
