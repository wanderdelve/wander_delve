//! The Lore tab: the package's lore entries in a list searched as you type and filtered by type,
//! tag and status, a new one by name, and the one picked's fields and Markdown text, where typing
//! [[ offers entries to link. Under them are what it links to, what shows it to players, with those
//! to check against it again as it's changed since, and what links to it.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use egui::text::{CCursor, CCursorRange};
use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_lore::{
    Readables, STATUSES, Shower, TYPES, links, search_entries, starting_text,
};
use wanderdelve_edit::json::text;

use super::RecordsScreen;
use super::items::combo;
use crate::loading::Loading;
use crate::screens::widgets::{ask, count, new_named, pick, red};
use crate::theme::muted;

type Entries = BTreeMap<String, Map<String, Value>>;

/// The most entries a link being typed is offered.
const MOST_CHOICES: usize = 6;
/// The most things listed to show an entry in.
const MOST_SHOWERS: usize = 30;

/// The Lore tab's state.
#[derive(Default)]
pub(super) struct Lore {
    find: String,
    /// What the list's filtered by, each "" for any, though a status of "" leaves out the dropped.
    kind: String,
    tag: String,
    status: String,
    new_name: String,
    pub(super) picked: Option<String>,
    /// The entries, as of these edits.
    entries: Option<(u64, Result<Rc<Entries>, String>)>,
    /// What the one picked's linked with and shown by, as of these edits.
    around: Option<(u64, String, Result<Value, String>)>,
    /// What can show lore, as of these edits.
    showers: Option<(u64, Rc<Vec<Shower>>)>,
    /// The Lands' readable objects, being read on another thread, and whether they have been.
    reading: Option<Loading<Result<Readables, String>>>,
    read: bool,
    pub(super) writing: Option<Writing>,
    renaming: Option<String>,
    removing: Option<String>,
    /// What's typed to find something to show the one picked in, while one's being picked.
    showing: Option<String>,
}

/// An entry's text as it's typed, so spaces at its end stay while more follows.
pub(super) struct Writing {
    id: String,
    text: String,
    /// The character the text cursor's before.
    caret: usize,
}

/// What a thing that shows lore is called.
fn kind_name(kind: &str) -> &str {
    match kind {
        "items" => "item",
        "quests" => "quest",
        "locations" => "location",
        "spawns" => "NPC",
        "objects" => "object",
        other => other,
    }
}

/// A thing that shows lore, in words, such as "The hunt, quest on main".
fn shower_name(name: &str, kind: &str, land: &str) -> String {
    let on = if land.is_empty() {
        String::new()
    } else {
        format!(" on {land}")
    };
    format!("{name}, {}{on}", kind_name(kind))
}

/// The link being typed before character `caret` of `text`: the character its [[ starts at, and
/// what's typed since.
fn link_typed(text: &str, caret: usize) -> Option<(usize, String)> {
    let before: String = text.chars().take(caret).collect();
    let at = before.rfind("[[")?;
    let words = &before[at + 2..];
    (!words.contains(['[', ']', '\n'])).then(|| (before[..at].chars().count(), words.to_string()))
}

/// `text` with the link typed from character `start` to `caret` made [[slug]], and the character
/// after it.
fn put_link(text: &str, start: usize, caret: usize, slug: &str) -> (String, usize) {
    let link = format!("[[{slug}]]");
    let before: String = text.chars().take(start).collect();
    let after: String = text.chars().skip(caret).collect();
    let caret = start + link.chars().count();
    (format!("{before}{link}{after}"), caret)
}

/// Words with commas between as a list, or null for none.
fn listed(words: &str) -> Value {
    let words: Vec<&str> = words
        .split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        Value::Null
    } else {
        json!(words)
    }
}

/// A list as words with commas between.
fn unlisted(v: Option<&Value>) -> String {
    let words = v.and_then(Value::as_array).into_iter().flatten();
    words.filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
}

/// A name for a missing entry from its slug: salt-war is Salt war.
fn name_of(slug: &str) -> String {
    crate::form::capital(&slug.replace('-', " "))
}

impl RecordsScreen {
    pub(super) fn lore_tab(&mut self, ui: &mut egui::Ui) {
        self.read_readables(ui.ctx());
        self.scrolled_sides(ui, "lore list", Self::lore_list, Self::lore_form);
        self.lore_removing(ui.ctx());
    }

    /// Reads the Lands' readable objects on another thread, once.
    fn read_readables(&mut self, ctx: &egui::Context) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        if let Some(done) = self.lore.reading.as_ref().and_then(Loading::take) {
            self.lore.reading = None;
            self.lore.read = true;
            match done {
                Ok(readables) => c.use_readables(readables),
                Err(e) => self.problem = Some(e),
            }
        }
        if !self.lore.read && self.lore.reading.is_none() {
            let folder = c.folder().to_path_buf();
            self.lore.reading = Some(Loading::start(ctx, move || Readables::read(&folder)));
        }
    }

    /// The package's entries, read again once something's changed.
    fn lore_entries(&mut self) -> Result<Rc<Entries>, String> {
        if let Some((then, entries)) = &self.lore.entries
            && *then == self.edits
        {
            return entries.clone();
        }
        let entries = self.catalog.as_ref().map_err(String::clone)?.lore_entries();
        let entries = entries.map(Rc::new);
        self.lore.entries = Some((self.edits, entries.clone()));
        entries
    }

    fn pick_lore(&mut self, id: &str) {
        self.end_writing();
        self.lore.picked = Some(id.to_string());
        self.lore.renaming = None;
        self.lore.showing = None;
        self.typing.clear();
    }

    /// Ends what's typed in an entry's text as a step to undo.
    pub(super) fn end_writing(&mut self) {
        if self.lore.writing.take().is_some()
            && let Ok(c) = &mut self.catalog
        {
            c.end_step();
            self.edits += 1;
        }
    }

    /// Makes a draft called `name` of type `kind`, with its type's headings, as `slug` or one from
    /// its name. Gives its slug. The step isn't ended.
    fn draft_lore(&mut self, name: &str, kind: &str, slug: Option<&str>) -> Result<String, String> {
        let c = self.catalog.as_mut().map_err(|e| e.clone())?;
        let id = match slug {
            Some(slug) => slug.to_string(),
            None => c.new_lore_slug(name)?,
        };
        let mut fields = Map::from_iter([("name".into(), json!(name)), ("type".into(), json!(kind))]);
        let start = starting_text(kind);
        if !start.is_empty() {
            fields.insert("text".into(), json!(start));
        }
        c.put_lore(&id, &fields, true).map(|_| id)
    }

    fn lore_list(&mut self, ui: &mut egui::Ui) {
        let (_, add) = new_named(ui, "New entry", "Add entry", &mut self.lore.new_name, 130.0);
        if add {
            let name = self.lore.new_name.trim().to_string();
            let kind = Some(self.lore.kind.clone()).filter(|k| !k.is_empty());
            let done = self.draft_lore(&name, kind.as_deref().unwrap_or("topic"), None);
            if let Ok(id) = &done {
                self.lore.new_name.clear();
                self.pick_lore(id);
            }
            self.finish(done.map(drop));
        }
        ui.separator();
        let entries = match self.lore_entries() {
            Ok(entries) => entries,
            Err(e) => {
                ui.label(red(e));
                return;
            }
        };
        let lore = &mut self.lore;
        egui::Grid::new("lore filters").num_columns(2).show(ui, |ui| {
            let label = ui.label("Find");
            ui.add(egui::TextEdit::singleline(&mut lore.find).desired_width(170.0))
                .labelled_by(label.id);
            ui.end_row();
            let any = [("", "any")];
            let types = any.into_iter().chain(TYPES.map(|t| (t, t)));
            combo(ui, "Of type", &lore.kind.clone(), types, |t| lore.kind = t.into());
            ui.end_row();
            let tags: BTreeSet<&str> = entries
                .values()
                .filter_map(|e| e.get("tags")?.as_array())
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let tags = any.into_iter().chain(tags.into_iter().map(|t| (t, t)));
            combo(ui, "Tagged", &lore.tag.clone(), tags, |t| lore.tag = t.into());
            ui.end_row();
            let statuses = [("", "all but dropped"), ("any", "any")];
            let statuses = statuses.into_iter().chain(STATUSES.map(|s| (s, s)));
            combo(ui, "With status", &lore.status.clone(), statuses, |s| {
                lore.status = s.into();
            });
            ui.end_row();
        });
        let wanted = |s: &String| Some(s.clone()).filter(|s| !s.is_empty());
        let (kind, tag, status) = (wanted(&lore.kind), wanted(&lore.tag), wanted(&lore.status));
        let found = search_entries(
            &entries,
            &lore.find,
            kind.as_deref(),
            tag.as_deref(),
            status.as_deref(),
        );
        if entries.is_empty() {
            ui.label(muted("The package has no lore yet"));
            return;
        }
        ui.label(match found.len() {
            1 => "1 entry".to_string(),
            n => format!("{n} entries"),
        });
        let mut picked = self.lore.picked.clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for hit in &found {
                let s = |k: &str| hit[k].as_str().unwrap_or_default();
                let line = format!("{} · {} · {}", s("name"), s("type"), s("status"));
                if pick(ui, &mut picked, s("id"), &line) {
                    self.pick_lore(s("id"));
                }
                if !s("summary").is_empty() {
                    ui.label(muted(s("summary")));
                }
            }
        });
    }

    /// Changes fields of entry `id`, as one step.
    fn change_lore(&mut self, id: &str, fields: Map<String, Value>) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.put_lore(id, &fields, false).map(drop);
        self.finish(done);
    }

    fn lore_form(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.lore.picked.clone() else {
            ui.label(muted("Pick an entry, or add one"));
            return;
        };
        let Ok(entries) = self.lore_entries() else {
            return;
        };
        let Some(entry) = entries.get(&id) else {
            self.lore.picked = None;
            return;
        };
        ui.heading(text(entry, "name"));
        ui.horizontal(|ui| {
            ui.label(muted(format!("[[{id}]]")))
                .on_hover_text("Its slug, which links to it name it by");
            let ready = ui.add_enabled(
                self.lore.read && self.lore.renaming.is_none(),
                egui::Button::new("Rename slug…"),
            );
            if ready.clicked() {
                self.lore.renaming = Some(id.clone());
            }
            if ui.button("Remove entry").clicked() {
                self.lore.removing = Some(id.clone());
            }
        });
        self.lore_renaming(ui, &id);
        if self.lore_fields(ui, &id, entry) {
            return;
        }
        ui.separator();
        self.lore_text(ui, &id, entry, &entries);
        self.lore_links(ui, text(entry, "text"), &entries);
        ui.separator();
        self.lore_around(ui, &id);
    }

    /// The entry's fields but its text. Gives whether one was changed.
    fn lore_fields(&mut self, ui: &mut egui::Ui, id: &str, entry: &Map<String, Value>) -> bool {
        let fid = |part: &str| egui::Id::unique(("lore", id.to_string(), part.to_string()));
        let mut fields = Map::new();
        egui::Grid::new("lore fields").num_columns(2).show(ui, |ui| {
            if let Some(t) = self.field(ui, fid("name"), "Name", text(entry, "name"), "") {
                fields.insert("name".into(), json!(t.trim()));
            }
            ui.end_row();
            let kind = text(entry, "type");
            combo(ui, "Type", kind, TYPES.iter().map(|t| (*t, *t)), |t| {
                fields.insert("type".into(), json!(t));
                // Headings not written under yet follow its type.
                if text(entry, "text") == starting_text(kind) {
                    let start = starting_text(t);
                    let start = if start.is_empty() {
                        Value::Null
                    } else {
                        json!(start)
                    };
                    fields.insert("text".into(), start);
                }
            });
            ui.end_row();
            let statuses = STATUSES.iter().map(|s| (*s, *s));
            combo(ui, "Status", text(entry, "status"), statuses, |s| {
                fields.insert("status".into(), json!(s));
            });
            ui.end_row();
            for (key, label, hint) in [
                ("summary", "Summary", "one line, for lists"),
                ("when", "When", "such as year 212, or before the cities"),
            ] {
                let now = text(entry, key);
                if let Some(t) = self.sized_field(ui, fid(key), label, now, hint, (420.0, 1)) {
                    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                    fields.insert(key.into(), if t.is_empty() { Value::Null } else { json!(t) });
                }
                ui.end_row();
            }
            for (key, label, hint) in [
                ("tags", "Tags", "commas between"),
                ("about", "About", "names of zones, places or NPCs, commas between"),
            ] {
                let now = unlisted(entry.get(key));
                if let Some(t) = self.sized_field(ui, fid(key), label, &now, hint, (420.0, 1)) {
                    fields.insert(key.into(), listed(&t));
                }
                ui.end_row();
            }
        });
        let changed = !fields.is_empty();
        if changed {
            self.change_lore(id, fields);
        }
        changed
    }

    /// The entry's text, kept as it's typed so saving takes it all, and undone as one step once
    /// it's left. Typing [[ offers entries to link.
    fn lore_text(&mut self, ui: &mut egui::Ui, id: &str, entry: &Map<String, Value>, entries: &Entries) {
        let fid = egui::Id::unique(("lore", id.to_string(), "text"));
        let kept = text(entry, "text");
        let writing = self.lore.writing.take().filter(|w| w.id == id);
        let caret = writing.as_ref().map(|w| w.caret);
        let mut words = writing.map_or_else(|| kept.to_string(), |w| w.text);
        let label = ui.label("Text");
        let output = egui::TextEdit::multiline(&mut words)
            .id(fid)
            .desired_rows(14)
            .desired_width(620.0)
            .hint_text("What there is to know, in Markdown. [[slug]] links another entry.")
            .show(ui);
        let field = output.response.response.labelled_by(label.id);
        let caret = match output.cursor_range.filter(|_| field.has_focus()) {
            Some(at) => Some(at.primary.index.0),
            None => caret,
        };
        if field.changed() {
            self.keep_lore_text(id, &words);
        }
        if field.lost_focus() {
            self.finish(Ok(()));
        }
        let typed = caret.and_then(|caret| Some((link_typed(&words, caret)?, caret)));
        if field.has_focus() || typed.is_some() {
            self.lore.writing = Some(Writing {
                id: id.into(),
                text: words.clone(),
                caret: caret.unwrap_or_default(),
            });
        }
        let Some(((start, query), caret)) = typed else {
            return;
        };
        let Some(slug) = self.lore_choices(ui, id, &query, entries) else {
            return;
        };
        let (now, caret) = put_link(&words, start, caret, &slug);
        self.keep_lore_text(id, &now);
        self.finish(Ok(()));
        self.lore.writing = Some(Writing {
            id: id.into(),
            text: now,
            caret,
        });
        let mut state = output.state;
        let at = CCursorRange::one(CCursor::new(caret));
        state.cursor.set_char_range(Some(at));
        state.store(ui.ctx(), fid);
        ui.memory_mut(|m| m.request_focus(fid));
    }

    /// Puts `words` in as entry `id`'s text, without ending the step.
    fn keep_lore_text(&mut self, id: &str, words: &str) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let words = words.trim();
        let words = if words.is_empty() {
            Value::Null
        } else {
            json!(words)
        };
        match c.put_lore(id, &Map::from_iter([("text".into(), words)]), false) {
            // In place, as reading every entry again for each letter would be slow.
            Ok(now) => {
                if let Some((_, Ok(entries))) = &mut self.lore.entries {
                    Rc::make_mut(entries).insert(id.to_string(), now);
                }
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// The entries that fit the link being typed in entry `of`, and a new one by that name. Gives
    /// the slug of the one picked.
    fn lore_choices(
        &mut self,
        ui: &mut egui::Ui,
        of: &str,
        query: &str,
        entries: &Entries,
    ) -> Option<String> {
        let mut found = search_entries(entries, query, None, None, None);
        found.retain(|hit| hit["id"] != of);
        let name = query.split_whitespace().collect::<Vec<_>>().join(" ");
        let named = entries
            .iter()
            .any(|(id, e)| *id == name || text(e, "name").to_lowercase() == name.to_lowercase());
        let mut chosen = None;
        let mut new = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(muted("Link to"));
            for hit in found.iter().take(MOST_CHOICES) {
                let s = |k: &str| hit[k].as_str().unwrap_or_default();
                let words = format!("{} · {}", s("name"), s("type"));
                if ui.small_button(words).clicked() {
                    chosen = Some(s("id").to_string());
                }
            }
            if !named && name.chars().any(char::is_alphanumeric) {
                new = ui.small_button(format!("New entry: {name}")).clicked();
            }
        });
        if new {
            match self.draft_lore(&name, "topic", None) {
                Ok(id) => chosen = Some(id),
                Err(e) => self.problem = Some(e),
            }
        }
        chosen
    }

    /// What the text links to, each opening its entry, and in red those there aren't, to make.
    fn lore_links(&mut self, ui: &mut egui::Ui, words: &str, entries: &Entries) {
        let slugs = links(words);
        if slugs.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Links to");
            for slug in slugs {
                match entries.get(slug) {
                    Some(e) => {
                        if ui.small_button(text(e, "name")).clicked() {
                            self.pick_lore(slug);
                        }
                    }
                    None => {
                        let words = red(format!("Make [[{slug}]]"));
                        let make = ui.small_button(words);
                        if make.on_hover_text("There's no such entry yet").clicked() {
                            let done = self.draft_lore(&name_of(slug), "topic", Some(slug));
                            if done.is_ok() {
                                self.pick_lore(slug);
                            }
                            self.finish(done.map(drop));
                        }
                    }
                }
            }
        });
    }

    /// What shows the entry to players, and what links to it.
    fn lore_around(&mut self, ui: &mut egui::Ui, id: &str) {
        if !self.lore.read {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(muted("Reading what shows it…"));
            });
            return;
        }
        let edits = self.edits;
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let fresh = |a: &&(u64, String, _)| a.0 == edits && a.1 == id;
        if self.lore.around.as_ref().filter(fresh).is_none() {
            self.lore.around = Some((edits, id.to_string(), c.show_lore(id)));
        }
        if self.lore.showers.as_ref().is_none_or(|(then, _)| *then != edits) {
            let showers = c.lore_showers().unwrap_or_default();
            self.lore.showers = Some((edits, Rc::new(showers)));
        }
        let (Some((_, _, around)), Some((_, showers))) = (&self.lore.around, &self.lore.showers) else {
            return;
        };
        let around = match around {
            Ok(around) => around.clone(),
            Err(e) => {
                ui.label(red(e));
                return;
            }
        };
        let showers = showers.clone();
        self.lore_shown(ui, id, &around, &showers);
        ui.separator();
        let linked = around["backlinks"].as_array().cloned().unwrap_or_default();
        ui.strong(format!("Linked from ({})", linked.len()));
        if linked.is_empty() {
            ui.label(muted("Nothing links here yet"));
        }
        for from in &linked {
            let name = from["name"].as_str().unwrap_or_default();
            if let Some(lore) = from["lore"].as_str() {
                if ui.small_button(name).clicked() {
                    self.pick_lore(lore);
                }
            } else {
                let note = from["note"].as_str().unwrap_or_default();
                let name = if name.is_empty() { note } else { name };
                let land = from["land"].as_str().unwrap_or_default();
                let on = if land.is_empty() {
                    String::new()
                } else {
                    format!(" on {land}")
                };
                ui.label(format!("{name}, in the notes{on}"));
            }
        }
    }

    /// What shows the entry to players, and showing it in something more.
    fn lore_shown(&mut self, ui: &mut egui::Ui, id: &str, around: &Value, showers: &[Shower]) {
        let shown = around["shown"].as_array().cloned().unwrap_or_default();
        ui.strong(format!("Shown in ({})", shown.len()));
        if shown.is_empty() {
            ui.label(muted(
                "No quest, NPC, location, or readable item or object shows it yet",
            ));
        }
        // What's done to one: whether it's to be checked off, or the entries it's to show.
        let mut done: Option<(&Shower, Option<Vec<String>>)> = None;
        for s in &shown {
            let one = showers
                .iter()
                .find(|o| o.kind == s["kind"] && o.id == s["id"] && o.land == s["land"]);
            let Some(one) = one else { continue };
            ui.horizontal(|ui| {
                let name = shower_name(&one.name, one.kind, &one.land);
                ui.label(&name);
                if s["recheck"] == true {
                    ui.label(red("the entry's changed since it was checked"));
                    let check = ui.small_button("It still fits");
                    if check
                        .on_hover_text("Marks it checked against the entry as it is now")
                        .clicked()
                    {
                        done = Some((one, None));
                    }
                }
                if ui
                    .small_button("Stop showing")
                    .on_hover_text(format!("{name} no longer shows this entry"))
                    .clicked()
                {
                    let left = one.lore.iter().filter(|l| *l != id).cloned().collect();
                    done = Some((one, Some(left)));
                }
            });
        }
        if let Some(mut find) = self.lore.showing.take() {
            let mut open = true;
            ui.horizontal(|ui| {
                let label = ui.label("Show it in");
                ui.add(
                    egui::TextEdit::singleline(&mut find)
                        .hint_text("a name")
                        .desired_width(200.0),
                )
                .labelled_by(label.id);
                open = !ui.button("Cancel").clicked();
            });
            let words = find.trim().to_lowercase();
            let fits: Vec<&Shower> = showers
                .iter()
                .filter(|s| !s.lore.iter().any(|l| l == id))
                .filter(|s| {
                    shower_name(&s.name, s.kind, &s.land)
                        .to_lowercase()
                        .contains(&words)
                })
                .collect();
            for s in fits.iter().take(MOST_SHOWERS) {
                if ui.small_button(shower_name(&s.name, s.kind, &s.land)).clicked() {
                    let more = s.lore.iter().cloned().chain([id.to_string()]).collect();
                    done = Some((s, Some(more)));
                    open = false;
                }
            }
            if fits.is_empty() {
                ui.label(muted("Nothing that fits can show lore"));
            } else if fits.len() > MOST_SHOWERS {
                let more = fits.len() - MOST_SHOWERS;
                ui.label(muted(format!("and {more} more: type to narrow them")));
            }
            self.lore.showing = open.then_some(find);
        } else if ui
            .button("Show it in…")
            .on_hover_text("A quest, NPC, location, or readable item or object that tells players this")
            .clicked()
        {
            self.lore.showing = Some(String::new());
        }
        if let (Some((one, entries)), Ok(c)) = (done, &mut self.catalog) {
            let (entries, check) = match entries {
                Some(entries) => (entries, false),
                None => (vec![id.to_string()], true),
            };
            let done = c.set_shown_lore(&one.land, one.kind, &one.id, &entries, check);
            self.finish(done);
        }
    }

    /// The row a new slug's typed in.
    fn lore_renaming(&mut self, ui: &mut egui::Ui, id: &str) {
        let Some(mut to) = self.lore.renaming.take() else {
            return;
        };
        let (mut rename, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            let label = ui.label("New slug");
            ui.add(egui::TextEdit::singleline(&mut to).desired_width(200.0))
                .labelled_by(label.id)
                .on_hover_text("Lowercase letters and digits with dashes between");
            rename = ui
                .add_enabled(to.trim() != id, egui::Button::new("Rename"))
                .on_hover_text("Every link to it changes with it")
                .clicked();
            cancel = ui.button("Cancel").clicked();
        });
        if rename && let Ok(c) = &mut self.catalog {
            let done = c.rename_lore(id, to.trim());
            let renamed = done.is_ok();
            self.finish(done);
            if renamed {
                self.pick_lore(to.trim());
                return;
            }
        }
        if !cancel {
            self.lore.renaming = Some(to);
        }
    }

    /// Asks before taking an entry away, saying what names it.
    fn lore_removing(&mut self, ctx: &egui::Context) {
        let Some(id) = self.lore.removing.clone() else {
            return;
        };
        let many = |k: &str| match &self.lore.around {
            Some((_, of, Ok(around))) if *of == id => around[k].as_array().map_or(0, Vec::len),
            _ => 0,
        };
        let (linked, shown) = (many("backlinks"), many("shown"));
        let why = match (linked, shown) {
            (0, 0) => "Undo brings it back.".to_string(),
            _ => format!(
                "It's linked from {} and shown in {}, which would name an entry there isn't.",
                count(linked, "place"),
                count(shown, "place")
            ),
        };
        let Some(yes) = ask(ctx, "Remove this entry?", why, "Remove it") else {
            return;
        };
        self.lore.removing = None;
        if yes && let Ok(c) = &mut self.catalog {
            let done = c.remove_lore(&id, true);
            if done.is_ok() {
                self.lore.picked = None;
                self.lore.writing = None;
            }
            self.finish(done);
        }
    }
}

#[cfg(test)]
mod tests;
