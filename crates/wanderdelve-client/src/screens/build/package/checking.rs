//! Checking a package as fully as the game can, and making its release, off the window's thread.
//! What's wrong is listed on its page till it's checked again.

use std::path::Path;

use wanderdelve_game::installed::Packages;
use wanderdelve_source::manifest::Version;

use super::PackageScreen;
use crate::Shared;
use crate::loading::Loading;
use crate::screens::build::parts::red;
use crate::theme;

/// How tall the list of problems gets before it scrolls.
const LIST_HEIGHT: f32 = 260.0;

/// What a check said.
pub(super) enum Said {
    Problems(Vec<String>),
    NothingWrong,
    /// Its release is installed, as the file named.
    Released {
        version: Version,
        file: String,
        world: bool,
    },
    /// Another release of this version is installed. `next` is free.
    Taken {
        version: Version,
        next: Version,
    },
    /// It couldn't be installed.
    Failed(String),
}

#[derive(Default)]
pub(super) struct Checking {
    work: Option<Loading<Said>>,
    said: Option<Said>,
}

impl Checking {
    /// Whether a check is under way.
    pub fn busy(&self) -> bool {
        self.work.is_some()
    }

    /// Takes back word that all's well, as the package may have changed. Problems stay listed, to
    /// go through one by one.
    pub fn changed(&mut self) {
        self.said.take_if(|s| !matches!(s, Said::Problems(_)));
    }
}

/// Checks the package in `folder` among the packages installed in `packages`.
fn check(folder: &Path, packages: &Path) -> Said {
    let problems = wanderdelve_server::compact::compact(folder, packages).problems;
    match problems.is_empty() {
        true => Said::NothingWrong,
        false => Said::Problems(problems),
    }
}

/// The first version after `version` that package `slug` has no release of in `packages`.
fn next_free(packages: &Packages, slug: &str, version: Version) -> Version {
    let last = packages
        .list()
        .into_iter()
        .filter(|p| p.manifest.slug == slug)
        .map(|p| p.manifest.version)
        .filter(|v| (v.major, v.minor) == (version.major, version.minor))
        .fold(version, Version::max);
    Version {
        patch: last.patch + 1,
        ..last
    }
}

/// Checks the package in `folder`, and where nothing's wrong installs its release in `packages`.
/// Another release of the same version there is left as it is: a release never changes.
fn release(folder: &Path, packages: &Path) -> Said {
    let compacted = wanderdelve_server::compact::compact(folder, packages);
    let Some(made) = compacted.release else {
        return Said::Problems(compacted.problems);
    };
    let packages = Packages::new(packages);
    let (slug, version) = (&made.manifest.slug, made.manifest.version);
    let file = made.file_name();
    let taken = packages.list().into_iter().any(|p| {
        p.manifest.slug == *slug
            && p.manifest.version == version
            && p.path.file_name().is_none_or(|n| n != file.as_str())
    });
    if taken {
        let next = next_free(&packages, slug, version);
        return Said::Taken { version, next };
    }
    match packages.install(&made.bytes, Some(&made.hash)) {
        Ok(_) => {
            crate::packages::forget_pool();
            Said::Released {
                version,
                file,
                world: made.manifest.holds_world(),
            }
        }
        Err(e) => Said::Failed(e.to_string()),
    }
}

impl PackageScreen {
    /// Has `work` check the package in its folder among the packages installed in theirs.
    fn check(&mut self, ctx: &egui::Context, shared: &Shared, work: fn(&Path, &Path) -> Said) {
        let (folder, packages) = (self.folder.clone(), shared.folders.packages());
        self.problem = None;
        self.checking.said = None;
        self.checking.work = Some(Loading::start(ctx, move || work(&folder, &packages)));
    }

    /// Takes what a check said once it's done, before any of the page is drawn.
    pub(super) fn take_checked(&mut self) {
        if let Some(said) = self.checking.work.as_ref().and_then(Loading::take) {
            self.checking.work = None;
            // One just installed is there to build on.
            self.stale |= matches!(said, Said::Released { .. });
            self.checking.said = Some(said);
        }
    }

    /// The buttons that check the package, at the foot of its details.
    pub(super) fn check_buttons(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        ui.label(theme::section("Release"));
        if self.checking.busy() {
            ui.label(theme::muted("Checking…"));
            return;
        }
        let mut work: Option<fn(&Path, &Path) -> Said> = None;
        ui.horizontal(|ui| {
            let validate = ui
                .button("Validate")
                .on_hover_text("Loads the package as the game would, and lists everything wrong with it.");
            if validate.clicked() {
                work = Some(check);
            }
            let make = ui.button("Make release").on_hover_text(
                "Validates the package, then installs it as it is now, as a zip to play with or share.",
            );
            if make.clicked() {
                work = Some(release);
            }
        });
        if let Some(work) = work {
            self.check(ui.ctx(), shared, work);
        }
    }

    /// What the last check said.
    pub(super) fn draw_checked(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        let Some(said) = &self.checking.said else {
            return;
        };
        let renumber = draw_said(ui, said, &shared.folders.packages());
        ui.add_space(8.0);
        if let Some(next) = renumber {
            self.change(|m| m.version = next);
            if self.problem.is_none() {
                self.check(ui.ctx(), shared, release);
            }
        }
    }
}

/// Shows what a check said, `packages` being where releases are installed. Gives the version to
/// release it as instead, once that's asked for.
fn draw_said(ui: &mut egui::Ui, said: &Said, packages: &Path) -> Option<Version> {
    match said {
        Said::NothingWrong => {
            ui.label("Nothing's wrong with it.");
        }
        Said::Failed(e) => {
            ui.label(red(e));
        }
        Said::Released { version, file, world } => {
            ui.label(format!("{version} is made and installed."))
                .on_hover_text(packages.join(file).display().to_string());
            ui.label(theme::muted(match world {
                true => "To play it, make a Game of it in Manage.",
                false => "Packages and Games can build on it now.",
            }));
        }
        Said::Taken { version, next } => {
            ui.label(red(format!(
                "There's already a release {version}, different from this. A release never \
                 changes, so this needs another version."
            )));
            return ui.button(format!("Make it {next}")).clicked().then_some(*next);
        }
        Said::Problems(problems) => {
            let count = match problems.len() {
                1 => "1 problem".to_string(),
                n => format!("{n} problems"),
            };
            ui.label(theme::strong(format!("{count} when it was last checked")));
            egui::ScrollArea::vertical()
                .id_salt("problems")
                .max_height(LIST_HEIGHT)
                .show(ui, |ui| {
                    for problem in problems {
                        ui.add(egui::Label::new(red(problem)).wrap());
                    }
                });
        }
    }
    None
}
