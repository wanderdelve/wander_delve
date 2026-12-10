//! Manage: the Games on this machine, each with its World and packages, and making a new one.
//! A running Game is shown, never changed.

use egui::{RichText, Vec2};
use wanderdelve_game::installed::Installed;

use crate::manage::{self, GameRow};
use crate::screen::{Nav, Screen};
use crate::{Shared, theme};

/// What the pane beside the list shows.
#[derive(Debug, Clone, PartialEq)]
enum Pane {
    /// Nothing picked.
    Nothing,
    /// The Game in this folder.
    Game(std::path::PathBuf),
    /// Making a new Game.
    New,
}

/// The Manage screen.
pub struct ManageScreen {
    games: Option<Vec<GameRow>>,
    pane: Pane,
    /// The new Game's name and the World picked for it, by its release's path.
    name: String,
    world: Option<std::path::PathBuf>,
    worlds: Vec<Installed>,
    /// What went wrong last, shown under what was tried.
    problem: Option<String>,
}

impl Default for ManageScreen {
    fn default() -> Self {
        ManageScreen {
            games: None,
            pane: Pane::Nothing,
            name: String::new(),
            world: None,
            worlds: Vec::new(),
            problem: None,
        }
    }
}

impl Screen for ManageScreen {
    fn title(&self) -> &str {
        "Manage"
    }

    fn returned(&mut self, _shared: &mut Shared) {
        self.games = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if self.games.is_none() {
            self.games = Some(manage::games(&shared.folders));
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(320.0);
                self.list(ui, shared);
            });
            ui.separator();
            ui.vertical(|ui| match self.pane.clone() {
                Pane::Nothing => {
                    ui.add_space(40.0);
                    ui.label(theme::muted("Pick a Game, or make a new one."));
                }
                Pane::Game(folder) => self.game_pane(ui, shared, &folder),
                Pane::New => self.new_pane(ui, shared),
            });
        });
        Nav::Stay
    }
}

impl ManageScreen {
    fn list(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        ui.label(theme::section("On this machine"));
        let games = self.games.clone().unwrap_or_default();
        if games.is_empty() {
            ui.add_space(8.0);
            ui.label(theme::muted("No Games yet."));
        }
        for row in &games {
            let picked = self.pane == Pane::Game(row.folder.clone());
            let mut name = RichText::new(&row.name).size(16.0);
            if picked {
                name = name.color(theme::ACCENT);
            }
            let mut button = egui::Button::new(name)
                .right_text(theme::muted(row.summary()))
                .min_size(Vec2::new(ui.available_width(), 48.0));
            if picked {
                button = button
                    .fill(theme::SELECTED)
                    .stroke(egui::Stroke::new(1.0, theme::ACCENT));
            }
            if ui.add(button).clicked() {
                self.pane = Pane::Game(row.folder.clone());
                self.problem = None;
            }
        }
        ui.add_space(12.0);
        if ui
            .add(egui::Button::new("+ New Game").min_size(Vec2::new(ui.available_width(), 44.0)))
            .clicked()
        {
            self.pane = Pane::New;
            self.problem = None;
            self.name.clear();
            self.worlds = manage::worlds(&shared.folders);
            self.world = self.worlds.first().map(|w| w.path.clone());
        }
    }

    fn game_pane(&mut self, ui: &mut egui::Ui, shared: &Shared, folder: &std::path::Path) {
        let Some(row) = self
            .games
            .as_ref()
            .and_then(|games| games.iter().find(|r| r.folder == folder))
            .cloned()
        else {
            self.pane = Pane::Nothing;
            return;
        };
        ui.label(theme::heading(&row.name, 30.0));
        ui.label(theme::muted(row.summary()));
        ui.add_space(12.0);
        if let Err(why) = &row.game {
            ui.label(theme::muted(format!("Its game.toml doesn't read: {why}")));
            return;
        }
        if row.running {
            ui.label("It's running. Manage never changes a running Game: stop it first.");
            return;
        }
        ui.label(theme::section("Packages"));
        let world = row.world().map(|p| p.slug.clone());
        for (pin, have) in &row.packages {
            ui.horizontal(|ui| {
                let what = if Some(&pin.slug) == world.as_ref() {
                    format!("World {} {}", pin.slug, pin.version)
                } else {
                    format!("{} {}", pin.slug, pin.version)
                };
                ui.label(what);
                if *have {
                    ui.label(theme::muted("installed"));
                } else {
                    ui.label(theme::muted("missing"));
                    if ui.button("Supply zip…").clicked() {
                        self.problem = None;
                        if let Some(zip) = rfd::FileDialog::new()
                            .set_title(format!("The zip of {} {}", pin.slug, pin.version))
                            .add_filter("Package release", &["zip"])
                            .pick_file()
                            && let Err(why) = manage::supply(&shared.folders, folder, &zip)
                        {
                            self.problem = Some(why);
                        }
                        self.games = None;
                    }
                }
            });
        }
        if let Some(problem) = &self.problem {
            ui.add_space(8.0);
            ui.label(theme::muted(problem));
        }
    }

    fn new_pane(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        ui.label(theme::heading("New Game", 30.0));
        ui.add_space(8.0);
        if self.worlds.is_empty() {
            ui.label(theme::muted(format!(
                "There are no Worlds installed. Put one's zip in {}.",
                shared.folders.packages().display()
            )));
            return;
        }
        let label = ui.label(theme::muted("Its name"));
        ui.add(
            egui::TextEdit::singleline(&mut self.name)
                .desired_width(280.0)
                .hint_text("Name"),
        )
        .labelled_by(label.id);
        ui.add_space(8.0);
        ui.label(theme::section("World"));
        for world in &self.worlds {
            let text = format!("{} {}", world.manifest.name, world.manifest.version);
            ui.radio_value(&mut self.world, Some(world.path.clone()), text);
        }
        ui.add_space(12.0);
        let ready = !self.name.trim().is_empty() && self.world.is_some();
        let make = theme::primary_button(ui, "Make it", ready);
        if !ready {
            make.on_disabled_hover_text("Give it a name and pick a World.");
        } else if make.clicked()
            && let Some(world) = &self.world
        {
            match manage::make(&shared.folders, &self.name, world) {
                Ok(game) => {
                    self.games = None;
                    self.pane = Pane::Game(game.folder);
                    self.problem = None;
                }
                Err(why) => self.problem = Some(why),
            }
        }
        if let Some(problem) = &self.problem {
            ui.add_space(8.0);
            ui.label(theme::muted(problem));
        }
    }
}
