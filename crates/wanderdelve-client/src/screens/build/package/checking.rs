//! Checking a package as fully as the game can, off the window's thread, with what's wrong listed
//! on its page till it's checked again.

use std::path::Path;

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

impl PackageScreen {
    /// The buttons that check the package, at the foot of its details.
    pub(super) fn check_buttons(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        ui.add_space(12.0);
        ui.label(theme::section("Release"));
        if self.checking.busy() {
            ui.label(theme::muted("Checking…"));
            return;
        }
        let validate = ui
            .button("Validate")
            .on_hover_text("Loads the package as the game would, and lists everything wrong with it.");
        if validate.clicked() {
            let (folder, packages) = (self.folder.clone(), shared.folders.packages());
            self.checking.said = None;
            self.checking.work = Some(Loading::start(ui.ctx(), move || check(&folder, &packages)));
        }
    }

    /// What the last check said.
    pub(super) fn draw_checked(&mut self, ui: &mut egui::Ui) {
        if let Some(said) = self.checking.work.as_ref().and_then(Loading::take) {
            self.checking.work = None;
            self.checking.said = Some(said);
        }
        match &self.checking.said {
            None => return,
            Some(Said::NothingWrong) => {
                ui.label("Nothing's wrong with it.");
            }
            Some(Said::Problems(problems)) => {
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
        ui.add_space(8.0);
    }
}
