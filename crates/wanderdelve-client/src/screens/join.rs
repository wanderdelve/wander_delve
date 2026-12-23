//! Join: the servers on this network and the ones you've saved, each asked how it is, and joining
//! the one picked with your name and password.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use egui::{RichText, Vec2};
use wanderdelve_protocol::PROTOCOL_VERSION;
use wanderdelve_protocol::login::{Credentials, Mode};
use wanderdelve_protocol::status::{GameState, Package, Status};

use crate::lan::{Finder, Listening};
use crate::loading::Loading;
use crate::net;
use crate::screen::{Nav, Screen};
use crate::screens::packages::PackagesScreen;
use crate::screens::server::{Joined, ServerScreen};
use crate::servers::{self, Invite, Saved};
use crate::{Shared, theme};

/// How often each server listed is asked again how it is.
const ASK_EVERY: Duration = Duration::from_secs(5);

/// Where a server listed came from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Lan,
    Saved,
    /// Typed in, or given on the command line, this time only.
    Other,
}

#[derive(Debug, Clone)]
struct Row {
    name: String,
    address: String,
    kind: Kind,
}

/// What a server said of itself, and what of it you have.
#[derive(Debug, Clone)]
struct Probed {
    status: Status,
    ping: Duration,
    /// Your copy of the world it runs, if you have one.
    world: Option<String>,
    /// For each of its packages, whether you have it.
    have: Vec<bool>,
}

impl Probed {
    /// Whether you have everything it runs.
    fn complete(&self) -> bool {
        self.world.is_some() && self.have.iter().all(|h| *h)
    }

    /// What it runs that you haven't got, and how big that is to download.
    fn missing(&self) -> (Vec<Package>, u64) {
        let missing: Vec<Package> = self
            .status
            .packages
            .iter()
            .zip(&self.have)
            .filter(|(_, have)| !**have)
            .map(|(p, _)| p.clone())
            .collect();
        let size = missing.iter().map(|p| p.size).sum();
        (missing, size)
    }
}

#[derive(Default)]
struct Probe {
    last: Option<Result<Probed, String>>,
    asking: Option<Loading<Result<Probed, String>>>,
    asked: Option<Instant>,
}

/// A form open over the list.
enum Form {
    /// Adding a server to those saved: its name and address.
    Add { name: String, address: String },
    /// Connecting to an address, or an invite, once.
    Connect { address: String },
}

/// A world downloading from a server.
struct Download {
    address: String,
    size: u64,
    got: Arc<AtomicU64>,
    done: Loading<Result<String, String>>,
    ended: Option<Result<String, String>>,
}

/// How wide a phone's list of servers is.
const PHONE_LIST: f32 = 300.0;

/// The Join screen.
#[derive(Default)]
pub struct JoinScreen {
    pub(crate) finder: Option<Finder>,
    /// Held while the screen shows, not while one's over it, since it costs a phone's battery.
    listening: Option<Listening>,
    saved: Option<Vec<Saved>>,
    others: Vec<String>,
    probes: HashMap<String, Probe>,
    picked: Option<String>,
    form: Option<Form>,
    problem: Option<String>,
    name: String,
    password: String,
    shared_password: String,
    /// Whether to remember the login in the keychain once the server takes it.
    remember: bool,
    /// A download of a server's world, from which server, how far along, and how it ended.
    downloading: Option<Download>,
    /// The server whose remembered login, if any, has been filled in.
    filled: Option<String>,
    /// Whether the command line's server has been taken in.
    started: bool,
}

impl Screen for JoinScreen {
    fn title(&self) -> &str {
        "Join"
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if !std::mem::replace(&mut self.started, true) {
            self.start(shared);
        }
        if self.listening.is_none() {
            self.listening = shared.ear.clone().map(Listening::with);
        }
        let rows = self.rows();
        self.ask(ui.ctx(), shared, &rows);

        let mut nav = Nav::Stay;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Connect to address").clicked() {
                    self.form = Some(Form::Connect {
                        address: String::new(),
                    });
                }
                if ui.button("Add server").clicked() {
                    self.form = Some(Form::Add {
                        name: String::new(),
                        address: String::new(),
                    });
                }
            });
        });
        self.form(ui, shared);
        if let Some(problem) = &self.problem {
            ui.label(theme::muted(problem));
        }
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(if shared.phone {
                    PHONE_LIST
                } else {
                    (ui.available_width() - 380.0).max(400.0)
                });
                self.list(ui, &rows, shared.phone);
            });
            ui.separator();
            let row = rows.iter().find(|r| Some(&r.address) == self.picked.as_ref());
            let pane = |this: &mut Self, ui: &mut egui::Ui| match row {
                Some(row) => this.pane(ui, shared, row),
                None => {
                    ui.add_space(40.0);
                    ui.label(theme::muted("Pick a server."));
                    Nav::Stay
                }
            };
            if shared.phone {
                // Join stays in sight under what scrolls, over the keyboard as you type.
                ui.vertical(|ui| {
                    let strip = 48.0 + 2.0 * ui.spacing().item_spacing.y;
                    egui::ScrollArea::vertical()
                        .id_salt("server pane")
                        .auto_shrink([false, false])
                        .max_height((ui.available_height() - strip).max(48.0))
                        .show(ui, |ui| nav = ui.vertical(|ui| pane(self, ui)).inner);
                    if let Some(row) = row {
                        let joined = ui.horizontal(|ui| self.join(ui, row)).inner;
                        if !matches!(joined, Nav::Stay) {
                            nav = joined;
                        }
                    }
                });
            } else {
                nav = ui.vertical(|ui| pane(self, ui)).inner;
            }
        });
        if matches!(nav, Nav::Open(_)) {
            self.listening = None;
        }
        nav
    }
}

impl JoinScreen {
    /// Reads the saved servers, starts looking on the network, and takes in the command line's
    /// server and passwords.
    fn start(&mut self, shared: &Shared) {
        self.saved = Some(servers::load(&shared.folders.servers()));
        if shared.find_lan {
            self.finder = Some(Finder::start());
        }
        if let Some(server) = &shared.server {
            self.others.push(server.clone());
            self.picked = Some(server.clone());
        }
        self.password = shared.password.clone();
        self.shared_password = shared.shared_password.clone();
        self.remember = true;
    }

    /// Fills in the login remembered for the server at `address`, once as it's picked.
    fn fill(&mut self, shared: &Shared, address: &str) {
        if self.filled.as_deref() == Some(address) {
            return;
        }
        self.filled = Some(address.to_string());
        if let Some(login) = shared.keychain.get(address) {
            self.name = login.name;
            self.password = login.password;
        }
    }

    /// The servers to list: on this network, then saved, then the others, each address once.
    fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let mut add = |row: Row| {
            if !rows.iter().any(|r| r.address == row.address) {
                rows.push(row);
            }
        };
        for saved in self.saved.iter().flatten() {
            add(Row {
                name: saved.name.clone(),
                address: saved.address.clone(),
                kind: Kind::Saved,
            });
        }
        for found in self.finder.iter().flat_map(Finder::found) {
            add(Row {
                name: found.name,
                address: found.addr,
                kind: Kind::Lan,
            });
        }
        for address in &self.others {
            add(Row {
                name: address.clone(),
                address: address.clone(),
                kind: Kind::Other,
            });
        }
        rows
    }

    /// Asks each server listed how it is, every few seconds, and takes the answers in.
    fn ask(&mut self, ctx: &egui::Context, shared: &Shared, rows: &[Row]) {
        for row in rows {
            let probe = self.probes.entry(row.address.clone()).or_default();
            if let Some(answer) = probe.asking.as_ref().and_then(Loading::take) {
                probe.asking = None;
                probe.last = Some(answer);
            }
            let due = probe.asked.is_none_or(|at| at.elapsed() >= ASK_EVERY);
            if probe.asking.is_none() && due {
                probe.asked = Some(Instant::now());
                let (addr, pins, worlds) = (row.address.clone(), shared.pins.clone(), shared.worlds.clone());
                probe.asking = Some(Loading::start(ctx, move || {
                    let (status, ping) = net::status(&addr, &pins)?;
                    let world = worlds.by_hash(&status.world.hash);
                    let have = status
                        .packages
                        .iter()
                        .map(|p| p.release && worlds.has_release(&p.hash))
                        .collect();
                    Ok(Probed {
                        status,
                        ping,
                        world,
                        have,
                    })
                }));
            }
        }
        ctx.request_repaint_after(ASK_EVERY);
    }

    fn form(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        let Some(form) = &mut self.form else { return };
        let mut done = None;
        let mut cancel = false;
        egui::Frame::group(ui.style()).show(ui, |ui| match form {
            Form::Add { name, address } => {
                ui.horizontal_wrapped(|ui| {
                    let label = ui.label("Server name");
                    ui.add(egui::TextEdit::singleline(name).desired_width(200.0))
                        .labelled_by(label.id);
                    let label = ui.label("Address");
                    ui.add(
                        egui::TextEdit::singleline(address)
                            .desired_width(220.0)
                            .hint_text("host, or host:port"),
                    )
                    .labelled_by(label.id);
                    let ready = !name.trim().is_empty() && !address.trim().is_empty();
                    if ui.add_enabled(ready, egui::Button::new("Save")).clicked() {
                        done = Some(Saved {
                            name: name.trim().into(),
                            address: wanderdelve_protocol::with_port(address),
                        });
                    }
                    cancel = ui.button("Cancel").clicked();
                });
            }
            Form::Connect { address } => {
                ui.horizontal_wrapped(|ui| {
                    let label = ui.label("Address or invite");
                    ui.add(
                        egui::TextEdit::singleline(address)
                            .desired_width(420.0)
                            .hint_text("host, host:port, or wanderdelve://…"),
                    )
                    .labelled_by(label.id);
                    if ui
                        .add_enabled(!address.trim().is_empty(), egui::Button::new("Connect"))
                        .clicked()
                    {
                        done = Some(Saved {
                            name: String::new(),
                            address: address.trim().into(),
                        });
                    }
                    cancel = ui.button("Cancel").clicked();
                });
            }
        });
        let adding = matches!(form, Form::Add { .. });
        if cancel {
            self.form = None;
        } else if let Some(server) = done {
            self.form = None;
            if adding {
                self.save(shared, server.clone());
                self.picked = Some(server.address);
            } else {
                self.connect(shared, &server.address);
            }
        }
    }

    /// Picks the server at `text`, an address or an invite, listing it this time only. An invite
    /// says how to know the server, and gives the code you join with.
    fn connect(&mut self, shared: &Shared, text: &str) {
        let address = match Invite::parse(text) {
            Some(invite) => {
                if let Some(known) = shared.pins.get(&invite.address)
                    && known != invite.fingerprint
                {
                    self.problem = Some(format!(
                        "The invite is for another server than the one you knew at {}. Ask its host.",
                        invite.address
                    ));
                    return;
                }
                shared.pins.set(&invite.address, &invite.fingerprint);
                self.password = invite.code;
                invite.address
            }
            None if text.starts_with("wanderdelve://") => {
                self.problem = Some("That invite isn't whole. Copy all of it.".into());
                return;
            }
            None => wanderdelve_protocol::with_port(text),
        };
        self.problem = None;
        if !self.others.contains(&address) {
            self.others.push(address.clone());
        }
        self.probes.remove(&address);
        self.picked = Some(address);
    }

    /// Offers the packages a Game's server runs that you haven't got, with their size, and shows
    /// the download as it goes.
    fn download(&mut self, ui: &mut egui::Ui, shared: &Shared, address: &str, probed: &Probed) {
        if let Some(download) = &mut self.downloading
            && download.address == address
        {
            if let Some(ended) = download.done.take() {
                if ended.is_ok()
                    && let Some(probe) = self.probes.get_mut(address)
                {
                    // Asks again, to find the world just installed.
                    probe.asked = None;
                }
                download.ended = Some(ended);
            }
            match &download.ended {
                None => {
                    let got = download.got.load(Ordering::Relaxed);
                    let fraction = if download.size > 0 {
                        got as f32 / download.size as f32
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(fraction.min(1.0))
                            .desired_width(280.0)
                            .text(format!("Downloading… {}", crate::manage::megabytes(got))),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Some(Ok(_)) => {
                    ui.label(theme::muted("Downloaded."));
                    return;
                }
                Some(Err(why)) => {
                    ui.label(theme::muted(format!("The download failed: {why}")));
                }
            }
        }
        self.download_packages(ui, shared, address, probed);
    }

    /// Offers the packages a Game's server runs that you haven't got, to download and install
    /// one after another.
    fn download_packages(&mut self, ui: &mut egui::Ui, shared: &Shared, address: &str, probed: &Probed) {
        let (missing, size) = probed.missing();
        let what = if missing.len() == 1 {
            "Download what it runs".to_string()
        } else {
            format!("Download the {} packages it runs", missing.len())
        };
        let label = if size > 0 {
            format!("{what} ({})", crate::manage::megabytes(size))
        } else {
            what
        };
        if ui.button(label).clicked() {
            let got = Arc::new(AtomicU64::new(0));
            let (addr, pins, worlds, counter) = (
                address.to_string(),
                shared.pins.clone(),
                shared.worlds.clone(),
                got.clone(),
            );
            let done = Loading::start(ui.ctx(), move || {
                let mut before = 0;
                for package in &missing {
                    let zip = net::download(&addr, &pins, &package.hash, &|n| {
                        counter.store(before + n, Ordering::Relaxed)
                    })?;
                    before += zip.len() as u64;
                    worlds.install_release(&zip, &package.hash)?;
                }
                Ok(String::new())
            });
            self.downloading = Some(Download {
                address: address.to_string(),
                size,
                got,
                done,
                ended: None,
            });
        }
    }

    fn save(&mut self, shared: &Shared, server: Saved) {
        let saved = self.saved.get_or_insert_with(Vec::new);
        saved.retain(|s| s.address != server.address);
        saved.push(server);
        self.keep(shared);
    }

    /// Forgets a saved server, the login remembered for it and its certificate, so a server
    /// there with a new one can be trusted again.
    fn forget(&mut self, shared: &Shared, address: &str) {
        if let Some(saved) = &mut self.saved {
            saved.retain(|s| s.address != address);
        }
        shared.keychain.forget(address);
        shared.pins.remove(address);
        self.keep(shared);
    }

    fn keep(&mut self, shared: &Shared) {
        let saved = self.saved.clone().unwrap_or_default();
        self.problem = servers::save(&shared.folders.servers(), &saved)
            .err()
            .map(|e| format!("Couldn't save the servers: {e}"));
    }

    fn list(&mut self, ui: &mut egui::Ui, rows: &[Row], phone: bool) {
        egui::ScrollArea::vertical()
            .id_salt("servers")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (kind, heading) in [
                    (Kind::Lan, "On this network"),
                    (Kind::Saved, "Saved servers"),
                    (Kind::Other, "Others"),
                ] {
                    let of_kind: Vec<&Row> = rows.iter().filter(|r| r.kind == kind).collect();
                    if of_kind.is_empty() && kind == Kind::Other {
                        continue;
                    }
                    ui.add_space(8.0);
                    ui.label(theme::section(heading));
                    if of_kind.is_empty() {
                        ui.label(theme::muted(match kind {
                            Kind::Lan if self.finder.is_none() => "Not looking on this network.",
                            Kind::Lan if self.finder.iter().any(|f| !f.found().is_empty()) => {
                                "All those found are saved."
                            }
                            Kind::Lan => {
                                "None found yet. A firewall, or a guest network that keeps \
                                 devices apart, can hide them: ask the host for their address."
                            }
                            _ => "None yet.",
                        }));
                    }
                    for row in of_kind {
                        self.row(ui, row, phone);
                    }
                }
            });
    }

    /// A server's button, and how it is beside it, or on a `phone` under it.
    fn row(&mut self, ui: &mut egui::Ui, row: &Row, phone: bool) {
        let picked = self.picked.as_ref() == Some(&row.address);
        let last = self.probes.get(&row.address).and_then(|p| p.last.clone());
        let line = match &last {
            None => "asking…".to_string(),
            Some(Err(_)) => "can't be reached".to_string(),
            Some(Ok(p)) => {
                let version = if p.status.protocol == PROTOCOL_VERSION {
                    p.status.version.clone()
                } else if p.status.protocol > PROTOCOL_VERSION {
                    "needs a newer app".into()
                } else {
                    "needs an older app".into()
                };
                let players = match p.status.state {
                    GameState::Running => format!("{} / {} playing", p.status.players, p.status.max_players),
                    state => format!("its Game is {}", state.word()),
                };
                let ping = format!("{} ms", p.ping.as_millis());
                [&p.status.game, &p.status.world.name, &version, &players, &ping]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(" · ")
            }
        };
        let playable = matches!(&last, Some(Ok(p))
            if p.status.protocol == PROTOCOL_VERSION && p.status.state == GameState::Running);
        let name = match &last {
            Some(Ok(p)) if row.kind != Kind::Saved && !p.status.name.is_empty() => p.status.name.clone(),
            _ => row.name.clone(),
        };
        let mut text = RichText::new(&name).size(16.0);
        if picked {
            text = text.color(theme::ACCENT);
        } else if !playable {
            text = text.color(theme::DISABLED);
        }
        let mut button = egui::Button::new(text).min_size(Vec2::new(ui.available_width().min(360.0), 40.0));
        if picked {
            button = button
                .fill(theme::SELECTED)
                .stroke(egui::Stroke::new(1.0, theme::ACCENT));
        }
        let both = |ui: &mut egui::Ui| {
            if ui.add(button).clicked() {
                self.picked = Some(row.address.clone());
            }
            ui.label(theme::muted(line));
        };
        if phone {
            ui.vertical(both);
        } else {
            ui.horizontal(both);
        }
    }

    /// The picked server: what it runs, who to join as, and Join.
    fn pane(&mut self, ui: &mut egui::Ui, shared: &Shared, row: &Row) -> Nav {
        self.fill(shared, &row.address);
        let last = self.probes.get(&row.address).and_then(|p| p.last.clone());
        let name = match &last {
            Some(Ok(p)) if !p.status.name.is_empty() => p.status.name.clone(),
            _ => row.name.clone(),
        };
        ui.label(theme::heading(&name, 24.0));
        ui.label(theme::muted(&row.address));
        match shared.pins.get(&row.address) {
            Some(print) => ui.label(theme::muted(format!(
                "Certificate {}",
                wanderdelve_protocol::tls::short(&print)
            ))),
            None => ui.label(theme::muted("Not met yet: the app will trust it the first time.")),
        };
        // A phone's buttons are never too small for a finger.
        let small = |text: &str| {
            let button = egui::Button::new(text);
            if shared.phone { button } else { button.small() }
        };
        ui.horizontal(|ui| match row.kind {
            Kind::Saved => {
                if ui.add(small("Forget")).clicked() {
                    self.forget(shared, &row.address);
                }
            }
            _ => {
                if ui.add(small("Save")).clicked() {
                    self.save(
                        shared,
                        Saved {
                            name: name.clone(),
                            address: row.address.clone(),
                        },
                    );
                }
            }
        });
        let downloads = matches!(&last, Some(Ok(p)) if !p.complete() && p.status.downloads);
        let probed = match last {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::muted("Asking the server…"));
                });
                return Nav::Stay;
            }
            Some(Err(err)) => {
                ui.label(theme::muted(format!("It can't be reached: {err}")));
                return Nav::Stay;
            }
            Some(Ok(probed)) => probed,
        };
        if !probed.status.message.is_empty() {
            ui.label(&probed.status.message);
        }
        ui.add_space(8.0);
        let world = &probed.status.world;
        ui.label(theme::section("World"));
        ui.horizontal(|ui| {
            ui.label(&world.name);
            if !world.version.is_empty() {
                ui.label(theme::muted(&world.version));
            }
        });
        let packages = probed.status.packages.len();
        let link = match packages {
            1 => "1 package".to_string(),
            n => format!("{n} packages"),
        };
        if packages > 0 && ui.link(link).clicked() {
            return Nav::open(PackagesScreen::new(&name, &probed.status.packages, &probed.have));
        }

        if !probed.status.world.release {
            ui.label(theme::muted(
                "It runs a World from its source folder, which it doesn't hand out. Only a Game's server can be joined.",
            ));
        } else if downloads {
            self.download(ui, shared, &row.address, &probed);
        }

        ui.add_space(12.0);
        let label = ui.label(theme::muted("Name"));
        let named = ui
            .add(
                egui::TextEdit::singleline(&mut self.name)
                    .id_salt("join name")
                    .desired_width(280.0),
            )
            .labelled_by(label.id);
        into_sight(&named);
        let mode = probed.status.login;
        {
            let label = ui.label(theme::muted(match mode {
                Mode::Invite => "Password, or your invite's code the first time",
                Mode::Trusted => "Password, if you've set one, or to keep your name yours",
                Mode::Open => "Password",
            }));
            let field = ui
                .add(
                    egui::TextEdit::singleline(&mut self.password)
                        .id_salt("join password")
                        .password(true)
                        .desired_width(280.0),
                )
                .labelled_by(label.id);
            into_sight(&field);
        }
        if mode == Mode::Open {
            let label = ui.label(theme::muted("The server's password, the first time"));
            let field = ui
                .add(
                    egui::TextEdit::singleline(&mut self.shared_password)
                        .id_salt("join shared password")
                        .password(true)
                        .desired_width(280.0),
                )
                .labelled_by(label.id);
            into_sight(&field);
        }
        let logs_in = mode != Mode::Trusted || !self.password.is_empty();
        if logs_in {
            ui.checkbox(
                &mut self.remember,
                if shared.phone {
                    "Remember me on this phone"
                } else {
                    "Remember me on this computer"
                },
            );
        }
        if shared.phone {
            return Nav::Stay; // Join's under the pane
        }
        ui.add_space(12.0);
        self.join(ui, row)
    }

    /// The Join button for the server in `row`, once it's answered, or why it can't be joined.
    fn join(&mut self, ui: &mut egui::Ui, row: &Row) -> Nav {
        let Some(Ok(probed)) = self.probes.get(&row.address).and_then(|p| p.last.clone()) else {
            return Nav::Stay;
        };
        let name = match probed.status.name.is_empty() {
            true => row.name.clone(),
            false => probed.status.name.clone(),
        };
        let mode = probed.status.login;
        let logs_in = mode != Mode::Trusted || !self.password.is_empty();
        let stopped = format!("Its Game is {}, so no one can join.", probed.status.state.word());
        let versions = other_version(&probed.status.version, probed.status.protocol);
        let lacking = lacking(&probed.missing().0, probed.status.downloads);
        let why_not = if let Some(versions) = &versions {
            Some(versions.as_str())
        } else if probed.status.state != GameState::Running {
            Some(stopped.as_str())
        } else if !probed.complete() {
            Some(lacking.as_str())
        } else if self.name.trim().is_empty() {
            Some("Say who you are.")
        } else if mode != Mode::Trusted && self.password.is_empty() {
            Some("Give your password.")
        } else {
            None
        };
        let join = theme::primary_button(ui, "Join", why_not.is_none());
        if let Some(why) = why_not {
            join.on_disabled_hover_text(why);
            ui.label(theme::muted(why));
            return Nav::Stay;
        }
        if !join.clicked() {
            return Nav::Stay;
        }
        let player = self.name.trim().to_string();
        Nav::open(ServerScreen::new(Joined {
            addr: row.address.clone(),
            server: name,
            world_id: probed.world.clone().unwrap_or_default(),
            world: probed.status.world.name.clone(),
            remember: self.remember,
            logs_in: logs_in.then(|| Credentials {
                name: player.clone(),
                password: self.password.clone(),
                shared: self.shared_password.clone(),
            }),
            player,
        }))
    }
}

/// Scrolls to a `field` as you start typing in it, as Tab can go to one that's out of sight.
fn into_sight(field: &egui::Response) {
    if field.gained_focus() {
        field.scroll_to_me(None);
    }
}

/// What to tell a player who hasn't got everything a server runs. Where the server offers
/// downloads, Join offers them. Where it doesn't, its host has to share them, so each is named
/// with its version: the very copies the server has, since an upgraded package gets a new hash.
pub(crate) fn lacking(missing: &[Package], downloads: bool) -> String {
    if downloads || missing.is_empty() {
        return "You don't have everything it runs.".to_string();
    }
    let named: Vec<String> = missing
        .iter()
        .map(|p| match p.version.is_empty() {
            true => p.name.clone(),
            false => format!("{} {}", p.name, p.version),
        })
        .collect();
    let list = match named.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    };
    format!(
        "You don't have {list}, and this server doesn't offer downloads: ask its host for {}.",
        if missing.len() == 1 { "it" } else { "them" }
    )
}

/// What to tell a player of a server on another protocol than this app's: both versions, and
/// which side needs updating. None when they speak the same one.
pub(crate) fn other_version(version: &str, protocol: u32) -> Option<String> {
    let advice = match protocol.cmp(&PROTOCOL_VERSION) {
        std::cmp::Ordering::Equal => return None,
        std::cmp::Ordering::Greater => "It's newer: update the app to join.",
        std::cmp::Ordering::Less => "It's older: its host needs to update it.",
    };
    Some(format!(
        "It runs version {version} (protocol {protocol}), and this app is version {} (protocol {PROTOCOL_VERSION}). {advice}",
        env!("CARGO_PKG_VERSION")
    ))
}
