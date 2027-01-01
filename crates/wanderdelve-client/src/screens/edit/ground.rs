//! The brushes that shape the ground and fill it with water, and what's laid over the ground: the
//! brush's ring and the overlay over ground too steep to walk.

use std::sync::Arc;

use glam::Vec3;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_edit::water::Kind;
use wanderdelve_render::camera::Camera;
use wanderdelve_render::shapes::{Shape, area, disc};

use super::EditScreen;
use super::pick::Pointer;
use super::tool_panel::slider;
use crate::Shared;
use crate::editor::biome_tool::How;
use crate::editor::brush::{Tool, radii};
use crate::editor::polygon::Polygon;
use crate::editor::steep;

/// What a kind of water's called.
pub(super) fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Lake => "Lake",
        Kind::Pond => "Pond",
        Kind::Swamp => "Swamp",
    }
}

/// The overlay over ground too steep to walk, as last made.
pub(super) struct Steep {
    shape: Option<Shape>,
    around: [f64; 2],
    edits: u64,
    made: f64,
}

/// How wide the brush's ring is on the screen, points.
const RING_PX: f32 = 3.0;

/// How often the overlay's made again while the ground's changing, seconds.
const STEEP_EVERY_S: f64 = 0.25;

/// A button that takes back every point of `area`.
pub(super) fn clear_points(ui: &mut egui::Ui, area: &mut Polygon) {
    if ui
        .add_enabled(!area.is_empty(), egui::Button::new("Clear points"))
        .clicked()
    {
        area.clear();
    }
}

impl EditScreen {
    /// The brush's size.
    pub(super) fn size_slider(&mut self, ui: &mut egui::Ui) {
        let (least, most) = radii(self.across);
        slider(
            ui,
            true,
            egui::Slider::new(&mut self.brush.radius, least..=most)
                .logarithmic(true)
                .clamping(egui::SliderClamping::Never)
                .fixed_decimals(0)
                .text("Size (ft)"),
        );
    }

    /// The tick box for the view's fog.
    pub(super) fn fog_box(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.fogged, "Fog as in play");
    }

    /// The tick box for the placed units' bodies, kept in the app's options.
    pub(super) fn bodies_box(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let mut on = !shared.options.editor.hide_bodies;
        let ticked = ui
            .checkbox(&mut on, "Show bodies")
            .on_hover_text("Draws each placed mob and NPC as it looks in play")
            .changed();
        shared.options.editor.hide_bodies = !on;
        if ticked && let Err(e) = shared.save_options() {
            self.problem = Some(format!("Couldn't keep that choice for next time: {e}"));
        }
    }

    /// The tick box for the overlay over ground too steep to walk, kept in the app's options.
    pub(super) fn steep_box(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let on = &mut shared.options.editor.show_steep;
        let ticked = ui
            .checkbox(on, "Show too steep to walk")
            .on_hover_text("Paints ground nobody can walk up red")
            .changed();
        if ticked && let Err(e) = shared.save_options() {
            self.problem = Some(format!("Couldn't keep that choice for next time: {e}"));
        }
    }

    /// The brushes' settings: the size and strength, or the level and kind of water.
    pub(super) fn brush_tools(&mut self, ui: &mut egui::Ui) {
        self.size_slider(ui);
        if self.brush.tool == Tool::Fill {
            let mut level = self.brush.level.unwrap_or_default();
            let changed = ui
                .add(
                    egui::DragValue::new(&mut level)
                        .speed(0.5)
                        .suffix(" ft")
                        .prefix("Level "),
                )
                .changed();
            if changed {
                self.brush.level = Some(level);
            }
            egui::ComboBox::from_label("Kind")
                .selected_text(kind_name(self.brush.kind))
                .show_ui(ui, |ui| {
                    for kind in [Kind::Lake, Kind::Pond, Kind::Swamp] {
                        ui.selectable_value(&mut self.brush.kind, kind, kind_name(kind));
                    }
                });
        } else {
            slider(
                ui,
                true,
                egui::Slider::new(&mut self.brush.strength, 0.05..=1.0).text("Strength"),
            );
        }
        self.fog_box(ui);
    }

    /// The brushes' clicks and strokes over the view, `dt` seconds since the last.
    pub(super) fn brush_input(&mut self, ui: &egui::Ui, pointer: &Pointer, dt: f64) {
        let feet = |p: Vec3| [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
        let cursor = pointer.ground;
        let editing = self.editing.as_mut().expect("open");
        if self.brush.tool != Tool::Ridge
            && self.brush.tool != Tool::Biome
            && self.brush.tool != Tool::Climate
            && self.brush.tool != Tool::Paint
            && self.brush.tool != Tool::Grow
            && !self.brush.tool.places()
            && !self.brush.tool.waters()
            && !self.brush.tool.erodes()
            && pointer.pressed
            && let Some(at) = cursor
        {
            if self.brush.tool.clicks() {
                if let Some(op) = self.brush.click(feet(at)) {
                    self.problem = editing.apply(&op).err();
                    editing.end_stroke();
                }
            } else {
                self.brush.start(feet(at));
                self.stroking = true;
            }
        }
        if self.stroking && !matches!(self.brush.tool, Tool::Biome | Tool::Paint) {
            if pointer.down {
                if let Some((at, radius, share)) = cursor.and_then(|at| self.brush.road_level(feet(at), dt)) {
                    self.problem = editing.level_road(at, radius, share).err();
                } else if let Some(op) = cursor.and_then(|at| self.brush.dab(feet(at), dt)) {
                    self.problem = editing.apply(&op).err();
                }
                ui.ctx().request_repaint();
            } else {
                self.stroking = false;
                editing.end_stroke();
            }
        }
    }

    /// What's laid over the ground: the steep ground's overlay, where water runs, and rings round
    /// the brush at `cursor` and what's picked. `middle` is the ground in the middle of the view, and
    /// `show_steep` whether the steep ground shows.
    pub(super) fn ground_shapes(
        &mut self,
        ui: &egui::Ui,
        camera: &Camera,
        rect: egui::Rect,
        (cursor, middle): (Option<Vec3>, Option<Vec3>),
        terrain: &Arc<Terrain>,
        show_steep: bool,
    ) -> Vec<Shape> {
        let height = |x: f32, z: f32| terrain.height_at(f64::from(x), f64::from(z)).map(|h| h as f32);
        // Rings RING_PX points wide on the screen, whatever their size.
        let ft_per_point = self.across as f32 / rect.width().max(1.0);
        // What's laid on the ground is lifted about a point's worth of feet at its distance, to
        // stay over far ground the renderer draws coarser.
        let half_fov = (camera.fov / 2.0).to_radians().tan();
        let lift = |at: Vec3| at.distance(camera.at) * half_fov * 2.0 / rect.height().max(1.0);
        let mut shapes = Vec::new();
        if show_steep {
            let look = middle.unwrap_or(camera.at);
            let around = [f64::from(look.x), f64::from(look.z)];
            let now = ui.input(|i| i.time);
            let edits = terrain.edits();
            let stale = self.steep.as_ref().is_none_or(|s| {
                let moved = (s.around[0] - around[0]).hypot(s.around[1] - around[1]) > steep::REACH_FT / 4.0;
                moved || (s.edits != edits && (!self.stroking || now - s.made > STEEP_EVERY_S))
            });
            if stale {
                self.steep = Some(Steep {
                    shape: steep::overlay(terrain, around[0], around[1]),
                    around,
                    edits,
                    made: now,
                });
            }
            if let Some(mut shape) = self.steep.as_ref().and_then(|s| s.shape.clone()) {
                shape.look.model[3][1] += lift(look);
                shapes.push(shape);
            }
        }
        if self.brush.tool == Tool::Flow {
            let look = middle.unwrap_or(camera.at);
            let around = [f64::from(look.x), f64::from(look.z)];
            shapes.extend(self.flow_overlay(ui.ctx(), terrain, around));
        }
        shapes.extend(self.way_shapes(ui.ctx()));
        shapes.extend(self.lip_shapes(ui.ctx()));
        shapes.extend(self.portal_shapes(ui.ctx()));
        shapes.extend(self.linkstone_shapes(ui.ctx()));
        let ring = |center: Vec3, radius: f32, color: [f32; 3]| {
            let inner = (1.0 - RING_PX * ft_per_point / radius).clamp(0.5, 0.98);
            let mesh = disc(radius, inner, 0.0, std::f32::consts::TAU, center, 0.0, &height);
            area(Arc::new(mesh), center + Vec3::Y * lift(center), 0.0, color, 0.85)
        };
        let biome_ring = match self.brush.tool {
            Tool::Biome => self.biome.how == How::Brush,
            Tool::Climate | Tool::Lake | Tool::River | Tool::Channel | Tool::Shallows => false,
            _ => true,
        };
        let ringed = !matches!(self.brush.tool, Tool::Ridge | Tool::Flow)
            && !self.brush.tool.erodes()
            && !self.brush.tool.places()
            && biome_ring;
        if let Some(at) = cursor.filter(|_| ringed) {
            // Water fills from a point, so its tools mark the point, not a brush's size.
            let water = matches!(self.brush.tool, Tool::Fill | Tool::Drain);
            shapes.push(match water {
                _ if self.brush.tool == Tool::Touch => {
                    ring(at, self.water.touch_radius as f32, [0.4, 0.75, 1.0])
                }
                true => ring(at, ft_per_point * 10.0, [0.4, 0.75, 1.0]),
                false => ring(at, self.brush.radius as f32, [1.0, 1.0, 1.0]),
            });
        }
        if let Some([x, y, z]) = self.brush.ramp_from {
            let r = (self.brush.radius / 2.0) as f32;
            shapes.push(ring(Vec3::new(x as f32, y as f32, z as f32), r, [1.0, 0.85, 0.2]));
        }
        for (at, r) in self.picked_rings() {
            shapes.push(ring(at, r, [1.0, 0.88, 0.4]));
        }
        for (at, r) in self.inside_rings() {
            shapes.push(ring(at, r, [0.88, 0.25, 0.23]));
        }
        shapes
    }
}
