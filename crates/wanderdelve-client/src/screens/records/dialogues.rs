//! The Dialogue tab: the package's dialogues, a new one, and the one picked as a graph (`graph.rs`),
//! its lines cards with what each says and its choices, each going to a line or doing something,
//! restoring you or not, and offered when your quests say (`when.rs`), and the openings that start
//! it elsewhere.

use serde_json::{Map, Value};
use wanderdelve_edit::catalog_dialogues::{Aim, ChoiceChange, dialogue_problems};

use super::{RecordsScreen, red};

mod graph;
mod when;

/// The Dialogue tab's state.
#[derive(Default)]
pub(super) struct Dialogues {
    picked: Option<String>,
    /// A dialogue NPCs say, asked about before it's taken away.
    removing: Option<(String, Vec<String>)>,
    graph: graph::Graph,
    /// The quests there are to ask about, read once: nothing here changes them.
    quests: Option<Vec<(String, String)>>,
}

/// A change to the dialogue picked, made where the form says.
enum Change {
    Text(String, String),
    Start(String),
    RemoveLine(String),
    AddLine([f64; 2]),
    Place(String, [f64; 2]),
    /// A new line there, for a choice to go to.
    NewLine(String, usize, [f64; 2]),
    AddChoice(String),
    Choice(String, usize, ChoiceChange),
    MoveChoice(String, usize, Option<usize>),
    Opening(String, Option<Map<String, Value>>),
    OpenEarlier(String),
}

/// Where a choice goes, as its record has it.
fn aim_of(choice: &Value) -> Aim {
    match (
        choice.get("next").and_then(Value::as_str),
        choice.get("do").and_then(Value::as_str),
    ) {
        (Some(n), _) => Aim::Line(n.to_string()),
        (None, Some(d)) => Aim::Do(d.to_string()),
        (None, None) => Aim::Do("close".into()),
    }
}

impl RecordsScreen {
    pub(super) fn dialogue_tab(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("dialogue list")
            .resizable(false)
            .default_size(280.0)
            .show(ui, |ui| self.dialogue_list(ui));
        egui::CentralPanel::default().show(ui, |ui| self.dialogue_form(ui));
        self.dialogue_removing(ui.ctx());
    }

    fn dialogue_list(&mut self, ui: &mut egui::Ui) {
        if ui.button("New dialogue").clicked()
            && let Ok(c) = &mut self.catalog
        {
            let done = c.add_dialogue().map(|id| self.dialogues.picked = Some(id));
            self.finish(done);
        }
        ui.separator();
        let Ok(c) = &self.catalog else {
            return;
        };
        let mut rows = c.dialogues();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for r in rows {
                let picked = self.dialogues.picked.as_deref() == Some(r.id.as_str());
                if ui.selectable_label(picked, &r.label).clicked() {
                    self.dialogues.picked = Some(r.id);
                    self.typing = None;
                }
            }
        });
    }

    fn dialogue_form(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.dialogues.picked.clone() else {
            ui.label(crate::theme::muted("Pick a dialogue, or add one"));
            return;
        };
        let Some(d) = self.catalog.as_ref().ok().and_then(|c| c.dialogue(&id).ok()) else {
            self.dialogues.picked = None;
            return;
        };
        if self.dialogues.quests.is_none()
            && let Ok(c) = &mut self.catalog
        {
            let read = c.quest_names();
            if let Err(e) = &read {
                self.problem = Some(format!("couldn't read the quests: {e}"));
            }
            self.dialogues.quests = Some(read.unwrap_or_default());
        }
        let quests = self.dialogues.quests.clone().unwrap_or_default();
        let mut add = false;
        ui.horizontal(|ui| {
            ui.heading(&id);
            add = ui
                .button("Add line")
                .on_hover_text("Or double-click the graph where it's empty")
                .clicked();
            if ui.button("Show the start").clicked() {
                self.dialogues.graph.show_start();
            }
            if ui.button("Remove dialogue").clicked() {
                self.ask_to_remove(&id);
            }
            ui.label(crate::theme::muted(
                "Drag a card by its top, or the graph to look around",
            ));
        });
        let known = quests.iter().map(|(id, _)| id.clone()).collect();
        let problems = dialogue_problems(&d, Some(&known));
        if !problems.is_empty() {
            let title = match problems.len() {
                1 => "1 problem".to_string(),
                n => format!("{n} problems"),
            };
            egui::CollapsingHeader::new(red(title))
                .id_salt("problems")
                .show(ui, |ui| {
                    for p in problems {
                        ui.label(red(p));
                    }
                });
        }
        for change in self.dialogue_graph(ui, &id, &d, &quests, add) {
            if !self.change_dialogue(&id, change) {
                break;
            }
        }
    }

    /// Takes a dialogue away, asking first about one NPCs say.
    fn ask_to_remove(&mut self, id: &str) {
        let saying = self.catalog.as_mut().map(|c| c.saying(id));
        match saying.ok().and_then(Result::ok).unwrap_or_default() {
            s if s.is_empty() => self.remove_dialogue(id, false),
            s => self.dialogues.removing = Some((id.to_string(), s)),
        }
    }

    /// Makes a change, as a step. False when it couldn't be.
    fn change_dialogue(&mut self, id: &str, change: Change) -> bool {
        let Ok(c) = &mut self.catalog else {
            return false;
        };
        let added = &mut self.dialogues.graph.added;
        let done = match change {
            Change::Text(key, text) => c.change_line(id, &key, Some(&text), None),
            Change::Start(key) => c.set_start(id, &key),
            Change::RemoveLine(key) => c.remove_line(id, &key),
            Change::AddLine(at) => c.add_line(id, at, "").map(|key| *added = Some(key)),
            Change::Place(key, at) => c.change_line(id, &key, None, Some(at)),
            Change::NewLine(key, n, at) => c.add_line(id, at, "").and_then(|to| {
                let aim = ChoiceChange {
                    aim: Some(Aim::Line(to.clone())),
                    ..ChoiceChange::default()
                };
                *added = Some(to);
                c.change_choice(id, &key, n, &aim)
            }),
            Change::AddChoice(key) => c.add_choice(id, &key, "", &Aim::Do("close".into())).map(drop),
            Change::Choice(key, n, ch) => c.change_choice(id, &key, n, &ch),
            Change::MoveChoice(key, n, to) => c.move_choice(id, &key, n, to),
            Change::Opening(key, when) => c.set_opening(id, &key, when.as_ref()),
            Change::OpenEarlier(key) => c.open_earlier(id, &key),
        };
        let made = done.is_ok();
        self.finish(done);
        made
    }

    fn remove_dialogue(&mut self, id: &str, anyway: bool) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.remove_dialogue(id, anyway);
        if done.is_ok() {
            self.dialogues.picked = None;
        }
        self.finish(done);
    }

    /// Asks before taking away a dialogue NPCs say.
    fn dialogue_removing(&mut self, ctx: &egui::Context) {
        let Some((id, saying)) = self.dialogues.removing.clone() else {
            return;
        };
        let mut answer = None;
        egui::Window::new("Remove dialogue?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(format!("{} say it.", saying.join(", ")));
                ui.horizontal(|ui| {
                    if ui.button("Remove anyway").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(false);
                    }
                });
            });
        if let Some(yes) = answer {
            self.dialogues.removing = None;
            if yes {
                self.remove_dialogue(&id, true);
            }
        }
    }
}
