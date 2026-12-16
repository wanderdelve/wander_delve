//! The game's character renderer and the meshes used by play, shown at the size of the draft.
mod walk;
use super::{Catalog, Kind, Value, json, word};
use crate::{Shared, WorldView, theme};
use egui::{Color32, Pos2, Vec2};
use glam::{Mat3, Vec3};
use wanderdelve_edit::{
    catalog_objects::{object_details, prepare_object},
    catalog_structures::read_plan,
};
use wanderdelve_ground::{Slab, StructureLooks};
use wanderdelve_render::{
    characters::{
        cast::{Cast, Stance, Unit},
        figures::SharedFigures,
    },
    objects::{build::object_mesh, lofi::lofi_recipe, recipe::Recipe},
    sky::Sky,
    slabs::mesh::{SlabVertex, slab_mesh},
    structures,
};

struct Face {
    at: [Vec3; 3],
    rgb: Vec3,
}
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
    faces: Vec<Face>,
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
            self.faces.clear();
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
            if self.walking
                && self.error.is_none()
                && let Some(walk) = &mut self.walk
            {
                walk.draw(ui, &response, &self.faces);
                return;
            }
            self.picture(ui, rect);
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
        if let Some(id) = shared.view_texture {
            ui.painter().image(
                id,
                rect,
                egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let scale = ui.ctx().pixels_per_point();
        let height = look["height"].as_f64().unwrap_or(6.).max(0.5) as f32;
        let mut camera = crate::screens::new_character::camera_on(height, rect.aspect_ratio());
        camera.at.z /= self.zoom;
        shared.view = Some(WorldView {
            size: ((rect.width() * scale) as u32, (rect.height() * scale) as u32),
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

    fn build(&mut self, c: &mut Catalog, k: Kind, v: &Value) -> Result<(), String> {
        let mut row = v.as_object().unwrap().clone();
        match k {
            Kind::Object => {
                prepare_object(&mut row, None)?;
                self.info = object_details(&row, self.probe)?;
                self.object(json!(row), Vec3::ZERO, 0., 1.)?;
            }
            Kind::Structure => {
                let old = c.definition(k, word(v, "id"))?;
                c.build_floors(&mut row, Some(&old))?;
                self.info = c.plan_details(&row, self.probe)?;
                self.plan(c, &row, Vec3::ZERO, 0.)?;
            }
            Kind::Template => {
                for o in v["objects"].as_array().into_iter().flatten() {
                    let obj = c.built_object(word(o, "type"))?;
                    let at = Vec3::new(num(&o["at"][0]), num(&o["y"]), num(&o["at"][1]));
                    self.object(
                        json!(obj),
                        at,
                        num(&o["yaw"]),
                        o["scale"].as_f64().unwrap_or(1.) as f32,
                    )?;
                }
                for s in v["structures"].as_array().into_iter().flatten() {
                    let name = word(s, "structure");
                    let plan = c
                        .named("structures", name)
                        .ok_or_else(|| format!("No structure {name}"))?;
                    self.plan(
                        c,
                        &plan,
                        Vec3::new(num(&s["at"][0]), num(&s["at"][1]), num(&s["at"][2])),
                        num(&s["turn"]).to_radians(),
                    )?;
                }
                for s in v["slabs"].as_array().into_iter().flatten() {
                    let mut corners = vec![];
                    let slab = Slab::read(s.clone()).map_err(|e| e.to_string())?;
                    slab_mesh(&slab, 0, 1., None, &mut corners);
                    self.surface(&corners, Vec3::ZERO, 0.);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn object(&mut self, v: Value, at: Vec3, yaw: f32, scale: f32) -> Result<(), String> {
        let mut recipe: Recipe = serde_json::from_value(v).map_err(|e| e.to_string())?;
        if self.far
            && let Some(low) = lofi_recipe(&recipe)
        {
            recipe = low;
        }
        if let Some(m) = object_mesh(&recipe, &[]) {
            let turn = Mat3::from_rotation_y(yaw);
            for (i, points) in m.positions.as_chunks::<3>().0.iter().enumerate() {
                self.faces.push(Face {
                    at: std::array::from_fn(|j| at + turn * Vec3::from(points[j]) * scale),
                    rgb: Vec3::from(m.colors[i * 3]),
                });
            }
        }
        Ok(())
    }

    fn plan(&mut self, c: &Catalog, row: &super::Obj, at: Vec3, turn: f32) -> Result<(), String> {
        let mut plan = read_plan(row)?;
        plan.wear(c.set().map(|set| StructureLooks::of(set, c.slug())));
        if self.walking {
            let ground = wanderdelve_ground::place(
                std::sync::Arc::new(wanderdelve_ground::prepare(&plan)),
                [0.; 3],
                0.,
            );
            self.walk = Some(walk::Walk::new(ground));
        }
        for floor in &plan.floors {
            for object in &floor.objects {
                if let Ok(r) = c.built_object(&object.kind) {
                    let offset = Vec3::new(
                        object.at[0] as f32,
                        (floor.y + object.up) as f32,
                        object.at[1] as f32,
                    );
                    self.object(
                        Value::Object(r),
                        at + Mat3::from_rotation_y(-turn) * offset,
                        object.yaw as f32 - turn,
                        object.scale as f32,
                    )?;
                }
            }
        }
        for p in structures::build(&plan).parts {
            self.surface(&p.corners, at, turn);
        }
        Ok(())
    }
    fn surface(&mut self, verts: &[SlabVertex], at: Vec3, turn: f32) {
        let rot = Mat3::from_rotation_y(-turn);
        for tri in verts.as_chunks::<3>().0 {
            self.faces.push(Face {
                at: std::array::from_fn(|j| at + rot * Vec3::from(tri[j].at)),
                rgb: Vec3::new(0.55, 0.45, 0.33),
            });
        }
    }
    fn picture(&self, ui: &egui::Ui, rect: egui::Rect) {
        if self.faces.is_empty() {
            return;
        }
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for p in self.faces.iter().flat_map(|f| f.at) {
            min = min.min(p);
            max = max.max(p);
        }
        let middle = (min + max) * 0.5;
        let scale = self.zoom * rect.width().min(rect.height()) * 0.95 / (max - min).length().max(0.01);
        let rot = Mat3::from_rotation_x(self.elevation) * Mat3::from_rotation_y(self.angle);
        let mut tris: Vec<_> = self
            .faces
            .iter()
            .map(|f| {
                let p = f.at.map(|p| rot * (p - middle));
                let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                let light = 0.35 + 0.65 * normal.dot(Vec3::new(-0.4, 0.75, 0.5)).abs();
                let [r, g, b] = (f.rgb * light).to_array().map(|x| (x.sqrt() * 255.) as u8);
                ((p[0] + p[1] + p[2]).z, p, Color32::from_rgb(r, g, b))
            })
            .collect();
        tris.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut mesh = egui::Mesh::default();
        for (_, p, color) in tris {
            let i = mesh.vertices.len() as u32;
            for x in p {
                mesh.colored_vertex(rect.center() + Vec2::new(x.x, -x.y) * scale, color);
            }
            mesh.add_triangle(i, i + 1, i + 2);
        }
        ui.painter_at(rect).add(mesh);
    }
}
fn num(v: &Value) -> f32 {
    v.as_f64().unwrap_or_default() as f32
}
