//! Getting Worlds that are published for anyone (`wanderdelve_game::index`): the index of them,
//! and downloading one with the packages it needs. Each release is checked by its hash as it's
//! installed. A download that's cut off keeps what came, and carries on from there the next time.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use wanderdelve_game::Game;
use wanderdelve_game::index::{Index, Published};
use wanderdelve_game::installed::{Packages, read_games};

use crate::Folders;
use crate::loading::Loading;

/// Where the index of published packages is.
pub const PUBLISHED: &str = "https://wanderdelve.net/packages/index.json";

/// How long to wait on the network before giving up.
const PATIENCE: Duration = Duration::from_secs(20);

/// The most an index may hold.
const MAX_INDEX: u64 = 16 << 20;

/// The folder in the app's that downloads go in till they're installed.
const DOWNLOADS: &str = "downloads";

/// A World being got, with what it needs.
#[derive(Debug)]
pub struct Getting {
    /// Its package's slug, and its name.
    pub slug: String,
    pub name: String,
    /// How many bytes there are to download, and how many are here.
    pub size: u64,
    got: Arc<AtomicU64>,
    done: Loading<Result<(), String>>,
    /// How it ended, once it has.
    pub ended: Option<Result<(), String>>,
}

impl Getting {
    /// Starts getting `world`, with what it needs, from the `index` that was at `address`.
    pub fn start(
        ctx: &egui::Context,
        folders: &Folders,
        index: &Index,
        address: &str,
        world: &Published,
    ) -> Getting {
        let parts = missing(index, world, &Packages::new(folders.packages()));
        let got = Arc::new(AtomicU64::new(0));
        let (folders, address, world_, counter) =
            (folders.clone(), address.to_owned(), world.clone(), got.clone());
        let size = parts.iter().map(|p| p.size).sum();
        Getting {
            slug: world.manifest.slug.clone(),
            name: world.manifest.name.clone(),
            size,
            got,
            done: Loading::start(ctx, move || get(&folders, &address, &parts, &world_, &counter)),
            ended: None,
        }
    }

    /// Takes in how it ended, if it has since last asked: whether it did.
    pub fn take(&mut self) -> bool {
        let done = self.done.take();
        let ended = done.is_some();
        if ended {
            self.ended = done;
        }
        ended
    }

    /// How many bytes are here so far.
    pub fn got(&self) -> u64 {
        self.got.load(Ordering::Relaxed)
    }
}

/// The releases to download to play `world`: it and what it needs, less what's in `packages`.
pub fn missing(index: &Index, world: &Published, packages: &Packages) -> Vec<Published> {
    index
        .parts_of(world)
        .into_iter()
        .filter(|p| !packages.dir().join(p.file_name()).is_file())
        .cloned()
        .collect()
}

fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(wanderdelve_server::tls::provider())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_resolve(Some(PATIENCE))
        .timeout_connect(Some(PATIENCE))
        .timeout_recv_response(Some(PATIENCE))
        .timeout_per_read(Some(PATIENCE))
        .build()
        .into()
}

/// The index at `address`.
pub fn index(address: &str) -> Result<Index, String> {
    let mut reply = agent().get(address).call().map_err(|e| e.to_string())?;
    let bytes = reply
        .body_mut()
        .with_config()
        .limit(MAX_INDEX)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    Index::read(&bytes).map_err(|e| format!("what's at {address} doesn't read: {e}"))
}

/// Downloads and installs `parts`, published by the index at `address`, then makes `world` a first
/// Game if it has none. `got` counts the bytes.
fn get(
    folders: &Folders,
    address: &str,
    parts: &[Published],
    world: &Published,
    got: &AtomicU64,
) -> Result<(), String> {
    let packages = Packages::new(folders.packages());
    let downloads = folders.root().join(DOWNLOADS);
    std::fs::create_dir_all(&downloads).map_err(|e| format!("couldn't make {}: {e}", downloads.display()))?;
    let agent = agent();
    let mut before = 0;
    for part in parts {
        let name = format!("{} {}", part.manifest.name, part.manifest.version);
        let file = downloads.join(format!("{}.part", part.hash));
        download(&agent, &part.address(address), part.size, &file, &|n| {
            got.store(before + n, Ordering::Relaxed);
        })
        .map_err(|why| format!("{name}: {why}"))?;
        let bytes = std::fs::read(&file).map_err(|e| format!("{name}: {e}"))?;
        let installed = packages.install(&bytes, Some(&part.hash));
        // Whether it's installed or isn't what it should be, it's no use any more.
        let _ = std::fs::remove_file(&file);
        installed.map_err(|e| format!("{name}: {e}"))?;
        before += part.size;
    }
    // What's left of other downloads goes once there's no carrying one on.
    let _ = std::fs::remove_dir(&downloads);
    let slug = &world.manifest.slug;
    if read_games(&folders.games()).iter().any(|g| &g.file.world == slug) {
        return Ok(());
    }
    let folder = wanderdelve_game::free_folder(&folders.games(), slug);
    let release: PathBuf = packages.dir().join(world.file_name());
    Game::of_world(&folder, &world.manifest.name, &release, packages.dir())
        .and_then(|game| game.write())
        .map_err(|e| e.to_string())
}

/// Downloads what's at `url`, `size` bytes, to `file`, going on from what's there of it already,
/// and telling `got` how many bytes are here. Where the connection's cut off, it goes on again as
/// long as more comes each time.
fn download(agent: &ureq::Agent, url: &str, size: u64, file: &Path, got: &dyn Fn(u64)) -> Result<(), String> {
    let have = || std::fs::metadata(file).map_or(0, |m| m.len());
    let mut most = have();
    got(most.min(size));
    while have() != size {
        let why = fetch(agent, url, size, file, got).err();
        let now = have();
        if now == size {
            break;
        }
        if now > size {
            let _ = std::fs::remove_file(file);
            return Err("it's bigger than it should be".into());
        }
        if now <= most {
            return Err(why.unwrap_or_else(|| "it ended early".into()));
        }
        most = now;
    }
    Ok(())
}

/// Asks once for the rest of what's at `url`, putting it after what's in `file`.
fn fetch(agent: &ureq::Agent, url: &str, size: u64, file: &Path, got: &dyn Fn(u64)) -> Result<(), String> {
    let have = std::fs::metadata(file).map_or(0, |m| m.len());
    let mut ask = agent.get(url);
    if have > 0 {
        ask = ask.header("Range", format!("bytes={have}-"));
    }
    let reply = ask.call().map_err(|e| e.to_string())?;
    // A server that doesn't do parts sends the whole of it again.
    let goes_on = have > 0 && reply.status() == 206;
    let mut at = if goes_on { have } else { 0 };
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(goes_on)
        .truncate(!goes_on)
        .open(file)
        .map_err(|e| format!("couldn't write {}: {e}", file.display()))?;
    // One byte past its size shows it's too big.
    let mut body = reply.into_body().into_reader().take(size + 1 - at);
    let mut piece = vec![0; 64 << 10];
    loop {
        let n = body.read(&mut piece).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        out.write_all(&piece[..n])
            .map_err(|e| format!("couldn't write {}: {e}", file.display()))?;
        at += n as u64;
        got(at.min(size));
    }
}
