//! A server's packages: everything the Game it runs is made of, each with its version and whether
//! you have it, opened from Join.

use wanderdelve_protocol::status::Package;

use crate::screen::{Nav, Screen};
use crate::{Shared, theme};

/// A package as the screen lists it.
struct Listed {
    name: String,
    version: String,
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

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("packages").striped(true).show(ui, |ui| {
                    for p in &self.packages {
                        ui.label(&p.name);
                        ui.label(theme::muted(&p.version));
                        ui.label(theme::muted(if p.have { "installed" } else { "not here" }));
                        ui.end_row();
                    }
                });
            });
        Nav::Stay
    }
}
