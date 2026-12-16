//! Open a package source folder. Only one editor owns its records at a time.
mod arranging;
mod drawing;
mod fields;
mod gallery;
mod painting;
mod preview;
mod shaping;
mod units;

use super::{edit::EditScreen, records::RecordsScreen};
use crate::{
    Shared,
    form::Obj,
    screen::{Nav, Screen},
    theme,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};
use wanderdelve_edit::{
    catalog::{Catalog, Named},
    catalog_definitions::Definition as Kind,
    collections::Shelved,
};

#[derive(Default)]
pub struct Build {
    folder: String,
    package: Option<(String, Vec<String>)>,
    error: Option<String>,
}

const TABS: [(Kind, &str); 7] = [
    (Kind::Creature, "Creatures"),
    (Kind::Npc, "NPCs"),
    (Kind::Object, "Objects"),
    (Kind::Image, "Images"),
    (Kind::Structure, "Structures"),
    (Kind::Template, "Templates"),
    (Kind::StructureCollection, "Structure collections"),
];

impl Screen for Build {
    fn title(&self) -> &str {
        "Build"
    }
    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let mut nav = Nav::Stay;
        ui.label("Open the source folder containing package.json.");
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Package folder");
            let path = ui
                .add(egui::TextEdit::singleline(&mut self.folder).desired_width(420.))
                .labelled_by(label.id);
            if path.changed() {
                self.package = None;
                self.error = None;
            }
            let browse = ui.button("Browse…").clicked() && choose_folder(&mut self.folder);
            if browse
                || ui.button("Open package").clicked()
                || path.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                self.package = None;
                self.error = None;
                match Catalog::open(Path::new(&self.folder))
                    .and_then(|mut c| Ok((c.slug().to_string(), c.lands()?)))
                {
                    Ok(p) => self.package = Some(p),
                    Err(e) => self.error = Some(e),
                }
            }
        });
        if let Some((name, lands)) = &self.package {
            ui.heading(name);
            let folder = Path::new(&self.folder);
            ui.horizontal_wrapped(|ui| {
                for (kind, title) in TABS {
                    if ui.button(title).clicked() {
                        match Library::open(folder, kind, shared) {
                            Ok(lib) => nav = Nav::open(lib),
                            Err(e) => self.error = Some(e),
                        }
                    }
                }
                if ui.button("Records").clicked() {
                    nav = Nav::open(RecordsScreen::open(folder));
                }
            });
            if !lands.is_empty() {
                ui.heading("Lands");
                for land in lands {
                    if ui.button(land).clicked() {
                        nav = Nav::open(EditScreen::open(folder, Some(land.clone())));
                    }
                }
            }
        }
        if let Some(e) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, e);
        }
        nav
    }
}

fn choose_folder(folder: &mut String) -> bool {
    if let Some(path) = rfd::FileDialog::new()
        .set_title("Package source folder")
        .pick_folder()
    {
        *folder = path.to_string_lossy().into_owned();
        true
    } else {
        false
    }
}

fn word<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}

/// The definitions to pick from. A structure's old versions, kept for where they're placed, can't be
/// changed, so they stay out.
fn rows(c: &Catalog, kind: Kind) -> Result<Vec<Named>, String> {
    let mut rows = c.definitions(kind)?;
    if kind == Kind::Structure {
        rows.retain(|r| {
            c.definition(kind, &r.id)
                .is_ok_and(|d| !d.contains_key("revisionOf"))
        });
    }
    Ok(rows)
}

struct Library {
    catalog: Catalog,
    kind: Kind,
    rows: Vec<Named>,
    choices: fields::Choices,
    filter: String,
    name: String,
    id: String,
    original: Value,
    draft: Value,
    preview: preview::Preview,
    painter: painting::Painter,
    gallery: gallery::Gallery,
    /// The objects or images shown as their shelves have them, and how many images each collection
    /// of objects has.
    shelved: Vec<Shelved>,
    pictured: BTreeMap<String, usize>,
    /// The definition the preview's of.
    shown: (Kind, String),
    error: Option<String>,
    removing: Option<Vec<String>>,
    leaving: bool,
}

impl Library {
    fn open(folder: &Path, kind: Kind, shared: &Shared) -> Result<Self, String> {
        let mut catalog = Catalog::open(folder)?;
        let error = catalog.read_among(&[shared.folders.packages()]).err();
        let rows = rows(&catalog, kind)?;
        let choices = fields::Choices::read(&mut catalog, kind)?;
        let mut lib = Self {
            catalog,
            kind,
            rows,
            choices,
            filter: String::new(),
            name: String::new(),
            id: String::new(),
            original: Value::Null,
            draft: Value::Null,
            preview: Default::default(),
            painter: Default::default(),
            gallery: Default::default(),
            shelved: vec![],
            pictured: BTreeMap::new(),
            shown: (kind, String::new()),
            error,
            removing: None,
            leaving: false,
        };
        lib.shelve()?;
        Ok(lib)
    }

    /// Reads which collection each object or image is in.
    fn shelve(&mut self) -> Result<(), String> {
        self.gallery.look_again();
        self.shelved.clear();
        self.pictured.clear();
        if matches!(self.kind, Kind::Object | Kind::Image) {
            self.shelved = self.catalog.shelved(self.kind)?;
        }
        if self.kind == Kind::Object {
            for image in self.catalog.shelved(Kind::Image)? {
                *self.pictured.entry(image.collection).or_default() += 1;
            }
            self.pictured.remove("");
        }
        Ok(())
    }

    fn select(&mut self, id: &str) -> Result<(), String> {
        let mut v = Value::Object(self.catalog.definition(self.kind, id)?);
        if let Some(base) = v["$overrides"]
            .as_str()
            .and_then(|id| self.catalog.named(self.kind.kind(), id))
        {
            let mut expanded = base;
            for (k, value) in v.as_object().unwrap() {
                if value.is_null() {
                    expanded.remove(k);
                } else {
                    expanded.insert(k.clone(), value.clone());
                }
            }
            v = Value::Object(expanded);
        }
        // The view stays as it was through a change to the one shown.
        if self.shown != (self.kind, id.to_string()) {
            self.shown = (self.kind, id.into());
            self.preview = Default::default();
        }
        self.id = id.into();
        self.original = v.clone();
        self.draft = v;
        self.removing = None;
        self.error = None;
        Ok(())
    }

    fn refresh(&mut self) -> Result<(), String> {
        self.rows = rows(&self.catalog, self.kind)?;
        self.choices = fields::Choices::read(&mut self.catalog, self.kind)?;
        self.shelve()?;
        self.painter.look_again();
        self.error = None;
        self.removing = None;
        if self.rows.iter().any(|r| r.id == self.id) {
            self.select(&self.id.clone())?;
        } else {
            self.draft = Value::Null;
            self.original = Value::Null;
        }
        Ok(())
    }

    /// The draft's fields that aren't as they were.
    fn changes(&self) -> Obj {
        let mut changes = Obj::new();
        for source in [&self.original, &self.draft] {
            for k in source.as_object().unwrap().keys() {
                if self.original[k] != self.draft[k] {
                    changes.insert(k.clone(), self.draft[k].clone());
                }
            }
        }
        changes
    }

    fn apply(&mut self) -> Result<(), String> {
        if self.original == self.draft {
            return Ok(());
        }
        let changes = self.changes();
        self.catalog.change_definition(self.kind, &self.id, &changes)?;
        self.catalog.end_step();
        self.refresh()
    }

    /// Puts what's been drawn in the package, as a step of its own.
    fn apply_drawn(&mut self) {
        let done = self.store_drawn();
        self.catalog.end_step();
        if let Err(why) = done {
            self.draft = self.original.clone();
            if self.kind == Kind::Image {
                self.error = Some(why);
            } else {
                self.preview.refused(self.kind, why);
            }
        }
    }

    fn store_drawn(&mut self) -> Result<(), String> {
        let changes = self.changes();
        self.catalog.change_definition(self.kind, &self.id, &changes)?;
        let moved = std::mem::take(&mut self.preview.drawing.moved);
        if moved != [0.; 3] {
            self.catalog.anchor_moved(&self.id, moved)?;
        }
        if ["name", "tags", "collection"]
            .iter()
            .any(|k| changes.contains_key(*k))
        {
            return self.refresh();
        }
        self.select(&self.id.clone())
    }

    /// Undoes a step, or with `again` does one again.
    fn step(&mut self, again: bool) -> Result<(), String> {
        let stepped = if again {
            self.catalog.redo()
        } else {
            self.catalog.undo()
        };
        if stepped {
            self.preview.let_go();
            self.refresh()?;
        }
        Ok(())
    }

    /// Adds a definition by the name typed in, or a copy of the one shown.
    fn add(&mut self, copy: bool) -> Result<(), String> {
        self.add_one(copy, None)
    }

    /// The same, as a ship in `hull` where there's one.
    fn add_one(&mut self, copy: bool, hull: Option<&str>) -> Result<(), String> {
        let mut fields = Obj::new();
        if self.kind == Kind::Template && !copy {
            fields.insert("slabs".into(), json!([fields::starter_slab()]));
            fields.insert("structures".into(), json!([]));
        }
        if let (Kind::Object, false, Some(shelf)) = (self.kind, copy, &self.gallery.shelf)
            && !shelf.is_empty()
        {
            fields.insert("collection".into(), json!(shelf));
        }
        if let Some(hull) = hull {
            let looks = self.choices.lists.looks.ok_or("there are no hulls")?;
            let ship = wanderdelve_edit::plan_hull::new_ship(hull, looks)?;
            fields.extend(ship.as_object().cloned().unwrap_or_default());
        }
        if copy {
            fields = self.draft.as_object().unwrap().clone();
            for k in [
                "id",
                "$overrides",
                "name",
                "revision",
                "revisionOf",
                "$written",
                "file",
            ] {
                fields.remove(k);
            }
        }
        let r = self
            .catalog
            .add_definition(self.kind, self.name.trim(), &fields)?;
        self.id = r["id"].as_str().unwrap().into();
        self.catalog.end_step();
        self.name.clear();
        self.filter.clear();
        self.refresh()
    }

    fn save(&mut self) -> Result<(), String> {
        self.apply()?;
        self.catalog.save()?;
        self.error = None;
        Ok(())
    }

    /// The objects' pictures by collection, and what's asked for there.
    fn show_gallery(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Result<(), String> {
        let find = self.filter.to_lowercase();
        let held = (&self.shelved[..], &self.pictured);
        let asked = self.gallery.draw(ui, shared, &self.catalog, held, &find);
        match asked {
            None => Ok(()),
            Some(gallery::Asked::Open(id)) => self.select(&id),
            Some(asked) => {
                let looks = matches!(asked, gallery::Asked::Uses(_) | gallery::Asked::Export(_));
                self.gallery.act(&mut self.catalog, asked)?;
                self.error = None;
                if looks { Ok(()) } else { self.refresh() }
            }
        }
    }

    /// The definition's name, and buttons to check it and take it away. Gives whether it's gone.
    fn heading(&mut self, ui: &mut egui::Ui) -> Result<bool, String> {
        let pending = self.draft != self.original;
        ui.horizontal_wrapped(|ui| -> Result<(), String> {
            ui.strong(word(&self.draft, "name"));
            ui.weak(&self.id);
            if ui.add_enabled(!pending, egui::Button::new("Check")).clicked() {
                self.catalog.check_definition(self.kind, &self.id)?;
                self.error = Some("No problems found.".into());
            }
            if ui.add_enabled(!pending, egui::Button::new("Remove")).clicked() {
                self.removing = Some(self.catalog.definition_uses(self.kind, &self.id)?);
            }
            Ok(())
        })
        .inner?;
        if let Some(uses) = &self.removing {
            ui.label(format!(
                "Remove this definition? Used by {}",
                if uses.is_empty() {
                    "nothing".into()
                } else {
                    uses.join(", ")
                }
            ));
            if ui.button("Confirm removal").clicked() {
                self.catalog.remove_definition(self.kind, &self.id, true)?;
                self.catalog.end_step();
                self.refresh()?;
                return Ok(true);
            }
            if ui.button("Keep").clicked() {
                self.removing = None;
            }
        }
        Ok(false)
    }

    /// Puts what's been done to the draft in the package as a step, once the pointer or the
    /// keyboard's done with it.
    fn apply_when_done(&mut self, ui: &egui::Ui) {
        let busy = ui.ctx().egui_is_using_pointer() || ui.ctx().egui_wants_keyboard_input();
        if self.draft != self.original && !busy {
            self.apply_drawn();
        }
    }

    /// Turns to definition `id` of another kind.
    fn turn_to(&mut self, kind: Kind, id: &str) -> Result<(), String> {
        self.kind = kind;
        self.id = id.into();
        self.filter.clear();
        self.name.clear();
        self.painter.from = None;
        self.refresh()
    }

    /// Opens an image of the object being shaped to paint, adding it first where it's new.
    fn paint(&mut self, wanted: shaping::Wanted) -> Result<(), String> {
        if self.draft != self.original {
            self.apply_drawn();
        }
        let image = match wanted {
            shaping::Wanted::Paint(id) => id,
            shaping::Wanted::New { kind } => {
                let name = format!("{} image", word(&self.draft, "name"));
                let fields = Obj::from_iter([
                    ("kind".into(), json!(kind)),
                    ("collection".into(), self.draft["collection"].clone()),
                ]);
                let fields = fields.into_iter().filter(|(_, v)| !v.is_null()).collect();
                let r = self.catalog.add_definition(Kind::Image, &name, &fields)?;
                self.catalog.end_step();
                r["id"].as_str().unwrap_or_default().to_owned()
            }
        };
        let object = Named {
            id: self.id.clone(),
            name: word(&self.draft, "name").to_owned(),
        };
        self.turn_to(Kind::Image, &image)?;
        self.painter.paint_for(&self.catalog, &object.id, &image);
        self.painter.from = Some(object);
        Ok(())
    }

    fn draw(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Result<Nav, String> {
        let mut nav = Nav::Stay;
        let pending = self.draft != self.original;
        let dirty = pending || self.catalog.changed();
        // Escape closes an open list, ends a walk or lets go of a wall begun before it's Back.
        let escaped = !ui.ctx().any_popup_open()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            && !self.preview.escape()
            && !self.painter.escape();
        if ui.button("‹ Back").clicked() || escaped {
            if dirty {
                self.leaving = true;
            } else {
                return Ok(Nav::Back);
            }
        }
        ui.horizontal_wrapped(|ui| -> Result<(), String> {
            ui.label(theme::heading(self.catalog.slug(), 22.));
            if ui.add_enabled(pending, egui::Button::new("Apply")).clicked() {
                self.apply()?;
            }
            if ui
                .add_enabled(pending, egui::Button::new("Revert draft"))
                .clicked()
            {
                self.draft = self.original.clone();
                self.error = None;
            }
            // Something being typed in has its own undo. Redo's first, as undo's keys would take it too.
            let keys = !pending && !ui.ctx().egui_wants_keyboard_input();
            let pressed = |keys_held| keys && ui.input_mut(|i| i.consume_key(keys_held, egui::Key::Z));
            let redo = pressed(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
            let undo = pressed(egui::Modifiers::COMMAND);
            if ui.add_enabled(!pending, egui::Button::new("Undo")).clicked() || undo {
                self.step(false)?;
            }
            if ui.add_enabled(!pending, egui::Button::new("Redo")).clicked() || redo {
                self.step(true)?;
            }
            if ui.add_enabled(dirty, egui::Button::new("Save")).clicked()
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S))
            {
                self.save()?;
            }
            ui.label(if pending {
                "Draft changes"
            } else if self.catalog.changed() {
                "Not saved"
            } else {
                "Saved"
            });
            Ok(())
        })
        .inner?;
        ui.horizontal_wrapped(|ui| -> Result<(), String> {
            for (kind, title) in TABS {
                if ui
                    .add_enabled(!pending, egui::Button::selectable(self.kind == kind, title))
                    .clicked()
                    && self.kind != kind
                {
                    self.turn_to(kind, "")?;
                }
            }
            Ok(())
        })
        .inner?;
        if let Some(err) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, err);
        }
        ui.separator();
        ui.horizontal_top(|ui| -> Result<(), String> {
            ui.vertical(|ui| -> Result<(), String> {
                ui.set_width(200.);
                let shelved = matches!(self.kind, Kind::Object | Kind::Image);
                let label = ui.label(if shelved {
                    "Find by name, tag or collection"
                } else {
                    "Find by name or id"
                });
                ui.text_edit_singleline(&mut self.filter).labelled_by(label.id);
                let label = ui.label("New name");
                ui.text_edit_singleline(&mut self.name).labelled_by(label.id);
                ui.horizontal(|ui| -> Result<(), String> {
                    let ready = !pending && !self.name.trim().is_empty();
                    if ui.add_enabled(ready, egui::Button::new("Add")).clicked() {
                        self.add(false)?;
                    }
                    if ui
                        .add_enabled(ready && !self.draft.is_null(), egui::Button::new("Duplicate"))
                        .clicked()
                    {
                        self.add(true)?;
                    }
                    Ok(())
                })
                .inner?;
                // A building and a ship can't be changed one into the other.
                let hull = self.choices.lists.hulls.first().map(|h| h.id.clone());
                if let Some(hull) = hull.filter(|_| self.kind == Kind::Structure) {
                    let ready = !pending && !self.name.trim().is_empty();
                    if ui.add_enabled(ready, egui::Button::new("Add a ship")).clicked() {
                        self.add_one(false, Some(&hull))?;
                    }
                }
                if !self.choices.bases.is_empty() && !pending {
                    let mut base = None;
                    egui::ComboBox::from_label("Override")
                        .selected_text("From another package")
                        .show_ui(ui, |ui| {
                            for b in &self.choices.bases {
                                if ui
                                    .selectable_label(false, format!("{} ({})", b.name, b.id))
                                    .clicked()
                                {
                                    base = Some(b.id.clone());
                                }
                            }
                        });
                    if let Some(base) = base {
                        let fields = Obj::from_iter([("$overrides".into(), json!(base))]);
                        let r = self.catalog.add_definition(self.kind, "", &fields)?;
                        self.id = r["id"].as_str().unwrap().into();
                        self.catalog.end_step();
                        self.refresh()?;
                    }
                }
                if self.kind == Kind::Object {
                    let shown = self.draft.is_null();
                    let button = egui::Button::selectable(shown, "Gallery");
                    if ui.add_enabled(!pending, button).clicked() && !shown {
                        self.turn_to(Kind::Object, "")?;
                    }
                }
                let needle = self.filter.to_lowercase();
                let on_shelf: BTreeMap<_, _> = self.shelved.iter().map(|s| (&s.id, s)).collect();
                let mut picked = None;
                egui::ScrollArea::vertical().id_salt("library").show(ui, |ui| {
                    for r in &self.rows {
                        let found = match on_shelf.get(&r.id) {
                            Some(s) => gallery::found(s, &needle),
                            None => format!("{} {}", r.name, r.id).to_lowercase().contains(&needle),
                        };
                        if !found {
                            continue;
                        }
                        ui.push_id(&r.id, |ui| {
                            let label = if r.name.is_empty() { &r.id } else { &r.name };
                            if ui
                                .add_enabled(!pending, egui::Button::selectable(self.id == r.id, label))
                                .on_hover_text(&r.id)
                                .clicked()
                            {
                                picked = Some(r.id.clone());
                            }
                        });
                    }
                });
                if let Some(id) = picked {
                    self.select(&id)?;
                }
                Ok(())
            })
            .inner?;
            ui.separator();
            if self.draft.is_null() && self.kind == Kind::Object {
                return ui.vertical(|ui| self.show_gallery(ui, shared)).inner;
            }
            if self.draft.is_null() {
                ui.label("Select a definition or give a new one a name.");
                return Ok(());
            }
            if self.preview.is_drawing(self.kind) {
                ui.vertical(|ui| {
                    let lists = &self.choices.lists;
                    self.preview
                        .draw_on(ui, shared, &mut self.catalog, self.kind, &mut self.draft, lists);
                });
                self.apply_when_done(ui);
                if let Some(wanted) = self.preview.shaping.wanted.take() {
                    self.paint(wanted)?;
                }
                return Ok(());
            }
            if self.kind == Kind::Image {
                return ui
                    .vertical(|ui| -> Result<(), String> {
                        if !self.heading(ui)? {
                            let choices = (&self.choices.objects[..], &self.choices.shelves);
                            self.painter
                                .draw(ui, &self.catalog, &self.id, &mut self.draft, choices);
                            self.apply_when_done(ui);
                        }
                        if std::mem::take(&mut self.painter.back)
                            && let Some(from) = self.painter.from.take()
                        {
                            self.turn_to(Kind::Object, &from.id)?;
                            self.preview.edit();
                        }
                        Ok(())
                    })
                    .inner;
            }
            let width = (ui.available_width() * 0.55).max(300.);
            ui.vertical(|ui| -> Result<(), String> {
                ui.set_width(width);
                if self.heading(ui)? {
                    return Ok(());
                }
                egui::ScrollArea::vertical()
                    .id_salt((self.kind.kind(), &self.id))
                    .show(ui, |ui| {
                        ui.push_id((self.kind.kind(), &self.id), |ui| {
                            if matches!(self.kind, Kind::Creature | Kind::Npc) {
                                units::draw(ui, &mut self.draft, self.kind, &self.choices);
                            } else {
                                fields::draw(ui, &mut self.draft, self.kind, &self.choices);
                            }
                        });
                    });
                Ok(())
            })
            .inner?;
            ui.separator();
            ui.vertical(|ui| {
                if !self.draft.is_null() {
                    self.preview
                        .draw(ui, shared, &mut self.catalog, self.kind, &mut self.draft);
                }
            });
            Ok(())
        })
        .inner?;
        if self.leaving {
            egui::Modal::new(egui::Id::unique("leave library"))
                .show(ui.ctx(), |ui| -> Result<(), String> {
                    ui.label("Save changes before leaving?");
                    if ui.button("Save and leave").clicked() {
                        self.save()?;
                        nav = Nav::Back;
                    }
                    if ui.button("Leave without saving").clicked() {
                        nav = Nav::Back;
                    }
                    if ui.button("Stay").clicked() {
                        self.leaving = false;
                    }
                    Ok(())
                })
                .inner?;
        }
        Ok(nav)
    }
}
impl Drop for Library {
    /// What's drawn elsewhere is read again, as it may have been changed here.
    fn drop(&mut self) {
        crate::packages::forget_objects(self.catalog.folder());
    }
}

impl Screen for Library {
    fn keeps_typing(&self) -> bool {
        true
    }

    fn title(&self) -> &str {
        "Package definitions"
    }
    fn has_header(&self) -> bool {
        false
    }
    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        self.draw(ui, shared).unwrap_or_else(|err| {
            self.error = Some(err);
            self.leaving = false;
            Nav::Stay
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        App,
        screens::start::Start,
        testing::{self, click},
    };
    use egui_kittest::kittest::Queryable;
    use wanderdelve_source::{Manifest, Package};

    fn package() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        Package::new(Manifest::new("workshop", "Workshop"))
            .write(dir.path())
            .unwrap();
        dir
    }

    #[test]
    fn build_opens_each_editor_in_one_package_without_a_land() {
        let dir = package();
        let mut h = testing::harness(App::new(Start::default(), testing::fileless()));
        click(&mut h, "Build");
        let path = h.get_by_label("Package folder");
        path.click();
        path.type_text(dir.path().to_str().unwrap());
        h.run();
        click(&mut h, "Open package");
        for (kind, title) in TABS {
            click(&mut h, title);
            h.get_by_label("New name").click();
            h.run();
            h.get_by_label("New name").type_text("Pine");
            h.run();
            click(&mut h, "Add");
            click(&mut h, "Save");
            let c = Catalog::open(dir.path()).unwrap();
            let rows = c.definitions(kind).unwrap();
            assert_eq!(rows.len(), 1, "{title}");
            assert_eq!(rows[0].name, "Pine");
            click(&mut h, "‹ Back");
        }
    }

    #[test]
    fn build_drafts_validate_before_apply_and_undo_as_one_step() {
        let dir = package();
        let mut lib = Library::open(dir.path(), Kind::Object, &testing::fileless()).unwrap();
        lib.name = "Stone".into();
        lib.add(false).unwrap();
        lib.save().unwrap();
        lib.draft["pieces"][0]["size"] = json!([0, 2, 4]);
        assert!(lib.apply().is_err());
        assert!(!lib.catalog.changed());
        lib.draft["pieces"][0]["size"] = json!([3, 2, 4]);
        lib.draft["palette"][0]["color"] = json!("#114477");
        lib.apply().unwrap();
        assert!(lib.catalog.undo());
        lib.refresh().unwrap();
        assert_eq!(lib.draft["pieces"][0]["size"], json!([1, 1, 1]));
        assert!(lib.catalog.redo());
        lib.refresh().unwrap();
        lib.save().unwrap();
        let c = Catalog::open(dir.path()).unwrap();
        let obj = c.definition(Kind::Object, &lib.id).unwrap();
        assert_eq!(obj["palette"][0]["color"], "#114477");
        assert_eq!(obj["pieces"][0]["size"], json!([3, 2, 4]));
    }

    #[test]
    fn a_name_still_being_typed_is_saved_and_escape_asks_before_losing_it() {
        let dir = package();
        let mut lib = Library::open(dir.path(), Kind::Object, &testing::fileless()).unwrap();
        lib.name = "Stone".into();
        lib.add(false).unwrap();
        lib.save().unwrap();
        let id = lib.id.clone();
        let name = || {
            let c = Catalog::open(dir.path()).unwrap();
            c.definition(Kind::Object, &id).unwrap()["name"].clone()
        };
        let mut app = App::new(Start::default(), testing::fileless());
        app.open(lib);
        let mut h = testing::harness(app);
        let type_in = |h: &mut egui_kittest::Harness<'_, App>, text: &str| {
            h.get_by_label("Name").click();
            h.run();
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.get_by_label("Name").type_text(text);
            h.run();
        };
        type_in(&mut h, "Boulder");
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
        h.run();
        assert_eq!(name(), "Boulder");
        type_in(&mut h, "Pebble");
        h.key_press(egui::Key::Escape);
        h.run();
        click(&mut h, "Save and leave");
        assert_eq!(name(), "Pebble");
    }

    #[test]
    fn a_structure_keeps_its_view_through_changes_and_lists_only_its_latest() {
        let dir = package();
        let mut lib = Library::open(dir.path(), Kind::Structure, &testing::fileless()).unwrap();
        lib.name = "Barn".into();
        lib.add(false).unwrap();
        lib.save().unwrap();
        let mut old = lib.draft.as_object().unwrap().clone();
        for (k, v) in [
            ("id", json!("barn0001")),
            ("revisionOf", json!(lib.id)),
            ("revision", json!(1)),
        ] {
            old.insert(k.into(), v);
        }
        lib.catalog
            .set_record("structures", "barn0001", Some(old))
            .unwrap();
        lib.save().unwrap();
        lib.refresh().unwrap();
        assert_eq!(lib.catalog.definitions(Kind::Structure).unwrap().len(), 2);
        assert_eq!(lib.rows.len(), 1);

        let mut app = App::new(Start::default(), testing::fileless());
        app.open(lib);
        let mut h = testing::harness(app);
        click(&mut h, "Edit plan");
        assert!(h.query_by_label("Floor plan").is_some());
        click(&mut h, "3D view");
        click(&mut h, "New story");
        click(&mut h, "Edit plan");
        click(&mut h, "Undo");
        assert!(h.query_by_label("Floor plan").is_some(), "the plan still");
        click(&mut h, "Walk");
        h.key_press(egui::Key::Escape);
        h.run();
        click(&mut h, "3D view");
        assert!(
            h.query_by_label("Drag to turn").is_some(),
            "the walk ended, not the screen"
        );
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(
            h.query_by_label("Save changes before leaving?").is_some(),
            "then it's Back"
        );
    }
}
