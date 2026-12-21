//! The packages you can open in Build: yours, with ways to start one and to add one you keep in a
//! folder elsewhere, and those installed, to look at or copy to edit. Both are grouped by what they
//! hold (`groups.rs`), and drawn in `shown.rs`.

mod groups;
mod shown;

use std::path::{Path, PathBuf};

use wanderdelve_edit::packages::{self, new_package, slug_for};
use wanderdelve_source::manifest::{Holds, Manifest};

use self::shown::Clicked;
use super::package::PackageScreen;
use crate::loading::Loading;
use crate::projects::{self, Project};
use crate::screen::{Nav, Screen};
use crate::screens::widgets::red;
use crate::{Folders, Shared, theme};

/// What the list shows, read off the window's thread.
#[derive(Default)]
struct Listed {
    yours: Vec<Project>,
    /// The newest installed release of each package, with what it holds and where it is.
    installed: Vec<(Manifest, Holds, PathBuf)>,
    problem: Option<String>,
}

impl Listed {
    fn read(folders: &Folders) -> Listed {
        let (yours, problem) = projects::list(folders);
        let mut installed: Vec<(Manifest, Holds, PathBuf)> = Vec::new();
        for (_, at) in packages::installed(&folders.packages()) {
            let Ok((manifest, holds)) = projects::look(&at) else {
                continue;
            };
            // In order of version, so a newer one takes an older one's place.
            installed.pop_if(|(m, ..)| m.slug == manifest.slug);
            installed.push((manifest, holds, at));
        }
        Listed {
            yours,
            installed,
            problem,
        }
    }

    /// Whether one of yours has this slug.
    fn mine(&self, slug: &str) -> bool {
        let yours = self.yours.iter().filter_map(|p| p.found.as_ref().ok());
        yours.into_iter().any(|(m, _)| m.slug == slug)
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
    /// An installed package being copied to edit.
    copying: Option<Loading<Result<PathBuf, String>>>,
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

    /// Why a new package can't have this slug, where another package has it.
    fn taken(&self, slug: &str) -> Option<String> {
        let listed = self.listed.as_ref()?;
        if listed.mine(slug) {
            return Some(format!("You already have a package with the id {slug}."));
        }
        let installed = listed.installed.iter().any(|(m, ..)| m.slug == slug);
        installed.then(|| {
            format!("There's a package with the id {slug} installed. Copy it to edit it, or pick another id.")
        })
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
        if let Some(taken) = self.taken(&slug) {
            self.problem = Some(taken);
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

/// Copies the installed package at `from` in among yours, off the window's thread.
pub(super) fn copy_off_thread(
    ctx: &egui::Context,
    shared: &Shared,
    from: &Path,
) -> Loading<Result<PathBuf, String>> {
    let (from, folders) = (from.to_path_buf(), shared.folders.clone());
    Loading::start(ctx, move || {
        let (manifest, _) = projects::look(&from)?;
        let mut yours = projects::list(&folders).0.into_iter();
        let mine = yours.find(|p| p.found.as_ref().is_ok_and(|(m, _)| m.slug == manifest.slug));
        match mine {
            Some(p) => Err(format!(
                "You already have a package with its id, in {}.",
                p.folder.display()
            )),
            None => packages::copy_to_edit(&from, &folders.projects()),
        }
    })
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
                && let Some(folder) = crate::pick::folder("A package's folder")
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
        if let Some(copied) = self.copying.as_ref().and_then(Loading::take) {
            self.copying = None;
            match copied {
                Ok(folder) => nav = Nav::open(PackageScreen::open(&folder)),
                Err(e) => self.problem = Some(e),
            }
        }
        let Some(listed) = &self.listed else {
            return nav;
        };
        for problem in self.problem.iter().chain(&listed.problem) {
            ui.label(red(problem));
        }
        let copying = self.copying.is_some();
        let clicked = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| listed.show(ui, copying))
            .inner;
        match clicked {
            Some(Clicked::Open(folder)) => nav = Nav::open(PackageScreen::open(&folder)),
            Some(Clicked::View(at)) => nav = Nav::open(PackageScreen::view(&at)),
            Some(Clicked::Details(at)) => nav = Nav::open(crate::screens::credits::PackageCredits::new(&at)),
            Some(Clicked::Copy(from)) => {
                self.problem = None;
                self.copying = Some(copy_off_thread(ui.ctx(), shared, &from));
            }
            Some(Clicked::Forget(folder)) => {
                self.problem = projects::forget(&shared.folders, &folder).err();
                self.read(ui.ctx(), shared);
            }
            None => {}
        }
        nav
    }
}

#[cfg(test)]
#[path = "listing/tests.rs"]
mod tests;
