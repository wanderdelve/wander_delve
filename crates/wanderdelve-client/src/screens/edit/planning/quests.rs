//! The Quest plans tool: a zone's quests before they're made, as protoquests in quest lines, each
//! with who gives it, what it comes after, and what it's for. One becomes a quest with a click, and
//! its plan stays beside it in the quest editor. Each shows by its giver's hub.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use egui::{Align2, Color32, Painter, Pos2, RichText, Sense, Stroke, Vec2};
use serde_json::{Value, json};
use wanderdelve_edit::Editing;
use wanderdelve_edit::forces::FORCE_COLORS;
use wanderdelve_edit::json::text;
use wanderdelve_edit::questing::{Protoquest, QuestLine, QuestPlans};
use wanderdelve_edit::review::HubReview;
use wanderdelve_render::camera::Camera;

use super::{Fields, GRAB_PX, INK, Kept, NoteBox, PICKED, SHORT, arrow_tip, listing, write};
use crate::editor::brush::Tool;
use crate::screens::edit::overlay::details;
use crate::screens::edit::pick::Pointer;
use crate::screens::edit::{EditScreen, Seen};
use crate::screens::widgets;
use crate::theme;

/// How big a protoquest's mark is, points.
const MARK_PX: f32 = 10.0;
/// How far out from its hub a mark is, at the least.
const RING_PX: f32 = 30.0;
/// How far apart two marks are round it, and how far they all reach at most, radians.
const FAN_STEP: f32 = 1.0;
const FAN_MOST: f32 = 4.0;
/// How strongly the others show while a line's picked.
const DIM: f32 = 0.25;

/// What a protoquest's plan asks, before and after who gives it.
const ASKED: [NoteBox; 6] = [
    NoteBox::new("name", "Name", "", 1),
    NoteBox::new("summary", "Summary", "what the player does, in a sentence", 2),
    NoteBox::new("objectives", "Objectives", "what's to be done, in words", 2),
    NoteBox::new("why", "Why", "why the giver wants it done", 2),
    NoteBox::new("level", "Level", "such as 6", 1),
    NoteBox::new("areas", "Areas", "where it's done", 1),
];
const GIVER: NoteBox = NoteBox::new("giver", "Giver", "a hub, an NPC, or a name", 1);
const HAND_IN: NoteBox = NoteBox::new("handIn", "Hand in", "where, if not to its giver", 1);
const NOTES: NoteBox = NoteBox::new("notes", "Notes", "anything else", 3);
/// What a quest line's plan asks.
const OF_LINE: [NoteBox; 3] = [
    NoteBox::new("name", "Name", "", 1),
    NoteBox::new(
        "summary",
        "Summary",
        "the story it tells, in a sentence or two",
        3,
    ),
    NoteBox::new("notes", "Notes", "anything else", 3),
];

/// The tool's state: the zone's plans, the line and protoquest picked, and the next one's name.
#[derive(Default)]
pub(in crate::screens::edit) struct Plotting {
    plans: Kept<QuestPlans>,
    line: Option<String>,
    quest: Option<String>,
    name: String,
}

/// What's done to the plans from their windows.
enum Act {
    AddQuest(Option<String>),
    AddLine,
    /// Puts a protoquest in a line, or out of every one, at a place in it.
    Put(String, Option<String>, Option<usize>),
    Change(String, Fields),
    /// Makes the quest, or opens it if it's made.
    Quest(String),
    RemoveQuest(String),
    RemoveLine(String),
}

impl Plotting {
    pub(super) fn plans(&mut self, editing: &Editing, zone: &str) -> Arc<QuestPlans> {
        let read = || editing.quest_plans(zone);
        self.plans.get(editing.edits(), zone, read)
    }

    /// Escape lets the protoquest picked go, then the line.
    pub(in crate::screens::edit) fn escape(&mut self) -> bool {
        self.quest.take().is_some() || self.line.take().is_some()
    }

    pub(super) fn draw(
        &self,
        painter: &Painter,
        view: &Seen,
        plans: &QuestPlans,
        hubs: &[HubReview],
        pointer: Option<Pos2>,
    ) {
        let marks = marks(plans, view);
        let bright = |q: &Protoquest| self.line.is_none() || self.line == q.line;
        for (q, at) in &marks {
            let strong = if bright(q) { 1.0 } else { DIM };
            // Where it's handed in, when that's another hub.
            let to = hubs.iter().find(|h| Some(&h.id) == q.hand_in.as_ref());
            if let Some(to) = to.and_then(|h| view.spot(h.at)) {
                arrow(
                    painter,
                    *at,
                    to,
                    14.0,
                    Stroke::new(1.5, SHORT.gamma_multiply(strong)),
                );
            }
            if self.line.is_some() && self.line == q.line {
                for before in marks.iter().filter(|(b, _)| q.after.contains(&b.id)) {
                    let stroke = Stroke::new(2.0, colour_of(plans, q));
                    arrow(painter, before.1, *at, MARK_PX, stroke);
                }
            }
        }
        let over = pointer.and_then(|p| nearest_mark(&marks, p));
        for (q, at) in &marks {
            let strong = if bright(q) { 1.0 } else { DIM };
            let colour = colour_of(plans, q).gamma_multiply(strong);
            let dark = Color32::from_black_alpha((190.0 * strong) as u8);
            if q.made {
                painter.circle(*at, MARK_PX, colour, Stroke::new(1.5, dark));
            } else {
                painter.circle_filled(*at, MARK_PX, dark);
                dashed(painter, *at, MARK_PX, Stroke::new(2.5, colour));
            }
            let level = q.level.map_or("?".to_string(), |l| l.to_string());
            write(
                painter,
                *at,
                Align2::CENTER_CENTER,
                &level,
                12.0,
                INK.gamma_multiply(strong),
            );
            let picked = self.quest.as_ref() == Some(&q.id);
            if picked {
                painter.circle_stroke(*at, MARK_PX + 4.0, Stroke::new(2.0, PICKED));
            }
            if picked || over == Some(q.id.as_str()) {
                let above = *at - egui::vec2(0.0, MARK_PX + 5.0);
                write(painter, above, Align2::CENTER_BOTTOM, &q.name, 14.0, INK);
            }
        }
    }
}

/// A line's colour, by its place among them; a protoquest in none is pale.
fn line_colour(plans: &QuestPlans, line: &str) -> Color32 {
    let n = plans.lines.iter().position(|l| l.key == line);
    let hex = n.map(|n| FORCE_COLORS[n % FORCE_COLORS.len()]);
    hex.and_then(|h| Color32::from_hex(h).ok()).unwrap_or(INK)
}

fn colour_of(plans: &QuestPlans, q: &Protoquest) -> Color32 {
    q.line.as_ref().map_or(Color32::GRAY, |l| line_colour(plans, l))
}

fn line_name(line: &QuestLine) -> &str {
    if line.name.is_empty() {
        &line.key
    } else {
        &line.name
    }
}

/// Where each protoquest that has somewhere to go shows: fanned over its hub or giver.
fn marks<'a>(plans: &'a QuestPlans, view: &Seen) -> Vec<(&'a Protoquest, Pos2)> {
    let mut at: BTreeMap<[i64; 2], Vec<&Protoquest>> = BTreeMap::new();
    for q in &plans.quests {
        if let Some(p) = q.at {
            at.entry(p.map(|v| (v * 10.0) as i64)).or_default().push(q);
        }
    }
    let mut out = Vec::new();
    for all in at.into_values() {
        let Some(middle) = all[0].at.and_then(|p| view.spot(p)) else {
            continue;
        };
        // Fanned over it, as its name's under it, and far enough out that they don't touch.
        let gaps = (all.len() - 1) as f32;
        let fan = (gaps * FAN_STEP).min(FAN_MOST);
        let ring = RING_PX.max(gaps * (MARK_PX * 2.0 + 4.0) / fan.max(FAN_STEP));
        let first = -(std::f32::consts::PI + fan) / 2.0;
        for (k, q) in all.into_iter().enumerate() {
            let turn = first + fan * k as f32 / gaps.max(1.0);
            out.push((q, middle + Vec2::angled(turn) * ring));
        }
    }
    out
}

/// The id of the protoquest whose mark's nearest `pointer`, near enough to press.
fn nearest_mark<'a>(marks: &[(&'a Protoquest, Pos2)], pointer: Pos2) -> Option<&'a str> {
    let near = marks.iter().map(|(q, at)| (at.distance(pointer), q.id.as_str()));
    let near = near.filter(|(d, _)| *d <= GRAB_PX);
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
}

/// An arrow from one mark to another or to a hub, stopping `short` of it.
fn arrow(painter: &Painter, from: Pos2, to: Pos2, short: f32, stroke: Stroke) {
    let way = (to - from).normalized();
    let (a, tip) = (from + way * MARK_PX, to - way * short);
    if from.distance(to) > MARK_PX + short + 4.0 {
        painter.line_segment([a, tip - way * 8.0], stroke);
        arrow_tip(painter, tip, way, 10.0, stroke.color);
    }
}

fn dashed(painter: &Painter, at: Pos2, radius: f32, stroke: Stroke) {
    const DASHES: usize = 8;
    let on = |n: f32| at + Vec2::angled(n / DASHES as f32 * std::f32::consts::TAU) * radius;
    for n in 0..DASHES {
        let n = n as f32;
        painter.add(egui::Shape::line(vec![on(n), on(n + 0.3), on(n + 0.6)], stroke));
    }
}

/// Whether protoquest `id` comes after `before`, or after one that does.
fn comes_after(plans: &QuestPlans, id: &str, before: &str) -> bool {
    let (mut seen, mut next) = (Vec::new(), vec![id]);
    while let Some(at) = next.pop() {
        if seen.contains(&at) {
            continue;
        }
        seen.push(at);
        let after = plans.quests.iter().find(|q| q.id == at).map(|q| &q.after);
        next.extend(after.into_iter().flatten().map(String::as_str));
    }
    seen[1..].contains(&before)
}

impl EditScreen {
    fn quest_plans(&mut self) -> Arc<QuestPlans> {
        match (&self.editing, &self.planning.zone) {
            (Some(editing), Some(zone)) => self.planning.quests.plans(editing, zone),
            _ => Arc::default(),
        }
    }

    /// The windows: the zone's lines and protoquests, and the plan picked.
    pub(super) fn plot_window(&mut self, ctx: &egui::Context) {
        let Some(view) = self.view_rect else { return };
        let plans = self.quest_plans();
        let state = &mut self.planning.quests;
        // What an undo took away is let go.
        if state
            .line
            .as_ref()
            .is_some_and(|l| plans.lines.iter().all(|x| x.key != *l))
        {
            state.line = None;
        }
        if state
            .quest
            .as_ref()
            .is_some_and(|q| plans.quests.iter().all(|x| x.id != *q))
        {
            state.quest = None;
        }
        let mut act = None;
        listing(ctx, "Quest plans", view, |ui| act = plot_list(ui, state, &plans));
        let quest = plans.quests.iter().find(|q| Some(&q.id) == state.quest.as_ref());
        let line = plans.lines.iter().find(|l| Some(&l.key) == state.line.as_ref());
        if let Some(q) = quest {
            details(ctx, "Protoquest", view, |ui| {
                act = self.quest_details(ui, &plans, q).or(act.take());
            });
        } else if let Some(line) = line {
            details(ctx, "Quest line", view, |ui| {
                act = self.line_details(ui, &plans, line).or(act.take());
            });
        }
        if let Some(act) = act {
            self.plot(act);
        }
    }

    fn plot(&mut self, act: Act) {
        let (Some(editing), Some(zone)) = (&mut self.editing, self.planning.zone.clone()) else {
            return;
        };
        let state = &mut self.planning.quests;
        let name = state.name.trim().to_string();
        let done = match act {
            Act::AddQuest(line) => editing.add_protoquest(&zone, &name, line.as_deref()).map(|id| {
                state.name.clear();
                state.quest = Some(id);
            }),
            Act::AddLine => editing.add_quest_line(&zone, &name).map(|key| {
                state.name.clear();
                (state.line, state.quest) = (Some(key), None);
            }),
            Act::Put(id, line, at) => editing.put_in_line(&id, line.as_deref(), at),
            Act::Change(id, fields) => editing.change_note(&id, Some(&fields)).map(drop),
            Act::Quest(id) => {
                let made = editing.land_rows("quests").any(|(q, _)| q == id);
                let done = if made {
                    Ok(())
                } else {
                    editing.make_quest(&id).map(drop)
                };
                if self.keep(done) {
                    self.harden();
                    self.questing.open(&id);
                    self.brush.pick(Tool::Quest);
                }
                return;
            }
            Act::RemoveQuest(id) => editing.remove_protoquest(&id),
            Act::RemoveLine(key) => editing.remove_quest_line(&key),
        };
        self.keep(done);
    }

    /// Opens quest `id`'s plan, in the zone it's in.
    pub(in crate::screens::edit) fn open_plan(&mut self, id: &str) {
        let Some(editing) = &self.editing else { return };
        let zones = [("notes", format!("quests/{id}")), ("quests", id.to_string())];
        let mut zones = zones.iter().filter_map(|(kind, id)| {
            let row = editing.land_rows(kind).find(|(key, _)| key == id)?.1;
            Some(text(row, "zone").to_string()).filter(|z| !z.is_empty())
        });
        let Some(zone) = zones.next() else { return };
        self.planning.zone = Some(zone);
        self.planning.quests.line = None;
        self.planning.quests.quest = Some(id.to_string());
        self.harden();
        self.brush.pick(Tool::QuestPlans);
    }

    /// A protoquest's plan. What's typed is kept here, and the rest is given back to do.
    fn quest_details(&mut self, ui: &mut egui::Ui, plans: &QuestPlans, q: &Protoquest) -> Option<Act> {
        let note = format!("quests/{}", q.id);
        let mut act = None;
        ui.strong(if q.made {
            "A quest made from its plan"
        } else {
            "A plan, not made yet"
        });
        let label = if q.made {
            "Edit the quest"
        } else {
            "Make the quest"
        };
        let tip = if q.made {
            "Open the quest with the Quests tool"
        } else {
            "Make a quest with its name, level, summary and giver, and open it with the Quests tool"
        };
        if ui.button(label).on_hover_text(tip).clicked() {
            act = Some(Act::Quest(q.id.clone()));
        }
        self.note_boxes(ui, &note, &q.note, &ASKED);
        self.who(ui, &note, &q.note, &GIVER);
        if q.at.is_none() {
            let why =
                "It isn't on the ground till its giver is a hub, or an NPC that's placed or planned at one";
            ui.label(theme::muted(why));
        }
        self.who(ui, &note, &q.note, &HAND_IN);
        self.note_boxes(ui, &note, &q.note, &[NOTES]);

        let mut line = q.line.clone();
        let named = |key: &Option<String>| {
            let line = plans.lines.iter().find(|l| Some(&l.key) == key.as_ref());
            line.map_or("None: a side quest", line_name)
        };
        egui::ComboBox::from_label("Line")
            .selected_text(named(&line))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut line, None, named(&None));
                for l in &plans.lines {
                    ui.selectable_value(&mut line, Some(l.key.clone()), line_name(l));
                }
            });
        if line != q.line {
            act = Some(Act::Put(q.id.clone(), line, None));
        }

        ui.label("Comes after");
        // One in a line picks among its line's, and one in none among the zone's.
        let others = plans.quests.iter().filter(|o| o.id != q.id);
        let others = others.filter(|o| q.line.is_none() || o.line == q.line || q.after.contains(&o.id));
        let mut none = true;
        for other in others {
            none = false;
            let mut on = q.after.contains(&other.id);
            let loops = !on && comes_after(plans, &other.id, &q.id);
            let tick = ui.add_enabled(!loops, egui::Checkbox::new(&mut on, &other.name));
            if tick.on_disabled_hover_text("It comes after this one").changed() {
                let mut after = q.after.clone();
                match on {
                    true => after.push(other.id.clone()),
                    false => after.retain(|id| *id != other.id),
                }
                // An empty list says it comes after none, where the quest made may say otherwise.
                let value = if after.is_empty() && !q.made {
                    Value::Null
                } else {
                    json!(after)
                };
                act = Some(Act::Change(
                    note.clone(),
                    Fields::from_iter([("after".into(), value)]),
                ));
            }
        }
        if none {
            ui.label(theme::muted("No others to come after yet"));
        }
        ui.separator();
        if !q.note.is_empty()
            && ui
                .button("Remove plan")
                .on_hover_text("Only the plan: a quest made from it stays")
                .clicked()
        {
            act = Some(Act::RemoveQuest(q.id.clone()));
        }
        act
    }

    /// A box for who gives a quest or takes it in, with the zone's hubs and NPCs to pick from.
    fn who(&mut self, ui: &mut egui::Ui, note: &str, now: &Fields, asks: &NoteBox) {
        self.note_boxes(ui, note, now, std::slice::from_ref(asks));
        let mut picked = None;
        let menu = format!("{}: pick a hub or NPC", asks.label);
        ui.menu_button(menu, |ui| {
            let mut names: Vec<String> = self
                .planning_hubs()
                .iter()
                .map(|h| h.name.clone())
                .filter(|n| !n.is_empty())
                .collect();
            let zone = self.planning.zone.clone().unwrap_or_default();
            let npcs = self.editing.as_mut().and_then(|e| e.npc_plans(&zone).ok());
            names.extend(npcs.into_iter().flatten().map(|n| n.name));
            let mut seen = BTreeSet::new();
            names.retain(|n| seen.insert(n.clone()));
            if names.is_empty() {
                ui.label("None in this zone yet");
            }
            for name in names {
                if ui.button(&name).clicked() {
                    picked = Some(name);
                    ui.close();
                }
            }
        });
        if let Some(name) = picked {
            self.note_change(note, Fields::from_iter([(asks.key.into(), json!(name))]));
        }
    }

    /// A quest line's plan, and its protoquests in order.
    fn line_details(&mut self, ui: &mut egui::Ui, plans: &QuestPlans, line: &QuestLine) -> Option<Act> {
        let mut act = None;
        ui.strong("Quest line");
        self.note_boxes(ui, &format!("chains/{}", line.key), &line.note, &OF_LINE);
        ui.label(format!(
            "{} in it",
            widgets::count(line.quests.len(), "protoquest")
        ));
        for (n, id) in line.quests.iter().enumerate() {
            let name = plans.quests.iter().find(|q| q.id == *id).map(|q| q.name.as_str());
            let says = format!("{}. {}", n + 1, name.unwrap_or(id));
            if ui.selectable_label(false, says).clicked() {
                self.planning.quests.quest = Some(id.clone());
            }
        }
        ui.separator();
        if ui
            .button("Remove line")
            .on_hover_text("Its protoquests stay, in no line")
            .clicked()
        {
            act = Some(Act::RemoveLine(line.key.clone()));
        }
        act
    }

    /// The tool's presses over the view: a click on a mark picks it.
    pub(super) fn plot_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &Pointer) {
        let (true, Some(at)) = (pointer.pressed, pointer.at) else {
            return;
        };
        let plans = self.quest_plans();
        let Some(editing) = &self.editing else { return };
        let view = Seen::of(camera, rect, editing);
        let marks = marks(&plans, &view);
        self.planning.quests.quest = nearest_mark(&marks, at).map(String::from);
    }
}

/// The list of the zone's lines and protoquests. One dragged onto a line goes in it, and onto
/// another in the line picked, takes its place.
fn plot_list(ui: &mut egui::Ui, state: &mut Plotting, plans: &QuestPlans) -> Option<Act> {
    let mut act = None;
    ui.label(theme::muted("Quest lines"));
    if plans.lines.is_empty() {
        ui.label("None yet");
    }
    for line in &plans.lines {
        let lit = state.line.as_ref() == Some(&line.key);
        let says = format!("{} ({})", line_name(line), line.quests.len());
        let says = RichText::new(says).color(line_colour(plans, &line.key));
        let row = ui
            .selectable_label(lit, says)
            .on_hover_text("Show only its protoquests");
        if row.clicked() {
            state.line = (!lit).then(|| line.key.clone());
            state.quest = None;
        }
        if let Some(id) = row.dnd_release_payload::<String>() {
            act = Some(Act::Put(id.to_string(), Some(line.key.clone()), None));
        }
    }
    ui.separator();
    let line = plans.lines.iter().find(|l| Some(&l.key) == state.line.as_ref());
    let mut shown: Vec<&Protoquest> = match line {
        Some(line) => {
            let of = |id: &String| plans.quests.iter().find(|q| q.id == *id);
            line.quests.iter().filter_map(of).collect()
        }
        None => plans.quests.iter().collect(),
    };
    match line {
        Some(line) => {
            ui.horizontal(|ui| {
                ui.label(theme::muted(format!("In {}", line_name(line))));
                if ui.small_button("Show all").clicked() {
                    state.line = None;
                }
            });
        }
        None => {
            ui.label(theme::muted("Protoquests"));
            shown.sort_by_key(|q| (q.level.unwrap_or(i64::MAX), q.name.to_lowercase()));
        }
    }
    if shown.is_empty() {
        ui.label("None yet");
    }
    for (n, q) in shown.iter().enumerate() {
        ui.horizontal(|ui| {
            let level = q.level.map_or("?".to_string(), |l| l.to_string());
            let mut says = RichText::new(format!("{level}  {}", q.name));
            if q.made {
                says = says.strong();
            }
            let lit = state.quest.as_ref() == Some(&q.id);
            let row = egui::Button::selectable(lit, says).sense(Sense::click_and_drag());
            let tip = if q.made { "Made" } else { "A plan, not made yet" };
            let row = ui
                .add(row)
                .on_hover_text(format!("{tip}. Drag it onto a line to put it there"));
            if row.clicked() {
                state.quest = Some(q.id.clone());
            }
            row.dnd_set_drag_payload(q.id.clone());
            let Some(line) = line else { return };
            if let Some(id) = row.dnd_release_payload::<String>()
                && *id != q.id
            {
                act = Some(Act::Put(id.to_string(), Some(line.key.clone()), Some(n)));
            }
            if n > 0
                && ui
                    .small_button("Up")
                    .on_hover_text("Earlier in the line")
                    .clicked()
            {
                act = Some(Act::Put(q.id.clone(), Some(line.key.clone()), Some(n - 1)));
            }
        });
    }
    ui.separator();
    ui.horizontal(|ui| {
        let label = ui.label("New");
        ui.add(egui::TextEdit::singleline(&mut state.name).hint_text("its name"))
            .labelled_by(label.id);
    });
    ui.horizontal(|ui| {
        let named = !state.name.trim().is_empty();
        let quest = if line.is_some() {
            "Add to this line"
        } else {
            "Add protoquest"
        };
        if ui.add_enabled(named, egui::Button::new(quest)).clicked() {
            act = Some(Act::AddQuest(line.map(|l| l.key.clone())));
        }
        if ui.add_enabled(named, egui::Button::new("Add line")).clicked() {
            act = Some(Act::AddLine);
        }
    });
    act
}

/// What a quest's plan says, for the quest editor: each field it has with its label.
pub(in crate::screens::edit) fn planned(editing: &Editing, id: &str) -> Vec<(&'static str, String)> {
    let key = format!("quests/{id}");
    let Some((_, note)) = editing.land_rows("notes").find(|(k, _)| *k == key) else {
        return Vec::new();
    };
    let asked = ASKED.iter().chain([&GIVER, &HAND_IN, &NOTES]);
    let said = asked.map(|b| (b.label, text(note, b.key).trim().to_string()));
    said.filter(|(_, said)| !said.is_empty()).collect()
}

#[cfg(test)]
mod tests;
