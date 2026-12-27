//! Manage's offer of a newer release of a Game's World than any here, as the registries the app
//! knows of list it, and its download, after which Upgrade… moves the Game to it.

use std::time::Duration;

use egui::RichText;
use wanderdelve_game::index::{Index, Published};
use wanderdelve_game::installed::Packages;

use super::{Fetched, GameRow, ManageScreen, Shared, manage, spinning, theme};
use crate::get_worlds::{self, Getting};

/// Every release the registries list, read once while Manage is open, and the download under way
/// or last made.
#[derive(Default)]
pub(crate) struct Downloads {
    pub(super) index: Fetched<Result<Index, String>>,
    pub(super) getting: Option<Getting>,
}

/// The newest release `index` lists of the World `row` is made from, where that's newer than its
/// own and any installed, and isn't installed in `packages`.
pub(crate) fn newer(index: &Index, row: &GameRow, packages: &Packages) -> Option<Published> {
    let pin = row.world()?;
    let have = row.newer_world.map_or(pin.version, |v| v.max(pin.version));
    index
        .packages
        .iter()
        .filter(|p| p.manifest.slug == pin.slug && p.manifest.version > have)
        .max_by_key(|p| p.manifest.version)
        .filter(|p| !packages.dir().join(p.file_name()).is_file())
        .cloned()
}

impl ManageScreen {
    /// A newer release of the Game's World than any here, with Download, or the download under
    /// way and how it went.
    pub(super) fn download_row(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &GameRow) {
        if self.down.getting.as_mut().is_some_and(Getting::take)
            && self
                .down
                .getting
                .as_ref()
                .is_some_and(|g| matches!(g.ended, Some(Ok(()))))
        {
            // Manage reads the Games again, and finds the upgrade to what came.
            self.games = None;
            self.up.upgrade = None;
        }
        if let Some(getting) = &self.down.getting {
            match &getting.ended {
                None => {
                    ui.label(format!("Downloading {}…", getting.name));
                    let got = getting.got();
                    let share = got as f32 / getting.size.max(1) as f32;
                    let (got, all) = (manage::megabytes(got), manage::megabytes(getting.size));
                    ui.add(
                        egui::ProgressBar::new(share.min(1.0))
                            .desired_width(360.0)
                            .text(format!("{got} of {all}")),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                    ui.add_space(8.0);
                    return;
                }
                Some(Ok(())) => {}
                Some(Err(why)) => {
                    ui.label(format!("{} wasn't all downloaded: {why}.", getting.name));
                    ui.label(theme::muted(
                        "Download it again to carry on from where it stopped.",
                    ));
                }
            }
        }
        let packages = Packages::new(shared.folders.packages());
        let sources = shared.published.clone();
        let Some(found) = self.down.index.get(ui.ctx(), move || get_worlds::index(&sources)) else {
            spinning(ui, "Looking for newer releases…");
            return;
        };
        let index = match found {
            Ok(index) => index,
            Err(why) => {
                ui.label(theme::muted(format!(
                    "It couldn't look for newer releases: {why}."
                )));
                return;
            }
        };
        let Some(world) = newer(index, row, &packages) else {
            return;
        };
        let getting = get_worlds::missing(index, &world, &packages);
        let size = getting.iter().map(|p| p.size).sum();
        let (name, version) = (&world.manifest.name, world.manifest.version);
        ui.label(RichText::new(format!("{name} {version} is out.")).color(theme::ACCENT));
        let label = format!(
            "Download ({} of {} packages, {})",
            getting.len(),
            index.parts_of(&world).len(),
            manage::megabytes(size)
        );
        // One download at a time, as Get a World makes them.
        let busy = shared.getting.as_ref().is_some_and(|g| g.ended.is_none());
        if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
            self.down.getting = Some(Getting::start(ui.ctx(), &shared.folders, index, &world));
        }
        ui.label(theme::muted("Then Upgrade… moves the Game to it."));
        ui.add_space(8.0);
    }
}
