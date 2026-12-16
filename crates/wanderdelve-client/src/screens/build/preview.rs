//! The game's character renderer and the meshes used by play, shown at the size of the draft.
mod lawn;
mod walk;
use super::{
    Catalog, Kind, Value,
    arranging::{Arranging, Solid},
    json,
    shaping::Shaping,
    word,
};
use crate::{
    Shared, WorldView,
    editor::{
        scene::{Scene, framing},
        view::{Shown, View},
    },
    theme,
};
use egui::{Color32, Pos2};
use glam::Vec3;
use std::sync::Arc;
use wanderdelve_edit::{
    catalog_objects::{object_details, prepare_object},
    catalog_structures::read_plan,
    object_parts::{corners, piece, piece_count},
    slab_shapes::SlabShape,
    template_parts::{Older, Part},
};
use wanderdelve_ground::{PlacedStructure, Placement, Slab, StructureLooks};
use wanderdelve_render::{
    Camera,
    characters::{
        cast::{Cast, Stance, Unit},
        figures::SharedFigures,
    },
    day_night::{MIDNIGHT, sky_at},
    ground::tiles::{GhostSlab, GhostStructure, PlacedObject},
    objects::{Catalogue, lofi::lofi_recipe, recipe::Recipe},
    sky::Sky,
};

/// How tall the person beside an object is, feet.
const PERSON_FT: f64 = 6.;
/// How wide the view is, top to bottom, turning round something and walking in it, degrees.
const FOV: f32 = 40.;
const WALK_FOV: f32 = 70.;

/// The corners of the boxes object `o`'s pieces fill, but for its holes.
pub(super) fn object_corners(o: &Value) -> Vec<[f64; 3]> {
    let pieces = (0..piece_count(o)).filter_map(|k| piece(o, k));
    pieces.filter(|p| !p.cut).flat_map(|p| corners(&p)).collect()
}

/// How far west of the middle `points` go, feet.
fn west(points: &[[f64; 3]]) -> f32 {
    points.iter().map(|p| -p[0]).fold(0., f64::max) as f32
}

/// Moves what the view aims at, so the place on the lawn it was held at, `from`, is under `p`.
pub(super) fn pan(eye: &mut Option<(Vec3, f32)>, shown: &Shown, from: [f64; 2], p: egui::Pos2) {
    if let (Some(to), Some((aim, _))) = (shown.on_level([p.x, p.y], 0.), eye) {
        aim.x += (from[0] - to[0]) as f32;
        aim.z += (from[1] - to[1]) as f32;
    }
}

/// How many shapes an object's been shown in before the lawn's new again.
const SHAPES_KEPT: u64 = 400;

/// What's built, standing on a lawn.
pub(super) struct Stand {
    pub lawn: Arc<lawn::Lawn>,
    /// Where to aim to see it all, and how far across it is, feet.
    pub aim: [f32; 3],
    pub size: f32,
    /// What a template's parts take up.
    pub solids: Vec<(Part, Solid)>,
    /// A template's structures that are older versions, and what it has that these packages don't.
    pub older: Vec<Older>,
    pub missing: Vec<String>,
}

#[derive(Default)]
pub(super) struct Preview {
    walking: bool,
    walk: Option<walk::Walk>,
    /// Whether it's being drawn on, arranged or shaped, not just looked at.
    editing: bool,
    /// A structure's floors, drawn on.
    pub drawing: super::drawing::Drawing,
    cast: Cast,
    figures: SharedFigures,
    /// Whether an object's shown with nobody beside it for scale, whether somebody's there now, and
    /// how far west of its middle it reaches, feet.
    alone: bool,
    beside: bool,
    reach: f32,
    pub(super) angle: f32,
    pub(super) elevation: f32,
    zoom: f32,
    far: bool,
    probe: [f64; 2],
    last: Value,
    /// A template's parts, arranged.
    pub arranging: Arranging,
    /// An object's pieces, shaped.
    pub shaping: Shaping,
    /// Where the view aims while it's arranged or shaped, and how far it is from there, none till
    /// it's been fitted.
    pub(super) eye: Option<(Vec3, f32)>,
    pub(super) scene: Option<Stand>,
    /// How many scenes there have been, so each one's structures are known apart.
    scenes: u64,
    night: bool,
    info: Value,
    error: Option<String>,
}

impl Preview {
    /// Ends a walk, or lets go of what's held on the plan. Gives whether there was either.
    pub fn escape(&mut self) -> bool {
        std::mem::take(&mut self.walking)
            || self.drawing.escape()
            || self.editing && (self.arranging.escape() || self.shaping.escape())
    }

    /// Whether a structure's being drawn on, a template arranged or an object shaped, where this is one.
    pub fn is_drawing(&self, kind: Kind) -> bool {
        matches!(kind, Kind::Structure | Kind::Template | Kind::Object) && self.editing
    }

    /// Lets go of what's held, as after an undo, when it may be gone.
    pub fn let_go(&mut self) {
        self.drawing.let_go();
        self.arranging.let_go();
        self.shaping.let_go();
    }

    /// Says why what was drawn didn't go in.
    pub fn refused(&mut self, kind: Kind, why: String) {
        match kind {
            Kind::Template => self.arranging.refused(why),
            Kind::Object => self.shaping.refused(why),
            _ => self.drawing.refused(why),
        }
    }

    /// Draws on a structure's floors, arranges a template or shapes an object, in all the room there
    /// is.
    pub fn draw_on(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        c: &mut Catalog,
        kind: Kind,
        v: &mut Value,
        lists: &super::drawing::Lists,
    ) {
        self.views(ui, kind);
        self.beside = false;
        if kind == Kind::Object {
            self.shape(ui, shared, c, v, &lists.pictures);
            return;
        }
        self.look_again(c, kind, v);
        if let Some(error) = &self.error {
            ui.colored_label(Color32::LIGHT_RED, error);
        }
        if kind == Kind::Template {
            self.arrange(ui, shared, c, v, lists);
            return;
        }
        self.drawing.draw(ui, v, lists, &c.recipes());
        self.drawing.sized(|kind| c.built_object(kind).map(Value::Object));
    }

    /// The ways to look at it.
    fn views(&mut self, ui: &mut egui::Ui, kind: Kind) {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.editing && !self.walking, "3D view")
                .clicked()
            {
                self.walking = false;
                self.editing = false;
                if kind == Kind::Object {
                    self.stand_again();
                }
            }
            let edit = match kind {
                Kind::Template => "Arrange",
                Kind::Object => "Shape",
                _ => "Edit plan",
            };
            if ui.selectable_label(self.editing, edit).clicked() {
                self.walking = false;
                self.editing = true;
                if kind == Kind::Object {
                    self.stand_again();
                }
            }
            if kind == Kind::Structure && ui.selectable_label(self.walking, "Walk").clicked() {
                self.walking = true;
                self.editing = false;
                self.last = Value::Null;
            }
        });
    }

    /// Has what's shown drawn on, arranged or shaped.
    pub fn edit(&mut self) {
        self.editing = true;
    }

    /// Has it stood afresh, for another way of looking at it.
    pub(super) fn stand_again(&mut self) {
        (self.last, self.scene, self.eye) = (Value::Null, None, None);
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
        let issues = self.info["problems"].as_array().into_iter().flatten();
        let missing = self.scene.iter().flat_map(|s| &s.missing);
        for issue in issues
            .filter_map(Value::as_str)
            .chain(missing.map(String::as_str))
        {
            ui.colored_label(Color32::LIGHT_RED, issue);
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
            if self.editing {
                // That's drawn in all the room there is, from the next frame.
                ui.ctx().request_repaint();
                return;
            }
        }
        let width = ui.available_width().max(60.);
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(width, width.clamp(180., 380.)),
            egui::Sense::click_and_drag(),
        );
        self.angle += response.drag_delta().x * 0.01;
        self.elevation = (self.elevation + response.drag_delta().y * 0.01).clamp(-1.55, 1.57);
        ui.painter().rect_filled(rect, 6., theme::PANEL);
        if character {
            self.unit(ui, rect, shared, c, kind, &v["look"]);
        } else {
            self.look_again(c, kind, v);
            ui.checkbox(&mut self.night, "At night");
            self.beside = false;
            if kind == Kind::Object {
                self.person_box(ui);
                self.stand_beside(ui, c);
            }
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
            stealthed: false,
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
            within: Default::default(),
            ground: None,
            figures: Some(self.figures.clone()),
            particles: None,
            shapes: None,
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }

    /// How far west of an object's middle the person beside it stands, feet.
    fn person_off(&self) -> f32 {
        self.reach + 2.5
    }

    /// How much to show for both an object and whoever's beside it, feet; none where nobody is.
    pub(super) fn room_beside(&self) -> f32 {
        if self.beside {
            2. * (self.person_off() + 2.)
        } else {
            0.
        }
    }

    /// A box to tick for someone to stand beside an object.
    pub(super) fn person_box(&mut self, ui: &mut egui::Ui) {
        let mut shown = !self.alone;
        if ui
            .checkbox(&mut shown, "Person for scale")
            .on_hover_text("Someone 6 ft tall")
            .changed()
        {
            self.alone = !shown;
        }
    }

    /// Stands someone beside an object for scale, facing the way it does, unless it's to be alone.
    pub(super) fn stand_beside(&mut self, ui: &egui::Ui, c: &Catalog) {
        self.beside = false;
        if self.alone {
            return;
        }
        let kit = c.set().map(crate::packages::kit).unwrap_or_default();
        let mut look = crate::look::BodyBase::of(&Default::default()).plain();
        look.insert("height".into(), json!(PERSON_FT));
        let look = Value::Object(look);
        let unit = Unit {
            id: 1,
            look: &look,
            npc: true,
            variants: 0,
            at: [-f64::from(self.person_off()), 0., 0.],
            yaw: 0.,
            stance: Stance::default(),
            hidden: false,
            stealthed: false,
        };
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        let figures = self.cast.frame(&kit, &[unit], f64::from(dt));
        self.beside = !figures.is_empty();
        *self.figures.lock().unwrap() = figures;
    }

    /// Where the thing's seen from as it's turned.
    fn orbit(&self) -> Camera {
        let (aim, size) = self.scene.as_ref().map_or(([0.; 3], 8.), |s| (s.aim, s.size));
        let size = size.max(self.room_beside());
        self.turned_round(Vec3::from(aim), away(size) / self.zoom)
    }

    /// The view of `aim` from `away` ft off, the way it's been turned.
    pub(super) fn turned_round(&self, aim: Vec3, away: f32) -> Camera {
        let mut camera = Camera {
            at: Vec3::ZERO,
            heading: 180. - self.angle.to_degrees(),
            tilt: -self.elevation.to_degrees(),
            fov: FOV,
            aspect: 1.,
        };
        camera.at = aim - camera.forward() * away;
        camera
    }

    /// Turns and zooms the view over `rect`, and fits it where it isn't yet, with `room` ft shown at
    /// the least, from `up` radians above level.
    pub(super) fn look_round(&mut self, ui: &egui::Ui, r: &egui::Response, room: f32, up: f32) {
        if self.eye.is_none() {
            let Some(stand) = &self.scene else { return };
            self.eye = Some((Vec3::from(stand.aim), away(stand.size.max(room))));
            (self.angle, self.elevation) = (0.45, up);
        }
        if r.dragged_by(egui::PointerButton::Secondary) || r.dragged_by(egui::PointerButton::Middle) {
            self.angle += r.drag_delta().x * 0.01;
            self.elevation = (self.elevation + r.drag_delta().y * 0.01).clamp(0.05, 1.55);
        }
        if let (true, Some((_, away))) = (r.hovered(), &mut self.eye) {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            *away = (*away / ((scroll * 0.004).exp() * zoom)).clamp(2., 900.);
        }
    }

    /// The view as it's been turned and moved, in `rect`.
    pub(super) fn seen_from(&self, rect: egui::Rect) -> Camera {
        let (aim, away) = self.eye.unwrap_or((Vec3::ZERO, 20.));
        let mut camera = self.turned_round(aim, away);
        camera.aspect = rect.aspect_ratio();
        camera
    }

    /// Stands object `v` on the lawn by itself, as something shown there and not put there, so it
    /// can change many times a second. Works out what's true of it, and what's wrong with it, only
    /// where it's `settled`.
    pub(super) fn show_shape(&mut self, c: &Catalog, v: &Value, settled: bool) -> Result<(), String> {
        let mut made = Made::new(c, false);
        let mut row = v.as_object().ok_or("there's nothing to show")?.clone();
        let sound = if settled {
            prepare_object(&mut row, None)
                .and_then(|()| object_details(&row, self.probe, &made.catalogue))
                .map(|info| self.info = info)
        } else {
            Ok(())
        };
        // Every shape's a kind of its own, as a kind's mesh is kept once it's made. After a lot of
        // them it starts again with a new lawn, which lets them go.
        self.scenes += 1;
        made.object(&format!("shape {}", self.scenes), &json!(row), [0.; 3], 0., 1.)?;
        // Whoever's beside it keeps still while it's dragged.
        let points = object_corners(v);
        if settled {
            self.reach = west(&points);
        }
        if self.scene.is_none() || self.scenes.is_multiple_of(SHAPES_KEPT) {
            let (aim, size) = framing(&points);
            let mut bare = Made::new(c, false);
            bare.scene.objects.clear();
            let (lawn, ..) = bare.scene(self.scenes);
            self.scene = Some(Stand {
                lawn: Arc::new(lawn),
                aim,
                size,
                solids: vec![],
                older: vec![],
                missing: vec![],
            });
        }
        if let Some(stand) = &self.scene {
            stand.lawn.ghost(made);
        }
        sound
    }

    /// What's true of the object shown: its triangles, parts and footholds.
    pub(super) fn info(&self) -> &Value {
        &self.info
    }

    /// Shows what's built as play would, from `camera`.
    pub(super) fn picture(&self, ui: &egui::Ui, rect: egui::Rect, shared: &mut Shared, mut camera: Camera) {
        let Some(stand) = &self.scene else { return };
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
            within: Default::default(),
            ground: Some(stand.lawn.clone()),
            figures: self.beside.then(|| self.figures.clone()),
            particles: None,
            shapes: None,
        });
        // It's read and lit over a few frames, and its flames flicker.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }

    fn build(&mut self, c: &mut Catalog, k: Kind, v: &Value) -> Result<(), String> {
        let mut row = v.as_object().ok_or("there's nothing to show")?.clone();
        let (mut missing, mut older) = (vec![], vec![]);
        let mut made = Made::new(c, self.far && k == Kind::Object);
        match k {
            Kind::Object => {
                prepare_object(&mut row, None)?;
                self.info = object_details(&row, self.probe, &made.catalogue)?;
                made.object("draft:draft", &json!(row), [0.; 3], 0., 1.)?;
            }
            Kind::Structure => {
                let old = c.definition(k, word(v, "id"))?;
                c.build_floors(&mut row, Some(&old))?;
                self.info = c.plan_details(&row, self.probe)?;
                let stood = made.plan(c, &row, [0.; 3], 0.)?;
                if self.walking {
                    self.walk = Some(walk::Walk::new(stood));
                }
            }
            Kind::Template => {
                (made, missing) = gathered(c, v);
                older = c.older_in(v);
            }
            _ => return Ok(()),
        }
        self.scenes += 1;
        let solids = std::mem::take(&mut made.solids);
        self.reach = west(&object_corners(v));
        let (lawn, aim, size) = made.scene(self.scenes);
        self.scene = Some(Stand {
            lawn: Arc::new(lawn),
            aim,
            size,
            solids,
            older,
            missing,
        });
        self.arranging.stood_again();
        Ok(())
    }
}

/// How far off to see something `size` ft across whole, feet.
pub(super) fn away(size: f32) -> f32 {
    size * 0.6 / (FOV / 2.).to_radians().tan()
}

/// Template `v`'s parts, and what's wrong with those that can't be shown.
pub(super) fn gathered(c: &mut Catalog, v: &Value) -> (Made, Vec<String>) {
    let (mut made, mut missing) = (Made::new(c, false), vec![]);
    let each = |key: &str| {
        v[key]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
    };
    for (k, o) in each("objects") {
        let at = [num(&o["at"][0]), num(&o["y"]), num(&o["at"][1])];
        let scale = o["scale"].as_f64().unwrap_or(1.);
        match made.named(c, word(&o, "type"), at, num(&o["yaw"]), scale) {
            Ok(solid) => made.solids.push((Part::Object(k), solid)),
            Err(why) => missing.push(why),
        }
    }
    for (k, s) in each("structures") {
        let name = word(&s, "structure");
        let at = [0, 1, 2].map(|k| num(&s["at"][k]));
        let plan = c
            .named("structures", name)
            .ok_or_else(|| format!("no structure {name}"));
        match plan.and_then(|plan| made.plan(c, &plan, at, num(&s["turn"]))) {
            Ok(stood) => made
                .solids
                .push((Part::Structure(k), Solid::Structure(Box::new(stood)))),
            Err(why) => missing.push(why),
        }
    }
    for (k, s) in each("slabs") {
        let shape = serde_json::from_value::<SlabShape>(s.clone()).map_err(|e| e.to_string());
        match made.slab(&s).and(shape) {
            Ok(shape) => made.solids.push((Part::Slab(k), Solid::Slab(Box::new(shape)))),
            Err(why) => missing.push(why),
        }
    }
    (made, missing)
}

/// What's being built, gathered to stand on the lawn.
pub(super) struct Made {
    slug: String,
    scene: Scene,
    solids: Vec<(Part, Solid)>,
    catalogue: Catalogue,
    /// Places that have to be in view, feet.
    points: Vec<[f64; 3]>,
    /// Whether objects are as they're drawn from afar.
    far: bool,
}

impl Made {
    fn new(c: &Catalog, far: bool) -> Self {
        let kept = c.set().map(crate::packages::catalogue);
        let mut catalogue = kept.map_or_else(Catalogue::default, |kept| (*kept).clone());
        for (id, image) in c.changed_images() {
            match image.and_then(|r| super::painting::image_of(&json!(r))) {
                Some(image) => catalogue.images.insert(id.to_owned(), Arc::new(image)),
                None => catalogue.images.remove(id),
            };
        }
        Self {
            slug: c.slug().to_owned(),
            scene: Scene {
                catalogue: Arc::default(),
                objects: vec![],
                structures: vec![],
                slabs: vec![],
            },
            solids: vec![],
            catalogue,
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
    ) -> Result<Solid, String> {
        let mut recipe: Recipe = serde_json::from_value(record.clone()).map_err(|e| e.to_string())?;
        if self.far
            && let Some(low) = lofi_recipe(&recipe)
        {
            recipe = low;
        }
        let height = num(&record["height"]);
        let f = &record["footprint"];
        let wide = [&f["rect"][0], &f["rect"][1], &f["circle"]].map(num);
        let wide = wide.into_iter().fold(0.5, f64::max);
        let reach = wide.max(height / 2.) * scale;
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
        Ok(Solid::Object {
            foot: at,
            reach: wide * scale,
            height: (height * scale).max(1.),
        })
    }

    /// Stands the object the packages know by `name` at `at`, as it is now, saved or not.
    fn named(
        &mut self,
        c: &Catalog,
        name: &str,
        at: [f64; 3],
        yaw: f64,
        scale: f64,
    ) -> Result<Solid, String> {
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
    ) -> Result<PlacedStructure, String> {
        let mut plan = read_plan(row)?;
        plan.wear(c.set().map(|set| StructureLooks::of(set, c.slug())));
        let (s, cos) = turn.to_radians().sin_cos();
        for floor in &mut plan.floors {
            for o in &mut floor.objects {
                let [x, z] = o.at;
                let there = [
                    at[0] + x * cos - z * s,
                    at[1] + floor.y + o.up,
                    at[2] + x * s + z * cos,
                ];
                // One that isn't in these packages is only left out: the plan's still shown.
                let _ = self.named(c, &o.kind, there, o.yaw - turn.to_radians(), o.scale);
                // As what's drawn is known, to find its holes by.
                o.kind = wanderdelve_source::names::qualify(&self.slug, &o.kind);
            }
        }
        let stood = wanderdelve_ground::place(Arc::new(wanderdelve_ground::prepare(&plan)), at, turn);
        if let Some((middle, radius)) = stood.sphere() {
            self.points.push(middle.map(|v| v - radius * 0.7));
            self.points.push(middle.map(|v| v + radius * 0.7));
        }
        self.scene.structures.push(GhostStructure {
            placement: Placement {
                id: format!("built {}", self.scene.structures.len()),
                structure: word(&json!(row), "id").to_owned(),
                at,
                turn,
                tiles: vec![],
            },
            plan: Arc::new(plan),
            clash: false,
        });
        Ok(stood)
    }

    fn slab(&mut self, s: &Value) -> Result<(), String> {
        let slab = Slab::read(s.clone()).map_err(|e| e.to_string())?;
        let mut corners = vec![];
        wanderdelve_render::slabs::mesh::slab_mesh(&slab, 0, 1., None, &mut corners);
        self.points.extend(corners.iter().map(|c| c.at.map(f64::from)));
        self.scene.slabs.push(GhostSlab { slab, wrong: false });
        Ok(())
    }

    /// It all, to be shown on a lawn and not put there.
    fn ghosts(mut self) -> Scene {
        self.scene.catalogue = Arc::new(self.catalogue);
        self.scene
    }

    /// It all on the lawn, as scene `n`.
    fn scene(mut self, n: u64) -> (lawn::Lawn, [f32; 3], f32) {
        for s in &mut self.scene.structures {
            s.placement.structure = format!("{} {n}", s.placement.structure);
        }
        self.scene.catalogue = Arc::new(self.catalogue);
        let (aim, size) = framing(&self.points);
        (lawn::Lawn::new(self.scene), aim, size)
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
