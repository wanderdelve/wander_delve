//! One package's page: what it holds, each opening in its editor.

use std::path::{Path, PathBuf};

use super::{Library, TABS, parts};
use crate::screen::{Nav, Screen};
use crate::screens::{edit::EditScreen, records::RecordsScreen};
use crate::{Shared, theme};
use wanderdelve_source::manifest::{Holds, Manifest};

pub(super) struct PackageScreen {
    folder: PathBuf,
    title: String,
    /// What it is and holds, once it's read.
    found: Result<(Manifest, Holds), String>,
    problem: Option<String>,
}

impl PackageScreen {
    pub fn open(folder: &Path) -> PackageScreen {
        let found = crate::projects::look(folder);
        PackageScreen {
            folder: folder.to_path_buf(),
            title: match &found {
                Ok((m, _)) => m.name.clone(),
                Err(_) => "Package".to_string(),
            },
            found,
            problem: None,
        }
    }
}

impl Screen for PackageScreen {
    fn title(&self) -> &str {
        &self.title
    }

    fn returned(&mut self, _shared: &mut Shared) {
        *self = PackageScreen::open(&self.folder);
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let mut nav = Nav::Stay;
        let holds = match &self.found {
            Ok((_, holds)) => holds,
            Err(e) => {
                ui.label(parts::red(e));
                return nav;
            }
        };
        if let Some(e) = &self.problem {
            ui.label(parts::red(e));
        }
        ui.horizontal_wrapped(|ui| {
            for (kind, title) in TABS {
                if ui.button(title).clicked() {
                    match Library::open(&self.folder, kind, shared) {
                        Ok(lib) => nav = Nav::open(lib),
                        Err(e) => self.problem = Some(e),
                    }
                }
            }
            if ui.button("Records").clicked() {
                nav = Nav::open(RecordsScreen::open(&self.folder));
            }
        });
        if !holds.lands.is_empty() {
            ui.label(theme::section("Lands"));
            for land in &holds.lands {
                if ui.button(land).clicked() {
                    nav = Nav::open(EditScreen::open(&self.folder, Some(land.clone())));
                }
            }
        }
        nav
    }
}
