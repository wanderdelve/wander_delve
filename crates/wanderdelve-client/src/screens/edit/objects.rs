//! The editor's Object tool on the screen: the strip of kinds used last, the library of every
//! kind by collection, the size and turn it places at, the ghost under the pointer, and a click
//! placing one.

use std::sync::Arc;

use egui::{Key, Modifiers};
use wanderdelve_edit::growing::Objects;
use wanderdelve_source::placements::Placement;

use super::EditScreen;
use super::overlay::{strip, turn_keys};
use super::tool_panel::{next_row, slider};
use crate::Shared;
use crate::editor::brush::Tool;
use crate::editor::object_tool::SIZES;
use crate::editor::snap::{self, size_name};
use crate::thumbnails::Wanted;

/// How big the strip's thumbnails are, and the library's, points.
const STRIP_PX: f32 = 56.0;
const LIBRARY_PX: f32 = 72.0;

/// A button for a kind named `name`: its thumbnail `px` points square once it's drawn, its name
/// till then, named for it either way.
pub(in crate::screens) fn kind_button(
    ui: &mut egui::Ui,
    thumb: Option<egui::TextureId>,
    name: &str,
    px: f32,
    chosen: bool,
) -> egui::Response {
    let button = match thumb {
        Some(id) => {
            let image = egui::Image::new(egui::load::SizedTexture::new(id, egui::vec2(px, px)));
            egui::Button::image(image).selected(chosen)
        }
        None => egui::Button::selectable(chosen, name).min_size(egui::vec2(px, px)),
    };
    let shown = name.to_string();
    let response = ui.add(button).on_hover_text(name);
    response.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &shown));
    response
}

impl EditScreen {
    /// The objects the packages have, read the first time they're asked for.
    fn placeable(&mut self) -> Option<Arc<Objects>> {
        if self.objects.is_none() {
            self.objects = self.editing.as_mut()?.objects().ok();
        }
        self.objects.clone()
    }

    /// Kind `kind`'s thumbnail, once the window's drawn it.
    fn thumb(&self, shared: &mut Shared, objects: &Objects, kind: &str) -> Option<egui::TextureId> {
        let catalogue = self.catalogue.as_ref()?;
        shared.thumbnails.get(Wanted {
            kind: kind.to_string(),
            catalogue: catalogue.clone(),
            height: objects.height(kind).max(1.0),
            reach: objects.reach(kind, 1.0).unwrap_or(1.0).max(0.5),
        })
    }

    /// The strip of kinds used last, along the top of the view, whose rectangle is `view`.
    pub(super) fn object_strip(&mut self, ctx: &egui::Context, shared: &mut Shared, view: egui::Rect) {
        if self.brush.tool != Tool::Object {
            return;
        }
        let Some(objects) = self.placeable() else {
            return;
        };
        let armed_set = self.object.kind.as_deref().map(|k| match objects.variants(k) {
            [] => vec![k.to_string()],
            set => set.to_vec(),
        });
        strip(ctx, "recent objects", view, self.object.recent.is_empty(), |ui| {
            for kind in self.object.recent.clone() {
                let lit = armed_set.as_ref().is_some_and(|set| set.contains(&kind));
                let name = objects.name(&kind).to_string();
                let thumb = self.thumb(shared, &objects, &kind);
                if kind_button(ui, thumb, &name, STRIP_PX, lit).clicked() {
                    self.object.arm(&kind);
                }
            }
        });
    }

    /// The Object tool's settings: the library, the size or its range, turning at random, and the
    /// grid.
    pub(super) fn object_tools(&mut self, ui: &mut egui::Ui) {
        if self.placeable().is_none() {
            ui.label("The packages' objects couldn't be read, so there's nothing to place");
            return;
        }
        ui.toggle_value(&mut self.object.library_open, "Library…")
            .on_hover_text("Every object the packages have, by collection");
        next_row(ui);
        if self.placing_ladder() {
            self.ladder_tools(ui);
            next_row(ui);
            self.grid_tools(ui);
            return;
        }
        let tool = &mut self.object;
        let mut changed = slider(
            ui,
            true,
            egui::Slider::new(&mut tool.scale, SIZES.0..=SIZES.1)
                .logarithmic(true)
                .prefix("×")
                .fixed_decimals(2)
                .text(if tool.vary { "Size from" } else { "Size" }),
        )
        .changed();
        changed |= ui
            .checkbox(&mut tool.vary, "Vary size")
            .on_hover_text("Each one's size is rolled within a range")
            .changed();
        if tool.vary {
            changed |= slider(
                ui,
                true,
                egui::Slider::new(&mut tool.scale_to, SIZES.0..=SIZES.1)
                    .logarithmic(true)
                    .prefix("×")
                    .fixed_decimals(2)
                    .text("to"),
            )
            .changed();
        }
        if changed {
            tool.resized();
        }
        ui.checkbox(&mut tool.random_turn, "Turn at random");
        self.turn_tools(ui);
        next_row(ui);
        self.grid_tools(ui);
    }

    /// The grid's settings: whether placing snaps to it, and its size.
    pub(super) fn grid_tools(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.grid.on, "Snap to grid");
        ui.add_enabled_ui(self.grid.on, |ui| {
            egui::ComboBox::from_label("Grid")
                .selected_text(size_name(self.grid.size))
                .show_ui(ui, |ui| {
                    for size in snap::SIZES {
                        ui.selectable_value(&mut self.grid.size, size, size_name(size));
                    }
                });
        });
    }

    /// The library: each package's collections, each kind or variant set a tile; choosing one
    /// closes it.
    pub(super) fn object_window(&mut self, ctx: &egui::Context, shared: &mut Shared) {
        if !(self.object.library_open && self.brush.tool == Tool::Object) {
            return;
        }
        let Some(objects) = self.placeable() else {
            return;
        };
        let mut open = true;
        let mut chosen = None;
        egui::Window::new("Objects")
            .open(&mut open)
            .default_size([560.0, 480.0])
            .show(ctx, |ui| {
                let shelves = objects.library();
                if shelves.is_empty() {
                    ui.label("Nothing to place yet");
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for shelf in shelves {
                        let title = format!("{}: {}", shelf.package, shelf.name);
                        egui::CollapsingHeader::new(title).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for tile in &shelf.tiles {
                                    let first = &tile.kinds[0];
                                    let armed =
                                        self.object.kind.as_ref().is_some_and(|k| tile.kinds.contains(k));
                                    let thumb = self.thumb(shared, &objects, first);
                                    let button = kind_button(ui, thumb, &tile.name, LIBRARY_PX, armed);
                                    if button.clicked() {
                                        chosen = Some(first.clone());
                                    }
                                }
                            });
                        });
                    }
                });
            });
        self.object.library_open = open;
        if let Some(kind) = chosen {
            self.object.arm(&kind);
            self.object.library_open = false;
        }
    }

    /// The Object tool's keys: C and V turn the next one, [ and ] size it.
    pub(super) fn object_keys(&mut self, ui: &egui::Ui) {
        let (way, less, more) = ui.input_mut(|i| {
            (
                turn_keys(i),
                i.consume_key(Modifiers::NONE, Key::OpenBracket),
                i.consume_key(Modifiers::NONE, Key::CloseBracket),
            )
        });
        self.object.turn_by(self.turn_step() * way);
        if less || more {
            self.object.grow(i32::from(more) - i32::from(less));
        }
    }

    /// Whether the kind the Object tool places is a ladder, stood by its foot and its top.
    fn placing_ladder(&mut self) -> bool {
        match (&self.object.kind, &mut self.editing) {
            (Some(kind), Some(editing)) => editing.is_ladder(kind),
            _ => false,
        }
    }

    /// A ladder's settings: what to click next, and starting again once its foot's down.
    fn ladder_tools(&mut self, ui: &mut egui::Ui) {
        match self.object.foot {
            None => {
                ui.label("Click where its foot stands, then the top it reaches");
            }
            Some(_) => {
                ui.label("Click the top it reaches");
                if ui
                    .button("Start again")
                    .on_hover_text("Choose its foot again")
                    .clicked()
                {
                    self.object.foot = None;
                }
            }
        }
    }

    /// Shows the ghost of what the Object tool would place over the ground at `hit`, and places it
    /// on a `click` there. A ladder takes two: its foot, then the top it reaches, at `ground`
    /// under the pointer, its ghost reaching there between them. Other tools show no ghost.
    pub(super) fn place_object(&mut self, hit: Option<[f64; 2]>, ground: Option<[f64; 3]>, click: bool) {
        let usable = self.brush.tool == Tool::Object && !self.busy();
        let ladder = usable && self.placing_ladder();
        if !ladder {
            self.object.foot = None;
        }
        if let (true, Some(foot)) = (ladder, self.object.foot.clone()) {
            self.reach_ladder(foot, ground, click);
            return;
        }
        let own = self
            .editing
            .as_ref()
            .map(|e| e.slug().to_string())
            .unwrap_or_default();
        let ghost = hit
            .filter(|_| usable)
            .and_then(|at| self.object.placement(self.grid.snap(at), &own))
            .map(|mut p| {
                if let Some(y) = self.floor_under() {
                    p.at = vec![p.x(), y, p.z()];
                }
                p
            });
        self.ghosts.extend(ghost.clone());
        let (true, Some(p), Some(editing)) = (click, ghost, self.editing.as_mut()) else {
            return;
        };
        if ladder {
            self.object.foot = Some(p);
            return;
        }
        let done = editing.place_object(p);
        self.placed_object(done);
    }

    /// Shows the ladder whose foot is `foot` reaching up to the snapped `ground` under the pointer,
    /// and places it so on a `click`.
    fn reach_ladder(&mut self, foot: Placement, ground: Option<[f64; 3]>, click: bool) {
        let top = ground.map(|[x, y, z]| {
            let [x, z] = self.grid.snap([x, z]);
            [x, self.floor_under().unwrap_or(y), z]
        });
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        let reaching = top.map(|top| (top, editing.ladder_reaching(foot.clone(), top)));
        match &reaching {
            Some((_, Ok(shown))) => self.ghosts.push(shown.clone()),
            _ => self.ghosts.push(foot.clone()),
        }
        if let (true, Some((top, _))) = (click, reaching) {
            let done = editing.place_ladder(foot, top);
            self.placed_object(done);
        }
    }

    /// After placing `done`: the strip and the next one's size and turn as the Object tool rolls
    /// them, or the problem shown.
    fn placed_object(&mut self, done: Result<Placement, String>) {
        if self.keep(done) {
            let kind = self.object.kind.clone().unwrap_or_default();
            let variants = self.objects.as_ref().map(|o| o.variants(&kind).to_vec());
            self.object.placed(&variants.unwrap_or_default());
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
