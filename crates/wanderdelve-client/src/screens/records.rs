//! The Records screen: a package's own records outside its Lands, such as its items and loot
//! tables, each kind on a tab, with undo, redo and saving of its own. The Land editor opens it.

use std::path::{Path, PathBuf};

use egui::{Key, Modifiers};
use wanderdelve_edit::catalog::Catalog;

use crate::Shared;
use crate::ability_stage::AbilityStage;
use crate::screen::{Nav, Screen};
use crate::screens::widgets::{Leaving, Typing, ask_to_leave, red};
use crate::theme;

mod achievement_fields;
mod achievements;
pub(super) mod class_fields;
mod classes;
mod dialogues;
mod factions;
mod fields;
mod flags;
mod items;
mod kits;
mod loot;
mod lore;
mod origins;
mod profession_fields;
mod professions;

/// The kinds of record, a tab each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Items,
    Loot,
    Dialogues,
    Factions,
    Flags,
    Origins,
    Professions,
    Classes,
    Kits,
    Lore,
    Achievements,
}

impl Tab {
    const ALL: [Tab; 11] = [
        Tab::Items,
        Tab::Loot,
        Tab::Dialogues,
        Tab::Factions,
        Tab::Flags,
        Tab::Origins,
        Tab::Professions,
        Tab::Classes,
        Tab::Kits,
        Tab::Lore,
        Tab::Achievements,
    ];

    fn name(self) -> &'static str {
        match self {
            Tab::Items => "Items",
            Tab::Loot => "Loot tables",
            Tab::Dialogues => "Dialogue",
            Tab::Factions => "Factions",
            Tab::Flags => "Flags",
            Tab::Origins => "Origins",
            Tab::Professions => "Professions",
            Tab::Classes => "Classes",
            Tab::Kits => "Creature abilities",
            Tab::Lore => "Lore",
            Tab::Achievements => "Achievements",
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
    /// The Lands it's written to since the last frame.
    wrote: bool,
    typing: Typing,
    items: items::Items,
    loot: loot::Loot,
    dialogues: dialogues::Dialogues,
    factions: factions::Factions,
    flags: flags::Flags,
    origins: origins::Origins,
    professions: professions::Professions,
    classes: classes::Classes,
    kits: kits::Kits,
    lore: lore::Lore,
    achievements: achievements::Achievements,
    /// How many times its records have changed, undone and redone among them, and been saved.
    edits: u64,
    saves: u64,
    /// The folder of packages it's read among, once read.
    packages: Option<PathBuf>,
    /// The stage playing the ability open on a tab, and what it's playing: the tab's own words
    /// for which record and ability it is.
    stage: AbilityStage,
    staged: Option<Vec<String>>,
}

/// An ability to play on the stage: the tab's own words for which it is, the ability, the
/// statuses it may put on, and how its caster looks, if not as a person.
pub(super) struct Staged {
    pub key: Vec<String>,
    pub ability: serde_json::Value,
    pub statuses: Vec<serde_json::Value>,
    pub look: Option<serde_json::Value>,
}

/// How a caster looks on the stage, but for a creature's.
static CASTER_LOOK: std::sync::LazyLock<serde_json::Value> =
    std::sync::LazyLock::new(|| serde_json::json!({"body": "human"}));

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
            wrote: false,
            typing: Typing::default(),
            items: Default::default(),
            loot: Default::default(),
            dialogues: Default::default(),
            factions: Default::default(),
            flags: Default::default(),
            origins: Default::default(),
            professions: Default::default(),
            classes: Default::default(),
            lore: Default::default(),
            kits: Default::default(),
            achievements: Default::default(),
            edits: 0,
            saves: 0,
            packages: None,
            stage: AbilityStage::default(),
            staged: None,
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
            // One that fails partway may have written some.
            self.wrote |= c.changed();
            self.problem = c.save().err();
            self.saves += 1;
        }
    }

    /// Ends a change made, as a step undo takes back whole, or says why it wasn't made.
    fn finish(&mut self, done: Result<(), String>) {
        match done {
            Ok(()) => {
                if let Ok(c) = &mut self.catalog {
                    c.end_step();
                }
                self.edits += 1;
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
        size: (f32, usize),
    ) -> Option<String> {
        self.typing.field(ui, id, label, now, hint, size)
    }

    /// A tab: its list at the left, called `name`, and what's picked beside it.
    fn sides(
        &mut self,
        ui: &mut egui::Ui,
        name: &'static str,
        list: impl FnOnce(&mut Self, &mut egui::Ui),
        form: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        egui::Panel::left(name)
            .resizable(false)
            .default_size(280.0)
            .show(ui, |ui| list(self, ui));
        egui::CentralPanel::default().show(ui, |ui| form(self, ui));
    }

    /// The stage, over a form, playing what's `staged` as it's changed. A new one starts the
    /// stage afresh.
    fn ability_stage(&mut self, ui: &mut egui::Ui, shared: &mut Shared, staged: Staged) {
        if self.staged.as_ref() != Some(&staged.key) {
            self.stage = AbilityStage::default();
            self.staged = Some(staged.key);
        }
        let look = staged.look.as_ref().unwrap_or(&CASTER_LOOK);
        let pool;
        let set = match self.catalog.as_ref().ok().and_then(|c| c.set()) {
            Some(set) => set,
            None => {
                pool = crate::packages::pool(&crate::packages::folder(&shared.folders.packages()));
                &pool
            }
        };
        let stage = &mut self.stage;
        egui::CollapsingHeader::new("Stage")
            .default_open(true)
            .show(ui, |ui| {
                stage.show(ui, shared, &staged.ability, look, &staged.statuses, set)
            });
        ui.separator();
    }

    /// Lists on the left and what's picked on the right, with the stage over it, standing still,
    /// while `staged` gives an ability, and the rest scrolling where it's long.
    fn staged_sides(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        name: &'static str,
        list: impl FnOnce(&mut Self, &mut egui::Ui),
        staged: impl FnOnce(&mut Self) -> Option<Staged>,
        form: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        self.sides(ui, name, list, |records, ui| {
            if let Some(staged) = staged(records) {
                records.ability_stage(ui, shared, staged);
            }
            egui::ScrollArea::vertical().show(ui, |ui| form(records, ui));
        });
    }

    /// The same, what's picked scrolling where it's long.
    fn scrolled_sides(
        &mut self,
        ui: &mut egui::Ui,
        name: &'static str,
        list: impl FnOnce(&mut Self, &mut egui::Ui),
        form: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        self.sides(ui, name, list, |records, ui| {
            egui::ScrollArea::vertical().show(ui, |ui| form(records, ui));
        });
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
            }
            if redo {
                c.redo();
            }
            if undo || redo {
                self.typing.clear();
                self.lore.writing = None;
                self.edits += 1;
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
                    self.end_writing();
                    self.tab = tab;
                    self.typing.clear();
                    self.problem = None;
                }
            }
        });
        nav
    }

    /// Asks whether to leave with changes not saved.
    fn ask_to_leave(&mut self, ctx: &egui::Context) -> Nav {
        let Some(answer) = ask_to_leave(ctx, "These records have changes that aren't saved.") else {
            return Nav::Stay;
        };
        if answer == Leaving::Discard {
            return Nav::Back;
        }
        self.leaving = false;
        if answer == Leaving::Save {
            self.save();
            if self.problem.is_none() {
                return Nav::Back;
            }
        }
        Nav::Stay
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
        // Escape is taken, so it isn't Back: only Back leaves.
        ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let mut nav = self.bar(ui);
        if let Err(e) = &self.catalog {
            ui.label(red(format!("couldn't open the package: {e}")));
            return nav;
        }
        if let Some(problem) = &self.problem {
            ui.label(red(problem));
        }
        ui.separator();
        match self.tab {
            Tab::Items => self.items_tab(ui, shared),
            Tab::Loot => self.loot_tab(ui),
            Tab::Dialogues => self.dialogue_tab(ui),
            Tab::Factions => self.faction_tab(ui),
            Tab::Flags => self.flag_tab(ui),
            Tab::Origins => self.origin_tab(ui),
            Tab::Professions => self.profession_tab(ui, shared),
            Tab::Classes => self.class_tab(ui, shared),
            Tab::Kits => self.kit_tab(ui, shared),
            Tab::Lore => self.lore_tab(ui),
            Tab::Achievements => self.achievement_tab(ui),
        }
        if self.leaving {
            let asked = self.ask_to_leave(ui.ctx());
            if !matches!(asked, Nav::Stay) {
                nav = asked;
            }
        }
        if let Ok(c) = &self.catalog
            && std::mem::take(&mut self.wrote)
        {
            shared.written.insert(c.folder().to_path_buf());
        }
        nav
    }
}
