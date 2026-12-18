//! The Grid spots window, opened by the Spots button under the party grid: for each of the seven
//! spots round a cell, the status of yours it shows, its colour, and a dot or its seconds left.

use egui::{Color32, RichText};
use wanderdelve_protocol::messages::{ClientMessage, GridSpotsFromClient};

use crate::grid_spots::{SPOTS, parse_color, spot_statuses, status_color, with_spot};
use crate::hud::Book;
use crate::phone_windows::{OnPhone, Side};
use crate::scene::Scene;
use crate::theme;

/// Whether the window's open.
#[derive(Debug, Clone, Default)]
pub struct SpotsWindow {
    pub open: bool,
}

impl SpotsWindow {
    /// Draws the window while it's open. A change sets your spots in `scene` at once and gives
    /// the message that asks the server to keep them.
    pub fn show(&mut self, ctx: &egui::Context, scene: &mut Scene, book: &Book) -> Option<ClientMessage> {
        if !self.open {
            return None;
        }
        let class = scene.you.as_ref().and_then(|y| book.class(&y.class));
        let shown = class.map(spot_statuses).unwrap_or_default();
        let mut changed = None;
        let mut open = self.open;
        egui::Window::new("Grid spots")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                if shown.is_empty() {
                    ui.label(
                        RichText::new("Your class puts no statuses on others to show.").color(theme::MUTED),
                    );
                    return;
                }
                ui.label(
                    RichText::new(
                        "What the party grid shows round each cell, of the statuses you put on them. \
                         The top left shows what you can cure.",
                    )
                    .color(theme::MUTED),
                );
                egui::Grid::new("grid spots").num_columns(4).show(ui, |ui| {
                    for (spot, label) in SPOTS {
                        let kept = scene.grid_spots.iter().find(|s| s.spot == spot);
                        let mut status = kept.map_or(String::new(), |k| k.status.clone());
                        let own = shown
                            .iter()
                            .find(|(id, _)| *id == status)
                            .map(|(_, name)| status_color(name));
                        let mut color = kept
                            .and_then(|k| parse_color(&k.color))
                            .or(own)
                            .unwrap_or(Color32::WHITE);
                        let mut number = kept.is_some_and(|k| k.show == "number");
                        let before = (status.clone(), color, number);
                        let named = ui.label(label);
                        let name = shown
                            .iter()
                            .find(|(id, _)| *id == status)
                            .map_or("none", |(_, n)| n.as_str());
                        egui::ComboBox::from_id_salt(("spot status", spot))
                            .selected_text(name)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut status, String::new(), "none");
                                for (id, name) in &shown {
                                    ui.selectable_value(&mut status, id.clone(), name);
                                }
                            })
                            .response
                            .labelled_by(named.id);
                        ui.add_enabled_ui(kept.is_some(), |ui| {
                            ui.color_edit_button_srgba(&mut color).on_hover_text("Its colour");
                        });
                        ui.add_enabled_ui(kept.is_some(), |ui| {
                            ui.checkbox(&mut number, "Seconds left")
                                .on_hover_text("Its seconds left, rather than a dot while it's on them");
                        });
                        ui.end_row();
                        if (status.clone(), color, number) != before {
                            // A new status takes its own colour.
                            let color = (status == before.0).then_some(color);
                            let show = if number { "number" } else { "dot" };
                            changed = Some(with_spot(&scene.grid_spots, spot, &status, color, show, &shown));
                        }
                    }
                });
            });
        self.open = open;
        let spots = changed?;
        scene.grid_spots = spots.clone();
        Some(ClientMessage::GridSpots(GridSpotsFromClient { spots }))
    }
}
