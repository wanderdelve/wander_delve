//! Play: pick a world, say who you are in it, and pick one of your characters.

use std::collections::HashMap;

use egui::{RichText, Vec2};

use crate::loading::Loading;
use crate::net::{self, Login};
use std::sync::Arc;

use crate::screen::{Nav, Screen};
use crate::screens::new_character::{Draft, OriginStep};
use crate::screens::playing::PlayingScreen;
use crate::worlds::{CharacterEntry, WorldDetails, WorldEntry};
use crate::{Shared, theme};

/// The Play screen.
pub struct PlayScreen {
    /// The worlds found, once looked for.
    worlds: Option<Vec<WorldEntry>>,
    /// Looking for worlds, which opens every zip, so it's done off the UI thread.
    looking: Option<Loading<Vec<WorldEntry>>>,
    picked: Option<String>,
    /// What the picked world offers, once read.
    details: Option<Result<WorldDetails, String>>,
    reading: Option<Loading<(String, Result<WorldDetails, String>)>>,
    /// Your name in the picked world, as you're typing it.
    name: String,
    characters: Result<Vec<CharacterEntry>, String>,
    /// Asking the server for your characters: for which world and name, and its answer.
    listing: Option<Loading<Listing>>,
    /// Whether the characters may have changed, as when one's been made.
    stale: bool,
    character: Option<i64>,
    covers: HashMap<String, Option<egui::TextureHandle>>,
}

impl Default for PlayScreen {
    fn default() -> Self {
        PlayScreen {
            worlds: None,
            looking: None,
            picked: None,
            details: None,
            reading: None,
            name: String::new(),
            characters: Ok(Vec::new()),
            listing: None,
            stale: false,
            character: None,
            covers: HashMap::new(),
        }
    }
}

/// Your characters as a server lists them: for which world and name, and its answer.
type Listing = (String, String, Result<Vec<CharacterEntry>, String>);

impl Screen for PlayScreen {
    fn title(&self) -> &str {
        "Play"
    }

    fn returned(&mut self, _shared: &mut Shared) {
        self.stale = true;
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if self.worlds.is_none() && self.looking.is_none() {
            self.look(ui.ctx(), shared);
        }
        if let Some(worlds) = self.looking.as_ref().and_then(Loading::take) {
            self.looking = None;
            self.found(worlds);
        }
        if std::mem::take(&mut self.stale) {
            self.load_characters(ui.ctx(), shared);
        }
        if let Some((id, name, characters)) = self.listing.as_ref().and_then(Loading::take) {
            self.listing = None;
            if self.picked.as_deref() == Some(id.as_str()) && self.name.trim() == name {
                self.listed(characters);
            }
        }
        if let Some((id, details)) = self.reading.as_ref().and_then(Loading::take) {
            self.reading = None;
            if self.picked.as_deref() == Some(id.as_str()) {
                self.details = Some(details);
            }
        }

        let mut nav = Nav::Stay;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(340.0);
                self.world_list(ui, shared);
            });
            ui.separator();
            ui.vertical(|ui| match self.picked_world().cloned() {
                Some(world) => nav = self.world_pane(ui, shared, &world),
                None => {
                    ui.add_space(40.0);
                    ui.label(theme::muted("Pick a world."));
                }
            });
        });
        nav
    }
}

impl PlayScreen {
    /// Looks for worlds again.
    fn look(&mut self, ctx: &egui::Context, shared: &Shared) {
        let worlds = shared.worlds.clone();
        self.looking = Some(Loading::start(ctx, move || worlds.list()));
    }

    /// Shows the worlds found, keeping the one picked if it's still there.
    fn found(&mut self, worlds: Vec<WorldEntry>) {
        let still_there = self
            .picked
            .as_ref()
            .is_some_and(|id| worlds.iter().any(|world| &world.id == id));
        if !still_there {
            self.picked = None;
        }
        self.covers.clear();
        self.worlds = Some(worlds);
    }

    fn picked_world(&self) -> Option<&WorldEntry> {
        let id = self.picked.as_ref()?;
        self.worlds.as_ref()?.iter().find(|world| &world.id == id)
    }

    fn pick(&mut self, ui: &egui::Ui, shared: &Shared, world: &WorldEntry) {
        self.picked = Some(world.id.clone());
        self.name = shared.worlds.player_name(&world.id).unwrap_or_default();
        self.character = None;
        self.details = None;
        self.reading = None;
        self.load_characters(ui.ctx(), shared);
        if world.problem.is_none() {
            let worlds = shared.worlds.clone();
            let id = world.id.clone();
            self.reading = Some(Loading::start(ui.ctx(), move || {
                let details = worlds.details(&id);
                (id, details)
            }));
        }
    }

    /// Reads your characters: from the world's save file, or with `--server`, from the server.
    fn load_characters(&mut self, ctx: &egui::Context, shared: &Shared) {
        let Some(id) = self.picked.clone() else { return };
        let name = self.name.trim().to_string();
        match &shared.server {
            Some(addr) => {
                let addr = addr.clone();
                let who = shared.login_as(&name);
                let pins = shared.pins.clone();
                self.listing = Some(Loading::start(ctx, move || {
                    let characters = net::characters(&addr, &pins, &name, who.as_ref());
                    (id, name, characters)
                }));
            }
            None => self.listed(shared.worlds.characters(&id, &name)),
        }
    }

    fn listed(&mut self, characters: Result<Vec<CharacterEntry>, String>) {
        self.characters = characters;
        let still_there = self
            .characters
            .as_ref()
            .is_ok_and(|characters| characters.iter().any(|c| Some(c.id) == self.character));
        if !still_there {
            self.character = None;
        }
    }

    fn world_list(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        ui.horizontal(|ui| {
            ui.label(theme::section("Worlds"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(self.looking.is_none(), egui::Button::new("Look again").small())
                    .clicked()
                {
                    self.look(ui.ctx(), shared);
                }
            });
        });
        let Some(worlds) = self.worlds.clone() else {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted("Looking for worlds…"));
            });
            return;
        };
        if worlds.is_empty() {
            ui.add_space(12.0);
            ui.label("No worlds yet.");
            ui.add(egui::Label::new(theme::muted(shared.worlds.where_they_go())).selectable(true));
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("worlds")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for world in &worlds {
                    let picked = self.picked.as_ref() == Some(&world.id);
                    let mut text = RichText::new(&world.name).size(16.0);
                    if picked {
                        text = text.color(theme::ACCENT);
                    } else if world.problem.is_some() {
                        text = text.color(theme::DISABLED);
                    }
                    let mut button = egui::Button::new(text).min_size(Vec2::new(ui.available_width(), 48.0));
                    if picked {
                        button = button
                            .fill(theme::SELECTED)
                            .stroke(egui::Stroke::new(1.0, theme::ACCENT));
                    }
                    if ui.add(button).clicked() && !picked {
                        self.pick(ui, shared, world);
                    }
                }
            });
    }

    fn world_pane(&mut self, ui: &mut egui::Ui, shared: &mut Shared, world: &WorldEntry) -> Nav {
        let mut nav = Nav::Stay;
        ui.horizontal(|ui| {
            self.cover(ui, world);
            ui.vertical(|ui| {
                ui.label(theme::heading(&world.name, 30.0));
                if let Some(problem) = &world.problem {
                    ui.label(theme::muted(format!("It can't be played: {problem}.")));
                    return;
                }
                let label = ui.label(theme::muted("Your name in this world"));
                let field = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.name)
                            .desired_width(280.0)
                            .hint_text("Your name"),
                    )
                    .labelled_by(label.id);
                if field.lost_focus() {
                    let saved = shared.worlds.player_name(&world.id).unwrap_or_default();
                    if self.name.trim() != saved {
                        if let Err(err) = shared.worlds.set_player_name(&world.id, &self.name) {
                            tracing::warn!("couldn't save your name: {err}");
                        }
                        self.load_characters(ui.ctx(), shared);
                    }
                }
            });
        });
        if world.problem.is_some() {
            return nav;
        }

        ui.add_space(16.0);
        ui.label(theme::section("Your characters"));
        self.character_list(ui);

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    nav = self.enter(ui, shared, world);
                    match &self.details {
                        Some(Ok(details)) => {
                            if ui
                                .add(egui::Button::new("New character").min_size(Vec2::new(0.0, 48.0)))
                                .clicked()
                            {
                                let draft = Draft::new(world, &self.name, Arc::new(details.clone()));
                                nav = Nav::open(OriginStep::new(draft));
                            }
                        }
                        Some(Err(err)) => {
                            ui.add_enabled(
                                false,
                                egui::Button::new("New character").min_size(Vec2::new(0.0, 48.0)),
                            )
                            .on_disabled_hover_text(format!("The world didn't read: {err}"));
                        }
                        None => {
                            ui.add_enabled(
                                false,
                                egui::Button::new("New character").min_size(Vec2::new(0.0, 48.0)),
                            )
                            .on_disabled_hover_text("Reading the world…");
                        }
                    }
                });
            });
        });
        nav
    }

    /// The Enter button, which plays the character picked: on the server given, or alone.
    fn enter(&self, ui: &mut egui::Ui, shared: &Shared, world: &WorldEntry) -> Nav {
        let picked = self.characters.as_ref().ok().and_then(|characters| {
            characters
                .iter()
                .find(|character| Some(character.id) == self.character)
        });
        let Some(character) = picked else {
            theme::primary_button(ui, "Enter", false).on_disabled_hover_text("Pick a character.");
            return Nav::Stay;
        };
        if !theme::primary_button(ui, "Enter", true).clicked() {
            return Nav::Stay;
        }
        let login = Login::Player {
            name: self.name.trim().to_string(),
            character: character.id,
        };
        Nav::open(match &shared.server {
            Some(server) => PlayingScreen::new(server, &world.id, login, shared.login_as(&self.name)),
            None => PlayingScreen::solo(&world.id, login),
        })
    }

    fn character_list(&mut self, ui: &mut egui::Ui) {
        if self.name.trim().is_empty() {
            ui.label(theme::muted("Set your name to see your characters."));
            return;
        }
        let characters = match &self.characters {
            Ok(characters) => characters.clone(),
            Err(err) => {
                ui.label(theme::muted(format!("Couldn't read the characters: {err}")));
                return;
            }
        };
        if characters.is_empty() {
            ui.label(theme::muted("You have no characters here yet."));
            return;
        }
        let details = match &self.details {
            Some(Ok(details)) => details.clone(),
            _ => WorldDetails::default(),
        };
        for character in &characters {
            let picked = self.character == Some(character.id);
            let mut button = egui::Button::new(theme::strong(details.describe(character)).size(16.0))
                .min_size(Vec2::new(ui.available_width().min(640.0), 44.0));
            if picked {
                button = button
                    .fill(theme::SELECTED)
                    .stroke(egui::Stroke::new(1.0, theme::ACCENT));
            }
            if ui.add(button).clicked() {
                self.character = Some(character.id);
            }
        }
    }

    fn cover(&mut self, ui: &mut egui::Ui, world: &WorldEntry) {
        let size = Vec2::new(320.0, 180.0);
        let texture = self
            .covers
            .entry(world.id.clone())
            .or_insert_with(|| {
                let bytes = world.cover.as_ref()?;
                let image = decode_png(bytes)?;
                Some(ui.ctx().load_texture(
                    format!("cover {}", world.id),
                    image,
                    egui::TextureOptions::LINEAR,
                ))
            })
            .clone();
        match texture {
            Some(texture) => {
                ui.add(
                    egui::Image::new(&texture)
                        .fit_to_exact_size(size)
                        .corner_radius(8),
                );
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter().rect_filled(rect, 8.0, theme::PANEL);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    &world.name,
                    egui::FontId::new(22.0, egui::FontFamily::Name(theme::HEADING_FAMILY.into())),
                    theme::MUTED,
                );
            }
        }
    }
}

/// A PNG's pixels, or `None` if it isn't one.
fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?;
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
