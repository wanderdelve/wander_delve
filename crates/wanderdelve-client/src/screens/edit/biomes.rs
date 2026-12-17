//! The tools that work on the Land's biomes: Biome, Climates, Grow and Paint.

use wanderdelve_edit::Editing;
use wanderdelve_edit::biomes::climate::{Area, Climate};
use wanderdelve_edit::biomes::kinds::Kind as GroundKind;
use wanderdelve_render::camera::Camera;

use super::ground::clear_points;
use super::pick::Pointer;
use super::tool_panel::{next_row, slider};
use super::{EditScreen, Seen};
use crate::editor::biome_tool::How;
use crate::editor::brush::Tool;
use crate::editor::grow_tool::Over;
use crate::editor::paint_tool::PaintTool;
use crate::editor::polygon::Polygon;
use crate::theme;

/// A checkbox for a band of values, from and to, `start` when it's ticked, each within `range`.
fn band(
    ui: &mut egui::Ui,
    label: &str,
    band: &mut Option<[f64; 2]>,
    start: [f64; 2],
    range: std::ops::RangeInclusive<f64>,
) {
    let mut on = band.is_some();
    if ui.checkbox(&mut on, label).changed() {
        *band = on.then_some(start);
    }
    if let Some([lo, hi]) = band {
        ui.add(egui::DragValue::new(lo).range(range.clone()));
        ui.label("to");
        ui.add(egui::DragValue::new(hi).range(range));
    }
}

/// What a climate's called.
fn climate_name(climate: Climate) -> &'static str {
    match climate {
        Climate::Cold => "Cold",
        Climate::Temperate => "Temperate",
        Climate::Hot => "Hot",
        Climate::Dry => "Dry",
    }
}

/// What a kind of ground's called.
fn kind_label(kind: GroundKind) -> &'static str {
    match kind {
        GroundKind::Flat => "Flat",
        GroundKind::Steep => "Steep",
        GroundKind::Wet => "Wet",
        GroundKind::Shore => "Shore",
        GroundKind::High => "High",
    }
}

/// The colour a climate's areas are outlined in.
fn climate_colour(climate: Climate) -> egui::Color32 {
    match climate {
        Climate::Cold => egui::Color32::from_rgb(170, 210, 255),
        Climate::Temperate => egui::Color32::from_rgb(150, 230, 140),
        Climate::Hot => egui::Color32::from_rgb(255, 170, 110),
        Climate::Dry => egui::Color32::from_rgb(235, 215, 140),
    }
}

impl EditScreen {
    /// Says why the Land's biomes couldn't be read, so these tools can't work. False when they were.
    fn no_biomes(&self, ui: &mut egui::Ui) -> bool {
        if let Some(problem) = &self.biome_problem {
            ui.label(format!("The Land's biomes couldn't be read: {problem}"));
        }
        self.biome_problem.is_some()
    }

    /// The Biome tool's settings: the biome, sparse, how it paints, and the ground it keeps to.
    pub(super) fn biome_tools(&mut self, ui: &mut egui::Ui) {
        if self.no_biomes(ui) {
            return;
        }
        let names = self
            .editing
            .as_ref()
            .map(Editing::biome_names)
            .unwrap_or_default();
        let none = "None: the climate's";
        egui::ComboBox::from_label("Biome")
            .selected_text(self.biome.biome.as_deref().unwrap_or(none))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.biome.biome, None, none);
                for name in names {
                    let shown = name.clone();
                    ui.selectable_value(&mut self.biome.biome, Some(name), shown);
                }
            });
        ui.add_enabled(
            self.biome.biome.is_some(),
            egui::Checkbox::new(&mut self.biome.sparse, "Sparse"),
        )
        .on_hover_text("Fewer trees");
        for how in How::ALL {
            if ui
                .add(egui::Button::selectable(self.biome.how == how, how.name()))
                .on_hover_text(how.tip())
                .clicked()
            {
                self.biome.how = how;
            }
        }
        match self.biome.how {
            How::Brush => {
                self.size_slider(ui);
            }
            How::Area => {
                clear_points(ui, &mut self.biome.area);
                let shape = self.biome.area_shape();
                let paint = ui
                    .add_enabled(shape.is_some(), egui::Button::new("Paint"))
                    .on_disabled_hover_text("Click three points round the ground first");
                if let (true, Some(shape), Some(editing)) = (paint.clicked(), shape, &mut self.editing) {
                    let only = self.biome.only();
                    self.problem = editing.paint_biome(&shape, &only, self.biome.painted()).err();
                    editing.end_stroke();
                    self.biome.area.clear();
                }
            }
            How::Fill => {}
        }
        next_row(ui);
        ui.label("Only where");
        band(ui, "Slope (°)", &mut self.biome.slope, [0.0, 35.0], 0.0..=90.0);
        band(
            ui,
            "Height (ft)",
            &mut self.biome.height,
            [0.0, 500.0],
            -1000.0..=20000.0,
        );
        let mut near = self.biome.water.is_some();
        if ui.checkbox(&mut near, "Water").changed() {
            self.biome.water = near.then_some(100.0);
        }
        if let Some(water) = &mut self.biome.water {
            let mut within = *water >= 0.0;
            let mut ft = water.abs();
            egui::ComboBox::from_id_salt("water")
                .selected_text(if within { "within" } else { "beyond" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut within, true, "within");
                    ui.selectable_value(&mut within, false, "beyond");
                });
            ui.add(egui::DragValue::new(&mut ft).range(1.0..=5280.0).suffix(" ft"));
            *water = if within { ft } else { -ft };
        }
    }

    /// The Climates tool's settings: the Land's climate, its picks, the area being laid and the
    /// climate it's to have, and the areas there are.
    pub(super) fn climate_tools(&mut self, ui: &mut egui::Ui) {
        if self.no_biomes(ui) {
            return;
        }
        let Some(editing) = &mut self.editing else {
            return;
        };
        let mut climate = editing.climate();
        egui::ComboBox::from_label("Land's climate")
            .selected_text(climate_name(climate))
            .show_ui(ui, |ui| {
                for c in Climate::ALL {
                    ui.selectable_value(&mut climate, c, climate_name(c));
                }
            });
        if climate != editing.climate() {
            self.problem = editing.set_climate(climate).err();
        }
        ui.toggle_value(&mut self.picks_open, "Biomes for each…")
            .on_hover_text("Which biome each climate gives each kind of ground");
        next_row(ui);
        egui::ComboBox::from_label("New area's climate")
            .selected_text(climate_name(self.area_climate))
            .show_ui(ui, |ui| {
                for c in Climate::ALL {
                    ui.selectable_value(&mut self.area_climate, c, climate_name(c));
                }
            });
        clear_points(ui, &mut self.climate_area);
        let ring = self.climate_area.ring();
        let add = ui
            .add_enabled(ring.is_some(), egui::Button::new("Add area"))
            .on_disabled_hover_text("Click three points round the ground first");
        if let (true, Some(ring)) = (add.clicked(), ring) {
            let points = ring.iter().map(|p| (p[0], p[1])).collect();
            let area = Area {
                climate: self.area_climate,
                points,
            };
            self.problem = editing.add_climate_area(area).err();
            self.climate_area.clear();
        }
        for (id, area) in editing.climate_areas() {
            let label = format!("Remove {id}, {}", climate_name(area.climate));
            if ui.button(label).on_hover_text("Take this area away").clicked() {
                self.problem = editing.remove_climate_area(&id).err();
            }
        }
    }

    /// The Grow tool's settings: an area or a biome's region, Grow and Regrow; or while it grows,
    /// how far along it is.
    pub(super) fn grow_tools(&mut self, ui: &mut egui::Ui) {
        if self.no_biomes(ui) {
            return;
        }
        if let Some(progress) = self.grow.progress() {
            ui.add(
                egui::ProgressBar::new(progress as f32)
                    .desired_width(240.0)
                    .show_percentage(),
            );
            ui.label("Growing…");
            return;
        }
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        for over in Over::ALL {
            ui.selectable_value(&mut self.grow.over, over, over.name());
        }
        if self.grow.over == Over::Area {
            clear_points(ui, &mut self.grow.area);
            let grow = ui
                .add_enabled(self.grow.area.ring().is_some(), egui::Button::new("Grow"))
                .on_hover_text("Fill the area with what its biomes grow, in place of what was grown there")
                .on_disabled_hover_text("Click three points round the ground first");
            if grow.clicked() {
                self.problem = self.grow.grow_area(ui.ctx(), editing).err();
            }
        }
        let regrow = ui
            .add_enabled(self.grow.can_regrow(), egui::Button::new("Regrow"))
            .on_hover_text("Grow the last area again another way");
        if regrow.clicked() {
            self.problem = self.grow.regrow(ui.ctx(), editing).err();
        }
        if let Some((cleared, placed)) = self.grow.done {
            ui.label(theme::muted(format!("Cleared {cleared}, placed {placed}")));
        }
    }

    /// The Paint tool's settings: the look, the biome's under the cursor first, Erase, the brush's
    /// size and its strength.
    pub(super) fn paint_tools(&mut self, ui: &mut egui::Ui) {
        if self.no_biomes(ui) {
            return;
        }
        let all = &wanderdelve_render::looks::LOOKS.names;
        let choices = PaintTool::choices(&self.biome_looks, all);
        let shown = self.paint.look.clone().unwrap_or_else(|| "Erase".into());
        egui::ComboBox::from_label("Look")
            .selected_text(shown)
            .height(400.0)
            .show_ui(ui, |ui| {
                for (n, name) in choices.into_iter().enumerate() {
                    if n == self.biome_looks.len() && n > 0 {
                        ui.separator();
                    }
                    let shown = name.clone();
                    ui.selectable_value(&mut self.paint.look, Some(name), shown);
                }
            })
            .response
            .on_hover_text("The biome's looks under the cursor come first");
        let erasing = self.paint.look.is_none();
        if ui
            .add(egui::Button::selectable(erasing, "Erase"))
            .on_hover_text("Takes painting by hand away, back to the looks the biome gives the ground")
            .clicked()
        {
            self.paint.look = if erasing { Some("grass".into()) } else { None };
        }
        self.size_slider(ui);
        slider(
            ui,
            true,
            egui::Slider::new(&mut self.paint.strength, 0.05..=1.0).text("Strength"),
        );
    }

    /// The window of each climate's biome for each kind of ground, while it's open.
    pub(super) fn picks_window(&mut self, ctx: &egui::Context) {
        let (true, Some(editing)) = (
            self.picks_open && self.brush.tool == Tool::Climate,
            &mut self.editing,
        ) else {
            return;
        };
        let mut open = true;
        let mut chosen = None;
        egui::Window::new("Biomes for each climate and kind of ground")
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("picks").striped(true).show(ui, |ui| {
                    ui.label("");
                    for kind in GroundKind::ALL {
                        ui.label(kind_label(kind));
                    }
                    ui.end_row();
                    for climate in Climate::ALL {
                        ui.label(climate_name(climate));
                        for kind in GroundKind::ALL {
                            let picked = editing.picked(climate, kind);
                            let shown = picked.as_deref().unwrap_or("as flat");
                            let named = format!("{} {}", climate_name(climate), kind_label(kind));
                            egui::ComboBox::from_id_salt((climate, kind))
                                .selected_text(shown)
                                .show_ui(ui, |ui| {
                                    for name in editing.fitting_biomes(climate, kind) {
                                        let on = picked.as_deref() == Some(name.as_str());
                                        if ui.selectable_label(on, &name).clicked() {
                                            chosen = Some((climate, kind, name));
                                        }
                                    }
                                })
                                .response
                                .widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &named)
                                });
                        }
                        ui.end_row();
                    }
                });
            });
        self.picks_open = open;
        if let Some((climate, kind, name)) = chosen {
            self.problem = editing.set_pick(climate, kind, &name).err();
        }
    }

    /// The Biome tool's clicks and strokes over the view.
    pub(super) fn biome_input(
        &mut self,
        ctx: &egui::Context,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &Pointer,
    ) {
        if self.biome.how == How::Area {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen::of(camera, rect, editing);
            pointer.lay_or_take(&mut self.biome.area, &view);
        }
        if self.biome_problem.is_some() {
            return;
        }
        let editing = self.editing.as_mut().expect("open");
        let here = pointer.spot();
        let only = self.biome.only();
        match self.biome.how {
            How::Fill => {
                if let (true, Some(at)) = (pointer.pressed, here) {
                    let fill = wanderdelve_edit::biomes::paint::Shape::Fill { at };
                    self.problem = editing.paint_biome(&fill, &only, self.biome.painted()).err();
                    editing.end_stroke();
                }
            }
            How::Brush => {
                if pointer.pressed && here.is_some() {
                    self.stroking = true;
                }
                if self.stroking && pointer.down {
                    let dab = here.and_then(|at| self.biome.dab(at, self.brush.radius));
                    if let Some(dab) = dab {
                        self.problem = editing.paint_biome_later(&dab, &only, self.biome.painted()).err();
                    }
                    ctx.request_repaint();
                } else if self.stroking {
                    self.stroking = false;
                    self.biome.lift();
                    editing.end_stroke();
                }
            }
            How::Area => {}
        }
    }

    /// Lays the points of a climate's new area.
    pub(super) fn climate_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) {
        let editing = self.editing.as_ref().expect("open");
        let view = Seen::of(camera, rect, editing);
        pointer.lay_or_take(&mut self.climate_area, &view);
    }

    /// The Grow tool's clicks over the view.
    pub(super) fn grow_input(
        &mut self,
        ctx: &egui::Context,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &Pointer,
    ) {
        if self.biome_problem.is_some() || self.busy() {
            return;
        }
        let editing = self.editing.as_mut().expect("open");
        let hit = pointer.spot();
        match self.grow.over {
            Over::Area => {
                let view = Seen::of(camera, rect, editing);
                pointer.lay_or_take(&mut self.grow.area, &view);
            }
            Over::Region => {
                if let (true, Some(at)) = (pointer.pressed, hit) {
                    let grow = wanderdelve_edit::growing::Grow::BiomeAt(at);
                    self.problem = self.grow.start(ctx, editing, grow, 1).err();
                }
            }
        }
    }

    /// The Paint tool's strokes over the view.
    pub(super) fn paint_input(&mut self, ctx: &egui::Context, pointer: &Pointer) {
        if self.biome_problem.is_some() {
            return;
        }
        let editing = self.editing.as_mut().expect("open");
        let here = pointer.spot();
        if let Some(at) = here {
            self.biome_looks = editing.biome_looks(at[0], at[1]);
        }
        if pointer.pressed && here.is_some() {
            self.stroking = true;
        }
        if self.stroking && pointer.down {
            let look = self
                .paint
                .look
                .as_deref()
                .map(wanderdelve_edit::painting::look_id);
            let dab = here.and_then(|at| self.paint.dab(at, self.brush.radius));
            if let Some(dab) = dab {
                self.problem = match look.transpose() {
                    Ok(look) => editing.paint_look(&dab, self.paint.strength, look).err(),
                    Err(e) => Some(e),
                };
            }
            ctx.request_repaint();
        } else if self.stroking {
            self.stroking = false;
            self.paint.lift();
            editing.end_stroke();
        }
    }

    /// The area the tool chosen's laying, over the view, and the climates' areas.
    pub(super) fn draw_biomes(&self, painter: &egui::Painter, view: &Seen, pointer: Option<egui::Pos2>) {
        match self.brush.tool {
            Tool::Biome if self.biome.how == How::Area => {
                let green = egui::Color32::from_rgb(170, 240, 140);
                self.biome.area.draw(painter, view, pointer, green);
            }
            Tool::Climate => {
                for (_, area) in view.editing.climate_areas() {
                    let mut laid = Polygon::default();
                    laid.points = area.points.iter().map(|&(x, z)| [x, z]).collect();
                    laid.draw(painter, view, None, climate_colour(area.climate));
                }
                self.climate_area
                    .draw(painter, view, pointer, egui::Color32::WHITE);
            }
            Tool::Grow if self.grow.over == Over::Area => {
                let to = pointer.filter(|_| !self.busy());
                let green = egui::Color32::from_rgb(120, 220, 120);
                self.grow.area.draw(painter, view, to, green);
            }
            _ => {}
        }
    }
}
