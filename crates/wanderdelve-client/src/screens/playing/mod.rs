//! Playing: on a server, once it's checked that it runs the world you picked, or alone, on the
//! app's own server.

mod connect;
mod overlay;
mod session;
mod view;
mod windows;

use std::sync::Arc;

use egui::Vec2;
use wanderdelve_protocol::login::Credentials;
use wanderdelve_protocol::messages::{ClientMessage, PickFromClient};

use crate::net::Login;
use crate::screen::{Nav, Screen};
use crate::solo::{Host, Lan};
use crate::{Shared, theme};

use connect::Stage;
use session::Session;

/// The Playing screen. Leaving it leaves the game.
pub struct PlayingScreen {
    /// The server's address, or none to play alone.
    addr: Option<String>,
    world: String,
    login: Login,
    /// The login the server asks for, if it asks.
    logs_in: Option<Credentials>,
    stage: Stage,
    /// The tries to enter again since the connection dropped, while it's getting back in.
    reconnecting: Option<u32>,
    /// The World's cover, shown while it starts, and its texture once made.
    splash: Option<Arc<[u8]>>,
    splash_texture: Option<Option<egui::TextureHandle>>,
}

impl PlayingScreen {
    /// Plays as `login` in your world `world`, on the server at `addr`, logging in as `logs_in` if
    /// it asks.
    pub fn new(addr: &str, world: &str, login: Login, logs_in: Option<Credentials>) -> PlayingScreen {
        PlayingScreen::on(Some(addr.into()), world, login, logs_in)
    }

    /// The same, showing `cover`, a PNG, while the world starts.
    pub fn with_splash(mut self, cover: Option<Arc<[u8]>>) -> PlayingScreen {
        self.splash = cover;
        self
    }

    /// Plays as `login` in your world `world`, alone.
    pub fn solo(world: &str, login: Login) -> PlayingScreen {
        PlayingScreen::on(None, world, login, None)
    }

    /// Plays as `login` in your world `world`, on the server at `addr` or alone, not started yet.
    fn on(addr: Option<String>, world: &str, login: Login, logs_in: Option<Credentials>) -> PlayingScreen {
        PlayingScreen {
            addr,
            world: world.into(),
            login,
            logs_in,
            stage: Stage::Waiting,
            reconnecting: None,
            splash: None,
            splash_texture: None,
        }
    }
}

impl Screen for PlayingScreen {
    fn title(&self) -> &str {
        "Playing"
    }

    fn ui_share(&self, shared: &Shared) -> Option<f32> {
        matches!(self.stage, Stage::Playing(_)).then_some(shared.options.interface.size)
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if let Some(nav) = self.advance(ui.ctx(), shared) {
            return nav;
        }
        match &self.stage {
            Stage::Waiting | Stage::Checking(_) | Stage::Starting(_) => self.loading_page(ui),
            Stage::Retrying { .. } => self.retrying_page(ui),
            Stage::Ended(_) => self.ended_page(ui),
            Stage::Playing(_) => self.playing(ui, shared),
        }
    }
}

impl PlayingScreen {
    /// A frame of play.
    fn playing(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let Stage::Playing(session) = &mut self.stage else {
            return Nav::Stay;
        };
        session.frame(ui, shared)
    }
}

impl Session {
    /// A frame of play: the windows, the side panel, and the world view. Gives where to go, if
    /// you leave.
    fn frame(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        // What you typed lately and the meter's state carry on from your last session.
        if !self.kept_read {
            self.kept_read = true;
            self.log.typed = crate::log::Typed::read(&shared.folders.typed());
            self.meter.open = shared.options.interface.meter_open;
        }
        self.keys.poll();
        self.keys
            .window(ui.ctx(), &shared.options.keys, self.host.as_ref());
        self.show_windows(ui.ctx(), shared);
        let mut nav = Nav::Stay;
        ui.horizontal_top(|ui| {
            if self.side_panel(ui, shared) {
                nav = Nav::Back;
            }
            ui.separator();
            let (rect, response) = ui.allocate_exact_size(
                ui.available_size().max(Vec2::splat(1.0)),
                egui::Sense::click_and_drag(),
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "World view"));
            // The view has you walking for the frame, and hands you back after it.
            let Some(mut walking) = self.walking.take() else {
                ui.painter().rect_filled(rect, 8.0, theme::PANEL);
                return;
            };
            self.view(ui, shared, rect, &response, &mut walking);
            self.walking = Some(walking);
        });
        nav
    }

    /// The panel at the side: the server, a class to pick, you, your mail, who's near you,
    /// walking to a click, opening to LAN, and Leave. Gives whether you leave.
    fn side_panel(&mut self, ui: &mut egui::Ui, shared: &Shared) -> bool {
        ui.vertical(|ui| {
            ui.set_width(300.0);
            ui.label(theme::section("Server"));
            ui.label(self.server.as_str());
            if !self.message.is_empty() {
                ui.label(theme::muted(self.message.as_str()));
            }
            ui.add_space(12.0);
            let scene = &self.scene;
            if !scene.classes.is_empty() {
                ui.label(theme::section("Pick a class"));
                for class in &scene.classes {
                    if ui.button(class).clicked() {
                        self.conn
                            .send(ClientMessage::Pick(PickFromClient { class: class.clone() }));
                    }
                }
                ui.add_space(12.0);
            }
            ui.label(theme::section("You"));
            match &scene.you {
                Some(you) => {
                    ui.label(&you.name);
                    let here = self.walking.as_ref().map_or(you.at, |w| w.walker.at);
                    ui.label(theme::muted(at(here)));
                }
                None => {
                    ui.label(theme::muted("Entering…"));
                }
            }
            match self.mail.unread {
                0 => {}
                1 => {
                    ui.label(theme::muted("You have an unread letter."));
                }
                n => {
                    ui.label(theme::muted(format!("You have {n} unread letters.")));
                }
            }
            ui.add_space(12.0);
            ui.label(theme::section("Near you"));
            if scene.near.is_empty() {
                ui.label(theme::muted("No one."));
            }
            for character in scene.near.values() {
                ui.label(format!("{} · {}", character.name, at(character.at)));
            }
            if let Some(walking) = self.walking.as_mut() {
                ui.add_space(12.0);
                let label = if walking.walk_to.on {
                    "Walk to: on"
                } else {
                    "Walk to: off"
                };
                if ui.button(label).clicked() {
                    walking.walk_to.toggle(&mut walking.walker);
                }
                if let Some(why) = &walking.walk_to.why {
                    ui.label(theme::muted(why.as_str()));
                }
            }
            if let Some(host) = &self.host {
                ui.add_space(12.0);
                let who = scene.you.as_ref().map_or("Your", |you| you.name.as_str());
                open_to_lan(
                    ui,
                    host,
                    who,
                    &mut self.lan,
                    &mut self.lan_password,
                    &mut self.lan_problem,
                    shared.lan_port,
                );
            }
            ui.add_space(16.0);
            // Leave goes at once, as the menu's Leave now does, and so does being logged off.
            ui.button("Leave").clicked() || self.menu.leave
        })
        .inner
    }
}

/// A place, as `x 10, y -4, z 20` in whole feet.
fn at(at: [f64; 3]) -> String {
    format!("x {:.0}, y {:.0}, z {:.0}", at[0], at[1], at[2])
}

/// Opening the app's own game to the network for friends, and closing it again.
fn open_to_lan(
    ui: &mut egui::Ui,
    host: &Host,
    who: &str,
    lan: &mut Option<Lan>,
    password: &mut String,
    problem: &mut Option<String>,
    port: u16,
) {
    ui.label(theme::section("Friends"));
    if let Some(open) = lan {
        ui.label("Open to LAN. Friends join from Join, or at:");
        for address in &open.addresses {
            ui.add(egui::Label::new(theme::muted(address)).selectable(true));
        }
        ui.label(theme::muted(format!("Password {}", open.password)));
        ui.label(theme::muted(format!("Certificate {}", open.fingerprint)));
        if ui.button("Close to LAN").clicked() {
            *lan = None;
        }
        return;
    }
    let label = ui.label(theme::muted("Password friends join with"));
    ui.add(egui::TextEdit::singleline(password).desired_width(200.0))
        .labelled_by(label.id);
    if ui.button("Open to LAN").clicked() {
        let name = format!("{who}'s game");
        // The usual port, so a saved server stays right; any other if that's taken.
        let opened = host
            .open_to_lan(&name, password.trim(), port)
            .or_else(|_| host.open_to_lan(&name, password.trim(), 0));
        match opened {
            Ok(open) => {
                *lan = Some(open);
                *problem = None;
            }
            Err(why) => *problem = Some(why),
        }
    }
    if let Some(why) = problem {
        ui.label(theme::muted(why.as_str()));
    }
}
