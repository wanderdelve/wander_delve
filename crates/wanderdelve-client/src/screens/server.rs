//! A server you've joined: your characters on it, to play one or make another.

use std::sync::Arc;

use egui::Vec2;
use wanderdelve_protocol::login::Credentials;

use crate::keychain::Remembered;
use crate::loading::Loading;
use crate::net::{self, Login};
use crate::screen::{Nav, Screen};
use crate::screens::new_character::{Draft, OriginStep};
use crate::screens::playing::PlayingScreen;
use crate::worlds::{CharacterEntry, WorldDetails};
use crate::{Shared, theme};

/// Who you joined a server as, and what it runs.
#[derive(Debug, Clone)]
pub struct Joined {
    /// Where it is, as `host:port`.
    pub addr: String,
    /// Its name, to show.
    pub server: String,
    /// Your copy of the world it runs, and that world's name.
    pub world_id: String,
    pub world: String,
    /// Your name there.
    pub player: String,
    /// The login it asks for, if it asks.
    pub logs_in: Option<Credentials>,
    /// Whether to remember the login once the server takes it.
    pub remember: bool,
}

/// The server screen.
pub struct ServerScreen {
    joined: Joined,
    characters: Option<Result<Vec<CharacterEntry>, String>>,
    listing: Option<Loading<Result<Vec<CharacterEntry>, String>>>,
    /// What the world offers, read from your copy, to make characters and describe them.
    details: Option<Result<WorldDetails, String>>,
    reading: Option<Loading<Result<WorldDetails, String>>>,
    character: Option<i64>,
    /// Whether the characters may have changed, as when one's been made.
    stale: bool,
}

impl ServerScreen {
    /// Your characters on the server you joined.
    pub fn new(joined: Joined) -> ServerScreen {
        ServerScreen {
            joined,
            characters: None,
            listing: None,
            details: None,
            reading: None,
            character: None,
            stale: true,
        }
    }

    fn list(&mut self, ctx: &egui::Context, shared: &Shared) {
        let joined = self.joined.clone();
        let pins = shared.pins.clone();
        self.listing = Some(Loading::start(ctx, move || {
            net::characters(&joined.addr, &pins, &joined.player, joined.logs_in.as_ref())
        }));
    }

    /// Remembers the login the server took, if you asked to, once.
    fn remember(&mut self, shared: &Shared) {
        if !std::mem::take(&mut self.joined.remember) {
            return;
        }
        let Some(login) = &self.joined.logs_in else { return };
        let kept = Remembered {
            name: login.name.clone(),
            password: login.password.clone(),
        };
        if let Err(e) = shared.keychain.set(&self.joined.addr, &kept) {
            tracing::warn!("{e}");
        }
    }

    fn character_list(&mut self, ui: &mut egui::Ui) {
        let characters = match &self.characters {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::muted("Asking the server…"));
                });
                return;
            }
            Some(Err(err)) => {
                ui.label(theme::muted(format!("The server said: {err}")));
                return;
            }
            Some(Ok(characters)) => characters.clone(),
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

    /// The Enter button, which plays the character picked.
    fn enter(&self, ui: &mut egui::Ui) -> Nav {
        let picked = self
            .characters
            .as_ref()
            .and_then(|c| c.as_ref().ok())
            .and_then(|characters| characters.iter().find(|c| Some(c.id) == self.character));
        let Some(character) = picked else {
            theme::primary_button(ui, "Enter", false).on_disabled_hover_text("Pick a character.");
            return Nav::Stay;
        };
        if !theme::primary_button(ui, "Enter", true).clicked() {
            return Nav::Stay;
        }
        let login = Login::Player {
            name: self.joined.player.clone(),
            character: character.id,
        };
        Nav::open(PlayingScreen::new(
            &self.joined.addr,
            &self.joined.world_id,
            login,
            self.joined.logs_in.clone(),
        ))
    }

    fn new_character(&self, ui: &mut egui::Ui) -> Nav {
        let size = Vec2::new(0.0, 48.0);
        let refused = matches!(self.characters, Some(Err(_)));
        match &self.details {
            Some(Ok(details)) if !refused => {
                if ui
                    .add(egui::Button::new("New character").min_size(size))
                    .clicked()
                {
                    let mut draft = Draft::new(
                        &self.joined.world_id,
                        &self.joined.world,
                        &self.joined.player,
                        Arc::new(details.clone()),
                    );
                    draft.joined = Some(self.joined.clone());
                    return Nav::open(OriginStep::new(draft));
                }
            }
            Some(Ok(_)) => {
                ui.add_enabled(false, egui::Button::new("New character").min_size(size))
                    .on_disabled_hover_text("The server hasn't let you in.");
            }
            Some(Err(err)) => {
                ui.add_enabled(false, egui::Button::new("New character").min_size(size))
                    .on_disabled_hover_text(format!("The world didn't read: {err}"));
            }
            None => {
                ui.add_enabled(false, egui::Button::new("New character").min_size(size))
                    .on_disabled_hover_text("Reading the world…");
            }
        }
        Nav::Stay
    }
}

impl Screen for ServerScreen {
    fn title(&self) -> &str {
        &self.joined.server
    }

    fn returned(&mut self, _shared: &mut Shared) {
        self.stale = true;
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if std::mem::take(&mut self.stale) {
            self.list(ui.ctx(), shared);
        }
        if self.details.is_none() && self.reading.is_none() {
            let worlds = shared.worlds.clone();
            let id = self.joined.world_id.clone();
            self.reading = Some(Loading::start(ui.ctx(), move || worlds.details(&id)));
        }
        if let Some(characters) = self.listing.as_ref().and_then(Loading::take) {
            self.listing = None;
            if characters.is_ok() {
                self.remember(shared);
            }
            self.characters = Some(characters);
            let still_there =
                matches!(&self.characters, Some(Ok(c)) if c.iter().any(|c| Some(c.id) == self.character));
            if !still_there {
                self.character = None;
            }
        }
        if let Some(details) = self.reading.as_ref().and_then(Loading::take) {
            self.reading = None;
            self.details = Some(details);
        }

        ui.label(theme::heading(&self.joined.server, 30.0));
        ui.label(theme::muted(format!(
            "{} · playing as {}",
            self.joined.world, self.joined.player
        )));
        ui.add_space(16.0);
        ui.label(theme::section("Your characters"));
        self.character_list(ui);

        let mut nav = Nav::Stay;
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    nav = self.enter(ui);
                    if matches!(nav, Nav::Stay) {
                        nav = self.new_character(ui);
                    }
                });
            });
        });
        nav
    }
}
