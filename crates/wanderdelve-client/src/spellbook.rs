//! The spellbook: a window of every ability you know, Attack first, each a tile like a slot's with
//! its name and level beside it, for reading their tooltips and dragging them onto your bars.

use egui::{Align2, Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, vec2};

use crate::hud::{Book, initials};
use crate::scene::Scene;

/// An ability as the spellbook lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub letters: String,
    /// The level it's learned at, 0 for Attack.
    pub level: i64,
}

/// What you know, as the spellbook lists it: Attack, then your class's abilities and your
/// origin's, in the order your level reached them.
pub fn entries(scene: &Scene, book: &Book) -> Vec<Entry> {
    let Some(you) = scene.you.as_ref() else {
        return Vec::new();
    };
    let known = book
        .class(&you.class)
        .map(|c| crate::bars::known(c, you.level, &scene.build, scene.learned.as_ref()))
        .unwrap_or_default();
    std::iter::once(crate::bars::ATTACK)
        .chain(known)
        .map(|id| {
            let (name, _) = book.ability(&you.class, id);
            let level = book
                .class(&you.class)
                .and_then(|c| c.ability(id))
                .map_or(0, |a| a.level);
            Entry {
                id: id.to_string(),
                letters: initials(&name),
                name,
                level,
            }
        })
        .collect()
}

const TILE_PX: f32 = 40.0;

/// The spellbook window, and the ability under the pointer in it, for its tooltip.
#[derive(Debug, Clone, Default)]
pub struct Spellbook {
    pub open: bool,
    pub hovered: Option<String>,
    /// The ability you started dragging out of it this frame, to put on a slot.
    pub picked: Option<String>,
}

impl Spellbook {
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Shows it, if it's open.
    pub fn show(&mut self, ctx: &egui::Context, scene: &Scene, book: &Book) {
        self.hovered = None;
        if !self.open {
            return;
        }
        let list = entries(scene, book);
        let mut open = true;
        egui::Window::new("Spellbook")
            .open(&mut open)
            .default_size([420.0, 360.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("spellbook")
                        .num_columns(2)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            for (k, e) in list.iter().enumerate() {
                                let tile = self.tile(ui, e);
                                if tile.hovered() {
                                    self.hovered = Some(e.id.clone());
                                }
                                if tile.drag_started() {
                                    self.picked = Some(e.id.clone());
                                }
                                if k % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                });
            });
        self.open = open;
    }

    /// One ability's tile and name, dragged to put it on a slot.
    fn tile(&mut self, ui: &mut egui::Ui, e: &Entry) -> egui::Response {
        ui.horizontal(|ui| {
            let (rect, response) = ui.allocate_exact_size(vec2(TILE_PX, TILE_PX), Sense::drag());
            let painter = ui.painter();
            painter.rect_filled(
                rect,
                CornerRadius::same(4),
                Color32::from_rgba_premultiplied(17, 15, 20, 217),
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                &e.letters,
                FontId::proportional(14.0),
                Color32::from_gray(0xee),
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_gray(89)),
                StrokeKind::Inside,
            );
            ui.vertical(|ui| {
                ui.set_width(130.0);
                ui.label(&e.name);
                if e.level > 0 {
                    ui.label(crate::theme::muted(format!("Level {}", e.level)));
                }
            });
            response.on_hover_cursor(egui::CursorIcon::Grab)
        })
        .inner
    }
}
