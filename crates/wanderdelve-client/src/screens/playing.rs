//! Playing: on a server, once it's checked that it runs the world you picked, or alone, on the
//! app's own server.

use std::time::Duration;

use egui::Vec2;
use wanderdelve_protocol::messages::{ClientMessage, PickFromClient};
use wanderdelve_protocol::status::Status;

use crate::loading::Loading;
use crate::net::{self, Connection, Heard};
use crate::scene::Scene;
use crate::screen::{Nav, Screen};
use crate::solo::Host;
use crate::{Shared, theme};

/// The Playing screen. Leaving it leaves the game.
pub struct PlayingScreen {
    /// The server's address, or none to play alone.
    addr: Option<String>,
    world: String,
    name: String,
    stage: Stage,
}

enum Stage {
    /// Not started yet.
    Waiting,
    /// Asking the server what it runs.
    Checking(Loading<Result<Checked, String>>),
    /// Starting the app's own server.
    Starting(Loading<Result<Host, String>>),
    Playing(Box<Session>),
    /// It ended, and why.
    Ended(String),
}

/// Being in the game.
struct Session {
    /// Where you play, as the screen says it.
    server: String,
    /// What the server says of itself.
    message: String,
    conn: Connection,
    scene: Scene,
    /// The app's own server, when playing alone. It stops as you leave, saving everyone.
    _host: Option<Host>,
}

/// What the server said, and which of your worlds it runs.
struct Checked {
    status: Status,
    ping: Duration,
    world: Option<String>,
}

impl PlayingScreen {
    /// Plays the character named `name` in your world `world`, on the server at `addr`.
    pub fn new(addr: &str, world: &str, name: &str) -> PlayingScreen {
        PlayingScreen {
            addr: Some(addr.into()),
            world: world.into(),
            name: name.into(),
            stage: Stage::Waiting,
        }
    }

    /// Plays the character named `name` in your world `world`, alone.
    pub fn solo(world: &str, name: &str) -> PlayingScreen {
        PlayingScreen {
            addr: None,
            world: world.into(),
            name: name.into(),
            stage: Stage::Waiting,
        }
    }

    fn start(&mut self, ctx: &egui::Context, shared: &Shared) {
        let Some(addr) = self.addr.clone() else {
            let files = shared.worlds.files(&self.world);
            self.stage = Stage::Starting(Loading::start(ctx, move || {
                let (world, saves) = files.ok_or("this world can't be played alone")?;
                Host::start(&world, &saves)
            }));
            return;
        };
        let worlds = shared.worlds.clone();
        self.stage = Stage::Checking(Loading::start(ctx, move || {
            let (status, ping) = net::status(&addr)?;
            let world = worlds.by_hash(&status.world.hash);
            Ok(Checked { status, ping, world })
        }));
    }

    /// Plays on the app's own server, once it's started.
    fn started(&self, ctx: &egui::Context, host: Result<Host, String>) -> Stage {
        let host = match host {
            Ok(host) => host,
            Err(why) => return Stage::Ended(why),
        };
        let ctx = ctx.clone();
        let conn = host.connect(&self.name, move || ctx.request_repaint());
        Stage::Playing(Box::new(Session {
            server: "Alone".into(),
            message: String::new(),
            conn,
            scene: Scene::default(),
            _host: Some(host),
        }))
    }

    /// Connects, if the server runs the world picked.
    fn checked(&self, ctx: &egui::Context, checked: Result<Checked, String>) -> Stage {
        let Some(addr) = &self.addr else {
            return Stage::Ended("there's no server to play on".into());
        };
        let Checked { status, ping, world } = match checked {
            Ok(checked) => checked,
            Err(why) => return Stage::Ended(why),
        };
        let server = if status.name.is_empty() {
            addr
        } else {
            &status.name
        };
        let theirs = if status.world.name.is_empty() {
            "a world"
        } else {
            &status.world.name
        };
        match world {
            Some(id) if id == self.world => {
                let ctx = ctx.clone();
                let conn = net::connect(addr, &self.name, move || ctx.request_repaint());
                Stage::Playing(Box::new(Session {
                    server: format!("{server} · {} ms", ping.as_millis()),
                    message: status.message,
                    conn,
                    scene: Scene::default(),
                    _host: None,
                }))
            }
            Some(_) => Stage::Ended(format!("{server} runs another of your worlds, {theirs}.")),
            None => Stage::Ended(format!("{server} runs {theirs}, which you don't have.")),
        }
    }
}

impl Screen for PlayingScreen {
    fn title(&self) -> &str {
        "Playing"
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        match &mut self.stage {
            Stage::Waiting => self.start(ui.ctx(), shared),
            Stage::Checking(loading) => {
                if let Some(checked) = loading.take() {
                    self.stage = self.checked(ui.ctx(), checked);
                }
            }
            Stage::Starting(loading) => {
                if let Some(host) = loading.take() {
                    self.stage = self.started(ui.ctx(), host);
                }
            }
            Stage::Playing(session) => {
                for heard in session.conn.heard() {
                    match heard {
                        Heard::Message(message) => session.scene.hear(&message),
                        Heard::Closed(why) => {
                            self.stage = Stage::Ended(why);
                            break;
                        }
                    }
                }
            }
            Stage::Ended(_) => {}
        }

        match &self.stage {
            Stage::Waiting | Stage::Checking(_) | Stage::Starting(_) => {
                let doing = match &self.addr {
                    Some(addr) => format!("Reaching {addr}…"),
                    None => "Starting the world…".into(),
                };
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::muted(doing));
                });
                Nav::Stay
            }
            Stage::Ended(why) => {
                ui.label(theme::heading("You're out of the game", 22.0));
                ui.label(theme::muted(why));
                ui.add_space(16.0);
                if ui.button("Back to Play").clicked() {
                    return Nav::Back;
                }
                Nav::Stay
            }
            Stage::Playing(_) => self.playing(ui),
        }
    }
}

impl PlayingScreen {
    fn playing(&mut self, ui: &mut egui::Ui) -> Nav {
        let Stage::Playing(session) = &mut self.stage else {
            return Nav::Stay;
        };
        let Session {
            server,
            message,
            conn,
            scene,
            ..
        } = session.as_mut();
        let mut nav = Nav::Stay;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                ui.label(theme::section("Server"));
                ui.label(server.as_str());
                if !message.is_empty() {
                    ui.label(theme::muted(message.as_str()));
                }
                ui.add_space(12.0);
                if !scene.classes.is_empty() {
                    ui.label(theme::section("Pick a class"));
                    for class in &scene.classes {
                        if ui.button(class).clicked() {
                            conn.send(ClientMessage::Pick(PickFromClient { class: class.clone() }));
                        }
                    }
                    ui.add_space(12.0);
                }
                ui.label(theme::section("You"));
                match &scene.you {
                    Some(you) => {
                        ui.label(&you.name);
                        ui.label(theme::muted(at(you.at)));
                    }
                    None => {
                        ui.label(theme::muted("Entering…"));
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
                ui.add_space(16.0);
                if ui.button("Leave").clicked() {
                    nav = Nav::Back;
                }
            });
            ui.separator();
            // The world's view goes here.
            let (rect, _) =
                ui.allocate_exact_size(ui.available_size().max(Vec2::splat(1.0)), egui::Sense::hover());
            ui.painter().rect_filled(rect, 8.0, theme::PANEL);
        });
        nav
    }
}

/// A place, as `x 10, y -4, z 20` in whole feet.
fn at(at: [f64; 3]) -> String {
    format!("x {:.0}, y {:.0}, z {:.0}", at[0], at[1], at[2])
}
