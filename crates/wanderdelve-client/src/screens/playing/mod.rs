//! Playing: on a server, once it's checked that it runs the world you picked, or alone, on the
//! app's own server.

mod connect;
mod overlay;
mod reporting;
mod session;
mod view;
mod windows;

use std::sync::Arc;

use egui::Vec2;
use wanderdelve_protocol::login::Credentials;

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
    /// What starts the game in the app, when it isn't one of your worlds: a play-test's.
    starter: Option<Starter>,
}

/// Starts a game in the app, off the window's thread.
pub type Starter = Box<dyn FnOnce() -> Result<crate::solo::Host, String> + Send>;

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

    /// Plays as `login` on the game `start` starts in the app, as a play-test does. It isn't
    /// started again once it ends.
    pub fn hosted(title: &str, login: Login, start: Starter) -> PlayingScreen {
        let mut screen = PlayingScreen::on(None, title, login, None);
        screen.starter = Some(start);
        screen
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
            starter: None,
        }
    }
}

impl Screen for PlayingScreen {
    fn title(&self) -> &str {
        "Playing"
    }

    /// Play draws no header: you leave from its menu. Loading, or once it's ended, Back shows.
    fn has_header(&self) -> bool {
        !matches!(self.stage, Stage::Playing(_))
    }

    fn fills_window(&self) -> bool {
        matches!(self.stage, Stage::Playing(_))
    }

    fn left_window(&mut self, shared: &Shared) {
        if let Stage::Playing(session) = &mut self.stage {
            session.left_window(shared.options.interface.pause_on_leaving);
        }
    }

    fn ui_share(&self, shared: &Shared) -> crate::ui_scale::Size {
        use crate::ui_scale::Size;
        match &self.stage {
            Stage::Playing(_) if shared.options.interface.phone_mode() => Size::Phone,
            Stage::Playing(_) => Size::Play(shared.options.interface.size),
            _ => Size::Usual,
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if let Some(nav) = self.advance(ui.ctx(), shared) {
            return nav;
        }
        // A finger lifted while the ground loads lets go, or you'd run on after.
        if let Stage::Playing(session) = &mut self.stage
            && session.arriving.is_some()
        {
            let events = ui.input(|i| i.events.clone());
            session.touch.hear_lifts(&events);
        }
        match &self.stage {
            Stage::Waiting | Stage::Checking(_) | Stage::Starting(_) => self.loading_page(ui),
            Stage::Retrying { .. } => self.retrying_page(ui),
            Stage::Ended(_) => self.ended_page(ui),
            Stage::Playing(session) if session.arriving.is_some() => self.loading_page(ui),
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
    /// A frame of play: the windows and the world view. Gives where to go, if
    /// you leave.
    fn frame(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        // What you typed lately and the meter's state carry on from your last session.
        if !self.kept_read {
            self.kept_read = true;
            self.log.typed = crate::log::Typed::read(&shared.folders.typed());
            self.meter.open = shared.options.interface.meter_open;
        }
        self.keys.poll();
        let yours = &mut shared.options.keys;
        if self.keys.window(ui.ctx(), yours, self.host.as_ref())
            && let Err(e) = shared.save_options()
        {
            self.log.add(format!("Couldn't keep your keys: {e}"), "error", "");
        }
        // Opened while you're elsewhere, play starts as if you'd just left.
        let in_front = ui.input(|i| i.focused);
        if !in_front && self.in_front {
            self.left_window(shared.options.interface.pause_on_leaving);
        }
        self.in_front = in_front;
        self.pause_if_open();
        // This frame shows play, so the next one lets the world go on.
        self.held_till_shown = false;
        let timed = wanderdelve_render::timing::part("windows");
        self.show_windows(ui.ctx(), shared);
        drop(timed);
        let (rect, response) = ui.allocate_exact_size(
            ui.available_size().max(Vec2::splat(1.0)),
            egui::Sense::click_and_drag(),
        );
        let here = match (&self.walking, &self.scene.you) {
            (Some(walking), _) => Some(walking.walker.at),
            (None, Some(you)) => Some(you.at),
            (None, None) => None,
        };
        // Where you are, for those who hear the screen read.
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(egui::Role::Canvas, true, "World view");
            info.current_text_value = here.map(at);
            info
        });
        if let Some(mut walking) = self.walking.take() {
            self.view(ui, shared, rect, &response, &mut walking);
            self.walking = Some(walking);
        } else {
            ui.painter().rect_filled(rect, 8.0, theme::PANEL);
        }
        // Leave goes at once, as being logged off does.
        if self.menu.leave { Nav::Back } else { Nav::Stay }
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
