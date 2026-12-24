//! Saving what's picked as a template, as the old browser editor asked it: what it holds and how
//! big it is, a new template's name and collection, or the package's own template it replaces
//! and what that changes, and whether it keeps the ground under it.

use std::sync::Arc;

use wanderdelve_edit::scene::{Scene, framing};
use wanderdelve_edit::slab_shapes::SlabShape;
use wanderdelve_edit::templates::Template;
use wanderdelve_render::ground::tiles::{GhostSlab, GhostStructure, PlacedObject};

use crate::Shared;
use crate::screens::widgets::count;

use super::EditScreen;
use crate::editor::picked;
use crate::editor::template_diff::{changes, footprint};
use crate::editor::template_tool::Chosen;

/// The collection a template goes in when none's chosen.
const HOME: &str = "my templates";

/// The template being saved, and how.
pub(super) struct Saving {
    template: Template,
    name: String,
    collection: String,
    /// A new collection's name, when one's being made.
    new_collection: Option<String>,
    /// The package's own template it replaces, by id, when replacing one.
    replacing: Option<String>,
    with_ground: bool,
    /// The template standing on nothing, to show it turning: known by its key, where to aim and
    /// how much to fit.
    scene: Option<(String, wanderdelve_render::ground::loader::Shared, [f32; 3], f32)>,
}

/// How fast the picture turns, degrees a second.
const TURN_DEG_S: f64 = 30.0;
/// How big it's shown, points.
const PICTURE_PX: f32 = 192.0;

impl EditScreen {
    /// Starts saving what's picked as a template.
    pub(super) fn ask_template(&mut self) {
        match self.capture(false) {
            Ok(template) => {
                let scene = self.scene_of(&template);
                self.saving = Some(Saving {
                    template,
                    name: String::new(),
                    collection: HOME.to_string(),
                    new_collection: None,
                    replacing: None,
                    with_ground: false,
                    scene,
                })
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// Template `t` standing on nothing, unturned, to show it: its objects as they're drawn, once
    /// they are, and its structures with their plans.
    fn scene_of(
        &mut self,
        t: &Template,
    ) -> Option<(String, wanderdelve_render::ground::loader::Shared, [f32; 3], f32)> {
        let catalogue = self.catalogue.clone().unwrap_or_default();
        let objects = self.objects.clone();
        let editing = self.editing.as_mut()?;
        let slug = editing.slug().to_string();
        let laid = editing.preview(t, &[0.0, 0.0, 0.0], 0.0).ok()?;
        let mut points = Vec::new();
        let placed: Vec<PlacedObject> = laid
            .objects
            .iter()
            .map(|p| {
                let (s, id) = wanderdelve_source::names::split(&slug, &p.kind);
                let kind = format!("{s}:{id}");
                let height = objects.as_ref().map_or(0.0, |o| o.height(&kind));
                let y = p.y().unwrap_or(p.lift);
                points.push([p.x(), y, p.z()]);
                points.push([p.x(), y + height * p.scale, p.z()]);
                let (looks, night) = wanderdelve_ground::Thing::own_looks(p);
                PlacedObject {
                    kind,
                    at: [p.x(), y, p.z()],
                    yaw: p.turn.to_radians(),
                    tilt: p.tilt.to_radians(),
                    spin: p.spin.to_radians(),
                    scale: p.scale,
                    height,
                    looks,
                    night,
                    only_for: None,
                }
            })
            .collect();
        let mut structures = Vec::new();
        for s in &laid.structures {
            let Ok(plan) = editing.plan(&s.structure) else {
                continue;
            };
            let standing =
                wanderdelve_ground::place(Arc::new(wanderdelve_ground::prepare(&plan)), s.at, s.turn);
            if let Some((middle, radius)) = standing.sphere() {
                points.push([middle[0] - radius, middle[1] - radius / 2.0, middle[2] - radius]);
                points.push([middle[0] + radius, middle[1] + radius / 2.0, middle[2] + radius]);
            }
            structures.push(GhostStructure {
                placement: wanderdelve_ground::Placement {
                    id: String::new(),
                    structure: s.structure.clone(),
                    at: s.at,
                    turn: s.turn,
                    tiles: Vec::new(),
                },
                plan,
                clash: false,
            });
        }
        for s in &laid.slabs {
            let shape: Option<SlabShape> = serde_json::from_value(serde_json::Value::Object(s.clone())).ok();
            points.extend(shape.iter().flat_map(SlabShape::top));
        }
        let slabs: Vec<GhostSlab> = laid
            .slabs
            .iter()
            .filter_map(|s| wanderdelve_ground::Slab::read(serde_json::Value::Object(s.clone())).ok())
            .map(|slab| GhostSlab { slab, wrong: false })
            .collect();
        let (aim, size) = framing(&points);
        self.scenes += 1;
        let scene = Scene {
            catalogue,
            objects: placed,
            structures,
            slabs,
        };
        Some((format!("template {}", self.scenes), Arc::new(scene), aim, size))
    }

    /// What's picked as a template, keeping the ground under it if `with_ground`.
    fn capture(&mut self, with_ground: bool) -> Result<Template, String> {
        let editing = self.editing.as_mut().ok_or("nothing's open")?;
        let objects = picked::objects(&self.pick.picked);
        let structures = picked::structure_ids(&self.pick.picked);
        let slabs = picked::slab_ids(&self.pick.picked);
        editing.capture_template("new template", &objects, &structures, &slabs, with_ground)
    }

    /// The window saving what's picked as a template, while it's open.
    pub(super) fn save_template_window(&mut self, ctx: &egui::Context, shared: &mut Shared) {
        let Some(mut saving) = self.saving.take() else {
            return;
        };
        let Some(editing) = &self.editing else {
            return;
        };
        let slug = editing.slug().to_string();
        let own: Vec<_> = editing
            .templates()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.package == slug)
            .collect();
        let mut collections: Vec<String> = own.iter().filter_map(|e| e.collection.clone()).collect();
        collections.push(HOME.to_string());
        collections.sort();
        collections.dedup();
        let old = saving.replacing.as_ref().and_then(|id| editing.template(id).ok());
        let (mut open, mut keep, mut ground) = (true, false, saving.with_ground);
        egui::Window::new("Save as template")
            .open(&mut open)
            .collapsible(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                if let Some((key, scene, aim, size)) = &saving.scene {
                    let heading = (ctx.input(|i| i.time) * TURN_DEG_S % 360.0) as f32;
                    shared.thumbnails.turning = Some(crate::thumbnails::Turning {
                        key: key.clone(),
                        scene: scene.clone(),
                        aim: *aim,
                        size: *size,
                        heading,
                    });
                    let side = egui::vec2(PICTURE_PX, PICTURE_PX);
                    match shared.thumbnails.turned_picture(key) {
                        Some(id) => {
                            ui.image(egui::load::SizedTexture::new(id, side));
                        }
                        None => {
                            ui.allocate_space(side);
                        }
                    }
                }
                let t = &saving.template;
                let f = footprint(t);
                ui.label(format!(
                    "{}, {} and {}, over {}: {} × {} ft",
                    count(t.objects.len(), "object"),
                    count(t.structures.len(), "structure"),
                    count(t.slabs.len(), "slab"),
                    count(f.cells, "cell"),
                    f.across,
                    f.deep
                ));
                ui.horizontal(|ui| {
                    if ui.selectable_label(saving.replacing.is_none(), "New").clicked() {
                        saving.replacing = None;
                    }
                    let replace = ui.add_enabled(
                        !own.is_empty(),
                        egui::Button::selectable(saving.replacing.is_some(), "Replace one"),
                    );
                    if replace.clicked() && saving.replacing.is_none() {
                        saving.replacing = own.first().map(|e| e.id.clone());
                    }
                });
                match &mut saving.replacing {
                    None => {
                        ui.horizontal(|ui| {
                            let label = ui.label("Name");
                            ui.add(egui::TextEdit::singleline(&mut saving.name).hint_text("new template"))
                                .labelled_by(label.id);
                        });
                        let shown = match &saving.new_collection {
                            Some(_) => "New collection…".to_string(),
                            None => saving.collection.clone(),
                        };
                        egui::ComboBox::from_label("Collection")
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                for c in &collections {
                                    if ui.selectable_label(*c == saving.collection, c).clicked() {
                                        saving.collection = c.clone();
                                        saving.new_collection = None;
                                    }
                                }
                                if ui.selectable_label(false, "New collection…").clicked() {
                                    saving.new_collection = Some(String::new());
                                }
                            });
                        if let Some(name) = &mut saving.new_collection {
                            ui.horizontal(|ui| {
                                let label = ui.label("Collection name");
                                ui.add(egui::TextEdit::singleline(name).hint_text("new collection"))
                                    .labelled_by(label.id);
                            });
                        }
                    }
                    Some(id) => {
                        let shown = own
                            .iter()
                            .find(|e| e.id == *id)
                            .map(|e| e.name.clone())
                            .unwrap_or_default();
                        egui::ComboBox::from_label("Replaces")
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                for e in &own {
                                    let text =
                                        format!("{} ({})", e.name, e.collection.as_deref().unwrap_or(HOME));
                                    ui.selectable_value(id, e.id.clone(), text);
                                }
                            });
                        if let Some(old) = &old {
                            let name_of = |kind: &str| {
                                let (s, k) = wanderdelve_source::names::split(&slug, kind);
                                let full = format!("{s}:{k}");
                                self.objects
                                    .as_ref()
                                    .map_or(full.clone(), |o| o.name(&full).to_string())
                            };
                            let rows = changes(old, &saving.template, name_of);
                            for c in &rows {
                                let (sign, n) = match c.after > c.before {
                                    true => ("+", c.after - c.before),
                                    false => ("−", c.before - c.after),
                                };
                                ui.label(format!("{sign}{n} {} ({} → {})", c.label, c.before, c.after));
                            }
                            if rows.is_empty() {
                                ui.label("The same things, though some may have moved or turned");
                            }
                            let (was, now) = (footprint(old), footprint(&saving.template));
                            if (was.across, was.deep) != (now.across, now.deep) {
                                ui.label(format!(
                                    "{} × {} ft → {} × {} ft",
                                    was.across, was.deep, now.across, now.deep
                                ));
                            }
                        }
                    }
                }
                ui.checkbox(&mut ground, "Keep the ground under it")
                    .on_hover_text("Stamping it shapes the ground as it is here");
                ui.separator();
                let verb = if saving.replacing.is_some() {
                    "Replace it"
                } else {
                    "Make it"
                };
                keep = ui.button(verb).clicked();
            });
        if ground != saving.with_ground {
            match self.capture(ground) {
                Ok(t) => {
                    saving.scene = self.scene_of(&t);
                    saving.template = t;
                    saving.with_ground = ground;
                }
                Err(e) => self.problem = Some(e),
            }
        }
        if keep && self.keep_template(&saving, old) {
            return;
        }
        if open {
            self.saving = Some(saving);
        }
    }

    /// Saves the template `saving` makes, in place of `old` where it replaces one, and chooses it
    /// to stamp. Gives whether it did.
    fn keep_template(&mut self, saving: &Saving, old: Option<Template>) -> bool {
        let Some(editing) = &mut self.editing else {
            return false;
        };
        let mut t = saving.template.clone();
        match &old {
            Some(old) => {
                t.name = old.name.clone();
                t.collection = old.collection.clone();
                t.tags = old.tags.clone();
                t.notes = old.notes.clone();
            }
            None => {
                let name = saving.name.trim();
                t.name = if name.is_empty() {
                    "new template".into()
                } else {
                    name.into()
                };
                let collection = match &saving.new_collection {
                    Some(c) if !c.trim().is_empty() => c.trim().to_string(),
                    Some(_) => "new collection".to_string(),
                    None => saving.collection.clone(),
                };
                t.collection = Some(collection);
            }
        }
        let name = t.name.clone();
        match editing.save_template(t, saving.replacing.as_deref()) {
            Ok(id) => {
                if let Ok(saved) = editing.template(&id) {
                    self.template.arm(Chosen { id, name }, saved);
                    self.template.stamped();
                }
                self.problem = None;
                true
            }
            Err(e) => {
                self.problem = Some(e);
                false
            }
        }
    }
}
