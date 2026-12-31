//! What the screen tests share: an app in a test window, and ways to drive it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use wanderdelve_source::Package;
use wanderdelve_source::release::Release;

use crate::{App, Folders, Options, Shared};

/// The test window's size, a laptop's.
pub const SIZE: egui::Vec2 = egui::vec2(1280.0, 800.0);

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

/// An app showing `screen` on a phone held sideways, the Pixel 4a 5G's size.
pub fn on_a_phone(
    builder: HarnessBuilder<App>,
    screen: impl crate::Screen + 'static,
    mut shared: Shared,
) -> Harness<'static, App> {
    shared.phone = true;
    shared.options.interface.phone = true;
    builder.with_size(egui::vec2(851.0, 393.0)).build_ui_state(
        |ui, app: &mut App| {
            crate::theme::install(ui.ctx());
            app.ui(ui);
        },
        App::new(screen, shared),
    )
}

/// What the screens share, for tests that never touch a file.
pub fn fileless() -> Shared {
    let mut shared = Shared::new(Folders::at("unused"), Options::default());
    shared.pins = Arc::new(crate::pins::Pins::default());
    shared.find_lan = false;
    shared.lan_port = 0;
    shared
}

/// The folder the pictures of the screens go in, `target/screens`.
pub fn pictures_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Clicks what's labelled `label`, scrolled to first, and runs till the screen's still.
pub fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).scroll_to_me();
    settle(harness);
    harness.get_by_label(label).click();
    settle(harness);
}

/// Clicks the button labelled `label`, for a label that shows elsewhere too, and runs as `click`
/// does. Waits for it to show first, as it may not while work on another thread ends.
pub fn press(harness: &mut Harness<'_, App>, label: &str) {
    let role = egui::accesskit::Role::Button;
    wait_until(harness, label, "showed", |h| {
        h.query_by_role_and_label(role, label).is_some()
    });
    harness.get_by_role_and_label(role, label).click();
    settle(harness);
}

/// Runs till the screen's still. Work on another thread, as a screen's loading, keeps it moving
/// longer than one run allows, so it gets as many as it needs within `WAIT`.
pub fn settle(harness: &mut Harness<'_, App>) {
    let start = Instant::now();
    while harness.try_run().is_err() {
        assert!(start.elapsed() < WAIT, "the screen never came to rest");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether what's labelled `label` is greyed out.
pub fn disabled(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

/// The longest a test waits on a server or another thread. A whole `bin/check` loads the machine
/// enough that a server just started can take seconds to answer; a wait ends as soon as what
/// it waits for happens, so only a failing test waits this long.
pub const WAIT: Duration = Duration::from_secs(60);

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

/// Runs frames until `done`, which waits on `label` to have done `what`, as a failure says.
pub fn wait_until(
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
    /// The server, to stop its Game.
    pub server: wanderdelve_server::server::Server,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
    _dir: tempfile::TempDir,
}

impl Server {
    /// The server on a World of sea, named Test server.
    pub fn at_sea() -> Server {
        let mut world = wanderdelve_source::testing::bare();
        // Alone, so it hands out one package.
        world.manifest.dependencies.clear();
        wanderdelve_source::testing::set_starts(
            &mut world,
            "stock-gameplay:human",
            &[("main", [10.0, 20.0])],
        );
        Server::of_world(&mut world)
    }

    /// The server on a Game of World `world` (`wanderdelve_source::testing`), handing out its
    /// release and, where it needs any, those of the test package set's other packages.
    pub fn of_world(world: &mut Package) -> Server {
        Server::serving(world, tempfile::tempdir().unwrap())
    }

    /// The same, open to newcomers who give its password, letmein.
    pub fn open_of_world(world: &mut Package) -> Server {
        Server::serving(world, open_saves())
    }

    /// The server on a Game of World `world`, as `of_world` has it, with its saves in `dir`.
    fn serving(world: &mut Package, dir: tempfile::TempDir) -> Server {
        let served = dir.path().join("served");
        let path = world_release(world).write_to(&served).unwrap();
        // Handed out with the packages it needs, and those they need.
        let others: Vec<PathBuf> = needed(&world.manifest.dependencies)
            .iter()
            .map(|r| r.write_to(&served).unwrap())
            .collect();
        let others: Vec<&Path> = others.iter().map(PathBuf::as_path).collect();
        Server::running_releases(&path, &others, dir)
    }

    /// The server on the world at `world`, a folder or zip.
    pub fn on(world: &Path) -> Server {
        Server::running(world, tempfile::tempdir().unwrap())
    }

    /// The server on a Game of the World release at `world`, handing out it and the other
    /// releases `others` as its packages.
    pub fn of_releases(world: &Path, others: &[&Path]) -> Server {
        Server::running_releases(world, others, tempfile::tempdir().unwrap())
    }

    /// The server on a Game of the World release at `world` and the releases `others`, with its
    /// saves in `dir`.
    fn running_releases(world: &Path, others: &[&Path], dir: tempfile::TempDir) -> Server {
        let served = |path: &Path| {
            let manifest =
                wanderdelve_source::Manifest::read(&wanderdelve_source::files::Folder::open(path).unwrap())
                    .unwrap();
            wanderdelve_server::status::Served {
                name: manifest.slug,
                version: manifest.version.to_string(),
                hash: wanderdelve_source::release::hash_of(path).unwrap(),
                size: std::fs::metadata(path).unwrap().len(),
                path: path.to_owned(),
            }
        };
        let mut packages = vec![served(world)];
        packages.extend(others.iter().map(|p| served(p)));
        Server::running_with(world, dir, packages)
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
                    origin: Some("stock-gameplay:human".into()),
                    ..Default::default()
                })
                .unwrap();
        }
        saves
            .create_character(&wanderdelve_protocol::create::NewCharacter {
                player: "Nev".into(),
                origin: "stock-gameplay:human".into(),
                ..Default::default()
            })
            .unwrap();
        // A Game's World is read from the releases it hands out, the packages it needs among them.
        let world = if packages.is_empty() {
            wanderdelve_world::World::open(world).unwrap()
        } else {
            let paths: Vec<PathBuf> = packages.iter().map(|p| p.path.clone()).collect();
            let set = wanderdelve_source::PackageSet::open(&paths).unwrap();
            wanderdelve_world::World::read_package(Arc::new(set), &packages[0].name).unwrap()
        };
        let world = Arc::new(world);
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let (addr_tx, addr_rx) = std::sync::mpsc::channel();
        let (server_tx, server_rx) = std::sync::mpsc::channel();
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
                let server = wanderdelve_server::server::Server::running(state);
                server_tx.send(server.clone()).unwrap();
                wanderdelve_server::serve(listener, server, async {
                    let _ = stopped.await;
                })
                .await
                .unwrap();
            });
        });
        Server {
            addr: addr_rx.recv().unwrap().to_string(),
            server: server_rx.recv().unwrap(),
            stop: Some(stop),
            thread: Some(thread),
            _dir: dir,
        }
    }
}

impl Server {
    /// The server of the Game in `folder`, a data folder's `games/<name>`, its packages in the data
    /// folder's `packages/`, as `serve --game` runs it over TLS: holding the Game's lock while it
    /// runs, starting it again from its folder, and taking its admins' logins. Nev is an admin,
    /// whose password is secret1.
    pub fn of_game(folder: &Path) -> Server {
        wanderdelve_server::manage::make_admin(folder, "Nev", Some("secret1")).unwrap();
        let folder = folder.to_path_buf();
        let start = {
            let folder = folder.clone();
            move || -> Result<(wanderdelve_server::AppState, wanderdelve_game::Running), String> {
                let game = wanderdelve_game::Game::read(&folder).map_err(|e| e.to_string())?;
                let lock = game.lock().map_err(|e| e.to_string())?;
                let world = game.load(&game.default_packages()).map_err(|e| e.to_string())?;
                let saves = wanderdelve_saves::Saves::open(game.save()).map_err(|e| e.to_string())?;
                let about = wanderdelve_server::status::About::of(&world, &game.file.name);
                let state = wanderdelve_server::AppState::start_about(
                    Arc::new(world),
                    saves,
                    &Default::default(),
                    about,
                );
                Ok((state, lock))
            }
        };
        let tls = {
            let game = wanderdelve_game::Game::read(&folder).unwrap();
            let saves = wanderdelve_saves::Saves::open(game.save()).unwrap();
            wanderdelve_server::tls::identity(&saves)
                .unwrap()
                .server_config()
                .unwrap()
        };
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let (addr_tx, addr_rx) = std::sync::mpsc::channel();
        let (server_tx, server_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let addr = listener.local_addr().unwrap();
                addr_tx.send(addr).unwrap();
                let listener = wanderdelve_server::tls::TlsListener::new(listener, tls).unwrap();
                let (state, lock) = start().unwrap();
                let packages = wanderdelve_game::Game::read(&folder).unwrap().default_packages();
                let server = wanderdelve_server::server::Server::of_game(state, lock, Arc::new(start))
                    .in_game(folder, packages)
                    .with_admin_logins()
                    .reached_at(Some(addr.to_string()));
                server_tx.send(server.clone()).unwrap();
                wanderdelve_server::serve(listener, server, async {
                    let _ = stopped.await;
                })
                .await
                .unwrap();
            });
        });
        Server {
            addr: addr_rx.recv().unwrap().to_string(),
            server: server_rx.recv().unwrap(),
            stop: Some(stop),
            thread: Some(thread),
            _dir: tempfile::tempdir().unwrap(),
        }
    }
}

/// A folder for a server's saves, open to newcomers who give its password, letmein.
fn open_saves() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let saves = wanderdelve_saves::Saves::open(dir.path().join("saves.sqlite")).unwrap();
    wanderdelve_server::auth::set_mode(&saves, wanderdelve_protocol::login::Mode::Open, Some("letmein"))
        .unwrap();
    dir
}

/// World `world` (`wanderdelve_source::testing`) built as a release: what it changes laid over
/// the test package set's copy of it, where there's one. It depends on exactly the test set's
/// releases of the packages it needs (`asset_releases`).
pub fn world_release(world: &mut Package) -> Release {
    released(world, asset_releases())
}

/// The test set's releases of the packages `needs` names, and of those they need in turn.
fn needed(needs: &[wanderdelve_source::Dependency]) -> Vec<&'static Release> {
    let mut slugs: Vec<&str> = needs.iter().map(|d| d.slug.as_str()).collect();
    let mut out: Vec<&'static Release> = Vec::new();
    while let Some(slug) = slugs.pop() {
        if out.iter().any(|r| r.manifest.slug == slug) {
            continue;
        }
        if let Some(r) = asset_releases().iter().find(|r| r.manifest.slug == slug) {
            slugs.extend(r.manifest.dependencies.iter().map(|d| d.slug.as_str()));
            out.push(r);
        }
    }
    out
}

/// The test package set's packages other than its Worlds as releases, built once, each depending on exactly the
/// others' releases.
pub fn asset_releases() -> &'static [Release] {
    static BUILT: std::sync::OnceLock<Vec<Release>> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let mut todo: Vec<Package> = wanderdelve_source::testing::others()
            .iter()
            .map(|path| Package::read(path).unwrap())
            .collect();
        let mut built: Vec<Release> = Vec::new();
        while !todo.is_empty() {
            // One whose needs among the set are built.
            let ready = todo
                .iter()
                .position(|p| {
                    p.manifest
                        .dependencies
                        .iter()
                        .all(|need| !todo.iter().any(|t| t.manifest.slug == need.slug))
                })
                .expect("the test set's packages don't need each other round in a circle");
            let mut package = todo.remove(ready);
            built.push(released(&mut package, &built));
        }
        built
    })
}

/// Package `package` of the test package set built as a release, as changed, depending on
/// `releases` where it needs one of them: a World on exactly those.
fn released(package: &mut Package, releases: &[Release]) -> Release {
    let world = package.is_world();
    for need in &mut package.manifest.dependencies {
        if let Some(release) = releases.iter().find(|r| r.manifest.slug == need.slug) {
            need.version = Some(release.manifest.version);
            need.hash = world.then(|| release.hash.clone());
        }
    }
    // Each record stamped the same, so the same World builds the same release whenever it's
    // built, and the server's copy and yours match.
    stamp(&mut package.records);
    for land in package.lands.values_mut() {
        stamp(&mut land.records);
    }
    // Written over a copy of the test set's, as a package read writes only what's changed.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(&package.manifest.slug);
    let own = wanderdelve_source::testing::folder().join(&package.manifest.slug);
    if own.is_dir() {
        copy(&own, &path);
    }
    package.write(&path).unwrap();
    wanderdelve_source::release::build(&path).unwrap()
}

/// Stamps every one of `records` as written by the tests at one moment.
fn stamp(records: &mut wanderdelve_source::Records) {
    let stamp = serde_json::json!({"build": "test", "at": "2026-01-01T00:00:00Z"});
    let serde_json::Value::Object(stamp) = stamp else {
        unreachable!()
    };
    let all: Vec<(String, String)> = records
        .kinds()
        .flat_map(|kind| {
            records
                .of(kind)
                .map(move |(id, _)| (kind.to_string(), id.to_string()))
        })
        .collect();
    for (kind, id) in all {
        records.set_written(&kind, &id, stamp.clone());
    }
}

/// Copies folder `from` and all in it to `to`.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let into = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy(&path, &into);
        } else {
            std::fs::copy(&path, into).unwrap();
        }
    }
}

/// Installs World `world` and the test package set's packages other than its Worlds as releases in folder
/// `packages`, as a server hands them out: the World's release's path there.
pub fn install_releases(packages: &Path, world: &mut Package) -> PathBuf {
    let installed = wanderdelve_game::installed::Packages::new(packages);
    for release in asset_releases() {
        installed.install(&release.bytes, None).unwrap();
    }
    installed.install(&world_release(world).bytes, None).unwrap()
}

/// Installs World `world` and the test package set's packages other than its Worlds in data folder `root`'s
/// `packages/`, and makes a Game called `name` of it in its `games/<folder>`: the Game's folder.
/// Its id among your worlds is `games/<folder>`.
pub fn game_of(root: &Path, folder: &str, name: &str, world: &mut Package) -> PathBuf {
    let packages = wanderdelve_game::packages_dir(root);
    let installed = install_releases(&packages, world);
    let game = wanderdelve_game::games_dir(root).join(folder);
    wanderdelve_game::Game::of_world(&game, name, &installed, &packages)
        .unwrap()
        .write()
        .unwrap();
    game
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

/// A PNG two pixels square.
pub fn tiny_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([200, 150, 60, 255]))
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

/// The release of a package `slug`, built under `dir`: a small World when `world`, else an empty
/// package.
pub fn release_of(dir: &Path, slug: &str, world: bool) -> wanderdelve_source::release::Release {
    use wanderdelve_source::{Manifest, Package};
    let mut package = Package::new(Manifest::new(slug, slug));
    if world {
        let serde_json::Value::Object(settings) = serde_json::json!({"name": "Small world"}) else {
            unreachable!()
        };
        package.records.insert("world", "settings", settings).unwrap();
    }
    let src = dir.join("src").join(slug);
    package.write(&src).unwrap();
    wanderdelve_source::release::build(&src).unwrap()
}

/// A Game called `name` in `root/games/<folder>`, of a World release installed in
/// `root/packages` with a cover.
pub fn game_in(root: &Path, folder: &str, name: &str) -> PathBuf {
    wanderdelve_game::testing::small_game(root, folder, name, Some(&tiny_png()))
}

/// Installs version 0.2 of the small World `game_in` makes Games of, in `root/packages/`.
pub fn newer_small(root: &Path) {
    wanderdelve_game::testing::newer_small(root, "0.2", &[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen that keeps moving for this many frames, as one that's loading does.
    struct Moving(usize);

    impl crate::screen::Screen for Moving {
        fn title(&self) -> &str {
            "Moving"
        }

        fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> crate::screen::Nav {
            if self.0 > 0 {
                self.0 -= 1;
                ui.ctx().request_repaint();
            } else {
                ui.label("Still");
            }
            crate::screen::Nav::Stay
        }
    }

    #[test]
    fn settling_waits_however_many_frames_a_screen_moves_for() {
        let mut harness = harness(App::new(Moving(60), fileless()));
        settle(&mut harness);
        assert!(harness.query_by_label("Still").is_some());
    }
}
