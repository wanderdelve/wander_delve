//! The Graveyards and Arrivals tools on the screen: the Land's graveyards or arrivals as markers
//! over the view, named, a click on the ground adding one, a click on one picking it to rename or
//! take away, dragging one moving it, and an arrival's facing handle turning it.

use egui::{Key, Modifiers};
use wanderdelve_edit::arrivals::ArrivalChange;
use wanderdelve_render::camera::Camera;

use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::markers::{Act, Marker, facing_end};
use crate::editor::view::View as _;

/// What a graveyard's called unless it's named.
const GRAVEYARD: &str = "Graveyard";

impl EditScreen {
    /// The markers of the tool chosen: the Land's graveyards or arrivals.
    fn markers(&self) -> Vec<Marker> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        match self.brush.tool {
            Tool::Graveyard => editing
                .graveyards()
                .into_iter()
                .map(|g| Marker {
                    id: g.id,
                    name: g.name,
                    at: g.at,
                    yaw: None,
                })
                .collect(),
            Tool::Arrival => editing
                .arrivals()
                .into_iter()
                .map(|a| Marker {
                    id: a.id,
                    name: a.name,
                    at: a.at,
                    yaw: Some(a.yaw),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The tool's settings: every marker, a click picking one; the one picked's name and
    /// Remove; and the name the next takes.
    pub(super) fn marker_tools(&mut self, ui: &mut egui::Ui) {
        let markers = self.markers();
        let (one, many) = match self.brush.tool {
            Tool::Graveyard => ("graveyard", "graveyards"),
            _ => ("arrival", "arrivals"),
        };
        ui.label(match markers.len() {
            0 => format!("No {many} yet"),
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        });
        egui::ComboBox::from_label("Picked")
            .selected_text(
                self.marking
                    .picked
                    .as_ref()
                    .and_then(|id| markers.iter().find(|m| &m.id == id))
                    .map_or("none".to_string(), shown_name),
            )
            .show_ui(ui, |ui| {
                for m in &markers {
                    ui.selectable_value(&mut self.marking.picked, Some(m.id.clone()), shown_name(m));
                }
            });
        let picked = self
            .marking
            .picked
            .as_ref()
            .and_then(|id| markers.iter().find(|m| &m.id == id))
            .cloned();
        if let Some(m) = picked {
            ui.separator();
            let label = ui.label("Name");
            let mut name = self.marker_name.take().unwrap_or_else(|| m.name.clone());
            let field = ui
                .add(egui::TextEdit::singleline(&mut name).desired_width(140.0))
                .labelled_by(label.id);
            if field.lost_focus() && name != m.name {
                self.rename_marker(&m.id, &name);
            } else if field.has_focus() {
                self.marker_name = Some(name);
            }
            if ui.button("Remove").clicked() {
                self.remove_marker(&m.id);
            }
        }
        ui.separator();
        let label = ui.label("Next one's name");
        let hint = if self.brush.tool == Tool::Graveyard {
            GRAVEYARD
        } else {
            "none"
        };
        ui.add(
            egui::TextEdit::singleline(&mut self.marking.name)
                .hint_text(hint)
                .desired_width(140.0),
        )
        .labelled_by(label.id);
    }

    /// Renames marker `id` to `name`, as one change to undo.
    fn rename_marker(&mut self, id: &str, name: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = match self.brush.tool {
            Tool::Graveyard => editing.change_graveyard(id, None, Some(name)).map(drop),
            _ => {
                let change = ArrivalChange {
                    name: Some(name.to_string()),
                    ..ArrivalChange::default()
                };
                editing.change_arrival(id, &change).map(drop)
            }
        };
        self.finish_marking(done);
    }

    /// Takes marker `id` away, as one change to undo.
    fn remove_marker(&mut self, id: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = match self.brush.tool {
            Tool::Graveyard => editing.remove_graveyard(id),
            _ => editing.remove_arrival(id),
        };
        if done.is_ok() {
            self.marking.picked = None;
        }
        self.finish_marking(done);
    }

    /// Ends a change made, or says why it wasn't.
    fn finish_marking(&mut self, done: Result<(), String>) {
        match done {
            Ok(()) => {
                if let Some(editing) = &mut self.editing {
                    editing.end_stroke();
                }
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// The tool's keys: Delete, Backspace or X takes away the one picked.
    pub(super) fn marker_keys(&mut self, ui: &egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let gone = ui.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            key(Key::Delete) | key(Key::Backspace) | key(Key::X)
        });
        if let (true, Some(id)) = (gone, self.marking.picked.clone()) {
            self.remove_marker(&id);
        }
    }

    /// The tool's presses and drags over the view.
    pub(super) fn marker_input(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
        hovered: bool,
    ) {
        if !matches!(self.brush.tool, Tool::Graveyard | Tool::Arrival) || self.busy() {
            return;
        }
        let (Some(at), Some(editing)) = (pointer.at, self.editing.as_ref()) else {
            return;
        };
        let markers = self.markers();
        // One picked that isn't among them, as after an undo or the other tool, is let go.
        if self
            .marking
            .picked
            .as_ref()
            .is_some_and(|id| !markers.iter().any(|m| &m.id == id))
        {
            self.marking.picked = None;
        }
        let ground = pointer.ground.map(|g| [f64::from(g.x), f64::from(g.z)]);
        let p = [at.x, at.y];
        let act = {
            let view = Seen {
                camera,
                rect,
                editing,
            };
            if pointer.pressed && hovered {
                self.marking.press(&markers, p, ground, &view)
            } else if pointer.down && self.marking.holding() {
                self.marking.drag(&markers, p, ground)
            } else if pointer.released {
                self.marking.release()
            } else {
                None
            }
        };
        let Some(act) = act else {
            return;
        };
        let editing = self.editing.as_mut().expect("open");
        let graveyards = self.brush.tool == Tool::Graveyard;
        let done = match act {
            Act::Add(at) => {
                let name = self.marking.name.trim().to_string();
                let added = match graveyards {
                    true => editing
                        .add_graveyard(if name.is_empty() { GRAVEYARD } else { &name }, at)
                        .map(|g| g.id),
                    false => editing.add_arrival(&name, at, 0.0).map(|a| a.id),
                };
                added.map(|id| {
                    self.marking.picked = Some(id);
                    editing.end_stroke();
                })
            }
            Act::Move(id, to) => match graveyards {
                true => editing.change_graveyard(&id, Some(to), None).map(drop),
                false => {
                    let change = ArrivalChange {
                        at: Some(to),
                        ..ArrivalChange::default()
                    };
                    editing.change_arrival(&id, &change).map(drop)
                }
            },
            Act::Face(id, yaw) => {
                let change = ArrivalChange {
                    yaw: Some(yaw),
                    ..ArrivalChange::default()
                };
                editing.change_arrival(&id, &change).map(drop)
            }
            Act::Done => {
                editing.end_stroke();
                Ok(())
            }
        };
        match done {
            Ok(()) => self.problem = None,
            Err(e) => self.problem = Some(e),
        }
    }

    /// The markers over the view: each a ring with its name, the one picked lit, and an arrival's
    /// facing handle.
    pub(super) fn draw_markers(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        if !matches!(self.brush.tool, Tool::Graveyard | Tool::Arrival) {
            return;
        }
        let Some(editing) = &self.editing else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        for m in self.markers() {
            let y = view.ground(m.at);
            let Some([x, sy]) = view.screen(m.at, y) else {
                continue;
            };
            let at = egui::pos2(x, sy);
            let lit = self.marking.picked.as_ref() == Some(&m.id);
            let colour = if lit {
                egui::Color32::from_rgb(255, 224, 102)
            } else {
                egui::Color32::from_rgb(220, 220, 255)
            };
            if let Some(end) = facing_end(&m, y, &view).and_then(|e| view.screen(e, y)) {
                let end = egui::pos2(end[0], end[1]);
                painter.line_segment([at, end], egui::Stroke::new(2.0, colour));
                painter.circle_filled(end, 5.0, colour);
            }
            painter.circle_stroke(at, 8.0, egui::Stroke::new(2.0, colour));
            painter.circle_filled(at, 3.0, colour);
            painter.text(
                at + egui::vec2(0.0, -12.0),
                egui::Align2::CENTER_BOTTOM,
                shown_name(&m),
                egui::FontId::proportional(13.0),
                colour,
            );
        }
    }
}

/// A marker's name as it's listed: its name, or its id where it has none.
fn shown_name(m: &Marker) -> String {
    match m.name.is_empty() {
        true => format!("({})", m.id),
        false => m.name.clone(),
    }
}
