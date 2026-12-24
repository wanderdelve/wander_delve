//! Manage's upgrades: a Game's to a newer World or to this app's formats, and old releases'.

use egui::RichText;

use super::{Fetched, GameRow, Loading, ManageScreen, Shared, manage, spinning, theme};

/// What an upgrade would move, None for nothing, or why it can't be made.
type Newest = Result<Option<wanderdelve_game::Upgrade>, String>;

/// An upgrade being worked out or made, giving what it moves and does to the characters.
type Upgrading = Loading<Result<manage::WorldUpgrade, String>>;

/// An upgrade to this app's formats being made, giving what it upgraded.
type FormatUpgrading = Loading<Result<wanderdelve_game::FormatUpgrade, String>>;

/// What's under way and what was last done, for every kind of upgrade Manage makes.
pub(crate) struct Upgrades {
    /// What upgrading the picked Game would move, by its folder; what it would do to the
    /// characters, being worked out and then to confirm; the upgrade under way; and the Game last
    /// upgraded, with what it did.
    pub(super) upgrade: Option<(std::path::PathBuf, Fetched<Newest>)>,
    pub(super) previewing: Option<(std::path::PathBuf, Upgrading)>,
    pub(super) preview: Option<(std::path::PathBuf, manage::WorldUpgrade)>,
    pub(super) upgrading: Option<(std::path::PathBuf, Upgrading)>,
    pub(super) upgraded: Option<(std::path::PathBuf, manage::WorldUpgrade)>,
    /// The upgrade to this app's formats under way, by the Game's folder; the last made, with
    /// the old releases it left; and their removal, under way, then how many went.
    pub(super) format_upgrading: Option<(std::path::PathBuf, FormatUpgrading)>,
    pub(super) format_upgraded: Option<(std::path::PathBuf, wanderdelve_game::FormatUpgrade)>,
    pub(super) removing: Option<Loading<Result<usize, String>>>,
    pub(super) removed: Option<usize>,
    /// The installed releases in an older format, a package's upgrade under way, and what the
    /// last upgraded.
    pub(super) old: Vec<(wanderdelve_game::installed::Old, bool)>,
    pub(super) package_upgrading: Option<Loading<Result<Vec<String>, String>>>,
    /// New Game's removing of an old release it upgraded, off the UI thread: how many went.
    pub(super) package_removing: Option<Loading<Result<usize, String>>>,
    pub(super) package_upgraded: Option<Vec<String>>,
    /// The steps that upgrade an older package format: `wanderdelve_formats::STEPS` but in tests.
    pub(crate) steps: &'static [wanderdelve_formats::Step],
}

impl Default for Upgrades {
    fn default() -> Self {
        Upgrades {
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
        }
    }
}

impl ManageScreen {
    /// The installed packages, upgraded through this screen's steps.
    pub(super) fn installed(&self, shared: &Shared) -> wanderdelve_game::installed::Packages {
        wanderdelve_game::installed::Packages::with_steps(shared.folders.packages(), self.up.steps)
    }

    /// The releases installed in an older format, each with Upgrade, which upgrades it and the old
    /// ones it needs beside them, so a Game can be made of it.
    pub(super) fn old_packages(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        if let Some(work) = &self.up.package_upgrading {
            match work.take() {
                None => {
                    spinning(ui, "Upgrading to this app's format…");
                    return;
                }
                Some(Ok(done)) => self.up.package_upgraded = Some(done),
                Some(Err(why)) => self.problem = Some(format!("It wasn't upgraded: {why}")),
            }
            self.up.package_upgrading = None;
            self.read_worlds(shared);
        }
        if let Some(work) = &self.up.package_removing {
            match work.take() {
                None => {
                    spinning(ui, "Removing the old release…");
                    return;
                }
                Some(Ok(0)) => self.problem = Some("A Game is made from it, so it stays.".into()),
                Some(Ok(_)) => {}
                Some(Err(why)) => self.problem = Some(format!("It wasn't removed: {why}")),
            }
            self.up.package_removing = None;
            self.read_worlds(shared);
        }
        if let Some(done) = &self.up.package_upgraded {
            ui.label(format!("Upgraded {} to this app's format.", done.join(", ")));
        }
        if self.up.old.is_empty() {
            return;
        }
        ui.add_space(8.0);
        ui.label(theme::section("In an older format"));
        let (mut upgrade, mut remove) = (None, None);
        for (old, upgraded) in &self.up.old {
            ui.horizontal(|ui| {
                ui.label(old.to_string());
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
            self.up.package_upgraded = None;
            let root = shared.folders.root().to_path_buf();
            // It reads every Game and hashes each zip, so it works off the UI thread.
            self.up.package_removing = Some(Loading::start(ui.ctx(), move || {
                manage::remove_old(&root, &[path])
            }));
        }
        if let Some(path) = upgrade {
            self.problem = None;
            self.up.package_upgraded = None;
            let installed = self.installed(shared);
            self.up.package_upgrading = Some(Loading::start(ui.ctx(), move || {
                manage::upgrade_package(&installed, &path)
            }));
        }
    }

    /// The upgrade under way, if there is one: nothing else shows till it's done.
    pub(super) fn upgrading(&mut self, ui: &mut egui::Ui, row: &GameRow) -> bool {
        let Some((folder, work)) = &self.up.upgrading else {
            return false;
        };
        let here = *folder == row.folder;
        match work.take() {
            None if here => {
                spinning(ui, "Upgrading… It reads the whole world first, to check it.");
                return true;
            }
            None => return false,
            Some(Ok(done)) => self.up.upgraded = Some((folder.clone(), done)),
            Some(Err(why)) => self.problem = Some(format!("It wasn't upgraded: {why}")),
        }
        self.up.upgrading = None;
        self.up.upgrade = None;
        self.games = None;
        // The list is read again before this Game's shown as it is now.
        here
    }

    /// The upgrade to this app's formats under way, if there is one: nothing else shows till it's
    /// done.
    pub(super) fn format_upgrading(&mut self, ui: &mut egui::Ui, row: &GameRow) -> bool {
        let Some((folder, work)) = &self.up.format_upgrading else {
            return false;
        };
        let here = *folder == row.folder;
        match work.take() {
            None if here => {
                spinning(ui, "Upgrading to this app's formats…");
                return true;
            }
            None => return false,
            Some(Ok(up)) => self.up.format_upgraded = Some((folder.clone(), up)),
            Some(Err(why)) => self.problem = Some(format!("It wasn't upgraded: {why}")),
        }
        self.up.format_upgrading = None;
        self.up.upgrade = None;
        self.games = None;
        here
    }

    /// What of the Game is in an older format, with Upgrade to bring it to this app's, and once
    /// it's upgraded, what players need and the old releases to remove. Whether it's in an older
    /// format still, so it can't move to a newer World yet.
    pub(super) fn format_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &GameRow) -> bool {
        let done = self
            .up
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
                self.up.format_upgrading.is_none(),
                egui::Button::new("Upgrade to this app's format"),
            )
            .clicked();
        ui.label(theme::muted(
            "Its save and characters stay. Each package is upgraded beside the old one, and a copy of the Game as it is goes in its folder first.",
        ));
        if upgrade {
            self.problem = None;
            self.up.format_upgraded = None;
            self.up.removed = None;
            let (installed, folder) = (self.installed(shared), row.folder.clone());
            let work = Loading::start(ui.ctx(), move || manage::upgrade_format_with(&installed, &folder));
            self.up.format_upgrading = Some((row.folder.clone(), work));
        }
        ui.add_space(8.0);
        true
    }

    /// Removing the old releases a format upgrade left, those no Game is made from any more.
    pub(super) fn remove_row(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        up: &wanderdelve_game::FormatUpgrade,
    ) {
        if let Some(work) = &self.up.removing {
            match work.take() {
                None => {
                    spinning(ui, "Removing the old releases…");
                    return;
                }
                Some(Ok(n)) => self.up.removed = Some(n),
                Some(Err(why)) => self.problem = Some(format!("They weren't removed: {why}")),
            }
            self.up.removing = None;
        }
        match self.up.removed {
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
                    self.up.removing =
                        Some(Loading::start(ui.ctx(), move || manage::remove_old(&root, &old)));
                }
            }
        }
    }

    /// What upgrading the Game would move, with Upgrade… to see what it does to the characters,
    /// and then Upgrade to do it; or why it can't be.
    pub(super) fn upgrade_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &GameRow) {
        if let Some((_, done)) = self
            .up
            .upgraded
            .as_ref()
            .filter(|(folder, _)| *folder == row.folder)
        {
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
        if self.up.upgrade.as_ref().is_none_or(|(of, _)| *of != row.folder) {
            self.up.upgrade = Some((row.folder.clone(), Fetched::default()));
        }
        let Some((_, found)) = &mut self.up.upgrade else {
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
                    .add_enabled(self.up.upgrading.is_none(), egui::Button::new("Upgrade…"))
                    .clicked();
                ui.label(theme::muted(
                    "First it says what it does to the characters, for you to confirm.",
                ));
                if look {
                    self.problem = None;
                    self.up.upgraded = None;
                    let work = Loading::start(ui.ctx(), move || manage::upgrade_preview(&root, &folder));
                    self.up.previewing = Some((row.folder.clone(), work));
                }
            }
        }
        ui.add_space(8.0);
    }

    /// What upgrading the Game does to its characters, being worked out or worked out, with
    /// Upgrade to do it and Cancel. Whether it showed.
    pub(super) fn confirm_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &GameRow) -> bool {
        if let Some((folder, work)) = &self.up.previewing
            && *folder == row.folder
        {
            match work.take() {
                None => {
                    spinning(
                        ui,
                        "Working out what it does to the characters… It reads the whole world.",
                    );
                    return true;
                }
                Some(Ok(up)) => self.up.preview = Some((folder.clone(), up)),
                Some(Err(why)) => self.problem = Some(format!("It can't be upgraded: {why}")),
            }
            self.up.previewing = None;
        }
        let Some((_, up)) = self
            .up
            .preview
            .as_ref()
            .filter(|(folder, _)| *folder == row.folder)
        else {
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
            self.up.upgrading = Some((row.folder.clone(), work));
        }
        if upgrade || cancel {
            self.up.preview = None;
        }
        true
    }
}
