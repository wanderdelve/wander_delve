//! What a package is, at the side of its page: its name and version, and the packages it builds
//! on, picked from those installed. Each change is saved as it's made.

use std::path::PathBuf;

use wanderdelve_edit::packages::{change_manifest, depend_on};
use wanderdelve_source::manifest::{Dependency, Manifest, Version};

use super::PackageScreen;
use crate::Shared;
use crate::loading::Loading;
use crate::screens::widgets::red;
use crate::theme;

const WIDTH: f32 = 340.0;
/// How tall the part about releasing it is, whatever it says, so its buttons keep their place.
const RELEASE_HEIGHT: f32 = 88.0;

/// A release found to pin a package by: the package, its version, and its hash.
type Pinned = Result<(String, Version, String), String>;

#[derive(Default)]
pub(super) struct Details {
    /// The packages installed, with where each is.
    pub installed: Vec<(Manifest, PathBuf)>,
    /// The name and version as they're being typed.
    name: Option<String>,
    version: Option<String>,
    /// A release being hashed, to pin.
    pinning: Option<Loading<Pinned>>,
    /// Whether the package is a World, the only kind that names the very release it needs.
    pub world: bool,
}

/// What's asked of the package's manifest.
enum Asked {
    Name(String),
    Version(Version),
    /// To build on this version of a package or later, or on exactly that release of it.
    Need(String, Version, bool),
    Drop(String),
}

/// A field of text `text`, its typing kept in `typed` till it's left: what's typed, then.
fn field(ui: &mut egui::Ui, name: &str, typed: &mut Option<String>, text: &str) -> Option<String> {
    let label = ui.label(theme::muted(name));
    let mut now = typed.clone().unwrap_or_else(|| text.to_string());
    let shown = ui
        .add(egui::TextEdit::singleline(&mut now).desired_width(f32::INFINITY))
        .labelled_by(label.id);
    if shown.changed() {
        *typed = Some(now);
    }
    if !shown.lost_focus() {
        return None;
    }
    typed.take().filter(|t| t != text)
}

impl PackageScreen {
    /// Draws what the package is at the page's right, and makes the changes asked for.
    pub(super) fn details(&mut self, ui: &mut egui::Ui, manifest: &Manifest, shared: &Shared) {
        if let Some(found) = self.details.pinning.as_ref().and_then(Loading::take) {
            self.details.pinning = None;
            match found {
                Ok((slug, version, hash)) => self.change(|m| depend_on(m, &slug, version, Some(hash))),
                Err(e) => self.problem = Some(e),
            }
        }
        let mut asked = None;
        egui::Panel::right("package details")
            .exact_size(WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::BACKGROUND)
                    .inner_margin(egui::Margin {
                        left: 20,
                        ..Default::default()
                    }),
            )
            .show(ui, |ui| {
                // At the foot, so a long list of what it builds on never hides them.
                if !self.installed {
                    egui::Panel::bottom("package release")
                        .exact_size(RELEASE_HEIGHT)
                        .resizable(false)
                        .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 12)))
                        .show(ui, |ui| self.check_buttons(ui, shared));
                }
                egui::ScrollArea::vertical()
                    .id_salt("package details")
                    .show(ui, |ui| {
                        let busy = self.checking.busy();
                        ui.add_enabled_ui(!busy, |ui| asked = self.draw_details(ui, manifest));
                    });
            });
        if let Some(asked) = asked {
            self.do_asked(ui.ctx(), asked);
        }
    }

    fn draw_details(&mut self, ui: &mut egui::Ui, manifest: &Manifest) -> Option<Asked> {
        ui.label(theme::section("Package"));
        if self.installed {
            self.draw_installed(ui, manifest);
            return None;
        }
        let mut asked = None;
        if let Some(name) = field(ui, "Name", &mut self.details.name, &manifest.name) {
            asked = Some(Asked::Name(name));
        }
        let version = manifest.version.to_string();
        if let Some(typed) = field(ui, "Version", &mut self.details.version, &version) {
            match typed.trim().parse() {
                Ok(v) => asked = Some(Asked::Version(v)),
                Err(_) => {
                    self.problem = Some(format!("{typed:?} isn't a version: it's two numbers, as in 1.2."));
                }
            }
        }
        ui.label(theme::muted(format!("Id: {}", manifest.slug)));
        ui.add_space(12.0);
        ui.label(theme::section("Builds on"));
        for need in &manifest.dependencies {
            ui.push_id(&need.slug, |ui| {
                asked = self.draw_need(ui, need).or(asked.take());
            });
        }
        if manifest.dependencies.is_empty() {
            ui.label(theme::muted("Nothing: it stands alone."));
        }
        asked.or(self.draw_more(ui, manifest))
    }

    /// An installed package's details, which can't be changed.
    fn draw_installed(&self, ui: &mut egui::Ui, manifest: &Manifest) {
        ui.label(format!("Version {}", manifest.version));
        ui.label(theme::muted(format!("Id: {}", manifest.slug)));
        ui.add_space(12.0);
        ui.label(theme::section("Builds on"));
        for need in &manifest.dependencies {
            let version = match (need.version, &need.hash) {
                (Some(v), Some(_)) => format!("exactly {v}"),
                (Some(v), None) => format!("{v} or later {}", v.series()),
                (None, _) => "one release".to_string(),
            };
            ui.label(format!("{}, {version}", self.called(&need.slug)));
            self.draw_missing(ui, need);
        }
        if manifest.dependencies.is_empty() {
            ui.label(theme::muted("Nothing: it stands alone."));
        }
    }

    /// Says where nothing installed is what `need` asks for.
    fn draw_missing(&self, ui: &mut egui::Ui, need: &Dependency) {
        if !self.met(need) {
            ui.label(red(match need.hash.is_some() {
                true => "That very release isn't installed.",
                false => "No version that would do is installed.",
            }));
        }
    }

    /// What package `need` is called here: its newest installed release's name, or its slug.
    fn called<'a>(&'a self, slug: &'a str) -> &'a str {
        let newest = self.details.installed.iter().rfind(|(m, _)| m.slug == slug);
        newest.map_or(slug, |(m, _)| m.name.as_str())
    }

    /// The installed versions of package `slug`, newest first.
    fn versions(&self, slug: &str) -> Vec<Version> {
        let of = self.details.installed.iter().rev();
        let mut out: Vec<Version> = of
            .filter(|(m, _)| m.slug == slug)
            .map(|(m, _)| m.version)
            .collect();
        out.dedup();
        out
    }

    /// Whether what `need` asks for is installed. An exact release is known by the end of its
    /// file's name, the start of its hash.
    fn met(&self, need: &Dependency) -> bool {
        let pin = need.hash.as_ref().map(|h| format!("-{}.zip", &h[..8]));
        self.details.installed.iter().any(|(m, at)| {
            m.slug == need.slug
                && need.version.is_none_or(|least| m.version.meets(least))
                && pin.as_ref().is_none_or(|end| at.to_string_lossy().ends_with(end))
        })
    }

    /// A package it builds on, with the versions to pick from and whether it's pinned.
    fn draw_need(&self, ui: &mut egui::Ui, need: &Dependency) -> Option<Asked> {
        let mut asked = None;
        let versions = self.versions(&need.slug);
        let pinned = need.hash.is_some();
        let name = ui.horizontal(|ui| {
            let name = ui.label(theme::strong(self.called(&need.slug)));
            let name = name.on_hover_text(&need.slug);
            if ui
                .button("Remove")
                .on_hover_text(format!("Stop building on {}", self.called(&need.slug)))
                .clicked()
            {
                asked = Some(Asked::Drop(need.slug.clone()));
            }
            name.id
        });
        ui.horizontal_wrapped(|ui| {
            let words = |v: Version| match pinned {
                true => v.to_string(),
                false => format!("{v} or later {}", v.series()),
            };
            let shown = need.version.map_or("One release".to_string(), words);
            let mut picked = need.version;
            egui::ComboBox::from_id_salt("version")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for v in &versions {
                        ui.selectable_value(&mut picked, Some(*v), words(*v));
                    }
                })
                .response
                .labelled_by(name.inner);
            let mut exactly = pinned;
            // Shown on another package only while it's pinned, to undo.
            if self.details.world || pinned {
                ui.checkbox(&mut exactly, "Exactly this")
                    .on_hover_text("A Game is made with this very release, and never a later one.");
            }
            if (picked, exactly) != (need.version, pinned)
                && let Some(version) = picked.or_else(|| versions.first().copied())
            {
                asked = Some(Asked::Need(need.slug.clone(), version, exactly));
            }
        });
        self.draw_missing(ui, need);
        ui.add_space(8.0);
        asked
    }

    /// The installed packages it could build on too.
    fn draw_more(&self, ui: &mut egui::Ui, manifest: &Manifest) -> Option<Asked> {
        let mut more: Vec<&str> = self
            .details
            .installed
            .iter()
            .map(|(m, _)| m.slug.as_str())
            .filter(|s| *s != manifest.slug && !manifest.dependencies.iter().any(|d| d.slug == *s))
            .collect();
        more.dedup();
        let mut asked = None;
        ui.add_enabled_ui(!more.is_empty(), |ui| {
            ui.menu_button("Build on another…", |ui| {
                egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                    for slug in more {
                        let newest = self.versions(slug)[0];
                        if ui
                            .button(format!("{} {newest}", self.called(slug)))
                            .on_hover_text(slug)
                            .clicked()
                        {
                            asked = Some(Asked::Need(slug.to_string(), newest, false));
                        }
                    }
                });
            });
        });
        asked
    }

    fn do_asked(&mut self, ctx: &egui::Context, asked: Asked) {
        match asked {
            Asked::Name(name) => self.change(|m| m.name = name.trim().to_string()),
            Asked::Version(version) => self.change(|m| m.version = version),
            Asked::Drop(slug) => self.change(|m| m.dependencies.retain(|d| d.slug != slug)),
            Asked::Need(slug, version, false) => self.change(|m| depend_on(m, &slug, version, None)),
            Asked::Need(slug, version, true) => {
                let zip = self
                    .details
                    .installed
                    .iter()
                    .rfind(|(m, p)| m.slug == slug && m.version == version && p.is_file());
                let Some((_, zip)) = zip.cloned() else {
                    self.problem = Some(format!(
                        "{slug} {version} isn't installed as a release, so it can't be pinned."
                    ));
                    return;
                };
                self.details.pinning = Some(Loading::start(ctx, move || {
                    let hash = wanderdelve_source::release::hash_of(&zip).map_err(|e| e.to_string())?;
                    Ok((slug, version, hash))
                }));
            }
        }
    }

    /// Saves the manifest changed as `change` says, and shows it.
    pub(super) fn change(&mut self, change: impl FnOnce(&mut Manifest)) {
        self.checking.changed();
        match change_manifest(&self.folder, change) {
            Ok(manifest) => {
                self.title = manifest.name.clone();
                if let Some(Ok(held)) = &mut self.found {
                    held.manifest = manifest;
                }
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }
}
