//! One package's page: what it holds and how many of each, each opening in its editor, and what
//! can be added. What the package is, beside it, is in `package/details.rs`, and
//! checking and releasing it in `package/checking.rs`.

mod checking;
mod details;
mod dungeons;
mod instanced;

use std::path::{Path, PathBuf};

use wanderdelve_edit::catalog_definitions::Definition;
use wanderdelve_edit::packages::{self, Contents, MOST_SQUARES, SQUARE_FT};
use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::Manifest;

use self::checking::Checking;
use self::details::Details;
use self::dungeons::DungeonForm;
use self::instanced::InstancedForm;
use super::Library;
use super::listing::copy_off_thread;
use super::parts::{self, Tile};
use crate::loading::Loading;
use crate::screen::{Nav, Screen};
use crate::screens::edit::EditScreen;
use crate::screens::records::{RecordsScreen, Tab};
use crate::screens::widgets::red;
use crate::{Shared, theme};

/// The editor a kind of thing opens in.
#[derive(Clone, Copy)]
enum Editor {
    Definitions(Definition),
    Records(Tab),
}

const ACHIEVEMENTS: &str = "achievements";

/// The kinds with editors, each as it's named in a package and on the page, in the page's order.
const KINDS: [(&str, &str, Editor); 17] = [
    (
        "creatures",
        "Creatures",
        Editor::Definitions(Definition::Creature),
    ),
    ("npcs", "NPCs", Editor::Definitions(Definition::Npc)),
    ("items", "Items", Editor::Records(Tab::Items)),
    ("loot-tables", "Loot tables", Editor::Records(Tab::Loot)),
    ("dialogues", "Dialogue", Editor::Records(Tab::Dialogues)),
    ("objects", "Objects", Editor::Definitions(Definition::Object)),
    ("images", "Images", Editor::Definitions(Definition::Image)),
    (
        "structures",
        "Structures",
        Editor::Definitions(Definition::Structure),
    ),
    (
        "structure-collections",
        "Structure collections",
        Editor::Definitions(Definition::StructureCollection),
    ),
    (
        "templates",
        "Templates",
        Editor::Definitions(Definition::Template),
    ),
    ("factions", "Factions", Editor::Records(Tab::Factions)),
    ("flags", "Flags", Editor::Records(Tab::Flags)),
    ("origins", "Origins", Editor::Records(Tab::Origins)),
    ("professions", "Professions", Editor::Records(Tab::Professions)),
    ("classes", "Classes", Editor::Records(Tab::Classes)),
    ("lore", "Lore", Editor::Records(Tab::Lore)),
    // Kept in one of the World's own records, so it isn't counted.
    (ACHIEVEMENTS, "Achievements", Editor::Records(Tab::Achievements)),
];

const TILE_HEIGHT: f32 = 78.0;

/// The Land being added.
struct NewLand {
    name: String,
    squares: [i32; 2],
}

/// What's read off the window's thread: what the package holds, and the packages installed.
type Read = (Result<Contents, String>, Vec<(Manifest, PathBuf)>);

pub(super) struct PackageScreen {
    folder: PathBuf,
    title: String,
    /// What it holds, once it's read, or why it doesn't read.
    found: Option<Result<Contents, String>>,
    reading: Option<Loading<Read>>,
    details: Details,
    checking: Checking,
    /// Whether it's an installed package, to look at and copy but not change.
    installed: bool,
    copying: Option<Loading<Result<PathBuf, String>>>,
    /// Whether what it holds may have changed since it was read.
    stale: bool,
    adding: Option<NewLand>,
    /// The dungeon being added, or whose settings are being changed.
    dungeon: Option<DungeonForm>,
    /// The instanced Land being set up.
    instanced: Option<InstancedForm>,
    problem: Option<String>,
}

impl PackageScreen {
    /// The page of the installed package at `at`, which can't be changed.
    pub fn view(at: &Path) -> PackageScreen {
        PackageScreen {
            installed: true,
            ..PackageScreen::open(at)
        }
    }

    /// The page of your package in source folder `folder`.
    pub fn open(folder: &Path) -> PackageScreen {
        let manifest = Folder::open(folder).and_then(|f| Manifest::read(&f));
        PackageScreen {
            folder: folder.to_path_buf(),
            title: manifest.map_or_else(|_| "Package".to_string(), |m| m.name),
            found: None,
            reading: None,
            details: Details::default(),
            checking: Checking::default(),
            installed: false,
            copying: None,
            stale: true,
            adding: None,
            dungeon: None,
            instanced: None,
            problem: None,
        }
    }

    /// Reads what it holds off the window's thread, showing it as it was till that's done.
    fn read(&mut self, ctx: &egui::Context, shared: &Shared) {
        if std::mem::take(&mut self.stale) {
            let (folder, installed) = (self.folder.clone(), shared.folders.packages());
            self.reading = Some(Loading::start(ctx, move || {
                (packages::contents(&folder), packages::installed(&installed))
            }));
        }
        if let Some((found, installed)) = self.reading.as_ref().and_then(Loading::take) {
            self.reading = None;
            self.details.installed = installed;
            self.found = Some(found);
        }
    }

    /// Opens `editor` on the package.
    fn edit(&mut self, editor: Editor, shared: &Shared) -> Nav {
        match editor {
            Editor::Records(tab) => Nav::open(RecordsScreen::at(&self.folder, tab)),
            Editor::Definitions(kind) => match Library::open(&self.folder, kind, shared) {
                Ok(lib) => {
                    self.problem = None;
                    Nav::open(lib)
                }
                Err(e) => {
                    self.problem = Some(e);
                    Nav::Stay
                }
            },
        }
    }

    /// For an installed package, that it can't be changed, and a button to copy it to edit, whose
    /// page this becomes.
    fn copy_row(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        if !self.installed {
            return;
        }
        if let Some(copied) = self.copying.as_ref().and_then(Loading::take) {
            self.copying = None;
            match copied {
                Ok(folder) => {
                    *self = PackageScreen::open(&folder);
                    ui.ctx().request_repaint();
                    return;
                }
                Err(e) => self.problem = Some(e),
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("This one's installed, so it can't be changed.");
            let words = match self.copying.is_some() {
                true => "Copying…",
                false => "Copy to edit",
            };
            let button = ui.add_enabled(self.copying.is_none(), egui::Button::new(words));
            if button.clicked() {
                self.problem = None;
                self.copying = Some(copy_off_thread(ui.ctx(), shared, &self.folder));
            }
        });
    }

    /// What it holds, then what it could.
    fn contents(&mut self, ui: &mut egui::Ui, shared: &Shared, held: &Contents) -> Nav {
        let size = |width| egui::vec2(width, TILE_HEIGHT);
        let count = |kind: &str| held.counts.get(kind).copied().unwrap_or(0);
        let (has, hasnt): (Vec<_>, Vec<_>) = KINDS.iter().partition(|(kind, ..)| count(kind) > 0);
        let mut nav = Nav::Stay;
        let mut opened = None;

        if !held.lands.is_empty() {
            ui.label(theme::section("Lands"));
            parts::tiles(ui, &held.lands, |ui, width, (key, name)| {
                let tile = Tile {
                    title: name.clone(),
                    line: key.clone(),
                    ..Default::default()
                };
                if tile.show(ui, size(width), !self.installed, |_| {}).clicked() {
                    nav = Nav::open(EditScreen::open(&self.folder, Some(key.clone())));
                }
            });
            ui.add_space(8.0);
        }
        if let Some(id) = self.dungeon_tiles(ui, &held.dungeons) {
            nav = Nav::open(EditScreen::open_dungeon(&self.folder, &id));
        }
        if !has.is_empty() {
            ui.label(theme::section("What's in it"));
            parts::tiles(ui, &has, |ui, width, (kind, title, editor)| {
                let tile = Tile {
                    title: title.to_string(),
                    line: count(kind).to_string(),
                    ..Default::default()
                };
                if tile.show(ui, size(width), !self.installed, |_| {}).clicked() {
                    opened = Some(*editor);
                }
            });
            ui.add_space(8.0);
        }
        let others: Vec<String> = held
            .counts
            .iter()
            .filter(|(kind, _)| !KINDS.iter().any(|(k, ..)| k == kind))
            .map(|(kind, n)| format!("{} ({n})", parts::kind_name(kind)))
            .collect();
        if !others.is_empty() {
            ui.label(theme::muted(format!(
                "{}: {}.",
                match self.installed {
                    true => "It also has these",
                    false => "It also has these, which Build can't edit yet",
                },
                others.join(", ")
            )));
            ui.add_space(8.0);
        }
        if self.installed {
            return Nav::Stay;
        }
        ui.label(theme::section("Add"));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Land").clicked() {
                self.adding = Some(NewLand {
                    name: String::new(),
                    squares: [2, 2],
                });
                (self.dungeon, self.instanced) = (None, None);
            }
            if ui
                .button("Instanced Land")
                .on_hover_text("A dungeon on ground of its own, played in copies, from a setup")
                .clicked()
            {
                let (folder, packages) = (self.folder.clone(), shared.folders.packages());
                self.instanced = Some(InstancedForm::new(ui.ctx(), folder, packages));
                (self.adding, self.dungeon) = (None, None);
            }
            if ui.button("Dungeon").clicked() {
                self.dungeon = Some(DungeonForm::default());
                (self.adding, self.instanced) = (None, None);
            }
            let world = count("world") > 0;
            for (_, title, editor) in hasnt.iter().filter(|(k, ..)| world || *k != ACHIEVEMENTS) {
                if ui.button(*title).clicked() {
                    opened = Some(*editor);
                }
            }
        });
        if let Some(editor) = opened {
            nav = self.edit(editor, shared);
        }
        self.new_land(ui);
        self.instanced_form(ui, shared.folders.packages());
        if self.dungeon.as_ref().is_some_and(DungeonForm::is_new) {
            self.dungeon_form(ui);
        }
        nav
    }

    /// The fields to add a Land with.
    fn new_land(&mut self, ui: &mut egui::Ui) {
        let Some(adding) = &mut self.adding else {
            return;
        };
        let (mut add, mut cancel) = (false, false);
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Land's name");
            ui.add(egui::TextEdit::singleline(&mut adding.name).desired_width(220.0))
                .labelled_by(label.id);
            for (i, way) in ["West to east", "North to south"].into_iter().enumerate() {
                let label = ui
                    .label(way)
                    .on_hover_text(format!("In squares {SQUARE_FT} ft wide."));
                ui.add(egui::DragValue::new(&mut adding.squares[i]).range(1..=MOST_SQUARES))
                    .labelled_by(label.id);
            }
            let [x, z] = adding.squares.map(|n| f64::from(n) * SQUARE_FT / 5280.0);
            ui.label(theme::muted(format!("{x:.1} by {z:.1} miles")));
            let ready = !adding.name.trim().is_empty();
            add = ui.add_enabled(ready, egui::Button::new("Add Land")).clicked();
            cancel = ui.button("Cancel").clicked();
        });
        if add {
            self.checking.changed();
            self.problem = packages::new_land(&self.folder, &adding.name, adding.squares).err();
            self.stale = true;
        }
        if cancel || add && self.problem.is_none() {
            self.adding = None;
        }
    }
}

impl Screen for PackageScreen {
    fn title(&self) -> &str {
        &self.title
    }

    fn keeps_typing(&self) -> bool {
        true
    }

    fn returned(&mut self, _shared: &mut Shared) {
        self.checking.changed();
        self.stale = true;
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        self.take_checked();
        self.read(ui.ctx(), shared);
        let held = match &self.found {
            None => {
                ui.label(theme::muted("Reading…"));
                return Nav::Stay;
            }
            Some(Err(e)) => {
                ui.label(red(e));
                return Nav::Stay;
            }
            Some(Ok(held)) => held.clone(),
        };
        self.details.world = held.counts.get("world").is_some_and(|n| *n > 0);
        self.details(ui, &held.manifest, shared);
        self.copy_row(ui, shared);
        if let Some(e) = &self.problem {
            ui.label(red(e));
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.draw_checked(ui, shared);
                // Changing it while it's read could check half of each.
                ui.add_enabled_ui(!self.checking.busy(), |ui| self.contents(ui, shared, &held))
                    .inner
            })
            .inner
    }
}

#[cfg(test)]
#[path = "package/tests.rs"]
mod tests;
