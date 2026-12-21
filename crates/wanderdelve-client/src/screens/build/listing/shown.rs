//! Build's list as it's drawn: your packages as tiles, by group, with what each World uses, and
//! the installed ones smaller, folded away under them.

use std::path::{Path, PathBuf};

use wanderdelve_source::manifest::{Holds, Manifest};

use super::Listed;
use super::groups::{Group, grouped, uses};
use crate::projects::Project;
use crate::screens::build::parts::{self, Tile};
use crate::theme;

const TILE_HEIGHT: f32 = 112.0;

/// What was clicked: one of yours or an installed package to open, one to copy to edit, or a
/// folder to take off the list.
pub(super) enum Clicked {
    Open(PathBuf),
    View(PathBuf),
    Copy(PathBuf),
    Forget(PathBuf),
    /// Its credits and license.
    Details(PathBuf),
}

/// A package a World uses, as far as it's here.
enum Found<'a> {
    Yours(&'a Manifest, &'a Holds, &'a Path),
    Installed(&'a Manifest, &'a Holds, &'a Path),
    Missing(&'a str),
}

impl Listed {
    /// The package with this slug: yours first, as that's the one you're working on.
    fn find<'a>(&'a self, slug: &'a str) -> Found<'a> {
        for p in &self.yours {
            if let Ok((m, holds)) = &p.found
                && m.slug == slug
            {
                return Found::Yours(m, holds, &p.folder);
            }
        }
        match self.installed.iter().find(|(m, ..)| m.slug == slug) {
            Some((m, holds, at)) => Found::Installed(m, holds, at),
            None => Found::Missing(slug),
        }
    }

    /// Draws the list, and says what was clicked in it. `copying` is whether one's being copied.
    pub(super) fn show(&self, ui: &mut egui::Ui, copying: bool) -> Option<Clicked> {
        let mut clicked = None;
        ui.label(theme::section("Yours"));
        if self.yours.is_empty() {
            ui.label(theme::muted(
                "You haven't got any yet. Start one, or add one you keep in a folder.",
            ));
        }
        let of = |p: &Project| Group::of(p.found.as_ref().ok().map(|(_, holds)| holds));
        for (group, packages) in grouped(&self.yours, of) {
            heading(ui, group);
            parts::tiles(ui, &packages, |ui, width, p| {
                clicked = yours(ui, width, p).or(clicked.take());
            });
            if group == Group::Worlds {
                for (m, _) in packages.iter().filter_map(|p| p.found.as_ref().ok()) {
                    clicked = self.used_by(ui, "yours", m).or(clicked.take());
                }
            }
        }
        if self.installed.is_empty() {
            return clicked;
        }
        ui.add_space(12.0);
        // With none of your own, these are all there is to see.
        egui::CollapsingHeader::new(format!("Installed ({})", self.installed.len()))
            .default_open(self.yours.is_empty())
            .show(ui, |ui| {
                for (group, packages) in grouped(&self.installed, |(_, holds, _)| Group::of(Some(holds))) {
                    heading(ui, group);
                    for (m, holds, at) in packages {
                        let copy = |ui: &mut egui::Ui| {
                            if self.copy_button(ui, m, copying) {
                                clicked = Some(Clicked::Copy(at.clone()));
                            }
                        };
                        match row(ui, (m, &m.version.to_string()), holds, at, copy) {
                            Some(Row::Name) => clicked = Some(Clicked::View(at.clone())),
                            Some(Row::Details) => clicked = Some(Clicked::Details(at.clone())),
                            None => {}
                        }
                        if group == Group::Worlds {
                            clicked = self.used_by(ui, "installed", m).or(clicked.take());
                        }
                    }
                }
            });
        clicked
    }

    /// The packages World `world` uses, folded away under a line that counts them. Their versions
    /// aren't said, since it may be pinned to others than those here.
    fn used_by(&self, ui: &mut egui::Ui, whose: &str, world: &Manifest) -> Option<Clicked> {
        let manifest = |slug: &str| {
            let yours = self.yours.iter().filter_map(|p| p.found.as_ref().ok());
            let installed = self.installed.iter().map(|(m, ..)| m);
            yours.map(|(m, _)| m).chain(installed).find(|m| m.slug == slug)
        };
        let slugs = uses(world, manifest);
        let words = match slugs.len() {
            0 => return None,
            1 => format!("{} uses 1 package", world.name),
            n => format!("{} uses {n} packages", world.name),
        };
        let found: Vec<Found> = slugs.into_iter().map(|slug| self.find(slug)).collect();
        let of = |f: &Found| match f {
            Found::Yours(_, holds, _) | Found::Installed(_, holds, _) => Group::of(Some(holds)),
            Found::Missing(_) => Group::Unread,
        };
        let mut clicked = None;
        egui::CollapsingHeader::new(theme::muted(words))
            .id_salt((whose, &world.slug))
            .show(ui, |ui| {
                for found in grouped(&found, of).into_iter().flat_map(|(_, found)| found) {
                    match *found {
                        Found::Yours(m, holds, at) => match row(ui, (m, "yours"), holds, at, |_| {}) {
                            Some(Row::Name) => clicked = Some(Clicked::Open(at.to_path_buf())),
                            Some(Row::Details) => clicked = Some(Clicked::Details(at.to_path_buf())),
                            None => {}
                        },
                        Found::Installed(m, holds, at) => match row(ui, (m, ""), holds, at, |_| {}) {
                            Some(Row::Name) => clicked = Some(Clicked::View(at.to_path_buf())),
                            Some(Row::Details) => clicked = Some(Clicked::Details(at.to_path_buf())),
                            None => {}
                        },
                        Found::Missing(slug) => {
                            ui.label(theme::muted(format!("{slug} isn't installed")));
                        }
                    }
                }
            });
        clicked
    }

    /// The button that copies an installed package in among yours.
    fn copy_button(&self, ui: &mut egui::Ui, m: &Manifest, copying: bool) -> bool {
        let words = if copying { "Copying…" } else { "Copy to edit" };
        let button = egui::Button::new(egui::RichText::new(words).size(12.0));
        let mine = self.mine(&m.slug);
        ui.add_enabled(!mine && !copying, button)
            .on_hover_text("Makes a copy of its own among yours.")
            .on_disabled_hover_text(match mine {
                true => "You have one with its id among yours already.",
                false => "One's being copied.",
            })
            .clicked()
    }
}

fn heading(ui: &mut egui::Ui, group: Group) {
    ui.add_space(6.0);
    ui.label(theme::strong(group.name()));
}

/// The tile of one of yours, `width` wide.
fn yours(ui: &mut egui::Ui, width: f32, p: &Project) -> Option<Clicked> {
    let mut clicked = None;
    let (title, about, chips) = match &p.found {
        Ok((m, holds)) => (m.name.clone(), m.version.to_string(), parts::kinds(holds)),
        Err(_) => {
            let name = p.folder.file_name().unwrap_or(p.folder.as_os_str());
            let about = "can't be opened".to_string();
            (name.to_string_lossy().into_owned(), about, Vec::new())
        }
    };
    let tile = Tile {
        title,
        about,
        chips,
        ..Default::default()
    };
    let more = |ui: &mut egui::Ui| {
        if p.found.is_ok() && crate::screens::credits::details_link(ui) {
            clicked = Some(Clicked::Details(p.folder.clone()));
        }
        if p.added
            && ui
                .button(egui::RichText::new("Take off the list").size(12.0))
                .on_hover_text("The folder stays as it is.")
                .clicked()
        {
            clicked = Some(Clicked::Forget(p.folder.clone()));
        }
    };
    let opens = p.found.is_ok();
    let shown = tile.show(ui, [width, TILE_HEIGHT].into(), opens, more);
    let hover = match &p.found {
        Ok(_) => p.folder.display().to_string(),
        Err(e) => format!("{}\n{e}", p.folder.display()),
    };
    if shown.on_hover_text(hover).clicked() && opens {
        return Some(Clicked::Open(p.folder.clone()));
    }
    clicked
}

/// Which link of a package's row was clicked.
enum Row {
    Name,
    Details,
}

/// A package on a line of its own, its name with `about` and a details link beside it and `more`
/// at its end: which link was clicked, if one was.
fn row(
    ui: &mut egui::Ui,
    (m, about): (&Manifest, &str),
    holds: &Holds,
    at: &Path,
    more: impl FnOnce(&mut egui::Ui),
) -> Option<Row> {
    let size = egui::vec2(ui.available_width(), 24.0);
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.spacing_mut().button_padding = egui::vec2(8.0, 2.0);
        more(ui);
        let rest = egui::Layout::left_to_right(egui::Align::Center);
        ui.with_layout(rest, |ui| {
            let open = ui.link(&m.name).on_hover_text(at.display().to_string());
            if !about.is_empty() {
                ui.label(theme::muted(about));
            }
            let details = crate::screens::credits::details_link(ui);
            let kinds = theme::muted(parts::kinds(holds).join(" · ")).size(13.0);
            ui.add(egui::Label::new(kinds).truncate());
            match (open.clicked(), details) {
                (true, _) => Some(Row::Name),
                (_, true) => Some(Row::Details),
                _ => None,
            }
        })
        .inner
    })
    .inner
}
