//! Manage: the Games on this machine, each with its World and packages, its players and their
//! problem reports, and making a new one; and remote Games, those of saved servers where you're an
//! admin, stopped and started from here, and managed as one here is while they're stopped.
//! A running Game is shown, never changed.

use egui::{RichText, Vec2};
use wanderdelve_game::installed::Installed;

use super::manage_parts as parts;
use super::manage_remote::RemoteGames;
use super::manage_target::Target;
use crate::loading::{Fetched, Loading};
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
    /// The remote Game of the server at this address.
    Remote(String),
    /// Making a new Game.
    New,
    /// Opening an exported Game.
    Open,
}

/// The picked Game's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Packages,
    Users,
    Reports,
}

/// What a zip's picked for.
#[derive(Debug, Clone)]
enum PickedFor {
    /// Opening it, an exported Game.
    Opening,
    /// A package the Game in this folder is missing.
    Supplying(std::path::PathBuf),
}

/// What an upgrade would move, None for nothing, or why it can't be made.
type Newest = Result<Option<wanderdelve_game::Upgrade>, String>;

/// An exported Game being opened, giving its folder and who you are in it, if only one's played it.
type Unpacking = Loading<Result<(std::path::PathBuf, Option<String>), String>>;

/// An upgrade being worked out or made, giving what it moves and does to the characters.
type Upgrading = Loading<Result<manage::WorldUpgrade, String>>;

/// An upgrade to this app's formats being made, giving what it upgraded.
type FormatUpgrading = Loading<Result<wanderdelve_game::FormatUpgrade, String>>;

/// The Manage screen.
pub struct ManageScreen {
    tab: Tab,
    /// The picked Game's players, once read, the one picked and their characters.
    users: Fetched<Result<manage::Users, String>>,
    player: Option<i64>,
    characters: Fetched<Result<Vec<wanderdelve_saves::ManagedCharacter>, String>>,
    /// A change being made, till it's made.
    changing: Option<Loading<Result<(), String>>>,
    /// An invite being made on a remote Game, and the link of the last one made, shown once.
    inviting: Option<Loading<Result<String, String>>>,
    invite_link: Option<String>,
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
    /// The installed release whose credits were asked for, till they're opened.
    details: Option<std::path::PathBuf>,
    remotes: RemoteGames,
    /// An export being written, and where the last one went.
    exporting: Option<Loading<Result<(std::path::PathBuf, String), String>>>,
    /// The Game last exported, and what there is to say of it.
    exported: Option<(std::path::PathBuf, String)>,
    /// A zip being picked, and what for.
    picking: Option<(PickedFor, crate::pick::Picking)>,
    /// The exported Game picked to open, till it's begun, and it being opened.
    export: Option<std::path::PathBuf>,
    unpacking: Option<Unpacking>,
    /// What upgrading the picked Game would move, by its folder; what it would do to the
    /// characters, being worked out and then to confirm; the upgrade under way; and the Game last
    /// upgraded, with what it did.
    upgrade: Option<(std::path::PathBuf, Fetched<Newest>)>,
    previewing: Option<(std::path::PathBuf, Upgrading)>,
    preview: Option<(std::path::PathBuf, manage::WorldUpgrade)>,
    upgrading: Option<(std::path::PathBuf, Upgrading)>,
    upgraded: Option<(std::path::PathBuf, manage::WorldUpgrade)>,
    /// The upgrade to this app's formats under way, by the Game's folder; the last made, with
    /// the old releases it left; and their removal, under way, then how many went.
    format_upgrading: Option<(std::path::PathBuf, FormatUpgrading)>,
    format_upgraded: Option<(std::path::PathBuf, wanderdelve_game::FormatUpgrade)>,
    removing: Option<Loading<Result<usize, String>>>,
    removed: Option<usize>,
    /// The installed releases in an older format, a package's upgrade under way, and what the
    /// last upgraded.
    old: Vec<(wanderdelve_game::installed::Old, bool)>,
    package_upgrading: Option<Loading<Result<Vec<String>, String>>>,
    /// New Game's removing of an old release it upgraded, off the UI thread: how many went.
    package_removing: Option<Loading<Result<usize, String>>>,
    package_upgraded: Option<Vec<String>>,
    /// The steps that upgrade an older package format: `wanderdelve_formats::STEPS` but in tests.
    pub(crate) steps: &'static [wanderdelve_formats::Step],
    /// The picked remote Game's state as last shown, its World and packages, how many seconds a
    /// stop waits, and a stop or start being asked for.
    remote_state: Option<wanderdelve_protocol::status::GameState>,
    remote_packages: super::manage_remote_packages::PackagesTab,
    stop_in: i64,
    acting: Option<Loading<Result<wanderdelve_server::admin::Shown, String>>>,
    /// The Game it's asking whether to delete, by its folder, and what would go with it.
    deleting: Option<(std::path::PathBuf, String)>,
}

impl Default for ManageScreen {
    fn default() -> Self {
        ManageScreen {
            tab: Tab::Packages,
            users: Fetched::default(),
            player: None,
            characters: Fetched::default(),
            changing: None,
            inviting: None,
            invite_link: None,
            opening: None,
            reports: Default::default(),
            games: None,
            pane: Pane::Nothing,
            name: String::new(),
            world: None,
            worlds: Vec::new(),
            problem: None,
            details: None,
            remotes: RemoteGames::default(),
            exporting: None,
            exported: None,
            picking: None,
            export: None,
            unpacking: None,
            upgrade: None,
            previewing: None,
            preview: None,
            upgrading: None,
            upgraded: None,
            format_upgrading: None,
            format_upgraded: None,
            removing: None,
            removed: None,
            old: Vec::new(),
            package_upgrading: None,
            package_removing: None,
            package_upgraded: None,
            steps: wanderdelve_formats::STEPS,
            remote_state: None,
            remote_packages: Default::default(),
            stop_in: wanderdelve_server::admin::STOP_IN,
            acting: None,
            deleting: None,
        }
    }
}

impl Screen for ManageScreen {
    fn title(&self) -> &str {
        "Manage"
    }

    fn returned(&mut self, shared: &mut Shared) {
        self.games = None;
        // One may have been got meanwhile.
        if self.pane == Pane::New {
            self.read_worlds(shared);
        }
        self.remotes.forget();
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if self.games.is_none() {
            self.games = Some(manage::games(shared.folders.root()));
        }
        // A phone manages only its own Games, which are never open to others.
        if !shared.phone {
            self.remotes.ask(ui.ctx(), shared);
        }
        self.picked(shared);
        self.unpacked(shared);
        let mut nav = Nav::Stay;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                if shared.phone {
                    ui.set_width(PHONE_LIST);
                    scrolling(ui, "games", |ui| self.list(ui, shared));
                } else {
                    ui.set_width(320.0);
                    self.list(ui, shared);
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                if shared.phone {
                    scrolling(ui, "pane", |ui| nav = self.pane(ui, shared));
                } else {
                    nav = self.pane(ui, shared);
                }
            });
        });
        if let Some(at) = self.details.take() {
            nav = Nav::open(super::credits::PackageCredits::new(&at));
        }
        nav
    }
}

/// How wide the Games' list is on a phone.
const PHONE_LIST: f32 = 270.0;

/// The picked thing's name, over its pane.
fn title(ui: &mut egui::Ui, shared: &Shared, name: &str) {
    ui.label(theme::heading(name, if shared.phone { 22.0 } else { 30.0 }));
}

/// Draws `show` in a part of the screen that scrolls, as there's little room on a phone.
fn scrolling(ui: &mut egui::Ui, id: &str, show: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| ui.vertical(show));
}

impl ManageScreen {
    /// What's picked in the list.
    fn pane(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Nav {
        match self.pane.clone() {
            Pane::Nothing => {
                ui.add_space(40.0);
                ui.label(theme::muted("Pick a Game, or make a new one."));
            }
            Pane::Game(folder) => self.game_pane(ui, shared, &folder),
            Pane::Remote(addr) => self.remote_pane(ui, shared, &addr),
            Pane::New => return self.new_pane(ui, shared),
            Pane::Open => self.open_pane(ui, shared),
        }
        Nav::Stay
    }

    /// Takes in a zip once it's picked, for what it was picked for.
    fn picked(&mut self, shared: &Shared) {
        let Some((what_for, zips)) = self
            .picking
            .as_ref()
            .and_then(|(what_for, picking)| Some((what_for.clone(), picking.take()?)))
        else {
            return;
        };
        self.picking = None;
        let zip = match zips {
            Ok(zips) => zips.into_iter().next(),
            Err(why) => {
                self.problem = Some(format!("Couldn't pick a file: {why}"));
                return;
            }
        };
        let Some(zip) = zip else { return };
        match what_for {
            PickedFor::Opening => self.export = Some(zip),
            PickedFor::Supplying(folder) => {
                self.problem = manage::supply(shared.folders.root(), &folder, &zip).err();
                self.upgrade = None;
                self.games = Some(manage::games(shared.folders.root()));
            }
        }
    }

    /// Manage, upgrading older package formats through `steps`: for tests, which have no older
    /// format to upgrade from.
    #[cfg(test)]
    pub fn with_steps(steps: &'static [wanderdelve_formats::Step]) -> ManageScreen {
        ManageScreen {
            steps,
            ..ManageScreen::default()
        }
    }

    /// Manage, open on the Game in `folder`.
    pub fn with_game(folder: std::path::PathBuf) -> ManageScreen {
        ManageScreen {
            pane: Pane::Game(folder),
            ..ManageScreen::default()
        }
    }

    /// Manage, opening the exported Game at `zip`.
    pub fn with_export(zip: std::path::PathBuf) -> ManageScreen {
        ManageScreen {
            pane: Pane::Open,
            export: Some(zip),
            ..ManageScreen::default()
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        ui.label(theme::section(if shared.phone {
            "Your Games"
        } else {
            "On this machine"
        }));
        let games = self.games.clone().unwrap_or_default();
        if games.is_empty() {
            ui.add_space(8.0);
            ui.label(theme::muted("No Games yet."));
        }
        for row in &games {
            let picked = self.pane == Pane::Game(row.folder.clone());
            if parts::game_button(ui, &row.name, row.summary(), picked).clicked() {
                self.pane = Pane::Game(row.folder.clone());
                self.deleting = None;
                self.problem = None;
                self.forget_users();
            }
        }
        let remotes: Vec<(String, String, String)> = self
            .remotes
            .listed()
            .map(|g| (g.remote.addr.clone(), g.name.clone(), g.summary()))
            .collect();
        if !remotes.is_empty() {
            ui.add_space(12.0);
            ui.label(theme::section("Remote (you're an admin)"));
        }
        for (addr, name, summary) in remotes {
            let picked = self.pane == Pane::Remote(addr.clone());
            if parts::game_button(ui, &name, summary, picked).clicked() {
                self.pane = Pane::Remote(addr);
                self.deleting = None;
                self.problem = None;
                self.forget_users();
                self.remote_state = None;
                self.remote_packages.forget();
                self.acting = None;
            }
        }
        ui.add_space(12.0);
        if ui
            .add(egui::Button::new("+ New Game").min_size(Vec2::new(ui.available_width(), 44.0)))
            .clicked()
        {
            self.pane = Pane::New;
            self.deleting = None;
            self.problem = None;
            self.name.clear();
            self.read_worlds(shared);
        }
        ui.add_space(4.0);
        let open = egui::Button::new("Open an exported Game").min_size(Vec2::new(ui.available_width(), 44.0));
        if ui.add(open).clicked() {
            self.pane = Pane::Open;
            self.deleting = None;
            self.problem = None;
        }
    }

    /// Finds the Worlds to make a new Game of, picking the first.
    fn read_worlds(&mut self, shared: &Shared) {
        self.worlds = manage::worlds(shared.folders.root());
        self.world = self.worlds.first().map(|w| w.path.clone());
        self.old = manage::old_packages(&self.installed(shared));
    }

    /// The installed packages, upgraded through this screen's steps.
    fn installed(&self, shared: &Shared) -> wanderdelve_game::installed::Packages {
        wanderdelve_game::installed::Packages::with_steps(shared.folders.packages(), self.steps)
    }

    /// The releases installed in an older format, each with Upgrade, which upgrades it and the old
    /// ones it needs beside them, so a Game can be made of it.
    fn old_packages(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        if let Some(work) = &self.package_upgrading {
            match work.take() {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted("Upgrading to this app's format…"));
                    });
                    return;
                }
                Some(Ok(done)) => self.package_upgraded = Some(done),
                Some(Err(why)) => self.problem = Some(format!("It wasn't upgraded: {why}")),
            }
            self.package_upgrading = None;
            self.read_worlds(shared);
        }
        if let Some(work) = &self.package_removing {
            match work.take() {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted("Removing the old release…"));
                    });
                    return;
                }
                Some(Ok(0)) => self.problem = Some("A Game is made from it, so it stays.".into()),
                Some(Ok(_)) => {}
                Some(Err(why)) => self.problem = Some(format!("It wasn't removed: {why}")),
            }
            self.package_removing = None;
            self.read_worlds(shared);
        }
        if let Some(done) = &self.package_upgraded {
            ui.label(format!("Upgraded {} to this app's format.", done.join(", ")));
        }
        if self.old.is_empty() {
            return;
        }
        ui.add_space(8.0);
        ui.label(theme::section("In an older format"));
        let (mut upgrade, mut remove) = (None, None);
        for (old, upgraded) in &self.old {
            ui.horizontal(|ui| {
                ui.label(format!("{} {}", old.slug, old.version));
                if *upgraded {
                    ui.label(theme::muted("upgraded"));
                    if ui.button("Remove the old release").clicked() {
                        remove = Some(old.path.clone());
                    }
                } else if ui.button("Upgrade").clicked() {
                    upgrade = Some(old.path.clone());
                }
            });
        }
        ui.label(theme::muted(
            "Each is upgraded beside the old one, which stays till it's removed.",
        ));
        if let Some(path) = remove {
            self.problem = None;
            self.package_upgraded = None;
            let root = shared.folders.root().to_path_buf();
            // It reads every Game and hashes each zip, so it works off the UI thread.
            self.package_removing = Some(Loading::start(ui.ctx(), move || {
                manage::remove_old(&root, &[path])
            }));
        }
        if let Some(path) = upgrade {
            self.problem = None;
            self.package_upgraded = None;
            let installed = self.installed(shared);
            self.package_upgrading = Some(Loading::start(ui.ctx(), move || {
                manage::upgrade_package(&installed, &path)
            }));
        }
    }

    /// Opening a Game that Export… wrote, here or on another machine, as one of yours.
    fn open_pane(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        title(ui, shared, "Open an exported Game");
        ui.add_space(8.0);
        ui.label("Adds a Game that Export… wrote to your Games, with its save and its packages.");
        ui.label(theme::muted(
            "It's a copy. Play it here and where it came from, and each goes its own way.",
        ));
        ui.add_space(12.0);
        if self.unpacking.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted("Opening…"));
            });
            return;
        }
        let idle = self.picking.is_none();
        if theme::primary_button(ui, "Pick its zip…", idle).clicked() {
            let kind = ("Game export", &["zip"][..]);
            let picking = crate::pick::one(ui.ctx(), shared, "The exported Game", kind);
            self.picking = Some((PickedFor::Opening, picking));
        }
        if let Some(zip) = self.export.take() {
            self.problem = None;
            let root = shared.folders.root().to_path_buf();
            self.unpacking = Some(Loading::start(ui.ctx(), move || {
                let folder = wanderdelve_server::export::unpack_beside(&root, &zip)?;
                let you = match manage::users(&folder)?.players.as_slice() {
                    [only] => Some(only.name.clone()),
                    _ => None,
                };
                Ok((folder, you))
            }));
        }
        parts::problem(ui, &self.problem);
    }

    /// Takes in an exported Game once it's opened, showing it, with your name in it if it's clear
    /// who you are.
    fn unpacked(&mut self, shared: &Shared) {
        let Some(done) = self.unpacking.as_ref().and_then(Loading::take) else {
            return;
        };
        self.unpacking = None;
        match done {
            Ok((folder, you)) => {
                if let (Some(you), Some(name)) = (you, folder.file_name().and_then(|n| n.to_str()))
                    && let Err(why) = shared.worlds.set_player_name(&format!("games/{name}"), &you)
                {
                    tracing::warn!("couldn't save your name: {why}");
                }
                self.forget_users();
                self.games = Some(manage::games(shared.folders.root()));
                self.problem = None;
                self.exported = None;
                self.pane = Pane::Game(folder);
            }
            Err(why) => {
                self.pane = Pane::Open;
                self.problem = Some(why);
            }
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
        title(ui, shared, &row.name);
        ui.label(theme::muted(row.summary()));
        ui.add_space(12.0);
        if let Err(why) = &row.game {
            ui.label(theme::muted(why.as_str()));
            ui.add_space(8.0);
            self.delete_row(ui, shared, &row);
            parts::problem(ui, &self.problem);
            return;
        }
        if row.running {
            ui.label("It's running. Manage never changes a running Game: stop it first.");
            return;
        }
        if self.upgrading(ui, &row) || self.format_upgrading(ui, &row) {
            return;
        }
        self.export_row(ui, shared, &row);
        self.delete_row(ui, shared, &row);
        ui.add_space(8.0);
        if !shared.phone {
            self.tabs(ui);
            let target = Target::Local(folder.to_path_buf());
            if self.tab == Tab::Users {
                self.users_tab(ui, &target);
                return;
            }
            if self.tab == Tab::Reports {
                self.reports.ui(ui, &target);
                return;
            }
        }
        ui.label(theme::section("Packages"));
        // A Game in an older format is upgraded to this app's before it can move to a newer World.
        if !self.format_row(ui, shared, &row) {
            self.upgrade_row(ui, shared, &row);
        }
        let world = row.world().map(|p| p.slug.clone());
        let old: Vec<std::ffi::OsString> = row
            .format_upgrade
            .iter()
            .flat_map(|up| up.packages.iter())
            .filter_map(|o| o.path.file_name().map(|n| n.to_os_string()))
            .collect();
        for (pin, have) in &row.packages {
            ui.horizontal(|ui| {
                let is_world = Some(&pin.slug) == world.as_ref();
                parts::package(ui, pin, is_world, None);
                if old.contains(&pin.file_name().into()) {
                    ui.label(theme::muted("in an older format"));
                } else if *have {
                    ui.label(theme::muted("installed"));
                    if super::credits::details_link(ui) {
                        self.details = Some(shared.folders.packages().join(pin.file_name()));
                    }
                } else {
                    ui.label(theme::muted("missing"));
                    let supply = egui::Button::new("Supply zip…");
                    if ui.add_enabled(self.picking.is_none(), supply).clicked() {
                        self.problem = None;
                        let title = format!("The zip of {} {}", pin.slug, pin.version);
                        let kind = ("Package release", &["zip"][..]);
                        let picking = crate::pick::one(ui.ctx(), shared, &title, kind);
                        self.picking = Some((PickedFor::Supplying(folder.to_path_buf()), picking));
                    }
                }
            });
        }
        parts::problem(ui, &self.problem);
    }

    /// The upgrade under way, if there is one: nothing else shows till it's done.
    fn upgrading(&mut self, ui: &mut egui::Ui, row: &GameRow) -> bool {
        let Some((folder, work)) = &self.upgrading else {
            return false;
        };
        let here = *folder == row.folder;
        match work.take() {
            None if here => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::muted(
                        "Upgrading… It reads the whole world first, to check it.",
                    ));
                });
                return true;
            }
            None => return false,
            Some(Ok(done)) => self.upgraded = Some((folder.clone(), done)),
            Some(Err(why)) => self.problem = Some(format!("It wasn't upgraded: {why}")),
        }
        self.upgrading = None;
        self.upgrade = None;
        self.games = None;
        // The list is read again before this Game's shown as it is now.
        here
    }

    /// The upgrade to this app's formats under way, if there is one: nothing else shows till it's
    /// done.
    fn format_upgrading(&mut self, ui: &mut egui::Ui, row: &GameRow) -> bool {
        let Some((folder, work)) = &self.format_upgrading else {
            return false;
        };
        let here = *folder == row.folder;
        match work.take() {
            None if here => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::muted("Upgrading to this app's formats…"));
                });
                return true;
            }
            None => return false,
            Some(Ok(up)) => self.format_upgraded = Some((folder.clone(), up)),
            Some(Err(why)) => self.problem = Some(format!("It wasn't upgraded: {why}")),
        }
        self.format_upgrading = None;
        self.upgrade = None;
        self.games = None;
        here
    }

    /// What of the Game is in an older format, with Upgrade to bring it to this app's, and once
    /// it's upgraded, what players need and the old releases to remove. Whether it's in an older
    /// format still, so it can't move to a newer World yet.
    fn format_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &GameRow) -> bool {
        let done = self
            .format_upgraded
            .as_ref()
            .filter(|(f, _)| *f == row.folder)
            .map(|(_, up)| up.clone());
        if let Some(up) = done {
            ui.label(format!(
                "Upgraded {up} to this app's formats. It's kept as it was in its folder, in {}.",
                wanderdelve_game::BEFORE_UPGRADE
            ));
            if let Some(need) = manage::players_need(&up) {
                ui.label(theme::muted(need));
            }
            self.remove_row(ui, shared, &up);
            ui.add_space(8.0);
        }
        let Some(up) = &row.format_upgrade else {
            return false;
        };
        ui.label(RichText::new(format!("It's in an older format: {up}.")).color(theme::ACCENT));
        let upgrade = ui
            .add_enabled(
                self.format_upgrading.is_none(),
                egui::Button::new("Upgrade to this app's format"),
            )
            .clicked();
        ui.label(theme::muted(
            "Its save and characters stay. Each package is upgraded beside the old one, and a copy of the Game as it is goes in its folder first.",
        ));
        if upgrade {
            self.problem = None;
            self.format_upgraded = None;
            self.removed = None;
            let (installed, folder) = (self.installed(shared), row.folder.clone());
            let work = Loading::start(ui.ctx(), move || manage::upgrade_format_with(&installed, &folder));
            self.format_upgrading = Some((row.folder.clone(), work));
        }
        ui.add_space(8.0);
        true
    }

    /// Removing the old releases a format upgrade left, those no Game is made from any more.
    fn remove_row(&mut self, ui: &mut egui::Ui, shared: &Shared, up: &wanderdelve_game::FormatUpgrade) {
        if let Some(work) = &self.removing {
            match work.take() {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted("Removing the old releases…"));
                    });
                    return;
                }
                Some(Ok(n)) => self.removed = Some(n),
                Some(Err(why)) => self.problem = Some(format!("They weren't removed: {why}")),
            }
            self.removing = None;
        }
        match self.removed {
            Some(0) => {
                ui.label(theme::muted(
                    "Another Game is made from the old releases, so they stay.",
                ));
            }
            Some(n) => {
                let what = if n == 1 {
                    "1 old release".to_string()
                } else {
                    format!("{n} old releases")
                };
                ui.label(theme::muted(format!("Removed {what}.")));
            }
            None if up.packages.is_empty() => {}
            None => {
                if ui.button("Remove the old releases").clicked() {
                    self.problem = None;
                    let root = shared.folders.root().to_path_buf();
                    let old: Vec<_> = up.packages.iter().map(|o| o.path.clone()).collect();
                    self.removing = Some(Loading::start(ui.ctx(), move || manage::remove_old(&root, &old)));
                }
            }
        }
    }

    /// What upgrading the Game would move, with Upgrade… to see what it does to the characters,
    /// and then Upgrade to do it; or why it can't be.
    fn upgrade_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &GameRow) {
        if let Some((_, done)) = self.upgraded.as_ref().filter(|(folder, _)| *folder == row.folder) {
            let n = done.moved.len();
            let packages = if n == 1 {
                "1 package".into()
            } else {
                format!("{n} packages")
            };
            ui.label(format!(
                "Upgraded {packages}. It's kept as it was in its folder, in {}.",
                wanderdelve_game::BEFORE_UPGRADE
            ));
            for line in done.summary() {
                ui.label(format!("  {line}"));
            }
        }
        if self.confirm_row(ui, shared, row) {
            ui.add_space(8.0);
            return;
        }
        let (root, folder) = (shared.folders.root().to_path_buf(), row.folder.clone());
        if self.upgrade.as_ref().is_none_or(|(of, _)| *of != row.folder) {
            self.upgrade = Some((row.folder.clone(), Fetched::default()));
        }
        let Some((_, found)) = &mut self.upgrade else {
            return;
        };
        let asked = (root.clone(), folder.clone());
        match found.get(ui.ctx(), move || manage::upgrade_of(&asked.0, &asked.1)) {
            None => {
                ui.label(theme::muted("Looking for newer packages…"));
            }
            Some(Ok(None)) => {}
            // What's missing is told beside it, with how to supply it.
            Some(Err(_)) if row.missing() > 0 => {}
            Some(Err(why)) => {
                ui.label(theme::muted(format!("It can't be upgraded: {why}.")));
            }
            Some(Ok(Some(up))) => {
                ui.label(RichText::new("Newer packages are installed:").color(theme::ACCENT));
                for moved in &up.moved {
                    ui.label(format!("  {moved}"));
                }
                let look = ui
                    .add_enabled(self.upgrading.is_none(), egui::Button::new("Upgrade…"))
                    .clicked();
                ui.label(theme::muted(
                    "First it says what it does to the characters, for you to confirm.",
                ));
                if look {
                    self.problem = None;
                    self.upgraded = None;
                    let work = Loading::start(ui.ctx(), move || manage::upgrade_preview(&root, &folder));
                    self.previewing = Some((row.folder.clone(), work));
                }
            }
        }
        ui.add_space(8.0);
    }

    /// What upgrading the Game does to its characters, being worked out or worked out, with
    /// Upgrade to do it and Cancel. Whether it showed.
    fn confirm_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &GameRow) -> bool {
        if let Some((folder, work)) = &self.previewing
            && *folder == row.folder
        {
            match work.take() {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted(
                            "Working out what it does to the characters… It reads the whole world.",
                        ));
                    });
                    return true;
                }
                Some(Ok(up)) => self.preview = Some((folder.clone(), up)),
                Some(Err(why)) => self.problem = Some(format!("It can't be upgraded: {why}")),
            }
            self.previewing = None;
        }
        let Some((_, up)) = self.preview.as_ref().filter(|(folder, _)| *folder == row.folder) else {
            return false;
        };
        ui.label(RichText::new("Upgrading it moves:").color(theme::ACCENT));
        for moved in &up.moved {
            ui.label(format!("  {moved}"));
        }
        match up.summary() {
            lines if lines.is_empty() => {
                ui.label("Its characters stay as they are.");
            }
            lines => {
                ui.label("And for its characters:");
                for line in lines {
                    ui.label(format!("  {line}"));
                }
                ui.label(theme::muted(
                    "What's set aside comes back once a later release of the World has it again.",
                ));
            }
        }
        let (upgrade, cancel) = ui
            .horizontal(|ui| (ui.button("Upgrade").clicked(), ui.button("Cancel").clicked()))
            .inner;
        ui.label(theme::muted(
            "A copy of the Game as it is goes in its folder first.",
        ));
        if upgrade {
            let (root, folder) = (shared.folders.root().to_path_buf(), row.folder.clone());
            let work = Loading::start(ui.ctx(), move || manage::upgrade(&root, &folder));
            self.upgrading = Some((row.folder.clone(), work));
        }
        if upgrade || cancel {
            self.preview = None;
        }
        true
    }

    /// A stopped Game's tabs, to pick between.
    fn tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Packages, "Packages");
            ui.selectable_value(&mut self.tab, Tab::Users, "Users and characters");
            ui.selectable_value(&mut self.tab, Tab::Reports, "Problem reports");
        });
        ui.add_space(8.0);
    }

    /// Export…, which writes a stopped Game and its packages as one zip to move it to a server,
    /// and how the last export went.
    fn export_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &manage::GameRow) {
        if let Some(done) = self.exporting.as_ref().and_then(Loading::take) {
            self.exporting = None;
            match done {
                Ok(done) => self.exported = Some(done),
                Err(why) => self.problem = Some(why),
            }
        }
        // What it's for goes under it where there's no room beside.
        ui.horizontal_wrapped(|ui| {
            if self.exporting.is_some() {
                ui.spinner();
                ui.label(theme::muted("Exporting…"));
                return;
            }
            let ready = row.missing() == 0;
            let export = ui
                .add_enabled(ready, egui::Button::new("Export…"))
                .on_disabled_hover_text("It's missing a package, so it can't be exported whole.");
            ui.label(theme::muted(if shared.phone {
                "One zip of the Game and its packages, for another machine to open."
            } else {
                "One zip of the Game and its packages, for another machine to open, or a server to run with serve --export."
            }));
            if !export.clicked() {
                return;
            }
            let file = row.folder.file_name().map(|n| n.to_string_lossy().into_owned());
            let (folder, packages) = (row.folder.clone(), shared.folders.packages());
            if let Some(files) = shared.files.clone() {
                let kept = shared.folders.root().join("exporting");
                let out = kept.join(format!("{}.zip", file.unwrap_or_default()));
                self.problem = None;
                self.exported = None;
                self.exporting = Some(Loading::start(ui.ctx(), move || {
                    let _ = std::fs::remove_dir_all(&kept);
                    std::fs::create_dir_all(&kept)
                        .map_err(|e| format!("couldn't make {}: {e}", kept.display()))?;
                    let given = wanderdelve_server::export::write(&folder, &packages, &out)
                        .and_then(|()| files.give(&out));
                    let _ = std::fs::remove_dir_all(&kept);
                    given.map(|()| (folder, "Exported to your Downloads.".into()))
                }));
                return;
            }
            let Some(out) = crate::pick::place_for(
                &format!("Export {}", row.name),
                ("Game export", &["zip"]),
                &format!("{}.zip", file.unwrap_or_default()),
            ) else {
                return;
            };
            self.problem = None;
            self.exported = None;
            self.exporting = Some(Loading::start(ui.ctx(), move || {
                wanderdelve_server::export::write(&folder, &packages, &out)
                    .map(|()| (folder, format!("Exported to {}.", out.display())))
            }));
        });
        if let Some((folder, said)) = &self.exported
            && *folder == row.folder
        {
            ui.label(theme::muted(said));
        }
    }

    /// Delete…, which asks first, saying what goes with the Game, then deletes it for good.
    fn delete_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &manage::GameRow) {
        let Some((_, goes)) = self.deleting.as_ref().filter(|(folder, _)| *folder == row.folder) else {
            // Not while something's reading or changing it.
            let idle = self.exporting.is_none() && self.changing.is_none();
            if ui.add_enabled(idle, egui::Button::new("Delete…")).clicked() {
                self.problem = None;
                self.deleting = Some((row.folder.clone(), manage::goes_with(&row.folder)));
            }
            return;
        };
        ui.add_space(8.0);
        ui.label(RichText::new(format!("Delete {}?", row.name)).strong());
        ui.label(format!("{goes} This can't be undone."));
        ui.horizontal(|ui| {
            if ui.button("Keep it").clicked() {
                self.deleting = None;
            }
            if ui.button(format!("Delete {} for good", row.name)).clicked() {
                self.deleting = None;
                self.problem = manage::delete(shared.folders.root(), &row.folder).err();
                self.games = None;
                self.forget_users();
            }
        });
    }

    /// The remote Game of the server at `addr`: how it is, stopping and starting it, and while it's
    /// stopped, the tabs a Game here has.
    fn remote_pane(&mut self, ui: &mut egui::Ui, shared: &Shared, addr: &str) {
        use wanderdelve_protocol::status::GameState;
        if let Some(done) = self.acting.as_ref().and_then(Loading::take) {
            self.acting = None;
            self.problem = done.err();
            self.remotes.ask_soon(addr);
        }
        let Some(game) = self.remotes.get(addr) else {
            self.pane = Pane::Nothing;
            return;
        };
        let (name, remote, shown) = (game.name.clone(), game.remote.clone(), game.shown.clone());
        let trouble = game.problem.clone();
        ui.label(theme::heading(&name, 30.0));
        ui.label(theme::muted(format!("{addr} · as {}", remote.name())));
        ui.add_space(12.0);
        let Some(shown) = shown else {
            ui.label(theme::muted("Asking how it is…"));
            return;
        };
        if self.remote_state != Some(shown.state) {
            // Its players and reports change as it runs, so they're read again.
            self.remote_state = Some(shown.state);
            self.forget_users();
            self.remote_packages.forget();
        }
        ui.label(wanderdelve_server::admin::said(&shown));
        if let Some(trouble) = trouble {
            ui.label(theme::muted(format!("It didn't answer last time: {trouble}")));
        }
        let busy = self.acting.is_some();
        match shown.state {
            GameState::Running => {
                ui.horizontal(|ui| {
                    let label = ui.label("Stop in");
                    ui.add(
                        egui::DragValue::new(&mut self.stop_in)
                            .range(0..=3600)
                            .suffix(" seconds"),
                    )
                    .labelled_by(label.id);
                    let mut stop = None;
                    if ui.add_enabled(!busy, egui::Button::new("Stop")).clicked() {
                        stop = Some(self.stop_in);
                    }
                    if ui.add_enabled(!busy, egui::Button::new("Stop now")).clicked() {
                        stop = Some(0);
                    }
                    if let Some(secs) = stop {
                        let remote = remote.clone();
                        self.acting = Some(Loading::start(ui.ctx(), move || remote.stop(secs)));
                    }
                });
                ui.label(theme::muted(
                    "Those playing are warned as it counts down. Manage changes a Game only while it's stopped.",
                ));
            }
            GameState::Stopping => {
                ui.label(theme::muted("Manage can change it once it's stopped."));
            }
            GameState::Starting => {}
            GameState::Stopped => {
                if ui.add_enabled(!busy, egui::Button::new("Start")).clicked() {
                    let remote = remote.clone();
                    self.acting = Some(Loading::start(ui.ctx(), move || remote.start()));
                }
                ui.add_space(12.0);
                self.remote_tabs(ui, shared, &remote);
            }
        }
        parts::problem(ui, &self.problem);
    }

    /// A stopped remote Game's tabs: its packages, its players and their problem reports.
    fn remote_tabs(&mut self, ui: &mut egui::Ui, shared: &Shared, remote: &crate::remote_admin::Remote) {
        self.tabs(ui);
        let target = Target::Remote(remote.clone());
        match self.tab {
            Tab::Users => self.users_tab(ui, &target),
            Tab::Reports => self.reports.ui(ui, &target),
            Tab::Packages => self.remote_packages.ui(ui, remote, shared.folders.packages()),
        }
    }

    fn new_pane(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Nav {
        title(ui, shared, "New Game");
        ui.add_space(8.0);
        self.old_packages(ui, shared);
        if self.worlds.is_empty() {
            ui.label(theme::muted("There are no Worlds installed."));
            ui.add_space(8.0);
            if ui.button("Get a World…").clicked() {
                return Nav::open(super::get_worlds::GetWorlds::default());
            }
            parts::problem(ui, &self.problem);
            return Nav::Stay;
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
        parts::problem(ui, &self.problem);
        Nav::Stay
    }

    fn forget_users(&mut self) {
        self.upgrade = None;
        self.upgraded = None;
        self.preview = None;
        self.users.forget();
        self.player = None;
        self.characters.forget();
        self.changing = None;
        self.inviting = None;
        self.invite_link = None;
        self.opening = None;
        self.reports.forget();
    }

    /// Starts making `change`; once it's made, the players are read again.
    fn make(&mut self, ctx: &egui::Context, target: &Target, change: manage::Change) {
        let target = target.clone();
        self.problem = None;
        self.changing = Some(Loading::start(ctx, move || target.change(&change)));
    }

    /// Takes in a change once it's made, reading the players again.
    fn changed(&mut self) {
        if let Some(done) = self.changing.as_ref().and_then(Loading::take) {
            self.changing = None;
            self.problem = done.err();
            self.users.forget();
            self.characters.forget();
        }
    }

    fn users_tab(&mut self, ui: &mut egui::Ui, target: &Target) {
        self.changed();
        let reading = target.clone();
        let users = match self.users.get(ui.ctx(), move || reading.users()) {
            None => {
                ui.label(theme::muted("Reading…"));
                return;
            }
            Some(Ok(users)) => users.clone(),
            Some(Err(why)) => {
                ui.label(theme::muted(format!("Its players don't read: {why}")));
                return;
            }
        };
        self.joining(ui, target, &users);
        self.invites(ui, target, &users);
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
                        self.characters.forget();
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
                self.player_pane(ui, target, player);
            });
        });
        parts::problem(ui, &self.problem);
    }

    /// How players join: Trusted or Open, with Open's shared password.
    /// A By invite Game's invites: each with who claimed it, or Revoke; and Make invite, on a
    /// remote Game, whose server knows where friends reach it.
    fn invites(&mut self, ui: &mut egui::Ui, target: &Target, users: &manage::Users) {
        use wanderdelve_protocol::login::Mode;
        if let Some(done) = self.inviting.as_ref().and_then(Loading::take) {
            self.inviting = None;
            match done {
                Ok(link) => self.invite_link = Some(link),
                Err(why) => self.problem = Some(why),
            }
            self.users.forget();
        }
        if users.mode != Mode::Invite {
            return;
        }
        ui.add_space(8.0);
        ui.label(theme::section("Invites"));
        for invite in &users.invites {
            ui.horizontal(|ui| {
                let made = invite.made_at.get(..10).unwrap_or(&invite.made_at);
                ui.label(format!("Made {made}"));
                match &invite.claimed_by {
                    Some(name) => {
                        ui.label(theme::muted(format!("claimed by {name}")));
                    }
                    None => {
                        ui.label(theme::muted("not claimed"));
                        if ui.button("Revoke").clicked() {
                            self.make(ui.ctx(), target, manage::Change::RevokeInvite(invite.id));
                        }
                    }
                }
            });
        }
        let remote = match target {
            Target::Remote(remote) => Some(remote.clone()),
            Target::Local(_) => None,
        };
        let idle = self.inviting.is_none();
        let make = ui
            .add_enabled(remote.is_some() && idle, egui::Button::new("Make invite"))
            .on_disabled_hover_text(if remote.is_some() {
                "Making one…"
            } else {
                "Invites are made on the server that runs the Game, so their links say where it is."
            });
        if make.clicked()
            && let Some(remote) = remote
        {
            self.problem = None;
            self.invite_link = None;
            self.inviting = Some(Loading::start(ui.ctx(), move || remote.invite()));
        }
        if let Some(link) = self.invite_link.clone() {
            ui.label(theme::muted(
                "Hand this to a friend. It's shown only now: its code is their password once they join.",
            ));
            ui.horizontal(|ui| {
                let mut shown = link.clone();
                let label = ui.label("Invite link");
                ui.add(egui::TextEdit::singleline(&mut shown).desired_width(420.0))
                    .labelled_by(label.id);
                if ui.button("Copy").clicked() {
                    ui.ctx().copy_text(link);
                }
            });
        }
    }

    fn joining(&mut self, ui: &mut egui::Ui, target: &Target, users: &manage::Users) {
        use wanderdelve_protocol::login::Mode;
        ui.horizontal(|ui| {
            ui.label(theme::muted("Joining:"));
            match users.mode {
                Mode::Trusted => {
                    ui.label("Trusted, by name alone");
                    if self.opening.is_none() && ui.button("Open it…").clicked() {
                        self.opening = Some(wanderdelve_server::auth::passphrase().unwrap_or_default());
                    }
                    if ui.button("Make it by invite").clicked() {
                        self.make(ui.ctx(), target, manage::Change::ByInvite);
                    }
                }
                Mode::Open => {
                    ui.label("Open, newcomers give the shared password");
                    if ui.button("Make it trusted").clicked() {
                        self.make(ui.ctx(), target, manage::Change::Trusted);
                    }
                    if self.opening.is_none() && ui.button("New shared password…").clicked() {
                        self.opening = Some(wanderdelve_server::auth::passphrase().unwrap_or_default());
                    }
                    if ui.button("Make it by invite").clicked() {
                        self.make(ui.ctx(), target, manage::Change::ByInvite);
                    }
                }
                Mode::Invite => {
                    ui.label("By invite");
                    if ui.button("Make it trusted").clicked() {
                        self.make(ui.ctx(), target, manage::Change::Trusted);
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
                self.make(ui.ctx(), target, manage::Change::Open(shared.clone()));
                self.opening = None;
                return;
            }
            if ui.button("Cancel").clicked() {
                self.opening = None;
                return;
            }
            self.opening = Some(shared);
        });
    }

    fn player_pane(&mut self, ui: &mut egui::Ui, target: &Target, player: &wanderdelve_saves::PlayerRow) {
        use manage::Change;
        ui.label(theme::heading(&player.name, 24.0));
        ui.horizontal(|ui| {
            if player.has_password && ui.button("Reset password").clicked() {
                self.make(ui.ctx(), target, Change::ResetPassword(player.id));
            }
            if player.banned_at.is_some() {
                if ui.button("Unban").clicked() {
                    self.make(ui.ctx(), target, Change::Unban(player.id));
                }
            } else if ui.button("Ban").clicked() {
                self.make(ui.ctx(), target, Change::Ban(player.id));
            }
            if player.deleted_at.is_some() {
                if ui.button("Restore").clicked() {
                    self.make(ui.ctx(), target, Change::RestorePlayer(player.id));
                }
            } else if ui.button("Delete").clicked() {
                self.make(ui.ctx(), target, Change::DeletePlayer(player.id));
            }
            if player.admin {
                let me = target
                    .me()
                    .is_some_and(|me| me.eq_ignore_ascii_case(&player.name));
                let unadmin = ui.add_enabled(!me, egui::Button::new("Unadmin"));
                if unadmin.clicked() {
                    self.make(ui.ctx(), target, Change::Unadmin(player.id));
                }
                unadmin
                    .on_disabled_hover_text("You can't stop being an admin while you're managing the Game.");
            } else {
                let make = ui.add_enabled(player.has_password, egui::Button::new("Make admin"));
                if make.clicked() {
                    self.make(ui.ctx(), target, Change::MakeAdmin(player.id));
                }
                make.on_disabled_hover_text("Admins log in with a password, and they haven't set one yet.");
            }
        });
        ui.add_space(8.0);
        ui.label(theme::section("Characters"));
        let (reading, id) = (target.clone(), player.id);
        let characters = match self.characters.get(ui.ctx(), move || reading.characters(id)) {
            None => {
                ui.label(theme::muted("Reading…"));
                return;
            }
            Some(Ok(characters)) => characters.clone(),
            Some(Err(why)) => {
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
                        self.make(ui.ctx(), target, Change::RestoreCharacter(c.id));
                    }
                } else if ui.button("Delete character").clicked() {
                    self.make(ui.ctx(), target, Change::DeleteCharacter(c.id));
                }
            });
        }
    }
}
