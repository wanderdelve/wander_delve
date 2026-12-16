//! Review the open Land and annotate its subjects using the Land's undo history.
use super::{EditScreen, Picked, Seen, Tool};
use crate::editor::view::View;
use egui::Color32;
use serde_json::{Value, json};
use wanderdelve_edit::Editing;
use wanderdelve_render::camera::Camera;
use wanderdelve_source::placements::Placement;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Page {
    #[default]
    Finds,
    Notes,
    Traps,
}

#[derive(Default)]
pub(super) struct Review {
    page: Page,
    zone: String,
    search: String,
    kind: String,
    pending: bool,
    loaded: bool,
    summary: String,
    rows: Vec<Row>,
    selected: Option<usize>,
    error: Option<String>,
    scan: Option<std::thread::JoinHandle<Result<Value, String>>>,
    new_id: String,
    remove: bool,
    typing: Option<(egui::Id, String)>,
}

struct Row {
    name: String,
    id: String,
    at: Option<[f64; 2]>,
    y: Option<f64>,
    color: Color32,
    hollow: bool,
    problems: Vec<String>,
    object: Option<Placement>,
    note: Value,
}

const PURPLE: Color32 = Color32::from_rgb(183, 123, 255);

fn dot(ui: &mut egui::Ui, color: Color32, hollow: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12., 12.), egui::Sense::hover());
    ui.painter().circle(
        rect.center(),
        4.,
        if hollow { Color32::TRANSPARENT } else { color },
        (1.5, color),
    );
}

impl Row {
    fn subject(r: &Value) -> Self {
        let at = &r["at"];
        let id = r["id"].as_str().unwrap_or_default().to_owned();
        Self {
            name: r["name"].as_str().unwrap_or(&id).into(),
            id,
            at: at
                .as_array()
                .and_then(|a| Some([a.first()?.as_f64()?, a.last()?.as_f64()?])),
            y: r["low"].as_f64(),
            color: Color32::LIGHT_BLUE,
            hollow: r["note"].is_null(),
            problems: vec![],
            object: None,
            note: r["note"].clone(),
        }
    }

    fn find(r: &Value) -> Result<Self, String> {
        let p: Placement = serde_json::from_value(r["object"].clone()).map_err(|err| err.to_string())?;
        let settings = &r["object"]["settings"];
        let mut row = Self::subject(r);
        row.at = Some([p.x(), p.z()]);
        row.y = p.y();
        row.id = p.id.clone().unwrap_or_default();
        row.name = settings["label"].as_str().unwrap_or(&p.kind).into();
        row.problems = serde_json::from_value(r["problems"].clone()).map_err(|e| e.to_string())?;
        row.hollow = settings["secret"] == "uncounted";
        row.color = if !row.problems.is_empty() {
            Color32::LIGHT_RED
        } else if !settings["secret"].is_null() {
            PURPLE
        } else {
            Color32::LIGHT_BLUE
        };
        row.object = Some(p);
        Ok(row)
    }

    fn trap(r: &Value) -> Self {
        let mut row = Self::subject(r);
        let where_at = if let Some(cave) = r["cave"].as_str() {
            format!("Cave {cave}")
        } else if let Some(depth) = r["depth"].as_f64() {
            format!("{depth:.1} ft deep")
        } else {
            "Surface".to_owned()
        };
        row.name = format!("{where_at} · {} sq ft", r["size"]);
        row.color = Color32::LIGHT_RED;
        row.hollow = false;
        row
    }
}

impl Review {
    pub(super) fn scanning(&self) -> bool {
        self.scan.is_some()
    }
    /// Turns to the notes on zone `zone` and what's in it, noted yet or not.
    pub(super) fn open_notes(&mut self, zone: String) {
        self.page = Page::Notes;
        self.zone = zone;
        self.pending = true;
        self.kind.clear();
        self.search.clear();
        self.refresh();
    }

    /// Turns to the traps in zone `zone`.
    pub(super) fn open_traps(&mut self, zone: String) {
        self.page = Page::Traps;
        self.zone = zone;
        self.refresh();
    }

    pub(super) fn refresh(&mut self) {
        self.loaded = false;
        self.rows.clear();
        self.summary.clear();
        self.error = None;
        self.remove = false;
        self.selected = None;
    }

    fn load(&mut self, e: &Editing) -> Result<(), String> {
        self.loaded = true;
        let zone = (!self.zone.is_empty()).then_some(self.zone.as_str());
        match self.page {
            Page::Finds => {
                let report = e.finds(zone)?;
                self.summary = format!(
                    "{} counted · {} uncounted · {} readable",
                    report["counted"], report["uncounted"], report["readable"]
                );
                self.rows = report["objects"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(Row::find)
                    .collect::<Result<_, _>>()?;
            }
            Page::Notes => {
                self.rows = e
                    .annotations(zone, self.pending)?
                    .iter()
                    .map(Row::subject)
                    .collect();
            }
            Page::Traps => {}
        }
        Ok(())
    }
    fn visible(&self, row: &Row) -> bool {
        let settings = row.object.as_ref().and_then(|p| p.settings.as_ref());
        let matches = match self.kind.as_str() {
            "" => true,
            "Secrets" => settings.is_some_and(|s| s.contains_key("secret")),
            "Readables" => settings.is_some_and(|s| s.contains_key("text")),
            "Problems" => !row.problems.is_empty(),
            kind => row.id.split('/').next() == Some(kind),
        };
        matches
            && (self.search.is_empty()
                || row.name.to_lowercase().contains(&self.search)
                || row.id.to_lowercase().contains(&self.search))
    }

    fn select(&mut self, i: usize) {
        self.selected = Some(i);
        self.remove = false;
    }
}

impl EditScreen {
    pub(super) fn find_tools(&mut self, ui: &mut egui::Ui) {
        let f = &mut self.finds;
        let Some(e) = self.editing.as_ref() else { return };
        ui.add_enabled_ui(!f.scanning(), |ui| {
            ui.horizontal_wrapped(|ui| {
                let old = f.page;
                for (page, label) in [
                    (Page::Finds, "Secrets & readables"),
                    (Page::Notes, "Annotate"),
                    (Page::Traps, "Traps"),
                ] {
                    ui.selectable_value(&mut f.page, page, label);
                }
                if old != f.page {
                    f.kind.clear();
                    f.search.clear();
                    f.refresh();
                }
                let old = f.zone.clone();
                egui::ComboBox::from_label("Zone")
                    .selected_text(if old.is_empty() { "All zones" } else { &old })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut f.zone, String::new(), "All zones");
                        for z in e.zones() {
                            ui.selectable_value(&mut f.zone, z.id, z.name);
                        }
                    });
                if old != f.zone {
                    f.refresh();
                }
                if f.page == Page::Notes && ui.checkbox(&mut f.pending, "Include unannotated").changed() {
                    f.refresh();
                }
            });
        });
    }

    pub(super) fn find_window(&mut self, ctx: &egui::Context) {
        let f = &mut self.finds;
        if let Some((id, _)) = &f.typing
            && (self.brush.tool != Tool::Finds || !ctx.memory(|m| m.has_focus(*id)))
        {
            f.typing = None;
            if let Some(e) = &mut self.editing {
                e.end_stroke();
            }
        }
        if self.brush.tool != Tool::Finds {
            if f.loaded {
                f.refresh();
            }
            return;
        }
        let (Some(e), Some(view), Some(fly)) = (&mut self.editing, self.view_rect, &mut self.fly) else {
            return;
        };
        if !f.loaded
            && let Err(err) = f.load(e)
        {
            f.error = Some(err);
        }
        if f.scan.as_ref().is_some_and(|t| t.is_finished()) {
            match f
                .scan
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Trap check stopped".into()))
            {
                Ok(v) => {
                    f.rows = v.as_array().into_iter().flatten().map(Row::trap).collect();
                    f.summary = format!("{} traps found", f.rows.len());
                }
                Err(err) => f.error = Some(err),
            }
        }
        let mut edit = None;
        egui::Window::new("Secrets, notes and traps")
            .constrain_to(view)
            .default_pos(view.left_top() + egui::vec2(8., 8.))
            .default_width(360.)
            .vscroll(true)
            .show(ctx, |ui| {
                if f.page == Page::Traps {
                    if f.scanning() {
                        ui.spinner();
                        ui.label("Checking ground, structures and caves…");
                        ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    } else {
                        let local = f.zone.is_empty();
                        if ui
                            .button(if local {
                                "Check 500 ft around camera"
                            } else {
                                "Check zone"
                            })
                            .clicked()
                        {
                            f.refresh();
                            let area = local.then_some(([fly.at.x as f64, fly.at.z as f64], 500.));
                            match e.trap_check((!local).then_some(f.zone.as_str()), area) {
                                Ok(check) => f.scan = Some(std::thread::spawn(move || check.run())),
                                Err(err) => f.error = Some(err),
                            }
                        }
                    }
                }
                if let Some(err) = &f.error {
                    ui.colored_label(Color32::LIGHT_RED, err);
                }
                if !f.summary.is_empty() {
                    ui.label(&f.summary);
                }
                if f.page == Page::Finds {
                    ui.horizontal_wrapped(|ui| {
                        dot(ui, PURPLE, false);
                        ui.label("Counted");
                        dot(ui, PURPLE, true);
                        ui.label("Uncounted");
                        dot(ui, Color32::LIGHT_BLUE, false);
                        ui.label("Readable only");
                    });
                    ui.colored_label(Color32::LIGHT_RED, "Red marks a problem");
                }
                if f.page != Page::Traps {
                    f.filters(ui);
                }
                let mut jump = None;
                let visible: Vec<_> = f
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| f.visible(r))
                    .map(|(i, _)| i)
                    .collect();
                egui::ScrollArea::vertical()
                    .id_salt("subjects")
                    .max_height(180.)
                    .show_rows(ui, ui.spacing().interact_size.y, visible.len(), |ui, range| {
                        for &i in &visible[range] {
                            let row = &f.rows[i];
                            let title = egui::RichText::new(&row.name).color(row.color);
                            if ui
                                .horizontal(|ui| {
                                    dot(ui, row.color, row.hollow);
                                    ui.add(egui::Button::selectable(f.selected == Some(i), title).truncate())
                                        .on_hover_text(&row.id)
                                        .clicked()
                                })
                                .inner
                            {
                                f.select(i);
                                jump = Some(i);
                            }
                        }
                    });
                if let Some(i) = f.selected {
                    let row = &f.rows[i];
                    ui.separator();
                    ui.label(&row.name);
                    if row.name != row.id && !row.id.is_empty() {
                        ui.weak(&row.id);
                    }
                    if let Some([x, z]) = row.at
                        && ui.button(format!("Go to {x:.0}, {z:.0}")).clicked()
                    {
                        jump = Some(i);
                    }
                    for problem in &row.problems {
                        ui.colored_label(Color32::LIGHT_RED, problem);
                    }
                    if let Some(p) = &row.object
                        && ui.button("Edit object").clicked()
                    {
                        edit = Some(p.clone());
                        jump = Some(i);
                    }
                    if f.page == Page::Traps && ui.button("Mark fixed").clicked() {
                        f.rows.remove(i);
                        f.selected = None;
                        jump = None;
                        f.summary = format!("{} left to review", f.rows.len());
                    }
                }
                if let Some(i) = jump
                    && let Some([x, z]) = f.rows[i].at
                {
                    let y = f.rows[i]
                        .y
                        .or_else(|| e.terrain().height_at(x, z))
                        .unwrap_or_default();
                    fly.look_at(glam::Vec3::new(x as f32, y as f32, z as f32), 100.);
                }
                if f.page == Page::Notes
                    && let Err(err) = f.notes(ui, e)
                {
                    f.error = Some(err);
                }
            });
        if let Some(p) = edit {
            self.harden();
            self.pick.clear();
            self.pick.picked.push(Picked::Object(p));
            self.brush.pick(Tool::Pick);
        }
    }
}
impl EditScreen {
    pub(super) fn draw_finds(
        &mut self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
        clicked: bool,
    ) {
        if self.brush.tool != Tool::Finds {
            return;
        }
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let f = &mut self.finds;
        let mut best = 12.;
        let mut hit = None;
        for (i, r) in f.rows.iter().enumerate() {
            let Some(at) = r.at else { continue };
            if !f.visible(r) {
                continue;
            }
            let Some([x, y]) = view.screen(at, r.y.unwrap_or_else(|| view.ground(at))) else {
                continue;
            };
            let p = egui::pos2(x, y);
            if !rect.contains(p) {
                continue;
            }
            if f.selected == Some(i) {
                painter.circle_stroke(p, 10., (2., Color32::GOLD));
            }
            painter.circle(
                p,
                6.,
                if r.hollow { Color32::TRANSPARENT } else { r.color },
                (2., if r.hollow { r.color } else { Color32::BLACK }),
            );
            if let Some(pos) = pointer
                && pos.distance(p) < best
            {
                best = pos.distance(p);
                hit = Some(i);
            }
        }
        if let Some(i) = hit
            && let Some(pos) = pointer
        {
            let r = &f.rows[i];
            let mut label = r.name.clone();
            if let Some(fields) = r.note.as_object() {
                for (key, value) in fields {
                    if key != "name" && key != "zone" {
                        label.push_str(&format!("\n{key} · {}", text(value)));
                    }
                }
            }
            painter.text(
                pos + egui::vec2(12., 0.),
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(15.),
                Color32::WHITE,
            );
            if clicked {
                f.select(i);
            }
        }
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    }
}
fn keys(id: &str, note: &Value) -> Vec<String> {
    let fields: &[&str] = match id.split('/').next().unwrap_or_default() {
        "zones" => &["before", "story", "mood", "progression"],
        "hubs" | "camps" | "dungeons" => &["purpose", "people", "mood"],
        "areas" => &["purpose"],
        "npcs" => &["traits", "voice"],
        _ => &[],
    };
    let mut keys: Vec<_> = fields
        .iter()
        .copied()
        .chain(["notes"])
        .map(String::from)
        .collect();
    if let Some(fields) = note.as_object() {
        for key in fields.keys() {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
    }
    keys
}

impl Review {
    fn filters(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let kinds: &[&str] = if self.page == Page::Notes {
                &[
                    "zones",
                    "hubs",
                    "camps",
                    "dungeons",
                    "areas",
                    "locations",
                    "npcs",
                    "quests",
                    "objects",
                ]
            } else {
                &["Secrets", "Readables", "Problems"]
            };
            egui::ComboBox::from_label("Kind")
                .selected_text(if self.kind.is_empty() {
                    "All kinds"
                } else {
                    &self.kind
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.kind, String::new(), "All kinds");
                    for &k in kinds {
                        ui.selectable_value(&mut self.kind, k.into(), k);
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search")
                    .desired_width(150.),
            );
            self.search.make_ascii_lowercase();
        });
    }

    fn notes(&mut self, ui: &mut egui::Ui, e: &mut Editing) -> Result<(), String> {
        ui.collapsing("Other subject", |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_id).hint_text("kind/key"));
            if ui.button("Open note").clicked() {
                let id = self.new_id.trim();
                if let Some(i) = self.rows.iter().position(|r| r.id == id) {
                    self.select(i);
                } else if !id.contains('/') || !wanderdelve_source::records::is_id(id) {
                    self.error = Some("Give kind/key, for example chains/harbour".into());
                } else {
                    let note = e.land_rows("notes").find(|(key, _)| *key == id).map(|(_, r)| r);
                    self.rows.push(Row::subject(&json!({"id":id,"note":note})));
                    self.select(self.rows.len() - 1);
                    self.error = None;
                }
            }
        });
        let Some(i) = self.selected else {
            ui.label("Select a subject or include unannotated subjects to start a note.");
            return Ok(());
        };
        let r = &mut self.rows[i];
        for key in keys(&r.id, &r.note) {
            let list = key == "traits" || r.note[&key].is_array();
            let label = ui.label(if list {
                format!("{key} (comma separated)")
            } else {
                key.clone()
            });
            let id = ui.make_persistent_id(("note", &r.id, &key));
            let mut buf = match &self.typing {
                Some((active, raw)) if *active == id => raw.clone(),
                _ => text(&r.note[&key]),
            };
            let field = ui
                .add(
                    egui::TextEdit::multiline(&mut buf)
                        .id(id)
                        .desired_rows(if list { 1 } else { 2 })
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label.id);
            if field.changed() {
                if self.typing.as_ref().is_some_and(|(old, _)| *old != id) {
                    e.end_stroke();
                }
                self.typing = Some((id, buf.clone()));
                let value = if buf.trim().is_empty() {
                    Value::Null
                } else if list {
                    json!(
                        buf.split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                    )
                } else {
                    json!(buf.trim())
                };
                let mut patch = serde_json::Map::new();
                patch.insert(key, value);
                if r.note.is_null() && !self.zone.is_empty() && !buf.trim().is_empty() {
                    patch.insert("zone".into(), json!(self.zone));
                }
                let note = e.change_note(&r.id, Some(&patch))?;
                r.hollow = note.is_none();
                r.note = json!(note);
                self.error = None;
            }
            if field.lost_focus() && self.typing.as_ref().is_some_and(|(active, _)| *active == id) {
                e.end_stroke();
                self.typing = None;
            }
        }
        if !r.note.is_null() {
            if self.remove {
                if ui.button("Confirm removal").clicked() {
                    e.change_note(&r.id, None)?;
                    e.end_stroke();
                    self.refresh();
                } else if ui.button("Cancel").clicked() {
                    self.remove = false;
                }
            } else if ui.button("Remove note").clicked() {
                self.remove = true;
            }
        }
        Ok(())
    }
}
