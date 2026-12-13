//! The Dialogue tab: the package's dialogues, a new one, and the one picked's lines as cards, the
//! start first: what each says, its choices, each going to a line or doing something, restoring
//! you or not, and offered when your quests say, and the openings that start it elsewhere.

use serde_json::{Map, Value};
use wanderdelve_edit::catalog_dialogues::{Aim, ChoiceChange, DOES, WHEN, unreachable};

use super::{RecordsScreen, red};

/// The Dialogue tab's state.
#[derive(Default)]
pub(super) struct Dialogues {
    picked: Option<String>,
    /// A dialogue NPCs say, asked about before it's taken away.
    removing: Option<(String, Vec<String>)>,
}

/// A change to the dialogue picked, made where the form says.
enum Change {
    Text(String, String),
    Start(String),
    RemoveLine(String),
    AddLine,
    AddChoice(String),
    Choice(String, usize, ChoiceChange),
    MoveChoice(String, usize, Option<usize>),
    Opening(String, Option<Map<String, Value>>),
    OpenEarlier(String),
}

/// A `when` as words: "finished: q1, q2; inLog: q3".
fn when_text(when: Option<&Value>) -> String {
    let Some(w) = when.and_then(Value::as_object) else {
        return String::new();
    };
    WHEN.iter()
        .filter_map(|(key, _)| {
            let ids: Vec<&str> = w
                .get(*key)?
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            Some(format!("{key}: {}", ids.join(", ")))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// A `when` from words, None for none, or why it can't be read.
fn parse_when(text: &str) -> Result<Option<Map<String, Value>>, String> {
    let mut when = Map::new();
    for part in text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (key, ids) = part
            .split_once(':')
            .ok_or_else(|| format!("write a condition as {}: quest ids", WHEN[0].0))?;
        let key = key.trim();
        if !WHEN.iter().any(|(k, _)| *k == key) {
            return Err(format!(
                "a condition is one of {}",
                WHEN.map(|(k, _)| k).join(", ")
            ));
        }
        let ids: Vec<Value> = ids
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| Value::String(s.to_string()))
            .collect();
        when.insert(key.to_string(), Value::Array(ids));
    }
    Ok((!when.is_empty()).then_some(when))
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

/// An aim as the list says it.
fn aim_words(aim: &Aim) -> String {
    match aim {
        Aim::Line(k) => format!("line {k}"),
        Aim::Do(d) => d.clone(),
    }
}

impl RecordsScreen {
    pub(super) fn dialogue_tab(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("dialogue list")
            .resizable(false)
            .default_size(280.0)
            .show(ui, |ui| self.dialogue_list(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.dialogue_form(ui));
        });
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
        ui.heading(&id);
        let problems = self
            .catalog
            .as_mut()
            .map(|c| c.check_dialogue(&id))
            .ok()
            .and_then(Result::ok);
        for p in problems.unwrap_or_default() {
            ui.label(red(p));
        }
        let lines = d
            .get("lines")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let start = d
            .get("start")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let openings: Vec<Value> = d
            .get("openings")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let lost = unreachable(&d);
        let mut keys: Vec<String> = lines.keys().cloned().collect();
        keys.sort_by_key(|k| (*k != start, k.clone()));
        let mut change = None;
        for key in &keys {
            let line = &lines[key];
            let opening = openings
                .iter()
                .position(|o| o.get("line").and_then(Value::as_str) == Some(key));
            ui.separator();
            ui.horizontal(|ui| {
                ui.strong(key);
                if *key == start {
                    ui.label(crate::theme::muted("the start"));
                } else if ui.small_button(format!("Start at {key}")).clicked() {
                    change = Some(Change::Start(key.clone()));
                }
                if lost.contains(key) {
                    ui.label(red("nothing leads here"));
                }
            });
            let fid = |part: &str| egui::Id::unique(("dialogue", id.clone(), key.clone(), part.to_string()));
            let says = line
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let typed = ui
                .horizontal(|ui| self.field(ui, fid("text"), &format!("{key} says"), &says, ""))
                .inner;
            if let Some(t) = typed {
                change = Some(Change::Text(key.clone(), t));
            }
            let choices: Vec<Value> = line
                .get("choices")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for (n, choice) in choices.iter().enumerate() {
                let name = format!("{key} choice {}", n + 1);
                ui.indent(("choice", key, n), |ui| {
                    let text = choice
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let typed = ui
                        .horizontal(|ui| self.field(ui, fid(&format!("{n}/text")), &name, &text, ""))
                        .inner;
                    if let Some(t) = typed {
                        let c = ChoiceChange {
                            text: Some(t),
                            ..ChoiceChange::default()
                        };
                        change = Some(Change::Choice(key.clone(), n, c));
                    }
                    ui.horizontal(|ui| {
                        let aim = aim_of(choice);
                        let mut picked = aim.clone();
                        let label = ui.label("goes to");
                        egui::ComboBox::from_id_salt(("aim", key, n))
                            .selected_text(aim_words(&aim))
                            .show_ui(ui, |ui| {
                                for k in &keys {
                                    ui.selectable_value(
                                        &mut picked,
                                        Aim::Line(k.clone()),
                                        format!("line {k}"),
                                    );
                                }
                                for d in DOES {
                                    ui.selectable_value(&mut picked, Aim::Do(d.to_string()), d);
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        if picked != aim {
                            let c = ChoiceChange {
                                aim: Some(picked),
                                ..ChoiceChange::default()
                            };
                            change = Some(Change::Choice(key.clone(), n, c));
                        }
                        let mut restore = choice.get("restore").and_then(Value::as_bool).unwrap_or(false);
                        if ui.checkbox(&mut restore, "restores you").changed() {
                            let c = ChoiceChange {
                                restore: Some(restore),
                                ..ChoiceChange::default()
                            };
                            change = Some(Change::Choice(key.clone(), n, c));
                        }
                        if n > 0 && ui.small_button("↑").on_hover_text("Offer it earlier").clicked() {
                            change = Some(Change::MoveChoice(key.clone(), n, Some(n - 1)));
                        }
                        if ui.small_button(format!("Take away {name}")).clicked() {
                            change = Some(Change::MoveChoice(key.clone(), n, None));
                        }
                    });
                    let now = when_text(choice.get("when"));
                    let label = format!("{name} when");
                    let typed = ui
                        .horizontal(|ui| {
                            self.field(ui, fid(&format!("{n}/when")), &label, &now, "finished: quest ids")
                        })
                        .inner;
                    if let Some(t) = typed {
                        match parse_when(&t) {
                            Ok(w) => {
                                let c = ChoiceChange {
                                    when: Some(w),
                                    ..ChoiceChange::default()
                                };
                                change = Some(Change::Choice(key.clone(), n, c));
                            }
                            Err(e) => self.problem = Some(e),
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button(format!("Add choice to {key}")).clicked() {
                    change = Some(Change::AddChoice(key.clone()));
                }
                if *key != start && ui.button(format!("Remove {key}")).clicked() {
                    change = Some(Change::RemoveLine(key.clone()));
                }
            });
            let now = opening
                .map(|i| when_text(openings[i].get("when")))
                .unwrap_or_default();
            let typed = ui
                .horizontal(|ui| {
                    let typed = self.field(ui, fid("opens"), &format!("{key} opens when"), &now, "never");
                    if opening.is_some_and(|i| i > 0)
                        && ui.small_button(format!("Check {key} earlier")).clicked()
                    {
                        change = Some(Change::OpenEarlier(key.clone()));
                    }
                    typed
                })
                .inner;
            if let Some(t) = typed {
                match parse_when(&t) {
                    Ok(w) => change = Some(Change::Opening(key.clone(), w)),
                    Err(e) => self.problem = Some(e),
                }
            }
        }
        ui.separator();
        if ui.button("Add line").clicked() {
            change = Some(Change::AddLine);
        }
        if let Some(change) = change {
            self.change_dialogue(&id, change, lines.len());
            return;
        }
        ui.separator();
        if ui.button("Remove dialogue").clicked() {
            let saying = self
                .catalog
                .as_mut()
                .map(|c| c.saying(&id))
                .ok()
                .and_then(Result::ok);
            match saying.unwrap_or_default() {
                s if s.is_empty() => self.remove_dialogue(&id, false),
                s => self.dialogues.removing = Some((id.clone(), s)),
            }
        }
    }

    fn change_dialogue(&mut self, id: &str, change: Change, lines: usize) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = match change {
            Change::Text(key, text) => c.change_line(id, &key, Some(&text), None),
            Change::Start(key) => c.set_start(id, &key),
            Change::RemoveLine(key) => c.remove_line(id, &key),
            Change::AddLine => c.add_line(id, [0.0, 120.0 * lines as f64], "…").map(drop),
            Change::AddChoice(key) => c.add_choice(id, &key, "…", &Aim::Do("close".into())).map(drop),
            Change::Choice(key, n, ch) => c.change_choice(id, &key, n, &ch),
            Change::MoveChoice(key, n, to) => c.move_choice(id, &key, n, to),
            Change::Opening(key, when) => c.set_opening(id, &key, when.as_ref()),
            Change::OpenEarlier(key) => c.open_earlier(id, &key),
        };
        self.finish(done);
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
