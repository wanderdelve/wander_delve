//! The packages you can open in Build: yours, with ways to start one and to add one you keep in a
//! folder elsewhere.

use std::path::{Path, PathBuf};

use wanderdelve_edit::packages::{new_package, slug_for};
use wanderdelve_source::manifest::Holds;

use super::package::PackageScreen;
use super::parts::{self, Tile};
use crate::loading::Loading;
use crate::projects::{self, Project};
use crate::screen::{Nav, Screen};
use crate::{Folders, Shared, theme};

const TILE_HEIGHT: f32 = 112.0;

/// What the list shows, read off the window's thread.
#[derive(Default)]
struct Listed {
    yours: Vec<Project>,
    problem: Option<String>,
}

impl Listed {
    fn read(folders: &Folders) -> Listed {
        let (yours, problem) = projects::list(folders);
        Listed { yours, problem }
    }
}

/// The package being started: its name, and its id once it's typed rather than made of the name.
#[derive(Default)]
struct Starting {
    name: String,
    slug: Option<String>,
}

#[derive(Default)]
pub struct Build {
    listed: Option<Listed>,
    reading: Option<Loading<Listed>>,
    /// Whether what was listed may have changed since.
    stale: bool,
    starting: Option<Starting>,
    problem: Option<String>,
}

impl Build {
    /// Reads the list again, showing it as it was till that's done.
    fn read(&mut self, ctx: &egui::Context, shared: &Shared) {
        let folders = shared.folders.clone();
        self.stale = false;
        self.reading = Some(Loading::start(ctx, move || Listed::read(&folders)));
    }

    /// Adds the package in `folder` to the list.
    fn add(&mut self, ctx: &egui::Context, shared: &Shared, folder: &Path) {
        self.problem = projects::add(&shared.folders, folder).err();
        self.read(ctx, shared);
    }

    /// Whether there's a package of yours with this slug.
    fn have(&self, slug: &str) -> bool {
        let yours = self.listed.iter().flat_map(|l| &l.yours);
        yours
            .filter_map(|p| p.found.as_ref().ok())
            .any(|(m, _)| m.slug == slug)
    }

    /// The fields to start a package with: the folder it's in, once it's made.
    fn start(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Option<PathBuf> {
        let starting = self.starting.as_mut()?;
        let (mut made, mut done) = (None, false);
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut starting.name).desired_width(240.0))
                .labelled_by(label.id);
            let label = ui.label("Id").on_hover_text(
                "What other packages call this one by. It's lowercase letters, digits and dashes, \
                 and can't be changed later.",
            );
            let mut slug = starting.slug.clone().unwrap_or_else(|| slug_for(&starting.name));
            if ui
                .add(egui::TextEdit::singleline(&mut slug).desired_width(200.0))
                .labelled_by(label.id)
                .changed()
            {
                starting.slug = Some(slug.clone());
            }
            let ready = !starting.name.trim().is_empty() && !slug.is_empty();
            if ui.add_enabled(ready, egui::Button::new("Create")).clicked() {
                made = Some((slug, starting.name.clone()));
            }
            done = ui.button("Cancel").clicked();
        });
        if done {
            self.starting = None;
            self.problem = None;
        }
        let (slug, name) = made?;
        if self.have(&slug) {
            self.problem = Some(format!("You already have a package with the id {slug}."));
            return None;
        }
        match new_package(&shared.folders.projects(), &slug, &name) {
            Ok(folder) => {
                self.starting = None;
                self.problem = None;
                Some(folder)
            }
            Err(e) => {
                self.problem = Some(e);
                None
            }
        }
    }
}

/// The tile of a package called `name` that holds `holds`.
fn tile(name: &str, about: &str, holds: &Holds) -> Tile {
    Tile {
        title: name.to_string(),
        about: about.to_string(),
        chips: parts::kinds(holds),
        ..Default::default()
    }
}

impl Screen for Build {
    fn title(&self) -> &str {
        "Build"
    }

    fn returned(&mut self, _shared: &mut Shared) {
        // What was opened from here may have changed.
        self.stale = true;
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let mut nav = Nav::Stay;
        if let Some(listed) = self.reading.as_ref().and_then(Loading::take) {
            self.listed = Some(listed);
            self.reading = None;
        }
        if self.stale || self.listed.is_none() && self.reading.is_none() {
            self.read(ui.ctx(), shared);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("New package").clicked() {
                self.starting = Some(Starting::default());
            }
            let add = ui.button("Add folder…").on_hover_text(
                "Add a package you keep in a folder elsewhere, the one with its package.json.",
            );
            if add.clicked()
                && let Some(folder) = rfd::FileDialog::new()
                    .set_title("A package's folder")
                    .pick_folder()
            {
                self.add(ui.ctx(), shared, &folder);
            }
            if self.reading.is_some() {
                ui.label(theme::muted("Reading…"));
            }
        });
        if let Some(folder) = self.start(ui, shared) {
            nav = Nav::open(PackageScreen::open(&folder));
        }
        let Some(listed) = &self.listed else {
            return nav;
        };
        for problem in self.problem.iter().chain(&listed.problem) {
            ui.label(parts::red(problem));
        }
        let mut forgotten = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(theme::section("Yours"));
                if listed.yours.is_empty() {
                    ui.label(theme::muted(
                        "You haven't got any yet. Start one, or add one you keep in a folder.",
                    ));
                }
                parts::tiles(ui, &listed.yours, |ui, size, p| {
                    let (tile, opens) = match &p.found {
                        Ok((m, holds)) => (tile(&m.name, &m.version.to_string(), holds), true),
                        Err(_) => {
                            let name = p.folder.file_name().unwrap_or(p.folder.as_os_str());
                            let name = name.to_string_lossy();
                            (tile(&name, "can't be opened", &Holds::default()), false)
                        }
                    };
                    let more = |ui: &mut egui::Ui| {
                        if p.added
                            && ui
                                .button(egui::RichText::new("Take off the list").size(12.0))
                                .on_hover_text("The folder stays as it is.")
                                .clicked()
                        {
                            forgotten = Some(p.folder.clone());
                        }
                    };
                    let shown = tile.show(ui, [size, TILE_HEIGHT].into(), opens, more);
                    let hover = match &p.found {
                        Ok(_) => p.folder.display().to_string(),
                        Err(e) => format!("{}\n{e}", p.folder.display()),
                    };
                    if shown.on_hover_text(hover).clicked() && opens {
                        nav = Nav::open(PackageScreen::open(&p.folder));
                    }
                });
            });
        if let Some(folder) = forgotten {
            self.problem = projects::forget(&shared.folders, &folder).err();
            self.read(ui.ctx(), shared);
        }
        nav
    }
}

#[cfg(test)]
#[path = "listing/tests.rs"]
mod tests;
