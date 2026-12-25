//! Getting into the game: checking the server runs your world, or starting the app's own server,
//! entering again when the connection drops, and the pages shown meanwhile.

use std::sync::Arc;

use wanderdelve_protocol::status::Status;

use crate::loading::Loading;
use crate::net::{self, Heard};
use crate::pins::Pins;
use crate::reconnect::{self, AfterClose};
use crate::screen::Nav;
use crate::solo::Host;
use crate::{Shared, theme};

use super::PlayingScreen;
use super::session::{Readings, Session};

/// How far the screen's got with getting into the game.
pub(super) enum Stage {
    /// Not started yet.
    Waiting,
    /// Asking the server what it runs.
    Checking(Loading<Result<Checked, String>>),
    /// Starting the app's own server.
    Starting(Loading<Result<(Host, Readings), String>>),
    Playing(Box<Session>),
    /// The connection dropped, why, and when to enter again.
    Retrying {
        why: String,
        at: std::time::Instant,
    },
    /// It ended, and why.
    Ended(String),
}

/// What the server said, and which of your worlds it runs.
pub(super) struct Checked {
    status: Status,
    world: Option<String>,
    /// What play needs of that world's content, here.
    readings: Readings,
    /// The servers the app knows, to connect with.
    pins: Arc<Pins>,
}

/// `host`, with what play needs of its World, read off the window's thread.
fn read(host: Host) -> (Host, Readings) {
    let source = host.world().source.clone();
    crate::packages::read_ahead(&source.set);
    (host, Readings::of(Some(source)))
}

impl PlayingScreen {
    fn start(&mut self, ctx: &egui::Context, shared: &Shared) {
        if let Some(start) = self.starter.take() {
            self.stage = Stage::Starting(Loading::start(ctx, move || Ok(read(start()?))));
            return;
        }
        let Some(addr) = self.addr.clone() else {
            let files = shared.worlds.files(&self.world);
            self.stage = Stage::Starting(Loading::start(ctx, move || {
                let (world, saves) = files.ok_or("this world can't be played alone")?;
                Ok(read(Host::start(&world, &saves)?))
            }));
            return;
        };
        let worlds = shared.worlds.clone();
        let pins = shared.pins.clone();
        let installed = shared.folders.packages();
        self.stage = Stage::Checking(Loading::start(ctx, move || {
            let (status, _ping) = net::status(&addr, &pins)?;
            let world = worlds.by_hash(&status.world.hash);
            let source = crate::packages::served(&status, &installed).map(Arc::new);
            if let Some(source) = &source {
                crate::packages::read_ahead(&source.set);
            }
            Ok(Checked {
                status,
                world,
                readings: Readings::of(source),
                pins,
            })
        }));
    }

    /// Waits to enter again, try `tries` since the connection dropped with `why`.
    fn retry(&mut self, why: String, tries: u32) {
        self.reconnecting = Some(tries);
        self.stage = Stage::Retrying {
            why,
            at: std::time::Instant::now() + reconnect::delay(tries),
        };
    }

    /// Ends with `why`, or while getting back in, waits to try again.
    fn ended_or_retried(&self, why: String) -> Stage {
        match self.reconnecting {
            Some(n) => Stage::Retrying {
                why,
                at: std::time::Instant::now() + reconnect::delay(n + 1),
            },
            None => Stage::Ended(why),
        }
    }

    /// Plays on the app's own server, once it's started.
    pub(super) fn started(&self, ctx: &egui::Context, host: Result<(Host, Readings), String>) -> Stage {
        let (host, readings) = match host {
            Ok(host) => host,
            Err(why) => return Stage::Ended(why),
        };
        // The world waits from before you enter till play's on screen.
        host.pause();
        let repaint = ctx.clone();
        let conn = host.connect(&self.login, move || repaint.request_repaint());
        let _timed = wanderdelve_render::timing::part("starting the session");
        let mut session = Session::new(String::new(), conn, readings, Some(host));
        session.hold_till_shown();
        session.keys = crate::character_keys::Keys::new(crate::character_keys::Store::Alone, &self.login);
        session.keys.read(ctx, session.host.as_ref());
        Stage::Playing(Box::new(session))
    }

    /// Connects, if the server runs the world picked.
    fn checked(&self, ctx: &egui::Context, checked: Result<Checked, String>) -> Stage {
        let Some(addr) = &self.addr else {
            return Stage::Ended("there's no server to play on".into());
        };
        let Checked {
            status,
            world,
            readings,
            pins,
        } = match checked {
            Ok(checked) => checked,
            Err(why) => return self.ended_or_retried(why),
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
                let repaint = ctx.clone();
                let conn = net::connect(addr, &pins, &self.login, self.logs_in.as_ref(), move || {
                    repaint.request_repaint()
                });
                let mut session = Session::new(status.message, conn, readings, None);
                let store = crate::character_keys::Store::Server {
                    addr: addr.clone(),
                    pins,
                    who: self.logs_in.clone(),
                };
                session.keys = crate::character_keys::Keys::new(store, &self.login);
                session.keys.read(ctx, None);
                Stage::Playing(Box::new(session))
            }
            Some(_) => Stage::Ended(format!("{server} runs another of your worlds, {theirs}.")),
            None => Stage::Ended(format!("{server} runs {theirs}, which you don't have.")),
        }
    }

    /// Moves on to the next stage once this one's done: started, checked, or entered again, and
    /// takes in what the server said while playing. Gives where to go if the game's left.
    pub(super) fn advance(&mut self, ctx: &egui::Context, shared: &Shared) -> Option<Nav> {
        match &mut self.stage {
            Stage::Waiting => self.start(ctx, shared),
            Stage::Checking(loading) => {
                if let Some(checked) = loading.take() {
                    self.stage = self.checked(ctx, checked);
                    if matches!(self.stage, Stage::Retrying { .. }) {
                        self.reconnecting = self.reconnecting.map(|n| n + 1);
                    }
                }
            }
            Stage::Starting(loading) => {
                if let Some(host) = loading.take() {
                    self.stage = self.started(ctx, host);
                }
            }
            Stage::Playing(session) => {
                let now = session.moment().duration_since(session.began);
                session.scene.advance(now.as_secs_f64());
                session.log.filter = shared.options.interface.chat_filter;
                if session.scene.you.is_some() {
                    self.reconnecting = None;
                }
                let _timed = wanderdelve_render::timing::part("hearing the server");
                for heard in session.conn.heard() {
                    match heard {
                        Heard::Message(message) => session.hear(&message),
                        Heard::Closed(why) => {
                            let told = session
                                .told
                                .as_ref()
                                .filter(|(_, at)| at.elapsed() <= reconnect::TOLD_WITHIN)
                                .map(|(text, _)| text.as_str());
                            let welcomed = session.scene.you.is_some();
                            match reconnect::after_close(self.addr.is_some(), session.menu.leave, told, &why)
                            {
                                AfterClose::Leave => return Some(Nav::Back),
                                AfterClose::End(why) => self.stage = Stage::Ended(why),
                                AfterClose::Retry => {
                                    let tries = match self.reconnecting {
                                        Some(n) if !welcomed => n + 1,
                                        _ => 0,
                                    };
                                    self.retry(why, tries);
                                }
                            }
                            break;
                        }
                    }
                }
                if let Stage::Playing(session) = &mut self.stage {
                    session.arrive(ctx);
                }
            }
            Stage::Retrying { at, .. } => {
                let wait = at.saturating_duration_since(std::time::Instant::now());
                if wait.is_zero() {
                    self.stage = Stage::Waiting;
                } else {
                    ctx.request_repaint_after(wait);
                }
            }
            Stage::Ended(_) => {}
        }
        None
    }

    /// The page while it reaches the server or starts the world: the World's cover, if it has
    /// one, and a spinner.
    pub(super) fn loading_page(&mut self, ui: &mut egui::Ui) -> Nav {
        let doing = match &self.addr {
            _ if matches!(self.stage, Stage::Playing(_)) => "Arriving…".into(),
            Some(addr) => format!("Reaching {addr}…"),
            None => "Starting the world…".into(),
        };
        let splash = self
            .splash_texture
            .get_or_insert_with(|| {
                let image = crate::screens::play::decode_png(self.splash.as_ref()?)?;
                Some(
                    ui.ctx()
                        .load_texture("splash", image, egui::TextureOptions::LINEAR),
                )
            })
            .clone();
        if let Some(texture) = splash {
            let room = ui.available_size() - egui::Vec2::new(0.0, 48.0);
            let size = texture.resolution_vec2();
            let scale = (room.x / size.x).min(room.y / size.y).min(1.0);
            ui.vertical_centered(|ui| {
                ui.add(
                    egui::Image::new(&texture)
                        .fit_to_exact_size(size * scale)
                        .corner_radius(8),
                );
            });
            ui.add_space(12.0);
        }
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(theme::muted(doing));
        });
        Nav::Stay
    }

    /// The page while it waits to enter again, after the connection dropped.
    pub(super) fn retrying_page(&mut self, ui: &mut egui::Ui) -> Nav {
        let Stage::Retrying { why, at } = &self.stage else {
            return Nav::Stay;
        };
        let wait = at.saturating_duration_since(std::time::Instant::now());
        ui.label(theme::heading("Reconnecting", 22.0));
        ui.label(theme::muted(format!("The connection dropped: {why}.")));
        if !wait.is_zero() {
            ui.label(theme::muted(format!(
                "Trying again in {} s.",
                wait.as_secs_f32().ceil()
            )));
        }
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if ui.button("Try now").clicked() {
                self.stage = Stage::Waiting;
            }
            if ui.button("Back to Play").clicked() {
                return Nav::Back;
            }
            Nav::Stay
        })
        .inner
    }

    /// The page once it's ended, saying why, and offering to go back in: to the server, or
    /// alone, starting your World again, as when a phone's let go of it while you were away.
    pub(super) fn ended_page(&mut self, ui: &mut egui::Ui) -> Nav {
        let Stage::Ended(why) = &self.stage else {
            return Nav::Stay;
        };
        ui.label(theme::heading("You're out of the game", 22.0));
        ui.label(theme::muted(why));
        ui.add_space(16.0);
        let mut nav = Nav::Stay;
        ui.horizontal(|ui| {
            if ui.button("Reconnect").clicked() {
                self.reconnecting = None;
                self.stage = Stage::Waiting;
            }
            if ui.button("Back to Play").clicked() {
                nav = Nav::Back;
            }
        });
        nav
    }
}
