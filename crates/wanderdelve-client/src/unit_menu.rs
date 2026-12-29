//! The menu a held touch on a unit's frame opens on a phone, as the old client's `unitMenu.js`
//! has it: for a player, inspecting, whispering, inviting, adding as an ally and ignoring them,
//! and for anyone, making them your focus or letting it go, and marking them.

use crate::log_view::LineAsk;

/// What an entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Ask(LineAsk),
    /// Makes them your focus, or lets your focus go if they're it.
    Focus,
    /// Opens the marker menu on them.
    Mark,
}

/// The menu open on a unit: who, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitMenu {
    pub id: i64,
    pub name: String,
    pub at: egui::Pos2,
}

/// A unit's entries: a `player`'s asks, then focus, as Set or Clear by whether they're `focused`,
/// then marking them.
pub fn entries(player: bool, focused: bool) -> Vec<(&'static str, Pick)> {
    let asks = LineAsk::ALL
        .iter()
        .filter(|_| player)
        .map(|a| (a.label(), Pick::Ask(*a)));
    let focus = if focused { "Clear focus" } else { "Set focus" };
    asks.chain([(focus, Pick::Focus), ("Mark", Pick::Mark)]).collect()
}

impl UnitMenu {
    /// Draws it, `entries` under the unit's name. Gives the entry picked, and whether it's still
    /// open: an entry or a touch outside shuts it.
    pub fn show(&self, ctx: &egui::Context, entries: &[(&'static str, Pick)]) -> (Option<Pick>, bool) {
        let mut picked = None;
        let shown = egui::Area::new(egui::Id::unique("unit menu"))
            .fixed_pos(self.at)
            .order(egui::Order::Foreground)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(egui::RichText::new(&self.name).strong());
                    for (label, pick) in entries {
                        let size = egui::vec2(150.0, 36.0);
                        if ui.add(egui::Button::new(*label).min_size(size)).clicked() {
                            picked = Some(*pick);
                        }
                    }
                });
            });
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|at| !shown.response.rect.contains(at))
        });
        (picked, picked.is_none() && !outside)
    }
}

#[cfg(test)]
#[path = "unit_menu_tests.rs"]
mod tests;
