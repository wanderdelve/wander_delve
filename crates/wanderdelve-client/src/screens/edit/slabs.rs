//! The editor's Slab tool on the screen: its settings, the pointer read onto the ground, a slab or
//! a level and snapped to slabs' corners and edges, what's half drawn shown as a ghost, red where
//! it can't be made, and drawn when it's finished, or refused saying why.

use egui::{Key, Modifiers};
use glam::Vec3;
use wanderdelve_edit::slab_shapes::{SlabShape, surface_problems};
use wanderdelve_edit::slabs::SlabChange;
use wanderdelve_render::camera::Camera;
use wanderdelve_render::ground::tiles::GhostSlab;
use wanderdelve_render::slabs::pictures::PRESETS;

use super::pick::{Pointer, on_level};
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::picked;
use crate::editor::slab_tool::{self, Mode, Point, Pointing, THICKNESS_FT};
use crate::editor::view::View as _;

/// The colour a preset's own colour is written in, as an egui colour.
fn preset_colour(hex: &str) -> egui::Color32 {
    egui::Color32::from_hex(hex).unwrap_or(egui::Color32::GRAY)
}

/// A small square of colour `hex`.
fn swatch(ui: &mut egui::Ui, hex: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 2.0, preset_colour(hex));
}

/// A surface's preset, with a swatch of each, and its tint, if it has one. Gives whether either
/// changed.
fn surface_picker(ui: &mut egui::Ui, surface: &mut String, tint: &mut Option<[u8; 3]>) -> bool {
    let before = (surface.clone(), *tint);
    let own = PRESETS
        .iter()
        .find(|p| p.0 == surface.as_str())
        .map_or("#808080", |p| p.1);
    swatch(ui, own);
    egui::ComboBox::from_label("Surface")
        .selected_text(surface.as_str())
        .height(480.0)
        .show_ui(ui, |ui| {
            for (name, hex, _) in PRESETS {
                ui.horizontal(|ui| {
                    swatch(ui, hex);
                    ui.selectable_value(surface, name.to_string(), name);
                });
            }
        });
    let mut tinted = tint.is_some();
    ui.checkbox(&mut tinted, "Tint");
    *tint = match tinted {
        true => {
            let [r, g, b, _] = preset_colour(own).to_array();
            let mut colour = tint.unwrap_or([r, g, b]);
            ui.color_edit_button_srgb(&mut colour).on_hover_text("The tint");
            Some(colour)
        }
        false => None,
    };
    before != (surface.clone(), *tint)
}

/// Slab `s` as a ghost, wrong where it can't be made.
fn ghost_of(s: &SlabShape) -> Option<GhostSlab> {
    let wrong = !s.problems().is_empty() || !surface_problems(&s.surface).is_empty();
    let slab = wanderdelve_ground::Slab::read(serde_json::to_value(s).ok()?).ok()?;
    Some(GhostSlab { slab, wrong })
}

/// Where the way from `from` along `along` meets the plane through `at` facing `normal`.
fn on_plane(from: [f64; 3], along: [f64; 3], at: [f64; 3], normal: [f64; 3]) -> Option<[f64; 3]> {
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let facing = dot(normal, along);
    if facing.abs() < 1e-9 {
        return None;
    }
    let t = dot(normal, [at[0] - from[0], at[1] - from[1], at[2] - from[2]]) / facing;
    (t > 0.0).then(|| [0, 1, 2].map(|k| from[k] + along[k] * t))
}

impl EditScreen {
    /// The Slab tool's settings: what it draws, its surface, tint and thickness, and whether it
    /// snaps.
    pub(super) fn slab_tools(&mut self, ui: &mut egui::Ui) {
        for mode in Mode::ALL {
            if ui
                .add(egui::Button::selectable(self.slab.mode == mode, mode.name()))
                .clicked()
            {
                self.slab.choose(mode);
            }
        }
        ui.separator();
        surface_picker(ui, &mut self.slab.surface, &mut self.slab.tint);
        let label = ui.label("Thickness");
        ui.add(
            egui::DragValue::new(&mut self.slab.thickness)
                .range(THICKNESS_FT[0]..=THICKNESS_FT[1])
                .speed(0.1)
                .suffix(" ft"),
        )
        .labelled_by(label.id);
        ui.checkbox(&mut self.slab.snapping, "Snap to slabs")
            .on_hover_text("Corners snap to slabs' corners near them, or else their edges");
    }

    /// The slabs picked: their surface and tint, and thickness, as the first has them, each change
    /// one to undo, the thickness once it's let go.
    pub(super) fn slab_settings(&mut self, ui: &mut egui::Ui, slabs: &[SlabShape]) {
        let Some(first) = slabs.first() else {
            return;
        };
        if let [one] = slabs {
            ui.label(format!("Id {}", picked::slab_id(one)));
        }
        let change = match slab_tool::surface_parts(&first.surface) {
            Some((mut surface, mut tint)) => {
                surface_picker(ui, &mut surface, &mut tint).then(|| SlabChange {
                    surface: Some(slab_tool::surface_of(&surface, tint)),
                    ..SlabChange::default()
                })
            }
            None => {
                ui.label("Its own surface, not a preset's");
                None
            }
        };
        if let Some(change) = change {
            self.change_slabs_picked(&change, true);
        }
        let mut thickness = first.thickness;
        let label = ui.label("Thickness");
        let dragged = ui
            .add(
                egui::DragValue::new(&mut thickness)
                    .range(THICKNESS_FT[0]..=THICKNESS_FT[1])
                    .speed(0.1)
                    .suffix(" ft"),
            )
            .labelled_by(label.id);
        if dragged.changed() {
            let change = SlabChange {
                thickness: Some(thickness),
                ..SlabChange::default()
            };
            self.change_slabs_picked(&change, !dragged.dragged() && !dragged.has_focus());
        } else if (dragged.drag_stopped() || dragged.lost_focus())
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
    }

    /// Makes `change` to the slabs picked, ending the change to undo if `done`.
    fn change_slabs_picked(&mut self, change: &SlabChange, done: bool) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        match editing.change_slabs(&picked::slab_ids(&self.pick.picked), change) {
            Ok(after) => {
                if done {
                    editing.end_stroke();
                }
                self.pick.picked = picked::of(
                    picked::objects(&self.pick.picked),
                    picked::structures(&self.pick.picked),
                    after,
                );
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// Where the pointer at `p` on the screen points as the Slab tool reads it, snapped to the
    /// corners and edges of `slabs`, and whether it snapped.
    fn slab_point(
        &self,
        camera: &Camera,
        rect: egui::Rect,
        p: egui::Pos2,
        ground: Option<Vec3>,
        slabs: &[SlabShape],
    ) -> Option<(Point, bool)> {
        let editing = self.editing.as_ref()?;
        let way = camera.ray(
            (p.x - rect.left()) / rect.width() * 2.0 - 1.0,
            1.0 - (p.y - rect.top()) / rect.height() * 2.0,
        );
        let from = camera.at.to_array().map(f64::from);
        let along = way.to_array().map(f64::from);
        let (at, level) = match self.slab.pointing() {
            Pointing::Hit => {
                let ground = ground.map(|g| (f64::from(g.distance(camera.at)), g.to_array().map(f64::from)));
                let top = slab_tool::top_hit(slabs, from, along).map(|(t, p, _)| (t, p));
                let nearer = match (ground, top) {
                    (Some(g), Some(t)) => Some(if t.0 < g.0 { t } else { g }),
                    (g, t) => g.or(t),
                };
                (nearer?.1, false)
            }
            Pointing::Level { y, keep } => {
                let [x, z] = on_level(camera, rect, p, y)?;
                ([x, y, z], keep)
            }
            Pointing::Plane { at, normal } => (on_plane(from, along, at, normal)?, false),
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let snapped = self
            .slab
            .snapping
            .then(|| slab_tool::snap(at, slabs, &view, level))
            .flatten();
        Some(match snapped {
            Some(s) => (
                Point {
                    at: s.at,
                    on_floor: s.on_floor,
                },
                true,
            ),
            None => (Point { at, on_floor: false }, false),
        })
    }

    /// The Slab tool's presses, drags and Enter over the view, and the ghost of what's drawn.
    pub(super) fn slab_input(
        &mut self,
        ui: &egui::Ui,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &Pointer,
        hovered: bool,
    ) {
        self.slab_snap = None;
        if self.brush.tool != Tool::Slab || self.busy() {
            self.slab.drawing = None;
            return;
        }
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        let slabs = editing.slabs();
        let pointed = pointer
            .at
            .and_then(|p| self.slab_point(camera, rect, p, pointer.ground, &slabs));
        let mut finished = None;
        if let Some((point, snapped)) = pointed {
            if snapped {
                self.slab_snap = Some(point.at);
            }
            self.slab.point(point);
            if pointer.pressed && hovered {
                let near_first = self.slab.first().is_some_and(|first| {
                    let editing = self.editing.as_ref().expect("open");
                    let view = Seen {
                        camera,
                        rect,
                        editing,
                    };
                    let a = view.screen([first[0], first[2]], first[1]);
                    let b = pointer.at.map(|p| [p.x, p.y]);
                    matches!((a, b), (Some(a), Some(b)) if crate::editor::view::distance(a, b) <= slab_tool::CLOSE_PX)
                });
                finished = self.slab.press(point, near_first);
                self.slab
                    .square_to(slab_tool::camera_yaw(camera.forward().to_array()));
            }
        }
        if pointer.released {
            finished = finished.or(self.slab.release());
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            finished = finished.or(self.slab.close());
        }
        let stuff = self.slab.stuff();
        let editing = self.editing.as_mut().expect("open");
        if let Some(draw) = finished {
            match editing.draw_slabs(&draw, &stuff) {
                Ok(_) => {
                    editing.end_stroke();
                    self.slab.made();
                    self.problem = None;
                }
                Err(e) => self.problem = Some(format!("That can't be made: {e}")),
            }
        }
        if let Some(draw) = self.slab.draw() {
            self.ghost_slabs = editing
                .draw_pieces(&draw, &stuff)
                .iter()
                .filter_map(ghost_of)
                .collect();
        }
    }

    /// What's half drawn that isn't a slab yet, over the view, and where the pointer snapped.
    pub(super) fn draw_slab_lines(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        if self.brush.tool != Tool::Slab {
            return;
        }
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let screen = |p: [f64; 3]| view.screen([p[0], p[2]], p[1]).map(|[x, y]| egui::pos2(x, y));
        let line = egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 224, 128));
        for [p, q] in self.slab.lines() {
            if let (Some(p), Some(q)) = (screen(p), screen(q)) {
                painter.line_segment([p, q], line);
            }
        }
        if let Some(first) = self.slab.first().and_then(screen) {
            painter.circle_stroke(first, slab_tool::CLOSE_PX, egui::Stroke::new(1.0, line.color));
        }
        if let Some(at) = self.slab_snap.and_then(screen) {
            let r = 5.0;
            let diamond = vec![
                at + egui::vec2(0.0, -r),
                at + egui::vec2(r, 0.0),
                at + egui::vec2(0.0, r),
                at + egui::vec2(-r, 0.0),
            ];
            painter.add(egui::Shape::convex_polygon(
                diamond,
                egui::Color32::from_rgb(64, 224, 255),
                egui::Stroke::NONE,
            ));
        }
    }
}
