//! Get a World: the Worlds published for anyone, each downloaded with the packages it needs.

use std::time::Duration;

use egui::RichText;
use wanderdelve_game::index::{Index, Published};
use wanderdelve_game::installed::{Packages, read_games};

use crate::get_worlds::{Getting, index, missing};
use crate::loading::Fetched;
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
}

impl Screen for GetWorlds {
    fn title(&self) -> &str {
        "Get a World"
    }

    fn returned(&mut self, _shared: &mut Shared) {
        self.offers = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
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
        self.offered(ui, shared);
        nav
    }
}

impl GetWorlds {
    /// The Worlds there are to get.
    fn offered(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let address = shared.published.clone();
        let asked = address.clone();
        let found = match self.index.get(ui.ctx(), move || index(&asked)) {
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
        egui::ScrollArea::vertical().show(ui, |ui| {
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
                            let label = format!("{what} {} ({})", manifest.name, megabytes(offer.size));
                            if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                                pick = Some(offer.world.clone());
                            }
                        });
                    });
                });
            }
        });
        if let Some(world) = pick {
            shared.getting = Some(Getting::start(ui.ctx(), &shared.folders, found, &address, &world));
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
        .map(|world| Offer {
            world: world.clone(),
            size: missing(index, world, &packages).iter().map(|p| p.size).sum(),
            played: games.iter().any(|g| g.file.world == world.manifest.slug),
            installed: packages.dir().join(world.file_name()).is_file(),
        })
        .collect()
}
