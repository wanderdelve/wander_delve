//! The Records screen: a package's own records outside its Lands, such as its items and loot
//! tables, each kind on a tab, with undo, redo and saving of its own. The Land editor opens it.

use std::path::{Path, PathBuf};

use egui::{Key, Modifiers};
use wanderdelve_edit::catalog::Catalog;

use crate::Shared;
use crate::screen::{Nav, Screen};
use crate::theme;

pub(super) mod class_fields;
mod classes;
mod dialogues;
mod factions;
mod fields;
mod items;
mod loot;
mod origins;
mod profession_fields;
mod professions;

/// Words in the red problems show in.
fn red(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).color(egui::Color32::from_rgb(230, 90, 80))
}

/// The kinds of record, a tab each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Items,
    Loot,
    Dialogues,
    Factions,
    Origins,
    Professions,
    Classes,
}

impl Tab {
    const ALL: [Tab; 7] = [
        Tab::Items,
        Tab::Loot,
        Tab::Dialogues,
        Tab::Factions,
        Tab::Origins,
        Tab::Professions,
        Tab::Classes,
    ];

    fn name(self) -> &'static str {
        match self {
            Tab::Items => "Items",
            Tab::Loot => "Loot tables",
            Tab::Dialogues => "Dialogue",
            Tab::Factions => "Factions",
            Tab::Origins => "Origins",
            Tab::Professions => "Professions",
            Tab::Classes => "Classes",
        }
    }
}

pub struct RecordsScreen {
    title: String,
    catalog: Result<Catalog, String>,
    /// Whether the packages it's among are read yet.
    read: bool,
    problem: Option<String>,
    tab: Tab,
    leaving: bool,
    /// The field being typed in, and what's typed, kept till it's left.
    typing: Option<(egui::Id, String)>,
    items: items::Items,
    loot: loot::Loot,
    dialogues: dialogues::Dialogues,
    factions: factions::Factions,
    origins: origins::Origins,
    professions: professions::Professions,
    classes: classes::Classes,
    /// The folder of packages it's read among, once read.
    packages: Option<PathBuf>,
}

impl RecordsScreen {
    /// The records of the package in `folder`.
    pub fn open(folder: &Path) -> RecordsScreen {
        let catalog = Catalog::open(folder);
        let title = match &catalog {
            Ok(c) => format!("Records of {}", c.slug()),
            Err(_) => "Records".to_string(),
        };
        RecordsScreen {
            title,
            catalog,
            read: false,
            problem: None,
            tab: Tab::Items,
            leaving: false,
            typing: None,
            items: Default::default(),
            loot: Default::default(),
            dialogues: Default::default(),
            factions: Default::default(),
            origins: Default::default(),
            professions: Default::default(),
            classes: Default::default(),
            packages: None,
        }
    }

    /// The same, at the kind on `tab`.
    pub(super) fn at(folder: &Path, tab: Tab) -> RecordsScreen {
        RecordsScreen {
            tab,
            ..RecordsScreen::open(folder)
        }
    }

    /// The same, at its origins.
    pub fn at_origins(folder: &Path) -> RecordsScreen {
        RecordsScreen::at(folder, Tab::Origins)
    }

    fn changed(&self) -> bool {
        self.catalog.as_ref().is_ok_and(Catalog::changed)
    }

    /// Reads the packages the package is among, from `packages`, once.
    fn read_among(&mut self, packages: PathBuf) {
        if self.read {
            return;
        }
        self.read = true;
        self.packages = Some(packages.clone());
        if let Ok(c) = &mut self.catalog
            && let Err(e) = c.read_among(&[packages])
        {
            self.problem = Some(format!("couldn't read the other packages: {e}"));
        }
    }

    fn save(&mut self) {
        if let Ok(c) = &mut self.catalog {
            self.problem = c.save().err();
        }
    }

    /// Ends a change made, as a step undo takes back whole, or says why it wasn't made.
    fn finish(&mut self, done: Result<(), String>) {
        match done {
            Ok(()) => {
                if let Ok(c) = &mut self.catalog {
                    c.end_step();
                }
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// A one-line field labelled `label`, showing `now` till it's typed in, giving what's typed
    /// when it's left changed.
    fn field(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        label: &str,
        now: &str,
        hint: &str,
    ) -> Option<String> {
        self.sized_field(ui, id, label, now, hint, (200.0, 1))
    }

    /// The same, `wide` and with as many `rows` as it starts with, more than one taking line breaks.
    fn sized_field(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        label: &str,
        now: &str,
        hint: &str,
        (wide, rows): (f32, usize),
    ) -> Option<String> {
        let mut text = match &self.typing {
            Some((typing, text)) if *typing == id => text.clone(),
            _ => now.to_string(),
        };
        let shown = ui.label(label);
        let edit = if rows > 1 {
            egui::TextEdit::multiline(&mut text).desired_rows(rows)
        } else {
            egui::TextEdit::singleline(&mut text)
        };
        let field = ui
            .add(edit.id(id).hint_text(hint).desired_width(wide))
            .labelled_by(shown.id);
        if field.has_focus() {
            self.typing = Some((id, text));
            None
        } else if field.lost_focus() {
            self.typing = None;
            (text != now).then_some(text)
        } else {
            None
        }
    }

    /// The row over the tabs: Back, Undo, Redo, Save, what's not saved, and the tabs.
    fn bar(&mut self, ui: &mut egui::Ui) -> Nav {
        let mut nav = Nav::Stay;
        let changed = self.changed();
        ui.horizontal(|ui| {
            if ui.button("‹ Back").clicked() {
                if changed {
                    self.leaving = true;
                } else {
                    nav = Nav::Back;
                }
            }
            ui.add_space(12.0);
            ui.label(theme::heading(&self.title, 22.0));
            ui.add_space(24.0);
            let Ok(c) = &mut self.catalog else {
                return;
            };
            // Redo's first, as undo's keys would take it too.
            let redo_keys = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z));
            let undo = ui.button("Undo (Ctrl+Z)").clicked()
                || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z));
            let redo = ui.button("Redo (Ctrl+Shift+Z)").clicked() || redo_keys;
            if undo {
                c.undo();
                self.typing = None;
            }
            if redo {
                c.redo();
                self.typing = None;
            }
            let save = ui
                .add_enabled(changed, egui::Button::new("Save (Ctrl+S)"))
                .clicked()
                || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S));
            if save {
                self.save();
            }
            ui.label(if self.changed() { "Not saved" } else { "Saved" });
        });
        ui.horizontal(|ui| {
            for tab in Tab::ALL {
                if ui.selectable_label(self.tab == tab, tab.name()).clicked() {
                    self.tab = tab;
                    self.typing = None;
                    self.problem = None;
                }
            }
        });
        nav
    }

    /// Asks whether to leave with changes not saved.
    fn ask_to_leave(&mut self, ctx: &egui::Context) -> Nav {
        let mut nav = Nav::Stay;
        egui::Window::new("Leave without saving?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label("These records have changes that aren't saved.");
                ui.horizontal(|ui| {
                    if ui.button("Save and leave").clicked() {
                        self.save();
                        if self.problem.is_none() {
                            nav = Nav::Back;
                        }
                        self.leaving = false;
                    }
                    if ui.button("Leave without saving").clicked() {
                        nav = Nav::Back;
                    }
                    if ui.button("Stay").clicked() {
                        self.leaving = false;
                    }
                });
            });
        nav
    }
}

impl Screen for RecordsScreen {
    fn keeps_typing(&self) -> bool {
        true
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn has_header(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        self.read_among(shared.folders.packages());
        let escaped = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let mut nav = self.bar(ui);
        if escaped {
            if self.changed() {
                self.leaving = true;
            } else {
                nav = Nav::Back;
            }
        }
        if let Err(e) = &self.catalog {
            ui.label(red(format!("couldn't open the package: {e}")));
            return nav;
        }
        if let Some(problem) = &self.problem {
            ui.label(red(problem));
        }
        ui.separator();
        match self.tab {
            Tab::Items => self.items_tab(ui),
            Tab::Loot => self.loot_tab(ui),
            Tab::Dialogues => self.dialogue_tab(ui),
            Tab::Factions => self.faction_tab(ui),
            Tab::Origins => self.origin_tab(ui),
            Tab::Professions => self.profession_tab(ui),
            Tab::Classes => self.class_tab(ui),
        }
        if self.leaving {
            let asked = self.ask_to_leave(ui.ctx());
            if !matches!(asked, Nav::Stay) {
                nav = asked;
            }
        }
        nav
    }
}
