//! The marker menu (#715): a grid of every mark to put over a target, the numbers first, then the
//! attack order for a party's leader or a player alone, then the symbols, with clearing the
//! target's mark and clearing them all. A click or tap on the target frame's mark badge, the
//! unit menu's Mark, or the marker menu key opens it.

use egui::{Color32, CornerRadius, Sense, Stroke, StrokeKind, vec2};

use crate::target_marks::{ATTACK, MARKS};

/// What a pick from it asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// Puts this mark over the target.
    Set(String),
    /// Clears the target's mark.
    Clear,
    /// Clears every mark.
    ClearAll,
}

/// The menu open on a target: whom, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerMenu {
    pub target: i64,
    pub at: egui::Pos2,
}

/// The marks it offers: all but the attack order, which only a `leader` gets.
pub fn offered(leader: bool) -> Vec<&'static str> {
    MARKS
        .iter()
        .map(|m| m.0)
        .filter(|m| leader || *m != ATTACK)
        .collect()
}

/// How big each mark's button is, and how many go in a row.
const CELL: f32 = 40.0;
const PER_ROW: usize = 5;

impl MarkerMenu {
    /// Draws it, showing which mark the target has now. Gives what's picked, and whether it's
    /// still open: a pick or a touch outside shuts it.
    pub fn show(&self, ctx: &egui::Context, leader: bool, now: Option<&str>) -> (Option<Pick>, bool) {
        let mut picked = None;
        let shown = egui::Area::new(egui::Id::unique("marker menu"))
            .fixed_pos(self.at)
            .order(egui::Order::Foreground)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(egui::RichText::new("Mark").strong());
                    for row in offered(leader).chunks(PER_ROW) {
                        ui.horizontal(|ui| {
                            for id in row {
                                if mark_button(ui, id, now == Some(*id)) {
                                    picked = Some(Pick::Set(id.to_string()));
                                }
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        let size = vec2(CELL * 2.5, 32.0);
                        if ui.add(egui::Button::new("Clear").min_size(size)).clicked() {
                            picked = Some(Pick::Clear);
                        }
                        if ui.add(egui::Button::new("Clear all").min_size(size)).clicked() {
                            picked = Some(Pick::ClearAll);
                        }
                    });
                });
            });
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|at| !shown.response.rect.contains(at))
        });
        (picked.clone(), picked.is_none() && !outside)
    }
}

/// A mark's button, ringed while it's the target's: whether it was clicked.
fn mark_button(ui: &mut egui::Ui, id: &str, current: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
    let name = crate::target_marks::name_of(id).unwrap_or(id);
    let response = response.on_hover_text(name);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let painter = ui.painter();
    let fill = if response.hovered() {
        Color32::from_white_alpha(30)
    } else {
        Color32::from_black_alpha(60)
    };
    painter.rect_filled(rect, CornerRadius::same(4), fill);
    if current {
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(2.0, Color32::from_rgb(0xff, 0xd2, 0x4a)),
            StrokeKind::Inside,
        );
    }
    crate::target_marks::paint(painter, rect.center(), CELL * 0.32, id);
    response.clicked()
}

#[cfg(test)]
#[path = "marker_menu_tests.rs"]
mod tests;
