//! The package's objects as pictures, on a shelf for each collection, where collections are made,
//! renamed, taken away, and written to files and read from them.
#[cfg(test)]
mod tests;

use super::{Catalog, Kind, Value, json, preview::object_corners};
use crate::{Shared, screens::edit::kind_button, theme, thumbnails::Wanted};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use wanderdelve_edit::{collections::Shelved, images::worn};
use wanderdelve_render::objects::{Catalogue, recipe::Recipe};

const TILE_PX: f32 = 96.;
/// How long reading objects for their pictures can take of a frame.
const BUDGET: Duration = Duration::from_millis(6);
/// What the things in no collection are called.
const LOOSE: &str = "In no collection";

/// An object read for its picture: what its thumbnail's known by, and what's drawn.
struct Read {
    key: String,
    catalogue: Arc<Catalogue>,
    height: f64,
    reach: f64,
}

/// What's asked of the package from the gallery.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Asked {
    Open(String),
    Rename(String, String),
    Uses(String),
    Remove(String),
    Export(String),
    Import,
}

#[derive(Default)]
pub(super) struct Gallery {
    /// The collection shown, or all of them.
    pub shelf: Option<String>,
    read: HashMap<String, Option<Read>>,
    /// The variant set opened, by its collection and name.
    open: Option<(String, String)>,
    /// A new collection's name, and one collection's new name, being typed.
    new: String,
    renaming: Option<(String, String)>,
    /// The collection to take away, and what uses what's in it.
    pub removing: Option<(String, Vec<String>)>,
    pub note: Option<String>,
}

/// Whether what's typed in `find`, in small letters, is in a thing's name, id, tags or collection.
pub(super) fn found(s: &Shelved, find: &str) -> bool {
    let rest = [&s.name, &s.id, &s.collection];
    let mut words = rest.into_iter().chain(&s.tags).chain(&s.set);
    words.any(|w| w.to_lowercase().contains(find))
}

/// `n` of a thing, as "1 object" or "3 objects".
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Object `id` as its thumbnail's drawn, wearing the images `c` has now.
fn read(c: &Catalog, id: &str) -> Option<Read> {
    let o = Value::Object(c.definition(Kind::Object, id).ok()?);
    let recipe: Recipe = serde_json::from_value(o.clone()).ok()?;
    let kept = c.set().map(crate::packages::catalogue).unwrap_or_default();
    let changed = c.changed_images();
    let mut catalogue = Catalogue {
        pictures: kept.pictures.clone(),
        ..Default::default()
    };
    let mut hash = DefaultHasher::new();
    o.to_string().hash(&mut hash);
    for image in worn(&o) {
        let drawn = match changed.get(image.as_str()) {
            Some(r) => super::painting::image_of(&json!(r)).map(Arc::new),
            None => kept.images.get(&image).cloned(),
        };
        if let Some(drawn) = drawn {
            drawn.rows.hash(&mut hash);
            catalogue.images.insert(image, drawn);
        }
    }
    let key = format!("{}:{id} {:x}", c.slug(), hash.finish());
    catalogue.recipes.insert(key.clone(), Arc::new(recipe));
    let points = object_corners(&o);
    let most = |of: fn(&[f64; 3]) -> f64, least| points.iter().map(of).fold(least, f64::max);
    Some(Read {
        key,
        catalogue: Arc::new(catalogue),
        height: most(|p| p[1], 1.),
        reach: most(|p| p[0].hypot(p[2]), 0.5),
    })
}

impl Gallery {
    /// Has the objects read again for their pictures, as after they're changed.
    pub fn look_again(&mut self) {
        self.read.clear();
        self.removing = None;
    }

    /// The gallery, of `objects` with `find` in them. Gives what's asked for in it.
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        c: &Catalog,
        (objects, images): (&[Shelved], &BTreeMap<String, usize>),
        find: &str,
    ) -> Option<Asked> {
        let mut asked = None;
        let mut names: BTreeSet<&str> = objects.iter().map(|o| o.collection.as_str()).collect();
        names.extend(images.keys().map(String::as_str));
        self.bar(ui, &names, &mut asked);
        if let Some(note) = &self.note {
            ui.label(note);
        }
        self.confirm(ui, &mut asked);
        ui.separator();
        let chosen = self.shelf.clone();
        let mut shelves: Vec<&str> = names.into_iter().filter(|n| !n.is_empty()).collect();
        shelves.push("");
        // A new one has nothing in it to be found by.
        if let Some(one) = &chosen {
            shelves = vec![one];
        }
        let start = Instant::now();
        egui::ScrollArea::vertical().id_salt("gallery").show(ui, |ui| {
            for name in shelves {
                let on_it = objects.iter().filter(|o| o.collection == name && found(o, find));
                let on_it: Vec<&Shelved> = on_it.collect();
                if on_it.is_empty() && (chosen.is_none() && (name.is_empty() || !find.is_empty())) {
                    continue;
                }
                ui.push_id(name, |ui| {
                    let held = objects.iter().filter(|o| o.collection == name).count();
                    let pictured = images.get(name).copied().unwrap_or_default();
                    self.shelf_bar(ui, name, held, pictured, &mut asked);
                    if held == 0 && pictured == 0 {
                        ui.label(theme::muted("Add an object at the left and it goes in here."));
                    }
                    self.tiles(ui, shared, c, &on_it, start, &mut asked);
                });
                ui.add_space(8.);
            }
        });
        asked
    }

    /// Which collection to show, a new one, and one from a file.
    fn bar(&mut self, ui: &mut egui::Ui, names: &BTreeSet<&str>, asked: &mut Option<Asked>) {
        let called = |name: &str| if name.is_empty() { LOOSE } else { name }.to_owned();
        ui.horizontal_wrapped(|ui| {
            let shown = self.shelf.as_deref().map_or("All of them".to_owned(), called);
            egui::ComboBox::from_label("Collection")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.shelf, None, "All of them");
                    for name in names {
                        ui.selectable_value(&mut self.shelf, Some((*name).to_owned()), called(name));
                    }
                });
            let label = ui.label("New collection");
            ui.add(egui::TextEdit::singleline(&mut self.new).desired_width(140.))
                .labelled_by(label.id);
            let name = self.new.trim().to_owned();
            if ui
                .add_enabled(!name.is_empty(), egui::Button::new("Start it"))
                .clicked()
            {
                self.shelf = Some(name.replace(['/', ':'], " "));
                self.new.clear();
            }
            if ui.button("Import a collection…").clicked() {
                *asked = Some(Asked::Import);
            }
        });
    }

    /// Asks before a collection's taken away.
    fn confirm(&mut self, ui: &mut egui::Ui, asked: &mut Option<Asked>) {
        let Some((name, uses)) = self.removing.clone() else {
            return;
        };
        let used = if uses.is_empty() {
            "Nothing else uses them.".to_owned()
        } else {
            format!("They're used by {}.", uses.join(", "))
        };
        ui.label(format!("Take away {name} and everything in it? {used}"));
        ui.horizontal(|ui| {
            if ui.button("Take it away").clicked() {
                *asked = Some(Asked::Remove(name));
            }
            if ui.button("Keep it").clicked() {
                self.removing = None;
            }
        });
    }

    /// A collection's name, what it holds, and what can be done with it.
    fn shelf_bar(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        objects: usize,
        images: usize,
        asked: &mut Option<Asked>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(if name.is_empty() { LOOSE } else { name });
            let held = [(objects, "object"), (images, "image")];
            let held = held.into_iter().filter(|(n, _)| *n > 0);
            let held: Vec<_> = held.map(|(n, what)| count(n, what)).collect();
            ui.label(theme::muted(held.join(", ")));
            if name.is_empty() || objects + images == 0 {
                return;
            }
            if let Some((from, to)) = self.renaming.as_mut().filter(|(from, _)| from == name) {
                let label = ui.label("Its new name");
                ui.add(egui::TextEdit::singleline(to).desired_width(140.))
                    .labelled_by(label.id);
                if ui.button("Rename it").clicked() {
                    *asked = Some(Asked::Rename(from.clone(), to.trim().to_owned()));
                }
                if ui.button("Never mind").clicked() {
                    self.renaming = None;
                }
                return;
            }
            let rename = ui.small_button("Rename");
            if rename
                .on_hover_text("Other packages that name its variant sets go on using the old name")
                .clicked()
            {
                self.renaming = Some((name.to_owned(), name.to_owned()));
            }
            if ui.small_button("Export…").clicked() {
                *asked = Some(Asked::Export(name.to_owned()));
            }
            if ui.small_button("Take away").clicked() {
                *asked = Some(Asked::Uses(name.to_owned()));
            }
        });
    }

    /// The objects on a shelf, each variant set one tile till it's opened.
    fn tiles(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        c: &Catalog,
        objects: &[&Shelved],
        start: Instant,
        asked: &mut Option<Asked>,
    ) {
        let mut sets: BTreeMap<&str, usize> = BTreeMap::new();
        for set in objects.iter().filter_map(|o| o.set.as_deref()) {
            *sets.entry(set).or_default() += 1;
        }
        let mut shown = BTreeSet::new();
        ui.horizontal_wrapped(|ui| {
            for o in objects {
                let set = o.set.as_deref().filter(|set| sets[set] > 1);
                let key = set.map(|set| (o.collection.clone(), set.to_owned()));
                let open = key.is_some() && key == self.open;
                let folded = set.is_some() && !open;
                if folded && !shown.insert(set) {
                    continue;
                }
                let name = match set {
                    Some(set) if folded => format!("{set} ({})", sets[set]),
                    _ => o.name.clone(),
                };
                let thumb = self.thumb(ui, shared, c, &o.id, start);
                ui.push_id(&o.id, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(TILE_PX + 16.);
                        let r = kind_button(ui, thumb, &name, TILE_PX, open);
                        if r.clicked() {
                            match key.filter(|_| folded) {
                                Some(set) => self.open = Some(set),
                                None => *asked = Some(Asked::Open(o.id.clone())),
                            }
                        }
                        if thumb.is_some() {
                            ui.add(egui::Label::new(theme::muted(&name)).truncate());
                        }
                    });
                });
            }
        });
    }

    /// Object `id`'s picture, read for where it's in view, as many as there's time for in a frame.
    fn thumb(
        &mut self,
        ui: &egui::Ui,
        shared: &mut Shared,
        c: &Catalog,
        id: &str,
        start: Instant,
    ) -> Option<egui::TextureId> {
        if !self.read.contains_key(id) {
            let next = egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::splat(TILE_PX));
            if !ui.is_rect_visible(next) {
                return None;
            }
            if start.elapsed() > BUDGET {
                ui.ctx().request_repaint();
                return None;
            }
            self.read.insert(id.to_owned(), read(c, id));
        }
        let read = self.read[id].as_ref()?;
        shared.thumbnails.get(Wanted {
            kind: read.key.clone(),
            catalogue: read.catalogue.clone(),
            height: read.height,
            reach: read.reach,
        })
    }

    /// Does what's asked for of the collections in `c`, as a step.
    pub fn act(&mut self, c: &mut Catalog, asked: Asked) -> Result<(), String> {
        self.note = None;
        match asked {
            Asked::Open(_) => {}
            Asked::Rename(from, to) => {
                let done = c.rename_collection(&from, &to);
                c.end_step();
                done?;
                self.renaming = None;
                if self.shelf.as_ref() == Some(&from) {
                    self.shelf = Some(to);
                }
            }
            Asked::Uses(name) => self.removing = Some((name.clone(), c.collection_uses(&name)?)),
            Asked::Remove(name) => {
                let done = c.remove_collection(&name);
                c.end_step();
                done?;
                (self.removing, self.shelf) = (None, None);
            }
            Asked::Export(name) => {
                let to = rfd::FileDialog::new()
                    .set_title("Export a collection")
                    .add_filter("Collection", &["json"])
                    .set_file_name(format!("{name}.json"))
                    .save_file();
                if let Some(to) = to {
                    self.export(c, &name, &to)?;
                }
            }
            Asked::Import => {
                let from = rfd::FileDialog::new()
                    .set_title("Import a collection")
                    .add_filter("Collection", &["json"])
                    .pick_file();
                if let Some(from) = from {
                    self.import(c, &from)?;
                }
            }
        }
        Ok(())
    }

    fn export(&mut self, c: &Catalog, name: &str, to: &Path) -> Result<(), String> {
        let file = c.export_collection(name)?;
        let text = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
        std::fs::write(to, text).map_err(|e| format!("couldn't write {}: {e}", to.display()))?;
        self.note = Some(format!("Exported {name} to {}.", to.display()));
        Ok(())
    }

    fn import(&mut self, c: &mut Catalog, from: &Path) -> Result<(), String> {
        let bytes = std::fs::read(from).map_err(|e| format!("couldn't read {}: {e}", from.display()))?;
        let file: Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("that isn't a collection: {e}"))?;
        let unnamed = from.file_stem().unwrap_or_default().to_string_lossy();
        let done = c.import_collection(&file, &unnamed);
        c.end_step();
        let came = done?;
        let (objects, images) = (count(came.objects, "object"), count(came.images, "new image"));
        self.note = Some(format!(
            "Imported {} with {objects} and {images}.",
            came.collection
        ));
        self.shelf = Some(came.collection);
        Ok(())
    }
}

/// Which collection `v` is in: one of `names`, none, or a new one by the name typed.
pub(super) fn pick_collection(ui: &mut egui::Ui, v: &mut Value, names: &BTreeSet<String>) {
    let held = super::word(v, "collection").to_owned();
    let mut now = held.clone();
    let typing = ui.scope_id().with("new collection");
    let mut typed: Option<String> = ui.data(|d| d.get_temp(typing)).flatten();
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Collection")
            .selected_text(if held.is_empty() { "None" } else { &held })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut now, String::new(), "None");
                for name in names {
                    ui.selectable_value(&mut now, name.clone(), name);
                }
            });
        match &mut typed {
            None => {
                if ui.button("New collection…").clicked() {
                    typed = Some(String::new());
                }
            }
            Some(name) => {
                let label = ui.label("Its name");
                ui.add(egui::TextEdit::singleline(name).desired_width(140.))
                    .labelled_by(label.id);
                let ready = !name.trim().is_empty();
                if ui.add_enabled(ready, egui::Button::new("Put it there")).clicked() {
                    now = name.trim().replace(['/', ':'], " ");
                    typed = None;
                } else if ui.button("Cancel").clicked() {
                    typed = None;
                }
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(typing, typed));
    if now != held {
        if now.is_empty() {
            v.as_object_mut().map(|v| v.remove("collection"));
        } else {
            v["collection"] = json!(now);
        }
    }
}
