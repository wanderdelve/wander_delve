//! A stopped remote Game's Packages tab (plans/upload-packages-79.md): what it pins and has, and
//! Upload for each missing package this app has installed, found by its hash. A missing package
//! the app hasn't got can't be sent from here.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use egui::RichText;
use wanderdelve_server::admin::GameShown;

use crate::loading::{Fetched, Loading};
use crate::remote_admin::Remote;
use crate::theme;

/// The Game's packages as it said them, and where this app has each it's missing, by hash.
#[derive(Debug, Clone)]
struct Seen {
    game: GameShown,
    here: HashMap<String, PathBuf>,
}

/// A release being sent: its package, how many bytes it has and how many have gone.
struct Upload {
    slug: String,
    size: u64,
    sent: Arc<AtomicU64>,
    done: Loading<Result<(), String>>,
}

/// The tab's state.
#[derive(Default)]
pub struct PackagesTab {
    seen: Fetched<Result<Seen, String>>,
    upload: Option<Upload>,
    problem: Option<String>,
}

impl PackagesTab {
    /// Reads the Game's packages again when next drawn.
    pub fn forget(&mut self) {
        self.seen.forget();
        self.upload = None;
        self.problem = None;
    }

    /// Draws the tab for `remote`, finding the releases it's missing in packages folder `packages`.
    pub fn ui(&mut self, ui: &mut egui::Ui, remote: &Remote, packages: PathBuf) {
        if let Some(done) = self.upload.as_ref().and_then(|u| u.done.take()) {
            self.upload = None;
            self.problem = done.err();
            self.seen.forget();
        }
        let reading = remote.clone();
        let seen = match self.seen.get(ui.ctx(), move || seen(&reading, packages)) {
            None => {
                ui.label(theme::muted("Reading…"));
                return;
            }
            Some(Err(why)) => {
                ui.label(theme::muted(format!("Its packages don't read: {why}")));
                return;
            }
            Some(Ok(seen)) => seen.clone(),
        };
        let game = &seen.game;
        ui.label(theme::section("Packages"));
        for (pin, have) in &game.packages {
            ui.horizontal(|ui| {
                if pin.slug == game.world {
                    ui.label(format!("World {} {}", pin.slug, pin.version));
                    if let Some(newer) = &game.newer_world {
                        ui.label(RichText::new(format!("{newer} is installed")).color(theme::ACCENT));
                    }
                } else {
                    ui.label(format!("{} {}", pin.slug, pin.version));
                }
                if *have {
                    ui.label(theme::muted("installed"));
                    return;
                }
                ui.label(theme::muted("missing"));
                let Some(path) = seen.here.get(&pin.hash) else {
                    ui.label(theme::muted("This app hasn't got it to send."));
                    return;
                };
                if let Some(upload) = self.upload.as_ref().filter(|u| u.slug == pin.slug) {
                    let sent = upload.sent.load(Ordering::Relaxed);
                    let fraction = sent as f32 / upload.size.max(1) as f32;
                    ui.add(
                        egui::ProgressBar::new(fraction.min(1.0))
                            .desired_width(200.0)
                            .text(format!("Uploading… {}", crate::manage::megabytes(sent))),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                    return;
                }
                let idle = self.upload.is_none();
                if ui.add_enabled(idle, egui::Button::new("Upload")).clicked() {
                    self.problem = None;
                    self.upload = Some(upload(ui.ctx(), remote, &pin.slug, path.clone()));
                }
            });
        }
        if let Some(problem) = &self.problem {
            ui.add_space(8.0);
            ui.label(theme::muted(problem));
        }
    }
}

/// The Game's packages, and where packages folder `packages` has each it's missing.
fn seen(remote: &Remote, packages: PathBuf) -> Result<Seen, String> {
    let game = remote.game()?;
    let installed = wanderdelve_game::installed::Packages::new(packages);
    let here = game
        .packages
        .iter()
        .filter(|(_, have)| !have)
        .filter_map(|(pin, _)| Some((pin.hash.clone(), installed.by_hash(&pin.hash)?.path)))
        .collect();
    Ok(Seen { game, here })
}

/// Starts sending the release at `path`, package `slug`'s, to `remote`.
fn upload(ctx: &egui::Context, remote: &Remote, slug: &str, path: PathBuf) -> Upload {
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let sent = Arc::new(AtomicU64::new(0));
    let (remote, counting) = (remote.clone(), sent.clone());
    let done = Loading::start(ctx, move || {
        let zip = std::fs::read(&path).map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
        remote.supply(&zip, &|n| counting.store(n, Ordering::Relaxed))
    });
    Upload {
        slug: slug.to_string(),
        size,
        sent,
        done,
    }
}
