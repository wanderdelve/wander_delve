//! Credits: who made what the game's built from, opened from Start, and a package's own credits
//! and license, opened from Credits or from any list of packages by its "details" link.

use std::path::{Path, PathBuf};

use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::Manifest;

use crate::screen::{Nav, Screen};
use crate::{Shared, theme};

/// The game's own credits: what's built into it that others made.
const BUILT_IN: &str = include_str!("../../../../ATTRIBUTIONS.md");

/// The credits of the game and of each package installed.
#[derive(Default)]
pub struct CreditsScreen {
    cache: CommonMarkCache,
    /// The newest installed release of each package, by name, once read.
    packages: Option<Vec<(String, PathBuf)>>,
}

impl Screen for CreditsScreen {
    fn title(&self) -> &str {
        "Credits"
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let packages = self.packages.get_or_insert_with(|| {
            let mut out: Vec<(String, PathBuf)> =
                wanderdelve_game::installed::Packages::new(shared.folders.packages())
                    .newest()
                    .into_iter()
                    .map(|p| (format!("{} {}", p.manifest.name, p.manifest.version), p.path))
                    .collect();
            out.sort();
            out
        });
        let mut nav = Nav::Stay;
        egui::ScrollArea::vertical()
            .id_salt("credits")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                CommonMarkViewer::new().show(ui, &mut self.cache, without_title(BUILT_IN));
                ui.add_space(16.0);
                ui.label(theme::section("Packages"));
                if packages.is_empty() {
                    ui.label(theme::muted("None are installed."));
                }
                for (name, at) in packages.iter() {
                    if ui.link(name).clicked() {
                        nav = Nav::open(PackageCredits::new(at));
                    }
                }
            });
        nav
    }
}

/// A package's credits and the terms it's under, from its `attributions.md` and `license.md`.
pub struct PackageCredits {
    title: String,
    cache: CommonMarkCache,
    read: Result<Notices, String>,
}

/// What a package says of who made it and its terms.
struct Notices {
    attributions: Option<String>,
    license: Option<String>,
}

impl PackageCredits {
    /// The credits of the package at `at`, a source folder or a release zip.
    pub fn new(at: &Path) -> Self {
        let read = Folder::open(at).map_err(|e| e.to_string()).and_then(|folder| {
            let manifest = Manifest::read(&folder).map_err(|e| e.to_string())?;
            let text = |file: &str| -> Result<Option<String>, String> {
                let bytes = folder.read(file).map_err(|e| e.to_string())?;
                Ok(bytes.map(|b| String::from_utf8_lossy(&b).into_owned()))
            };
            let [license, attributions] = wanderdelve_source::release::NOTICES;
            Ok((
                format!("{} {}", manifest.name, manifest.version),
                Notices {
                    attributions: text(attributions)?,
                    license: text(license)?,
                },
            ))
        });
        let (title, read) = match read {
            Ok((title, notices)) => (title, Ok(notices)),
            Err(e) => ("A package".to_string(), Err(e)),
        };
        PackageCredits {
            title,
            cache: CommonMarkCache::default(),
            read,
        }
    }
}

impl Screen for PackageCredits {
    fn title(&self) -> &str {
        &self.title
    }

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        let notices = match &self.read {
            Ok(notices) => notices,
            Err(e) => {
                ui.label(theme::muted(format!("It doesn't read: {e}")));
                return Nav::Stay;
            }
        };
        egui::ScrollArea::vertical()
            .id_salt(("package credits", &self.title))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                match notices.attributions.as_deref() {
                    Some(text) => {
                        CommonMarkViewer::new().show(ui, &mut self.cache, without_title(text));
                    }
                    None => {
                        ui.label(theme::section("Attributions"));
                        ui.label(theme::muted("It credits no one else."));
                    }
                }
                ui.add_space(16.0);
                match notices.license.as_deref() {
                    Some(text) => {
                        egui::CollapsingHeader::new(theme::section("License"))
                            .default_open(notices.attributions.is_none())
                            .show(ui, |ui| {
                                CommonMarkViewer::new().show(ui, &mut self.cache, without_title(text));
                            });
                    }
                    None => {
                        ui.label(theme::section("License"));
                        ui.label(theme::muted("It doesn't say what terms it's under."));
                    }
                }
            });
        Nav::Stay
    }
}

/// Markdown `text` without its first line when that's a top heading, as the screen's title says it.
fn without_title(text: &str) -> &str {
    match text.strip_prefix("# ") {
        Some(rest) => rest.split_once('\n').map_or("", |(_, rest)| rest),
        None => text,
    }
}

/// A small "details" link, for a list of packages: whether it was clicked.
pub fn details_link(ui: &mut egui::Ui) -> bool {
    ui.link(egui::RichText::new("details").size(12.0))
        .on_hover_text("Its credits and license")
        .clicked()
}
