//! A server's packages: everything the Game it runs is made of, each with its version and whether
//! you have it, opened from Join.

use wanderdelve_protocol::status::Package;

use crate::screen::{Nav, Screen};
use crate::{Shared, theme};

/// A package as the screen lists it.
struct Listed {
    name: String,
    version: String,
    hash: String,
    have: bool,
}

/// The packages a server runs, as it said when Join last asked.
pub struct PackagesScreen {
    title: String,
    packages: Vec<Listed>,
}

impl PackagesScreen {
    /// Server `server`'s packages, `have` saying for each whether you have it.
    pub fn new(server: &str, packages: &[Package], have: &[bool]) -> Self {
        let packages = packages
            .iter()
            .zip(have.iter().chain(std::iter::repeat(&false)))
            .map(|(p, have)| Listed {
                name: if p.name.is_empty() {
                    p.hash.get(..12).unwrap_or(&p.hash).to_string()
                } else {
                    p.name.clone()
                },
                version: p.version.clone(),
                hash: p.hash.clone(),
                have: *have,
            })
            .collect();
        PackagesScreen {
            title: format!("{server}: packages"),
            packages,
        }
    }
}

impl Screen for PackagesScreen {
    fn title(&self) -> &str {
        &self.title
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let mut nav = Nav::Stay;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("packages").striped(true).show(ui, |ui| {
                    for p in &self.packages {
                        ui.label(&p.name);
                        ui.label(theme::muted(&p.version));
                        ui.label(theme::muted(if p.have { "installed" } else { "not here" }));
                        if p.have && super::credits::details_link(ui) {
                            let installed =
                                wanderdelve_game::installed::Packages::new(shared.folders.packages());
                            if let Some(found) = installed.by_hash(&p.hash) {
                                nav = Nav::open(super::credits::PackageCredits::new(&found.path));
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        nav
    }
}
