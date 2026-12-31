//! Play: pick one of your worlds, say who you are in it, and pick one of your characters to
//! play alone.

use std::collections::HashMap;

use egui::{RichText, Vec2};

use crate::loading::Loading;
use crate::net::Login;
use std::sync::Arc;

use crate::screen::{Nav, Screen};
use crate::screens::characters;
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
    /// Whether the characters and worlds may have changed, as when one's been made.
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
            stale: false,
            character: None,
            covers: HashMap::new(),
        }
    }
}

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
            self.found(ui.ctx(), shared, worlds);
        }
        if std::mem::take(&mut self.stale) {
            self.load_characters(shared);
            // Manage may have made or deleted a Game.
            if self.looking.is_none() {
                self.look(ui.ctx(), shared);
            }
        }
        if let Some((id, details)) = self.reading.as_ref().and_then(Loading::take) {
            self.reading = None;
            if self.picked.as_deref() == Some(id.as_str()) {
                self.details = Some(details);
            }
        }

        let mut nav = Nav::Stay;
        let mut get = Nav::Stay;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(if shared.phone { 230.0 } else { 340.0 });
                get = self.world_list(ui, shared);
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
        if matches!(get, Nav::Stay) { nav } else { get }
    }
}

impl PlayScreen {
    /// Looks for worlds again.
    fn look(&mut self, ctx: &egui::Context, shared: &Shared) {
        let worlds = shared.worlds.clone();
        self.looking = Some(Loading::start(ctx, move || worlds.list()));
    }

    /// Shows the worlds found, keeping the one picked if it's still there, and reading it again,
    /// since its packages may have changed, such as by an upgrade that let it be played.
    fn found(&mut self, ctx: &egui::Context, shared: &Shared, worlds: Vec<WorldEntry>) {
        let picked = self
            .picked
            .as_ref()
            .and_then(|id| worlds.iter().find(|world| &world.id == id))
            .cloned();
        self.covers.clear();
        self.worlds = Some(worlds);
        match picked {
            // What was read shows till it's read again, unless it can't be played now.
            Some(world) => {
                let kept = self.details.take().filter(|_| world.problem.is_none());
                self.read_details(ctx, shared, &world);
                self.details = kept;
            }
            None => self.picked = None,
        }
    }

    /// Starts reading `world`'s details, if it can be played; until they're read, there are none.
    fn read_details(&mut self, ctx: &egui::Context, shared: &Shared, world: &WorldEntry) {
        self.details = None;
        self.reading = None;
        if world.problem.is_none() {
            let worlds = shared.worlds.clone();
            let id = world.id.clone();
            self.reading = Some(Loading::start(ctx, move || {
                let details = worlds.details(&id);
                (id, details)
            }));
        }
    }

    fn picked_world(&self) -> Option<&WorldEntry> {
        let id = self.picked.as_ref()?;
        self.worlds.as_ref()?.iter().find(|world| &world.id == id)
    }

    fn pick(&mut self, ui: &egui::Ui, shared: &Shared, world: &WorldEntry) {
        self.picked = Some(world.id.clone());
        self.name = shared.worlds.player_name(&world.id).unwrap_or_default();
        self.character = None;
        self.load_characters(shared);
        self.read_details(ui.ctx(), shared, world);
    }

    /// Reads your characters from the world's save file.
    fn load_characters(&mut self, shared: &Shared) {
        let Some(id) = &self.picked else { return };
        let last = shared.worlds.last_character(id);
        self.listed(shared.worlds.characters(id, self.name.trim()), last);
    }

    /// Takes the characters listed, keeping the one picked if it's still there, or else picking
    /// the one you `last` played.
    fn listed(&mut self, characters: Result<Vec<CharacterEntry>, String>, last: Option<i64>) {
        self.characters = characters;
        let still_there = self
            .characters
            .as_ref()
            .is_ok_and(|characters| characters.iter().any(|c| Some(c.id) == self.character));
        if !still_there {
            let characters = self.characters.as_deref().unwrap_or_default();
            self.character = characters::preselect(characters, last);
        }
    }

    /// The worlds to pick from, and getting more.
    fn world_list(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let mut nav = Nav::Stay;
        ui.horizontal(|ui| {
            ui.label(theme::section("Worlds"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // A phone's Worlds only come by the app itself, so there's nothing to look for.
                if !shared.phone
                    && ui
                        .add_enabled(self.looking.is_none(), egui::Button::new("Look again").small())
                        .clicked()
                {
                    self.look(ui.ctx(), shared);
                }
                let get = egui::Button::new("Get a World…");
                let get = if shared.phone { get } else { get.small() };
                if ui.add(get).clicked() {
                    nav = Nav::open(crate::screens::get_worlds::GetWorlds::default());
                }
            });
        });
        let Some(worlds) = self.worlds.clone() else {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted("Looking for worlds…"));
            });
            return nav;
        };
        if worlds.is_empty() {
            ui.add_space(12.0);
            ui.label("No worlds yet.");
            ui.add(egui::Label::new(theme::muted(shared.worlds.where_they_go())).selectable(true));
            return nav;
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
        nav
    }

    fn world_pane(&mut self, ui: &mut egui::Ui, shared: &mut Shared, world: &WorldEntry) -> Nav {
        let mut nav = Nav::Stay;
        ui.horizontal(|ui| {
            let cover = if shared.phone {
                Vec2::new(160.0, 90.0)
            } else {
                Vec2::new(320.0, 180.0)
            };
            self.cover(ui, world, cover);
            ui.vertical(|ui| {
                ui.label(theme::heading(
                    &world.name,
                    if shared.phone { 22.0 } else { 30.0 },
                ));
                if let Some(problem) = &world.problem {
                    ui.label(theme::muted(format!("It can't be played: {problem}.")));
                    return;
                }
                if let Some(newer) = &world.newer {
                    ui.horizontal(|ui| {
                        let says = match &newer.version {
                            Some(version) => format!("A newer version, {version}, is installed."),
                            None => "Newer packages for it are installed.".to_owned(),
                        };
                        ui.label(RichText::new(says).color(theme::ACCENT));
                        if ui.button("Manage…").clicked() {
                            nav = Nav::open(crate::screens::manage::ManageScreen::with_game(
                                newer.game.clone(),
                            ));
                        }
                    });
                    ui.add_space(4.0);
                }
                let label = ui.label(theme::muted("Your name in this world"));
                let field = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.name)
                            .desired_width(ui.available_width().min(280.0))
                            .hint_text("Your name"),
                    )
                    .labelled_by(label.id);
                if field.lost_focus() {
                    let saved = shared.worlds.player_name(&world.id).unwrap_or_default();
                    if self.name.trim() != saved {
                        if let Err(err) = shared.worlds.set_player_name(&world.id, &self.name) {
                            tracing::warn!("couldn't save your name: {err}");
                        }
                        self.load_characters(shared);
                    }
                }
            });
        });
        if world.problem.is_some() {
            return nav;
        }

        ui.add_space(if shared.phone { 4.0 } else { 16.0 });
        ui.label(theme::section("Your characters"));
        // They scroll over the buttons under them.
        let room = ui.available_height() - 48.0 - 2.0 * ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical()
            .id_salt("characters")
            .max_height(room.max(44.0))
            .show(ui, |ui| self.character_list(ui));

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let entered = self.enter(ui, shared, world);
                    if !matches!(entered, Nav::Stay) {
                        nav = entered;
                    }
                    match &self.details {
                        Some(Ok(details)) => {
                            if ui
                                .add(egui::Button::new("New character").min_size(Vec2::new(0.0, 48.0)))
                                .clicked()
                            {
                                let draft =
                                    Draft::new(&world.id, &world.name, &self.name, Arc::new(details.clone()));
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

    /// The Enter button, which plays the character picked alone.
    fn enter(&self, ui: &mut egui::Ui, shared: &Shared, world: &WorldEntry) -> Nav {
        let characters = self.characters.as_deref().unwrap_or_default();
        let Some(character) = characters::enter(ui, characters, self.character) else {
            return Nav::Stay;
        };
        if let Err(err) = shared.worlds.set_last_character(&world.id, character) {
            tracing::warn!("{err}");
        }
        let login = Login::Player {
            name: self.name.trim().to_string(),
            character,
        };
        Nav::open(PlayingScreen::solo(&world.id, login).with_splash(world.cover.clone()))
    }

    fn character_list(&mut self, ui: &mut egui::Ui) {
        if self.name.trim().is_empty() {
            ui.label(theme::muted("Set your name to see your characters."));
            return;
        }
        let characters = match &self.characters {
            Ok(characters) => characters,
            Err(err) => {
                ui.label(theme::muted(format!("Couldn't read the characters: {err}")));
                return;
            }
        };
        let details = match &self.details {
            Some(Ok(details)) => details.clone(),
            _ => WorldDetails::default(),
        };
        characters::pick(ui, characters, &details, &mut self.character);
    }

    fn cover(&mut self, ui: &mut egui::Ui, world: &WorldEntry, size: Vec2) {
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
                    egui::FontId::new(size.y / 8.0, egui::FontFamily::Name(theme::HEADING_FAMILY.into())),
                    theme::MUTED,
                );
            }
        }
    }
}

/// A PNG's pixels, or `None` if it isn't one.
pub fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?;
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
