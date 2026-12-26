//! Get a World: the Worlds published for anyone, each downloaded with the packages it needs, and
//! importing packages from zips you have.

use std::time::Duration;

use egui::RichText;
use wanderdelve_game::index::{Index, Published};
use wanderdelve_game::installed::{Packages, read_games};

use crate::get_worlds::{Getting, index, missing};
use crate::import::{self, Imported, Offer as Todo};
use crate::loading::{Fetched, Loading};
use crate::manage::megabytes;
use crate::screen::{Nav, Screen};
use crate::screens::play::PlayScreen;
use crate::{Shared, theme};

/// A published World, as it's offered.
#[derive(Debug, Clone)]
struct Offer {
    world: Published,
    /// How many bytes it'd download, what's installed left out.
    size: u64,
    /// How many packages it'd download, and how many a Game of it is made of.
    getting: usize,
    parts: usize,
    /// Whether there's a Game of it, of any version, and whether this one's installed.
    played: bool,
    installed: bool,
}

/// The Get a World screen. What's being got is kept in `Shared`, so it goes on if you leave.
#[derive(Debug, Default)]
pub struct GetWorlds {
    index: Fetched<Result<Index, String>>,
    /// The Worlds offered, worked out from the index and what's installed.
    offers: Option<Vec<Offer>>,
    /// Zips being picked, then being imported, and what came of the last.
    picking: Option<crate::pick::Picking>,
    importing: Option<Loading<Imported>>,
    imported: Option<Imported>,
    /// One of the things it offers being done, and how those done went.
    doing: Option<Loading<Result<String, String>>>,
    done: Vec<Result<String, String>>,
}

impl Screen for GetWorlds {
    fn title(&self) -> &str {
        "Get a World"
    }

    fn returned(&mut self, _shared: &mut Shared) {
        self.offers = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| self.all(ui, shared))
            .inner
    }
}

impl GetWorlds {
    fn all(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if shared.getting.as_mut().is_some_and(Getting::take) {
            self.offers = None;
        }
        let mut nav = Nav::Stay;
        if let Some(getting) = &shared.getting {
            match &getting.ended {
                None => {
                    ui.label(theme::heading(format!("Getting {}", getting.name), 24.0));
                    let got = getting.got();
                    let share = got as f32 / getting.size.max(1) as f32;
                    ui.add(
                        egui::ProgressBar::new(share.min(1.0))
                            .desired_width(360.0)
                            .text(format!("{} of {}", megabytes(got), megabytes(getting.size))),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
                Some(Ok(())) => {
                    ui.label(format!("{} is ready.", getting.name));
                    if theme::primary_button(ui, "Play", true).clicked() {
                        nav = Nav::open(PlayScreen::default());
                    }
                }
                Some(Err(why)) => {
                    ui.label(format!("{} wasn't all downloaded: {why}.", getting.name));
                    ui.label(theme::muted("Get it again to carry on from where it stopped."));
                }
            }
            ui.add_space(16.0);
        }
        if self.import(ui, shared) {
            nav = Nav::open(PlayScreen::default());
        }
        ui.add_space(12.0);
        self.offered(ui, shared);
        nav
    }

    /// Importing zips you have, what came of it and what there is to do with them: whether to go
    /// and play.
    fn import(&mut self, ui: &mut egui::Ui, shared: &Shared) -> bool {
        let root = shared.folders.root().to_path_buf();
        match self.picking.as_ref().and_then(Loading::take) {
            Some(Ok(zips)) => {
                self.picking = None;
                if !zips.is_empty() {
                    self.imported = None;
                    self.done.clear();
                    let root = root.clone();
                    self.importing = Some(Loading::start(ui.ctx(), move || import::import(&root, &zips)));
                }
            }
            Some(Err(why)) => {
                self.picking = None;
                self.done = vec![Err(format!("Couldn't pick a file: {why}"))];
            }
            None => {}
        }
        if let Some(imported) = self.importing.as_ref().and_then(Loading::take) {
            self.importing = None;
            self.imported = Some(imported);
            self.offers = None;
        }
        if let Some(done) = self.doing.as_ref().and_then(Loading::take) {
            self.doing = None;
            self.done.push(done);
            self.offers = None;
        }
        let busy = self.picking.is_some() || self.importing.is_some() || self.doing.is_some();
        ui.horizontal(|ui| {
            let import = egui::Button::new("Import packages…");
            if ui
                .add_enabled(!busy, import)
                .on_hover_text("Install package zips you have, such as a World you made.")
                .clicked()
            {
                let kind = ("Package release", &["zip"][..]);
                self.picking = Some(crate::pick::files(ui.ctx(), shared, "Packages to import", kind));
            }
            if self.importing.is_some() || self.doing.is_some() {
                ui.spinner();
                ui.label(theme::muted(if self.doing.is_some() {
                    "Making it ready… It reads the whole world first, to check it."
                } else {
                    "Importing…"
                }));
            }
        });
        let Some(imported) = &mut self.imported else {
            for done in &self.done {
                if let Err(why) = done {
                    ui.label(theme::muted(why));
                }
            }
            return false;
        };
        if !imported.installed.is_empty() {
            ui.label(format!("Installed {}.", imported.installed.join(", ")));
        }
        for problem in &imported.problems {
            ui.label(theme::muted(problem));
        }
        let mut taken = None;
        for (i, offer) in imported.offers.iter().enumerate() {
            let (label, about) = match offer {
                Todo::Make { name, .. } => (format!("Make a Game of {name}"), String::new()),
                Todo::Upgrade { name, moved, .. } => (
                    format!("Upgrade {name}"),
                    format!("{}. Its save and characters stay.", moved.join(", ")),
                ),
            };
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                    taken = Some(i);
                }
                ui.label(theme::muted(about));
            });
        }
        if let Some(i) = taken {
            let offer = imported.offers.remove(i);
            self.doing = Some(Loading::start(ui.ctx(), move || import::take_up(&root, &offer)));
        }
        let mut play = false;
        for done in &self.done {
            match done {
                Ok(said) => {
                    ui.label(said);
                }
                Err(why) => {
                    ui.label(theme::muted(why));
                }
            }
        }
        if self.done.iter().any(Result::is_ok) {
            play = theme::primary_button(ui, "Play", true).clicked();
        }
        play
    }

    /// The Worlds there are to get.
    fn offered(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let sources = shared.published.clone();
        let found = match self.index.get(ui.ctx(), move || index(&sources)) {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::muted("Looking for Worlds…"));
                });
                return;
            }
            Some(Err(why)) => {
                ui.label("Couldn't find what Worlds there are.");
                ui.label(theme::muted(why));
                ui.add_space(8.0);
                if ui.button("Try again").clicked() {
                    self.index.forget();
                }
                return;
            }
            Some(Ok(found)) => found,
        };
        let offers = self.offers.get_or_insert_with(|| offers(found, shared));
        if offers.is_empty() {
            ui.label(theme::muted("There are no Worlds to get yet."));
        }
        let busy = shared.getting.as_ref().is_some_and(|g| g.ended.is_none());
        let mut pick = None;
        ui.vertical(|ui| {
            for offer in offers.iter() {
                let manifest = &offer.world.manifest;
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&manifest.name).size(18.0));
                        ui.label(theme::muted(manifest.version.to_string()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if offer.installed && offer.played {
                                ui.label(theme::muted("You have it."));
                                return;
                            }
                            let what = if offer.played {
                                "Get the newer version of"
                            } else {
                                "Get"
                            };
                            let label = format!(
                                "{what} {} ({} of {} packages, {})",
                                manifest.name,
                                offer.getting,
                                offer.parts,
                                megabytes(offer.size)
                            );
                            if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                                pick = Some(offer.world.clone());
                            }
                        });
                    });
                });
            }
        });
        if let Some(world) = pick {
            shared.getting = Some(Getting::start(ui.ctx(), &shared.folders, found, &world));
        }
    }
}

/// The Worlds in `index`, by how they stand with what's installed.
fn offers(index: &Index, shared: &Shared) -> Vec<Offer> {
    let packages = Packages::new(shared.folders.packages());
    let games = read_games(&shared.folders.games());
    index
        .worlds()
        .into_iter()
        .map(|world| {
            let getting = missing(index, world, &packages);
            Offer {
                world: world.clone(),
                size: getting.iter().map(|p| p.size).sum(),
                getting: getting.len(),
                parts: index.parts_of(world).len(),
                played: games.iter().any(|g| g.file.world == world.manifest.slug),
                installed: packages.dir().join(world.file_name()).is_file(),
            }
        })
        .collect()
}
