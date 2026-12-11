//! Manage: the Games on this machine, each with its World and packages, its players and their
//! problem reports, and making a new one.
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

/// The picked Game's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Packages,
    Users,
    Reports,
}

/// The Manage screen.
pub struct ManageScreen {
    tab: Tab,
    /// The picked Game's players, once read, the one picked and their characters.
    users: Option<Result<manage::Users, String>>,
    player: Option<i64>,
    characters: Option<Result<Vec<wanderdelve_saves::ManagedCharacter>, String>>,
    /// A shared password being set to open the Game, while it's being set.
    opening: Option<String>,
    reports: super::manage_reports::ReportsTab,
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
            tab: Tab::Packages,
            users: None,
            player: None,
            characters: None,
            opening: None,
            reports: Default::default(),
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
            self.games = Some(manage::games(shared.folders.root()));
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
    /// Manage, open on the Game in `folder`.
    pub fn with_game(folder: std::path::PathBuf) -> ManageScreen {
        ManageScreen {
            pane: Pane::Game(folder),
            ..ManageScreen::default()
        }
    }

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
                self.forget_users();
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
            self.worlds = manage::worlds(shared.folders.root());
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
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Packages, "Packages");
            ui.selectable_value(&mut self.tab, Tab::Users, "Users and characters");
            ui.selectable_value(&mut self.tab, Tab::Reports, "Problem reports");
        });
        ui.add_space(8.0);
        if self.tab == Tab::Users {
            self.users_tab(ui, folder);
            return;
        }
        if self.tab == Tab::Reports {
            self.reports.ui(ui, folder);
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
                if Some(&pin.slug) == world.as_ref()
                    && let Some(newer) = &row.newer_world
                {
                    ui.label(RichText::new(format!("{newer} is installed")).color(theme::ACCENT));
                    ui.add_enabled(false, egui::Button::new(format!("Upgrade to {newer}")))
                        .on_disabled_hover_text("Upgrading a Game isn't built yet.");
                }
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
                            && let Err(why) = manage::supply(shared.folders.root(), folder, &zip)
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
            match manage::make(shared.folders.root(), &self.name, world) {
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

    fn forget_users(&mut self) {
        self.users = None;
        self.player = None;
        self.characters = None;
        self.opening = None;
        self.reports.forget();
    }

    /// Makes `change`, then reads the players again.
    fn make(&mut self, folder: &std::path::Path, change: manage::Change) {
        self.problem = manage::change(folder, &change).err();
        self.users = None;
        self.characters = None;
    }

    fn users_tab(&mut self, ui: &mut egui::Ui, folder: &std::path::Path) {
        let users = self.users.get_or_insert_with(|| manage::users(folder)).clone();
        let users = match users {
            Ok(users) => users,
            Err(why) => {
                ui.label(theme::muted(format!("Its save file doesn't read: {why}")));
                return;
            }
        };
        self.joining(ui, folder, &users);
        ui.add_space(12.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                ui.label(theme::section("Players"));
                if users.players.is_empty() {
                    ui.label(theme::muted("No one has played yet."));
                }
                for player in &users.players {
                    let status = if player.deleted_at.is_some() {
                        "deleted".to_string()
                    } else if player.banned_at.is_some() {
                        "banned".to_string()
                    } else {
                        let characters = match player.characters {
                            1 => "1 character".to_string(),
                            n => format!("{n} characters"),
                        };
                        if player.admin {
                            format!("admin · {characters}")
                        } else {
                            characters
                        }
                    };
                    let picked = self.player == Some(player.id);
                    let button = egui::Button::new(RichText::new(&player.name).size(15.0))
                        .right_text(theme::muted(status))
                        .selected(picked)
                        .min_size(Vec2::new(ui.available_width(), 36.0));
                    if ui.add(button).clicked() {
                        self.player = Some(player.id);
                        self.characters = None;
                    }
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                let Some(player) = self
                    .player
                    .and_then(|id| users.players.iter().find(|p| p.id == id))
                else {
                    ui.label(theme::muted("Pick a player."));
                    return;
                };
                self.player_pane(ui, folder, player);
            });
        });
        if let Some(problem) = &self.problem {
            ui.add_space(8.0);
            ui.label(theme::muted(problem));
        }
    }

    /// How players join: Trusted or Open, with Open's shared password.
    fn joining(&mut self, ui: &mut egui::Ui, folder: &std::path::Path, users: &manage::Users) {
        use wanderdelve_protocol::login::Mode;
        ui.horizontal(|ui| {
            ui.label(theme::muted("Joining:"));
            match users.mode {
                Mode::Trusted => {
                    ui.label("Trusted, by name alone");
                    if self.opening.is_none() && ui.button("Open it…").clicked() {
                        self.opening = Some(wanderdelve_server::auth::passphrase().unwrap_or_default());
                    }
                }
                Mode::Open => {
                    ui.label("Open, newcomers give the shared password");
                    if ui.button("Make it trusted").clicked() {
                        self.make(folder, manage::Change::Trusted);
                    }
                    if self.opening.is_none() && ui.button("New shared password…").clicked() {
                        self.opening = Some(wanderdelve_server::auth::passphrase().unwrap_or_default());
                    }
                }
                Mode::Invite => {
                    ui.label("By invite");
                    if ui.button("Make it trusted").clicked() {
                        self.make(folder, manage::Change::Trusted);
                    }
                }
            }
        });
        let Some(mut shared) = self.opening.clone() else {
            return;
        };
        ui.horizontal(|ui| {
            let label = ui.label(theme::muted("Shared password"));
            ui.add(egui::TextEdit::singleline(&mut shared).desired_width(200.0))
                .labelled_by(label.id);
            if ui.button("Open with it").clicked() {
                self.make(folder, manage::Change::Open(shared.clone()));
                if self.problem.is_none() {
                    self.opening = None;
                    return;
                }
            }
            if ui.button("Cancel").clicked() {
                self.opening = None;
                return;
            }
            self.opening = Some(shared);
        });
    }

    fn player_pane(
        &mut self,
        ui: &mut egui::Ui,
        folder: &std::path::Path,
        player: &wanderdelve_saves::PlayerRow,
    ) {
        use manage::Change;
        ui.label(theme::heading(&player.name, 24.0));
        ui.horizontal(|ui| {
            if player.has_password && ui.button("Reset password").clicked() {
                self.make(folder, Change::ResetPassword(player.id));
            }
            if player.banned_at.is_some() {
                if ui.button("Unban").clicked() {
                    self.make(folder, Change::Unban(player.id));
                }
            } else if ui.button("Ban").clicked() {
                self.make(folder, Change::Ban(player.id));
            }
            if player.deleted_at.is_some() {
                if ui.button("Restore").clicked() {
                    self.make(folder, Change::RestorePlayer(player.id));
                }
            } else if ui.button("Delete").clicked() {
                self.make(folder, Change::DeletePlayer(player.id));
            }
        });
        ui.add_space(8.0);
        ui.label(theme::section("Characters"));
        let characters = self
            .characters
            .get_or_insert_with(|| manage::characters(folder, player.id))
            .clone();
        let characters = match characters {
            Ok(characters) => characters,
            Err(why) => {
                ui.label(theme::muted(why));
                return;
            }
        };
        if characters.is_empty() {
            ui.label(theme::muted("None yet."));
        }
        for c in &characters {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let deleted = c.deleted_at.is_some();
                let mut title = RichText::new(manage::character_title(c));
                if deleted {
                    title = title.color(theme::DISABLED);
                }
                ui.label(title);
                ui.label(theme::muted(manage::character_line(c)));
                if deleted {
                    if ui.button("Restore character").clicked() {
                        self.make(folder, Change::RestoreCharacter(c.id));
                    }
                } else if ui.button("Delete character").clicked() {
                    self.make(folder, Change::DeleteCharacter(c.id));
                }
            });
        }
    }
}
