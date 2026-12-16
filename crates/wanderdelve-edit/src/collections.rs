//! The collections a package's objects and images are kept in. A collection is the name they say
//! they're in, so there's one for as long as something's in it. One can be written to a file with
//! the images its objects wear, and read into another package.
use crate::catalog::Catalog;
use crate::catalog_definitions::{Definition, Fields};
use crate::images::worn;
use crate::json::text;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use wanderdelve_source::{assets, files::Folder};

/// The kinds of thing a collection holds.
const HELD: [Definition; 2] = [Definition::Object, Definition::Image];

/// An object or image as it's found on its shelf.
#[derive(Debug, Clone, PartialEq)]
pub struct Shelved {
    pub id: String,
    pub name: String,
    pub tags: Vec<String>,
    /// The collection it's in, or nothing for one in none.
    pub collection: String,
    /// The variant set it's in, in its collection.
    pub set: Option<String>,
}

impl Shelved {
    fn of(id: &str, r: &Fields) -> Self {
        let tags = r.get("tags").and_then(Value::as_array).into_iter().flatten();
        let name = text(r, "name");
        Self {
            id: id.to_owned(),
            name: if name.is_empty() { id } else { name }.to_owned(),
            tags: tags.filter_map(|t| t.as_str().map(str::to_owned)).collect(),
            collection: text(r, "collection").to_owned(),
            set: Some(text(r, "set").to_owned()).filter(|s| !s.is_empty()),
        }
    }
}

/// What came in with a file: the collection it's in now, and how many objects and images.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub collection: String,
    pub objects: usize,
    pub images: usize,
}

fn list(v: &Value, key: &str) -> Result<Vec<Fields>, String> {
    let all = match v.get(key) {
        None => return Ok(vec![]),
        Some(all) => all.as_array().ok_or_else(|| format!("its {key} aren't a list"))?,
    };
    let fields = |v: &Value| v.as_object().cloned();
    let read: Option<Vec<_>> = all.iter().map(fields).collect();
    read.ok_or_else(|| format!("its {key} aren't all records"))
}

/// Has object `o` wear the images `renamed` gives in place of those it names.
fn wear(o: &mut Value, renamed: &BTreeMap<String, String>) {
    let swap = |image: &mut Value| {
        if let Some(to) = image.as_str().and_then(|id| renamed.get(id)) {
            *image = json!(to);
        }
    };
    for p in o["pieces"].as_array_mut().into_iter().flatten() {
        if let Some(image) = p.pointer_mut("/tile/image") {
            swap(image);
        }
        let laid = p.get_mut("decals").and_then(Value::as_array_mut);
        for image in laid.into_iter().flatten().filter_map(|d| d.get_mut("image")) {
            swap(image);
        }
    }
}

impl Catalog {
    /// This package's objects or images by their names, as they're kept now.
    pub fn shelved(&self, what: Definition) -> Result<Vec<Shelved>, String> {
        let f = Folder::open(self.folder()).map_err(|e| e.to_string())?;
        let kept = assets::list(&f, what.kind()).map_err(|e| e.to_string())?;
        let mut all: BTreeMap<String, Shelved> = kept
            .into_iter()
            .map(|a| (a.id.clone(), Shelved::of(&a.id, &a.meta)))
            .collect();
        for ((kind, id), r) in &self.asset_changes {
            if kind == what.kind() {
                match r {
                    Some(r) => all.insert(id.clone(), Shelved::of(id, r)),
                    None => all.remove(id),
                };
            }
        }
        let mut all: Vec<_> = all.into_values().collect();
        all.sort_by_key(|s| (s.name.to_lowercase(), s.id.clone()));
        Ok(all)
    }

    /// The names of the collections there are.
    pub fn collections(&self) -> Result<BTreeSet<String>, String> {
        let mut names = BTreeSet::new();
        for what in HELD {
            names.extend(self.shelved(what)?.into_iter().map(|s| s.collection));
        }
        names.remove("");
        Ok(names)
    }

    /// The ids of what's in collection `name`, of one kind.
    fn held_in(&self, what: Definition, name: &str) -> Result<Vec<Shelved>, String> {
        let mut held = self.shelved(what)?;
        held.retain(|s| s.collection == name);
        Ok(held)
    }

    /// Calls collection `from` `to`, with what names its variant sets in this package.
    pub fn rename_collection(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = to.trim();
        if to.is_empty() || to.contains(['/', ':']) {
            return Err("give a collection a name, with no / or : in it".into());
        }
        if to == from {
            return Ok(());
        }
        if self.collections()?.contains(to) {
            return Err(format!("there's a collection called {to} already"));
        }
        let mut sets = BTreeMap::new();
        for what in HELD {
            for held in self.held_in(what, from)? {
                if let Some(set) = &held.set {
                    let slug = self.slug();
                    sets.insert(format!("{from}/{set}"), format!("{to}/{set}"));
                    sets.insert(format!("{slug}:{from}/{set}"), format!("{slug}:{to}/{set}"));
                }
                let fields = Fields::from_iter([("collection".into(), json!(to))]);
                self.change_definition(what, &held.id, &fields)?;
            }
        }
        if sets.is_empty() {
            return Ok(());
        }
        self.rewrite(|r| renamed(r, &sets))
    }

    /// Where the objects and images in collection `name` are used, but for each other.
    pub fn collection_uses(&mut self, name: &str) -> Result<Vec<String>, String> {
        let mut uses = BTreeSet::new();
        for what in HELD {
            let ids: Vec<_> = self.held_in(what, name)?.into_iter().map(|s| s.id).collect();
            uses.extend(self.uses_of_any(what, &ids)?);
        }
        for held in self.held_in(Definition::Object, name)? {
            uses.remove(&format!("objects/{}", held.id));
        }
        Ok(uses.into_iter().collect())
    }

    /// Takes away collection `name` with all that's in it.
    pub fn remove_collection(&mut self, name: &str) -> Result<(), String> {
        for what in HELD {
            for held in self.held_in(what, name)? {
                self.remove_definition(what, &held.id, true)?;
            }
        }
        Ok(())
    }

    /// Image `id`, from this package or one it's read among.
    pub(crate) fn image(&self, id: &str) -> Option<Fields> {
        if let Ok(own) = self.definition(Definition::Image, id) {
            return Some(own);
        }
        let members = self.set()?.members().iter();
        let mut read = members
            .filter(|m| m.slug() != self.slug())
            .filter_map(|m| assets::read_one(&m.folder, "images", id).ok().flatten());
        let a = read.next()?;
        let mut r: Fields = serde_json::from_slice(&a.bytes).ok()?;
        r.insert("id".into(), json!(id));
        r.insert("name".into(), a.meta.get("name").cloned().unwrap_or(json!(id)));
        Some(r)
    }

    /// Collection `name` as a file holds it: its objects and images, and the images its objects wear
    /// from anywhere else.
    pub fn export_collection(&self, name: &str) -> Result<Value, String> {
        let bare = |mut r: Fields| {
            r.remove("collection");
            json!(r)
        };
        let (mut objects, mut images, mut wears) = (vec![], vec![], BTreeSet::new());
        for held in self.held_in(Definition::Object, name)? {
            let o = self.definition(Definition::Object, &held.id)?;
            wears.extend(worn(&json!(o)));
            objects.push(bare(o));
        }
        for held in self.held_in(Definition::Image, name)? {
            wears.insert(held.id);
        }
        for id in wears {
            let image = self
                .image(&id)
                .ok_or_else(|| format!("there's no image {id}, which its objects wear"))?;
            images.push(bare(image));
        }
        Ok(json!({"collection": name, "objects": objects, "images": images}))
    }

    /// Reads a collection from `file`, as a collection of its own, calling it `unnamed` where the
    /// file gives it no name. What's here keeps its ids: a thing with the id of another gets a new
    /// one, and an image the same as one here isn't added again.
    pub fn import_collection(&mut self, file: &Value, unnamed: &str) -> Result<Imported, String> {
        let (mut objects, images) = (list(file, "objects")?, list(file, "images")?);
        if objects.is_empty() && images.is_empty() {
            return Err("there are no objects or images in that file".into());
        }
        let called = |r: &Fields| {
            let known = ["name", "id"].map(|key| text(r, key));
            known
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap_or("one")
                .to_owned()
        };
        // All of it's checked before any's added.
        for o in &mut objects {
            crate::catalog_objects::prepare_object(o, None).map_err(|e| format!("{}: {e}", called(o)))?;
        }
        for image in &images {
            crate::images::check(image).map_err(|e| format!("{}: {e}", called(image)))?;
        }
        let source = file["collection"]
            .as_str()
            .unwrap_or(unnamed)
            .replace(['/', ':'], " ");
        let source = Some(source.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("imported");
        let taken = self.collections()?;
        let others = (2..).map(|n| format!("{source} {n}"));
        let collection = std::iter::once(source.to_owned())
            .chain(others)
            .find(|name| !taken.contains(name))
            .ok_or("there's no name left for it")?;

        let fields = |mut r: Fields, keeps_id: bool| {
            let name = called(&r);
            for key in ["file", "$written", "name"] {
                r.remove(key);
            }
            if !keeps_id {
                r.remove("id");
            }
            r.insert("collection".into(), json!(collection));
            r.insert("source".into(), json!(source));
            (name, r)
        };
        let is_id = |r: &Fields| wanderdelve_source::records::is_id(text(r, "id"));
        let (mut renamed, mut added) = (BTreeMap::new(), 0);
        for image in images {
            let id = text(&image, "id").to_owned();
            let here = self.image(&id);
            let same = |here: &Fields| ["kind", "rows"].iter().all(|k| here.get(*k) == image.get(*k));
            if here.as_ref().is_some_and(same) {
                continue;
            }
            let keeps = is_id(&image) && here.is_none();
            let (name, image) = fields(image, keeps);
            let made = self.add_definition(Definition::Image, &name, &image)?;
            renamed.insert(id, text(&made, "id").to_owned());
            added += 1;
        }
        let count = objects.len();
        for o in objects {
            let mut o = json!(o);
            wear(&mut o, &renamed);
            let Value::Object(o) = o else { continue };
            let free = self.definition(Definition::Object, text(&o, "id")).is_err();
            let (name, o) = fields(o.clone(), is_id(&o) && free);
            self.add_definition(Definition::Object, &name, &o)?;
        }
        Ok(Imported {
            collection,
            objects: count,
            images: added,
        })
    }
}

/// Gives each text in `v` that's a name in `names` the name it has there. Says whether any had.
fn renamed(v: &mut Value, names: &BTreeMap<String, String>) -> bool {
    match v {
        Value::String(s) => match names.get(s) {
            Some(to) => {
                to.clone_into(s);
                true
            }
            None => false,
        },
        Value::Array(all) => all.iter_mut().fold(false, |any, v| renamed(v, names) | any),
        Value::Object(all) => all.values_mut().fold(false, |any, v| renamed(v, names) | any),
        _ => false,
    }
}
