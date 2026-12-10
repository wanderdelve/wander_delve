//! What the screen tests share: an app in a test window, and ways to drive it.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};

use crate::{App, Folders, Options, Shared};

/// The test window's size, a laptop's.
const SIZE: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// The app in a test window, in the game's look.
pub fn harness(app: App) -> Harness<'static, App> {
    harness_from(Harness::builder(), app)
}

/// The app in a test window `builder` makes, such as one drawn on the GPU.
pub fn harness_from(builder: HarnessBuilder<App>, app: App) -> Harness<'static, App> {
    builder.with_size(SIZE).build_ui_state(
        |ui, app: &mut App| {
            crate::theme::install(ui.ctx());
            app.ui(ui);
        },
        app,
    )
}

/// What the screens share, with the files in a folder that's thrown away.
pub fn fresh() -> (tempfile::TempDir, Shared) {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders::at(dir.path());
    folders.create().unwrap();
    let mut shared = Shared::new(folders, Options::default());
    shared.find_lan = false;
    shared.lan_port = 0;
    (dir, shared)
}

/// What the screens share, for tests that never touch a file.
pub fn fileless() -> Shared {
    let mut shared = Shared::new(Folders::at("unused"), Options::default());
    shared.pins = Arc::new(crate::pins::Pins::default());
    shared.find_lan = false;
    shared.lan_port = 0;
    shared
}

/// Clicks what's labelled `label`, and runs till the screen's still. A repaint asked for from
/// another thread, as a screen's loading finishes, can keep it moving a few frames longer than
/// one run allows, so it gets a second.
pub fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    if harness.try_run().is_err() {
        harness.run();
    }
}

/// Whether what's labelled `label` is greyed out.
pub fn disabled(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

/// The longest a test waits on a server or another thread. A whole `bin/check` loads the machine
/// enough that a server just started can take seconds to answer; a wait ends as soon as what
/// it waits for happens, so only a failing test waits this long.
pub const WAIT: Duration = Duration::from_secs(15);

/// Runs frames until `label` shows, as work on other threads finishes.
pub fn wait_for(harness: &mut Harness<'_, App>, label: &str) {
    wait_until(harness, label, "showed", |h| h.query_by_label(label).is_some());
}

/// Runs frames until `label` shows and can be used.
pub fn wait_for_enabled(harness: &mut Harness<'_, App>, label: &str) {
    wait_until(harness, label, "was enabled", |h| {
        h.query_by_label(label)
            .is_some_and(|node| !node.accesskit_node().is_disabled())
    });
}

/// Runs frames until the button labelled `label` shows and can be used, for a label that shows
/// elsewhere too, as a screen's title.
pub fn wait_for_enabled_button(harness: &mut Harness<'_, App>, label: &str) {
    wait_until(harness, label, "was enabled", |h| {
        h.query_by_role_and_label(egui::accesskit::Role::Button, label)
            .is_some_and(|node| !node.accesskit_node().is_disabled())
    });
}

/// Runs frames until something whose label holds `text` shows.
pub fn wait_until_shows(harness: &mut Harness<'_, App>, text: &str) {
    wait_until(harness, text, "showed", |h| {
        h.query_by_label_contains(text).is_some()
    });
}

fn wait_until(
    harness: &mut Harness<'_, App>,
    label: &str,
    what: &str,
    done: impl Fn(&Harness<'_, App>) -> bool,
) {
    let start = Instant::now();
    while !done(harness) {
        assert!(start.elapsed() < WAIT, "{label:?} never {what}");
        std::thread::sleep(Duration::from_millis(5));
        // A frame at a time: the work it waits for asks for frames of its own as it ends.
        harness.step();
    }
}

/// A real game server on a thread of its own, with Ada and Bob, humans of no class, and the
/// player Nev, who has a human of no class too.
pub struct Server {
    pub addr: String,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
    _dir: tempfile::TempDir,
}

impl Server {
    /// The server on a world of sea, named Test server.
    pub fn at_sea() -> Server {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("world.json"),
            r#"{"version": 2, "continents": [{"key": "main"}],
                "origins": [{"origin": "stock/human", "spawns": [{"continent": "main", "at": [10, 20]}]}]}"#,
        )
        .unwrap();
        let world = dir.path().to_owned();
        Server::running(&world, dir)
    }

    /// The server on the world at `world`, a folder or zip.
    pub fn on(world: &Path) -> Server {
        Server::running(world, tempfile::tempdir().unwrap())
    }

    /// The server on the world at `world`, open to newcomers who give its password, letmein.
    pub fn open_on(world: &Path) -> Server {
        let dir = tempfile::tempdir().unwrap();
        let saves = wanderdelve_saves::Saves::open(dir.path().join("saves.sqlite")).unwrap();
        wanderdelve_server::auth::set_mode(&saves, wanderdelve_protocol::login::Mode::Open, Some("letmein"))
            .unwrap();
        Server::running(world, dir)
    }

    /// The server on a Game of the World release at `world`, handing out it and the other
    /// releases `others` as its packages.
    pub fn of_releases(world: &Path, others: &[&Path]) -> Server {
        let served = |path: &Path| {
            let manifest =
                wanderdelve_source::Manifest::read(&wanderdelve_source::files::Folder::open(path).unwrap())
                    .unwrap();
            wanderdelve_server::status::Served {
                name: manifest.slug,
                hash: wanderdelve_source::release::hash_of(path).unwrap(),
                size: std::fs::metadata(path).unwrap().len(),
                path: path.to_owned(),
            }
        };
        let mut packages = vec![served(world)];
        packages.extend(others.iter().map(|p| served(p)));
        Server::running_with(world, tempfile::tempdir().unwrap(), packages)
    }

    fn running(world: &Path, dir: tempfile::TempDir) -> Server {
        Server::running_with(world, dir, Vec::new())
    }

    fn running_with(
        world: &Path,
        dir: tempfile::TempDir,
        packages: Vec<wanderdelve_server::status::Served>,
    ) -> Server {
        let saves = wanderdelve_saves::Saves::open(dir.path().join("saves.sqlite")).unwrap();
        for (id, name) in [(1, "Ada"), (2, "Bob")] {
            saves
                .import_character(&wanderdelve_protocol::rails::Character {
                    id,
                    name: name.into(),
                    origin: Some("stock/human".into()),
                    ..Default::default()
                })
                .unwrap();
        }
        saves
            .create_character(&wanderdelve_protocol::create::NewCharacter {
                player: "Nev".into(),
                origin: "stock/human".into(),
                ..Default::default()
            })
            .unwrap();
        let world = Arc::new(wanderdelve_world::World::open(world).unwrap());
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let (addr_tx, addr_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                addr_tx.send(listener.local_addr().unwrap()).unwrap();
                let config = wanderdelve_server::tls::identity(&saves)
                    .unwrap()
                    .server_config()
                    .unwrap();
                let listener = wanderdelve_server::tls::TlsListener::new(listener, config).unwrap();
                let mut about = wanderdelve_server::status::About::of(&world, "saves");
                about.name = "Test server".into();
                if let Some(world) = packages.first() {
                    about.world_hash = world.hash.clone();
                }
                about.packages = packages;
                let state =
                    wanderdelve_server::AppState::start_about(world, saves, &Default::default(), about);
                wanderdelve_server::serve(listener, state, async {
                    let _ = stopped.await;
                })
                .await
                .unwrap();
            });
        });
        Server {
            addr: addr_rx.recv().unwrap().to_string(),
            stop: Some(stop),
            thread: Some(thread),
            _dir: dir,
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
