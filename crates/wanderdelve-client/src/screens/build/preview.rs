//! The game's character renderer and the meshes used by play, shown at the size of the draft.
mod lawn;
mod walk;
use super::{Catalog, Kind, Value, json, word};
use crate::{
    Shared, WorldView,
    editor::scene::{Scene, framing},
    theme,
};
use egui::{Color32, Pos2};
use glam::Vec3;
use std::sync::Arc;
use wanderdelve_edit::{
    catalog_objects::{object_details, prepare_object},
    catalog_structures::read_plan,
};
use wanderdelve_ground::{Placement, Slab, Structure, StructureLooks};
use wanderdelve_render::{
    Camera,
    characters::{
        cast::{Cast, Stance, Unit},
        figures::SharedFigures,
    },
    day_night::{MIDNIGHT, sky_at},
    ground::{
        loader,
        tiles::{GhostSlab, GhostStructure, PlacedObject},
    },
    objects::{Catalogue, lofi::lofi_recipe, recipe::Recipe},
    sky::Sky,
};

/// How wide the view is, top to bottom, turning round something and walking in it, degrees.
const FOV: f32 = 40.;
const WALK_FOV: f32 = 70.;

#[derive(Default)]
pub(super) struct Preview {
    walking: bool,
    walk: Option<walk::Walk>,
    plan: super::plan::Plan,
    /// A structure's floors, drawn on.
    pub drawing: super::drawing::Drawing,
    cast: Cast,
    figures: SharedFigures,
    angle: f32,
    elevation: f32,
    zoom: f32,
    far: bool,
    probe: [f64; 2],
    last: Value,
    /// What's built, standing on a lawn, with where to aim at it and how far across it is.
    scene: Option<(loader::Shared, [f32; 3], f32)>,
    /// How many scenes there have been, so each one's structures are known apart.
    scenes: u64,
    night: bool,
    info: Value,
    error: Option<String>,
}

impl Preview {
    /// Ends a walk, or lets go of what's held on the plan. Gives whether there was either.
    pub fn escape(&mut self) -> bool {
        std::mem::take(&mut self.walking) || self.drawing.escape()
    }

    /// Whether a structure of `kind` is being drawn on.
    pub fn is_drawing(&self, kind: Kind) -> bool {
        kind == Kind::Structure && self.plan.editing
    }

    /// Draws on a structure's floors, in all the room there is.
    pub fn draw_on(
        &mut self,
        ui: &mut egui::Ui,
        c: &mut Catalog,
        v: &mut Value,
        lists: &super::drawing::Lists,
    ) {
        self.views(ui, Kind::Structure);
        self.look_again(c, Kind::Structure, v);
        if let Some(error) = &self.error {
            ui.colored_label(Color32::LIGHT_RED, error);
        }
        self.drawing.draw(ui, v, lists);
        self.drawing.sized(|kind| c.built_object(kind).map(Value::Object));
    }

    /// The ways to look at it.
    fn views(&mut self, ui: &mut egui::Ui, kind: Kind) {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.plan.editing && !self.walking, "3D view")
                .clicked()
            {
                self.walking = false;
                self.plan.editing = false;
            }
            if ui.selectable_label(self.plan.editing, "Edit plan").clicked() {
                self.walking = false;
                self.plan.editing = true;
            }
            if kind == Kind::Structure && ui.selectable_label(self.walking, "Walk").clicked() {
                self.walking = true;
                self.plan.editing = false;
                self.last = Value::Null;
            }
        });
    }

    /// Works out the draft's faces and what's wrong with it, where it changed.
    fn look_again(&mut self, c: &mut Catalog, kind: Kind, v: &Value) {
        if self.last != *v {
            self.last = v.clone();
            self.scene = None;
            self.info = Value::Null;
            self.error = self.build(c, kind, v).err();
        }
    }

    /// Says what's wrong with the draft.
    fn problems(&self, ui: &mut egui::Ui) {
        if let Some(error) = &self.error {
            ui.colored_label(Color32::LIGHT_RED, error);
            return;
        }
        for issue in self.info["problems"].as_array().into_iter().flatten() {
            ui.colored_label(Color32::LIGHT_RED, issue.as_str().unwrap_or_default());
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        c: &mut Catalog,
        kind: Kind,
        v: &mut Value,
    ) {
        if kind == Kind::StructureCollection {
            return;
        }
        if self.zoom == 0. {
            self.zoom = 1.;
            self.angle = 0.45;
            self.elevation = 0.4;
        }
        let character = matches!(kind, Kind::Creature | Kind::Npc);
        if !character {
            self.views(ui, kind);
        }
        let width = ui.available_width().max(60.);
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(width, width.clamp(180., 380.)),
            egui::Sense::click_and_drag(),
        );
        if self.plan.editing {
            ui.painter().rect_filled(rect, 6., theme::PANEL);
            self.plan.draw(ui, rect, &response, v, kind, self.zoom);
            ui.add(egui::Slider::new(&mut self.zoom, 0.2..=4.).text("Zoom"));
            self.look_again(c, kind, v);
            self.problems(ui);
            return;
        }
        self.angle += response.drag_delta().x * 0.01;
        self.elevation = (self.elevation + response.drag_delta().y * 0.01).clamp(-1.55, 1.57);
        ui.painter().rect_filled(rect, 6., theme::PANEL);
        if character {
            self.unit(ui, rect, shared, c, kind, &v["look"]);
        } else {
            self.look_again(c, kind, v);
            ui.checkbox(&mut self.night, "At night");
            if self.walking
                && self.error.is_none()
                && let Some(walk) = &mut self.walk
            {
                let camera = walk.draw(ui, &response);
                self.picture(ui, rect, shared, camera);
                return;
            }
            self.picture(ui, rect, shared, self.orbit());
        }
        ui.label("Drag to turn");
        ui.add(egui::Slider::new(&mut self.zoom, 0.2..=4.).text("Zoom"));
        if character {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Plan").clicked() {
                self.angle = 0.;
                self.elevation = std::f32::consts::FRAC_PI_2;
            }
            if ui.button("Front").clicked() {
                self.angle = 0.;
                self.elevation = 0.;
            }
            if ui.button("Reset view").clicked() {
                self.zoom = 0.;
            }
        });
        if kind == Kind::Object && ui.checkbox(&mut self.far, "Far rendition").changed() {
            self.last = Value::Null;
        }
        if matches!(kind, Kind::Object | Kind::Structure) {
            ui.horizontal_wrapped(|ui| {
                for (n, title) in ["Probe X", "Probe Z"].iter().enumerate() {
                    let l = ui.label(*title);
                    if ui
                        .add(egui::DragValue::new(&mut self.probe[n]).speed(0.25))
                        .labelled_by(l.id)
                        .changed()
                    {
                        self.last = Value::Null;
                    }
                }
            });
        }
        self.problems(ui);
        if self.error.is_some() {
            return;
        }
        if kind == Kind::Object {
            ui.label(format!(
                "{} triangles, {} far",
                self.info["triangles"], self.info["lofiTriangles"]
            ));
            ui.label(format!("{} solid parts", self.info["parts"]));
        }
        if let Some(heights) = self.info["footholds"].as_array() {
            let heights = heights
                .iter()
                .filter_map(Value::as_f64)
                .map(|h| format!("{h:.2} ft"))
                .collect::<Vec<_>>();
            ui.label(format!(
                "Footholds   {}",
                if heights.is_empty() {
                    "None".into()
                } else {
                    heights.join(", ")
                }
            ));
        }
    }

    fn unit(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        shared: &mut Shared,
        c: &Catalog,
        kind: Kind,
        look: &Value,
    ) {
        let Some(set) = c.set() else { return };
        let kit = crate::packages::kit(set);
        let unit = Unit {
            id: 0,
            look,
            npc: kind == Kind::Npc,
            variants: 0,
            at: [0.; 3],
            yaw: std::f64::consts::PI + self.angle as f64,
            stance: Stance::default(),
            hidden: false,
        };
        let figures = self
            .cast
            .frame(&kit, &[unit], ui.input(|i| i.stable_dt).min(0.1) as f64);
        if figures.is_empty() {
            ui.label("Model unavailable in these packages");
            return;
        }
        *self.figures.lock().unwrap() = figures;
        show(ui, rect, shared);
        let height = look["height"].as_f64().unwrap_or(6.).max(0.5) as f32;
        let mut camera = crate::screens::new_character::camera_on(height, rect.aspect_ratio());
        camera.at.z /= self.zoom;
        shared.view = Some(WorldView {
            size: pixels(ui, rect),
            camera,
            sky: Sky::day(),
            fogged: true,
            ground: None,
            figures: Some(self.figures.clone()),
            particles: None,
            shapes: None,
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }

    /// Where the thing's seen from as it's turned.
    fn orbit(&self) -> Camera {
        let (aim, size) = self.scene.as_ref().map_or(([0.; 3], 8.), |s| (s.1, s.2));
        let mut camera = Camera {
            at: Vec3::ZERO,
            heading: 180. - self.angle.to_degrees(),
            tilt: -self.elevation.to_degrees(),
            fov: FOV,
            aspect: 1.,
        };
        let away = size * 0.6 / (FOV / 2.).to_radians().tan() / self.zoom;
        camera.at = Vec3::from(aim) - camera.forward() * away;
        camera
    }

    /// Shows what's built as play would, from `camera`.
    fn picture(&self, ui: &egui::Ui, rect: egui::Rect, shared: &mut Shared, mut camera: Camera) {
        let Some((scene, ..)) = &self.scene else { return };
        show(ui, rect, shared);
        camera.aspect = rect.aspect_ratio();
        shared.view = Some(WorldView {
            size: pixels(ui, rect),
            camera,
            sky: match self.night {
                true => Sky::at(&sky_at(MIDNIGHT)),
                false => Sky::day(),
            },
            fogged: false,
            ground: Some(scene.clone()),
            figures: None,
            particles: None,
            shapes: None,
        });
        // It's read and lit over a few frames, and its flames flicker.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }

    fn build(&mut self, c: &mut Catalog, k: Kind, v: &Value) -> Result<(), String> {
        let mut row = v.as_object().ok_or("there's nothing to show")?.clone();
        let mut made = Made::new(c, self.far && k == Kind::Object);
        match k {
            Kind::Object => {
                prepare_object(&mut row, None)?;
                self.info = object_details(&row, self.probe)?;
                made.object("draft:draft", &json!(row), [0.; 3], 0., 1.)?;
            }
            Kind::Structure => {
                let old = c.definition(k, word(v, "id"))?;
                c.build_floors(&mut row, Some(&old))?;
                self.info = c.plan_details(&row, self.probe)?;
                let plan = made.plan(c, &row, [0.; 3], 0.)?;
                if self.walking {
                    let ground = wanderdelve_ground::prepare(&plan);
                    let ground = wanderdelve_ground::place(Arc::new(ground), [0.; 3], 0.);
                    self.walk = Some(walk::Walk::new(ground));
                }
            }
            Kind::Template => {
                for o in v["objects"].as_array().into_iter().flatten() {
                    let at = [num(&o["at"][0]), num(&o["y"]), num(&o["at"][1])];
                    let scale = o["scale"].as_f64().unwrap_or(1.);
                    made.named(c, word(o, "type"), at, num(&o["yaw"]), scale)?;
                }
                for s in v["structures"].as_array().into_iter().flatten() {
                    let name = word(s, "structure");
                    let plan = c
                        .named("structures", name)
                        .ok_or_else(|| format!("No structure {name}"))?;
                    let at = [0, 1, 2].map(|k| num(&s["at"][k]));
                    made.plan(c, &plan, at, num(&s["turn"]))?;
                }
                for s in v["slabs"].as_array().into_iter().flatten() {
                    made.slab(s)?;
                }
            }
            _ => return Ok(()),
        }
        self.scenes += 1;
        self.scene = Some(made.scene(self.scenes));
        Ok(())
    }
}

/// What's being built, gathered to stand on the lawn.
struct Made {
    slug: String,
    scene: Scene,
    catalogue: Catalogue,
    /// Places that have to be in view, feet.
    points: Vec<[f64; 3]>,
    /// Whether objects are as they're drawn from afar.
    far: bool,
}

impl Made {
    fn new(c: &Catalog, far: bool) -> Self {
        let catalogue = c.set().map(crate::packages::catalogue);
        Self {
            slug: c.slug().to_owned(),
            scene: Scene {
                catalogue: Arc::default(),
                objects: vec![],
                structures: vec![],
                slabs: vec![],
            },
            catalogue: catalogue.map_or_else(Catalogue::default, |c| (*c).clone()),
            points: vec![],
            far,
        }
    }

    /// Stands object `record` at `at`, known by `kind`.
    fn object(
        &mut self,
        kind: &str,
        record: &Value,
        at: [f64; 3],
        yaw: f64,
        scale: f64,
    ) -> Result<(), String> {
        let mut recipe: Recipe = serde_json::from_value(record.clone()).map_err(|e| e.to_string())?;
        if self.far
            && let Some(low) = lofi_recipe(&recipe)
        {
            recipe = low;
        }
        let height = num(&record["height"]);
        let f = &record["footprint"];
        let wide = [&f["rect"][0], &f["rect"][1], &f["circle"]].map(num);
        let reach = wide.into_iter().fold(height / 2., f64::max).max(0.5) * scale;
        self.points.push([at[0] - reach, at[1], at[2] - reach]);
        self.points
            .push([at[0] + reach, at[1] + height * scale, at[2] + reach]);
        self.catalogue.recipes.insert(kind.to_owned(), Arc::new(recipe));
        self.scene.objects.push(PlacedObject {
            kind: kind.to_owned(),
            at,
            yaw,
            scale,
            height,
            looks: None,
            night: None,
        });
        Ok(())
    }

    /// Stands the object the packages know by `name` at `at`, as it is now, saved or not.
    fn named(&mut self, c: &Catalog, name: &str, at: [f64; 3], yaw: f64, scale: f64) -> Result<(), String> {
        let (slug, id) = wanderdelve_source::names::split(&self.slug, name);
        let kind = format!("{slug}:{id}");
        self.object(&kind, &Value::Object(c.built_object(name)?), at, yaw, scale)
    }

    fn plan(
        &mut self,
        c: &Catalog,
        row: &super::Obj,
        at: [f64; 3],
        turn: f64,
    ) -> Result<Arc<Structure>, String> {
        let mut plan = read_plan(row)?;
        plan.wear(c.set().map(|set| StructureLooks::of(set, c.slug())));
        let (s, cos) = turn.to_radians().sin_cos();
        for floor in &plan.floors {
            for o in &floor.objects {
                let [x, z] = o.at;
                let there = [
                    at[0] + x * cos - z * s,
                    at[1] + floor.y + o.up,
                    at[2] + x * s + z * cos,
                ];
                // One that isn't in these packages is only left out: the plan's still shown.
                let _ = self.named(c, &o.kind, there, o.yaw - turn.to_radians(), o.scale);
            }
        }
        let stood = wanderdelve_ground::place(Arc::new(wanderdelve_ground::prepare(&plan)), at, turn);
        if let Some((middle, radius)) = stood.sphere() {
            self.points.push(middle.map(|v| v - radius * 0.7));
            self.points.push(middle.map(|v| v + radius * 0.7));
        }
        let plan = Arc::new(plan);
        self.scene.structures.push(GhostStructure {
            placement: Placement {
                id: format!("built {}", self.scene.structures.len()),
                structure: word(&json!(row), "id").to_owned(),
                at,
                turn,
                tiles: vec![],
            },
            plan: plan.clone(),
            clash: false,
        });
        Ok(plan)
    }

    fn slab(&mut self, s: &Value) -> Result<(), String> {
        let slab = Slab::read(s.clone()).map_err(|e| e.to_string())?;
        let mut corners = vec![];
        wanderdelve_render::slabs::mesh::slab_mesh(&slab, 0, 1., None, &mut corners);
        self.points.extend(corners.iter().map(|c| c.at.map(f64::from)));
        self.scene.slabs.push(GhostSlab { slab, wrong: false });
        Ok(())
    }

    /// It all on the lawn, as scene `n`.
    fn scene(mut self, n: u64) -> (loader::Shared, [f32; 3], f32) {
        for s in &mut self.scene.structures {
            s.placement.structure = format!("{} {n}", s.placement.structure);
        }
        self.scene.catalogue = Arc::new(self.catalogue);
        let (aim, size) = framing(&self.points);
        (Arc::new(lawn::Lawn(self.scene)), aim, size)
    }
}

/// The view the window last drew.
fn show(ui: &egui::Ui, rect: egui::Rect, shared: &Shared) {
    if let Some(id) = shared.view_texture {
        let whole = egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.));
        ui.painter().image(id, rect, whole, Color32::WHITE);
    }
}

fn pixels(ui: &egui::Ui, rect: egui::Rect) -> (u32, u32) {
    let size = rect.size() * ui.ctx().pixels_per_point();
    (size.x as u32, size.y as u32)
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}
