//! Editing a package's own records: those outside its Lands (its items, loot tables, dialogues,
//! factions, classes, professions and origins) and those on its Lands that aren't the Land
//! editor's, such as its quests, as the old browser editors kept them. A `Catalog` holds the
//! records, changes them a step at a time, undoes and redoes whole steps, and writes back the
//! package's `records/` folder and those of the Lands it changed. Read among the installed
//! packages, it also knows what the packages it plays among have, for the names its records give.
//!
//! The editors for each kind of record are their own modules, each adding to `Catalog`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};
use wanderdelve_source::files::Folder;
use wanderdelve_source::{Manifest, PackageSet, Records};

/// What a step changed: each record by where it is (empty for the package's own records, else its
/// Land's key), kind and id, as it was before the step and as it is now.
/// Two kinds outside the record format share that history. @lore holds a Markdown asset
/// by slug. @object holds a readable's settings by placement file and object id.
type Step = BTreeMap<(String, String, String), (Option<Map<String, Value>>, Option<Map<String, Value>>)>;

/// A Land's record: its Land's key, its id, and the record.
pub type LandRecord = (String, String, Map<String, Value>);

/// A package's own records, being edited.
pub struct Catalog {
    folder: PathBuf,
    manifest: Manifest,
    records: Records,
    lore_changes: BTreeMap<String, Option<Map<String, Value>>>,
    /// An asset kind and id, with the editable fields together as the author sees them.
    pub(crate) asset_changes: BTreeMap<(String, String), Option<Map<String, Value>>>,
    /// Its images saved since it was opened, as they were saved, with None for one removed.
    pub(crate) saved_images: BTreeMap<String, Option<Map<String, Value>>>,
    /// Changes to readable settings by placement file and object id.
    pub(crate) object_changes: BTreeMap<String, BTreeMap<String, Map<String, Value>>>,
    done: Vec<Step>,
    undone: Vec<Step>,
    step: Step,
    changed: bool,
    set: Option<PackageSet>,
    others: BTreeMap<String, Records>,
    /// Its Lands' records, by key, read as they're asked for, and the Lands whose records it
    /// changed since it last saved.
    lands: Option<BTreeMap<String, Records>>,
    lands_changed: BTreeSet<String>,
}

/// Something a record can name, as the package names it: its own by id, another package's as
/// `<package>:<id>`.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Named {
    pub id: String,
    pub name: String,
}

impl Catalog {
    /// Opens the package source in `folder`.
    pub fn open(folder: &Path) -> Result<Catalog, String> {
        let f = Folder::open(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let manifest = Manifest::read(&f).map_err(|e| format!("{}: {e}", folder.display()))?;
        let records = Records::read(&f, "records").map_err(|e| format!("{}: {e}", folder.display()))?;
        Ok(Catalog {
            folder: folder.to_path_buf(),
            manifest,
            records,
            lore_changes: BTreeMap::new(),
            asset_changes: BTreeMap::new(),
            saved_images: BTreeMap::new(),
            object_changes: BTreeMap::new(),
            done: Vec::new(),
            undone: Vec::new(),
            step: Step::new(),
            changed: false,
            set: None,
            others: BTreeMap::new(),
            lands: None,
            lands_changed: BTreeSet::new(),
        })
    }

    /// Reads the packages it's played among, from the installed packages in folders `packages`.
    pub fn read_among(&mut self, packages: &[PathBuf]) -> Result<(), String> {
        self.set = Some(PackageSet::among(&self.folder, packages).map_err(|e| e.to_string())?);
        self.others.clear();
        Ok(())
    }

    /// Reads it among the packages in `set`, read already.
    pub(crate) fn use_set(&mut self, set: PackageSet) {
        self.set = Some(set);
        self.others.clear();
    }

    pub fn slug(&self) -> &str {
        &self.manifest.slug
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The packages it's played among, once read.
    pub fn set(&self) -> Option<&PackageSet> {
        self.set.as_ref()
    }

    /// Its record of `kind` with id `id`.
    pub fn get(&self, kind: &str, id: &str) -> Option<&Map<String, Value>> {
        self.records.get(kind, id)
    }

    /// Its records of `kind`, in id order.
    pub fn of(&self, kind: &str) -> impl Iterator<Item = (&str, &Map<String, Value>)> {
        self.records.of(kind)
    }

    /// Whether it has unsaved changes.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// Sets record `id` of `kind` to `record`, or with None takes it away, in the step. The record's
    /// `id` is set to `id`.
    pub fn set_record(
        &mut self,
        kind: &str,
        id: &str,
        record: Option<Map<String, Value>>,
    ) -> Result<(), String> {
        if !wanderdelve_source::records::is_id(id) {
            return Err(format!(
                "{id} isn't an id: lower-case words of letters, digits, dashes and underscores, joined by /"
            ));
        }
        let before = self.records.get(kind, id).cloned();
        match &record {
            Some(r) => {
                let mut r = r.clone();
                r.insert("id".into(), Value::String(id.into()));
                self.records.insert(kind, id, r).map_err(|e| e.to_string())?;
            }
            None => {
                self.records.remove(kind, id);
            }
        }
        let after = self.records.get(kind, id).cloned();
        let key = (String::new(), kind.to_string(), id.to_string());
        let first = self.step.get(&key).map_or(before, |(b, _)| b.clone());
        self.step.insert(key, (first, after));
        self.changed = true;
        Ok(())
    }

    /// Ends the step: what follows is undone apart from it.
    pub fn end_step(&mut self) {
        let step = std::mem::take(&mut self.step);
        let step: Step = step.into_iter().filter(|(_, (b, a))| b != a).collect();
        if !step.is_empty() {
            self.done.push(step);
            self.undone.clear();
        }
    }

    fn apply(&mut self, step: &Step, forward: bool) {
        for ((land, kind, id), (before, after)) in step {
            let to = if forward { after } else { before };
            if kind == "@asset" {
                self.asset_changes.insert((land.clone(), id.clone()), to.clone());
                continue;
            }
            if kind == "@object" {
                if let Some(settings) = to {
                    self.object_changes
                        .entry(land.clone())
                        .or_default()
                        .insert(id.clone(), settings.clone());
                }
                continue;
            }
            if kind == "@lore" {
                self.lore_changes.insert(id.clone(), to.clone());
                continue;
            }
            let records = if land.is_empty() {
                &mut self.records
            } else {
                self.lands_changed.insert(land.clone());
                match self.lands.as_mut().and_then(|l| l.get_mut(land)) {
                    Some(r) => r,
                    None => continue,
                }
            };
            match to {
                Some(r) => {
                    let _ = records.insert(kind, id, r.clone());
                }
                None => {
                    records.remove(kind, id);
                }
            }
        }
        self.changed = true;
    }

    /// Undoes the last step. Gives whether there was one.
    pub fn undo(&mut self) -> bool {
        self.end_step();
        let Some(step) = self.done.pop() else {
            return false;
        };
        self.apply(&step, false);
        self.undone.push(step);
        true
    }

    /// Does the last step undone again. Gives whether there was one.
    pub fn redo(&mut self) -> bool {
        self.end_step();
        let Some(step) = self.undone.pop() else {
            return false;
        };
        self.apply(&step, true);
        self.done.push(step);
        true
    }

    /// Writes its records back to the package.
    pub fn save(&mut self) -> Result<(), String> {
        self.end_step();
        let f = Folder::open(&self.folder).map_err(|e| e.to_string())?;
        for ((kind, id), r) in &self.asset_changes {
            if let Some(r) = r {
                crate::catalog_definitions::write_asset(&f, kind, id, Some(r))?;
            }
        }
        for (path, changes) in &self.object_changes {
            crate::catalog_lore::write_settings(&f, path, changes)?;
        }
        self.object_changes.clear();
        // Save renamed assets and their references before removing the old names.
        for (id, entry) in &self.lore_changes {
            if let Some(r) = entry {
                crate::catalog_lore::write_entry(&f, id, Some(r))?;
            }
        }
        self.records.write(&f, "records").map_err(|e| e.to_string())?;
        // Each is kept till it's written, so a save that fails partway can be tried again.
        while let Some(land) = self.lands_changed.first().cloned() {
            if let Some(records) = self.lands.as_ref().and_then(|l| l.get(&land)) {
                records
                    .write(&f, &format!("lands/{land}/records"))
                    .map_err(|e| format!("land {land}: {e}"))?;
            }
            self.lands_changed.remove(&land);
        }
        for (id, entry) in &self.lore_changes {
            if entry.is_none() {
                crate::catalog_lore::write_entry(&f, id, None)?;
            }
        }
        self.lore_changes.clear();
        for ((kind, id), r) in &self.asset_changes {
            if r.is_none() {
                crate::catalog_definitions::write_asset(&f, kind, id, None)?;
            }
        }
        for ((kind, id), r) in std::mem::take(&mut self.asset_changes) {
            if kind == "images" {
                self.saved_images.insert(id, r);
            }
        }
        self.changed = false;
        Ok(())
    }

    /// Package `from`'s records: its own, or one's it's read among; None for one it isn't.
    pub fn package_records(&mut self, from: &str) -> Result<Option<&Records>, String> {
        if from == self.slug() {
            return Ok(Some(&self.records));
        }
        let Some(member) = self.set.as_ref().and_then(|s| s.get(from)) else {
            return Ok(None);
        };
        if !self.others.contains_key(from) {
            let records = Records::read(&member.folder, "records").map_err(|e| format!("{from}: {e}"))?;
            self.others.insert(from.to_string(), records);
        }
        Ok(self.others.get(from))
    }

    /// Its Lands' records of `kind`, each with its Land's key, read the first time they're asked
    /// for: such as its quests and its placed NPCs, which its own records name or are named by.
    pub fn land_records(&mut self, kind: &str) -> Result<Vec<LandRecord>, String> {
        self.read_lands()?;
        let lands = self.lands.as_ref().expect("just read");
        Ok(lands
            .iter()
            .flat_map(|(key, records)| {
                records
                    .of(kind)
                    .map(|(id, r)| (key.clone(), id.to_string(), r.clone()))
            })
            .collect())
    }

    /// Has `change` go over every record of the package and its Lands, in the step. It says whether
    /// it changed the one it's given.
    pub(crate) fn rewrite(&mut self, change: impl Fn(&mut Value) -> bool) -> Result<(), String> {
        self.read_lands()?;
        let rewritten = |records: &Records| {
            let mut out = vec![];
            for kind in records.kinds() {
                for (id, r) in records.of(kind) {
                    let mut now = Value::Object(r.clone());
                    if change(&mut now)
                        && let Value::Object(now) = now
                    {
                        out.push((kind.to_owned(), id.to_owned(), now));
                    }
                }
            }
            out
        };
        for (kind, id, r) in rewritten(&self.records) {
            self.set_record(&kind, &id, Some(r))?;
        }
        let lands = self.lands.as_ref().expect("just read");
        let all: Vec<_> = lands
            .iter()
            .map(|(land, records)| (land.clone(), rewritten(records)))
            .collect();
        for (land, records) in all {
            for (kind, id, r) in records {
                self.set_land_record(&land, &kind, &id, Some(r))?;
            }
        }
        Ok(())
    }

    /// The keys of its Lands.
    pub fn lands(&mut self) -> Result<Vec<String>, String> {
        self.read_lands()?;
        Ok(self.lands.as_ref().expect("just read").keys().cloned().collect())
    }

    /// Land `land`'s record of kind `kind` with id `id`.
    pub fn land_record(
        &mut self,
        land: &str,
        kind: &str,
        id: &str,
    ) -> Result<Option<Map<String, Value>>, String> {
        self.read_lands()?;
        let records = self
            .lands
            .as_ref()
            .expect("just read")
            .get(land)
            .ok_or_else(|| format!("there's no Land {land}"))?;
        Ok(records.get(kind, id).cloned())
    }

    /// Sets Land `land`'s record of kind `kind` with id `id`, giving it that id, or takes it away
    /// with None, as part of the step under way.
    pub fn set_land_record(
        &mut self,
        land: &str,
        kind: &str,
        id: &str,
        record: Option<Map<String, Value>>,
    ) -> Result<(), String> {
        if !wanderdelve_source::records::is_id(id) {
            return Err(format!("{id} isn't an id"));
        }
        self.read_lands()?;
        let records = self
            .lands
            .as_mut()
            .expect("just read")
            .get_mut(land)
            .ok_or_else(|| format!("there's no Land {land}"))?;
        let before = records.get(kind, id).cloned();
        match &record {
            Some(r) => {
                let mut r = r.clone();
                r.insert("id".into(), Value::String(id.into()));
                records.insert(kind, id, r).map_err(|e| e.to_string())?;
            }
            None => {
                records.remove(kind, id);
            }
        }
        let after = records.get(kind, id).cloned();
        let key = (land.to_string(), kind.to_string(), id.to_string());
        let first = self.step.get(&key).map_or(before, |(b, _)| b.clone());
        self.step.insert(key, (first, after));
        self.lands_changed.insert(land.to_string());
        self.changed = true;
        Ok(())
    }

    /// Run a reference query with the editor's current Land records, leaving the catalog intact.
    pub(crate) fn with_land_records<T>(
        &mut self,
        editing: &crate::Editing,
        query: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        self.read_lands()?;
        let land = editing.land();
        let current = editing.package.lands[land].records.clone();
        let old = self.lands.as_mut().unwrap().insert(land.into(), current);
        let result = query(self);
        let lands = self.lands.as_mut().unwrap();
        if let Some(old) = old {
            lands.insert(land.into(), old);
        } else {
            lands.remove(land);
        }
        result
    }

    fn read_lands(&mut self) -> Result<(), String> {
        if self.lands.is_none() {
            let f = Folder::open(&self.folder).map_err(|e| e.to_string())?;
            let mut lands = BTreeMap::new();
            for key in f.folders("lands").map_err(|e| e.to_string())? {
                let records = Records::read(&f, &format!("lands/{key}/records"))
                    .map_err(|e| format!("land {key}: {e}"))?;
                lands.insert(key, records);
            }
            self.lands = Some(lands);
        }
        Ok(())
    }

    /// The packages its records can name things from: its own, then those read among.
    pub fn packages(&self) -> Vec<String> {
        let slug = self.slug().to_string();
        let mut out = vec![slug.clone()];
        if let Some(set) = &self.set {
            out.extend(
                set.members()
                    .iter()
                    .map(|m| m.slug().to_string())
                    .filter(|s| *s != slug),
            );
        }
        out
    }

    /// Every record of `kind` its records can name, by name then id.
    pub fn nameable(&mut self, kind: &str) -> Vec<Named> {
        let slug = self.slug().to_string();
        let mut out = Vec::new();
        for from in self.packages() {
            let Ok(Some(records)) = self.package_records(&from) else {
                continue;
            };
            for (id, r) in records.of(kind) {
                let id = if from == slug {
                    id.to_string()
                } else {
                    wanderdelve_source::names::qualify(&from, id)
                };
                let name = r.get("name").and_then(Value::as_str).unwrap_or(&id).to_string();
                out.push(Named { id, name });
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// The record of `kind` that `id` names, the package's own by bare id or another's as
    /// `<package>:<id>`, among those read.
    pub fn named(&mut self, kind: &str, id: &str) -> Option<Map<String, Value>> {
        let slug = self.slug().to_string();
        let (from, own) = wanderdelve_source::names::split(&slug, id);
        let (from, own) = (from.to_string(), own.to_string());
        self.package_records(&from).ok()??.get(kind, &own).cloned()
    }

    /// The item `id` names, as `named` finds it, or the package's own in one of its collections by
    /// its bare id, as the World reads those too.
    pub fn item_named(&mut self, id: &str) -> Option<Map<String, Value>> {
        self.named("items", id).or_else(|| {
            let in_collection = |own: &str| own.split_once('/').is_some_and(|(_, bare)| bare == id);
            self.of("items")
                .find(|(own, _)| in_collection(own))
                .map(|(_, r)| r.clone())
        })
    }

    /// A new id for a record of `kind` from `name`: its words joined by dashes, with a number after
    /// it when it's taken.
    pub fn new_id(&self, kind: &str, name: &str) -> String {
        let mut base: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        base = base
            .split('-')
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        if base.is_empty() {
            base = kind.trim_end_matches('s').to_string();
        }
        let taken: BTreeSet<&str> = self.records.of(kind).map(|(id, _)| id).collect();
        if !taken.contains(base.as_str()) {
            return base;
        }
        (2..)
            .map(|n| format!("{base}-{n}"))
            .find(|id| !taken.contains(id.as_str()))
            .expect("a free id")
    }
}

impl Catalog {
    pub(crate) fn lore_changes(&self) -> &BTreeMap<String, Option<Map<String, Value>>> {
        &self.lore_changes
    }

    pub(crate) fn edit_asset(
        &mut self,
        kind: &str,
        id: &str,
        before: Option<Map<String, Value>>,
        after: Option<Map<String, Value>>,
    ) {
        let key = (kind.into(), "@asset".into(), id.into());
        self.step.entry(key).or_insert((before, None)).1 = after.clone();
        self.asset_changes.insert((kind.into(), id.into()), after);
        self.changed = true;
    }

    pub(crate) fn edit_settings(
        &mut self,
        path: &str,
        id: &str,
        before: Map<String, Value>,
        after: Map<String, Value>,
    ) {
        let key = (path.into(), "@object".into(), id.into());
        self.step.entry(key).or_insert((Some(before), None)).1 = Some(after.clone());
        self.object_changes
            .entry(path.into())
            .or_default()
            .insert(id.into(), after);
        self.changed = true;
    }

    pub(crate) fn edit_lore(
        &mut self,
        id: &str,
        before: Option<Map<String, Value>>,
        after: Option<Map<String, Value>>,
    ) {
        let key = (String::new(), "@lore".into(), id.into());
        self.step.entry(key).or_insert((before, None)).1 = after.clone();
        self.lore_changes.insert(id.into(), after);
        self.changed = true;
    }
}
