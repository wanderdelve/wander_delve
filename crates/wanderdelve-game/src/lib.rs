//! A Game: a World and the packages it's made from, with its save, in a folder of its own.
//!
//! The folder is laid out the same on a player's machine and on a server: `games/<name>/` beside
//! `packages/`, holding `game.toml` (what people may edit by hand: its name, its World, and every
//! package it's made from, pinned by version and the release zip's full hash) and `save.sqlite`.
//! The packages are release zips in the packages folder, each named `<slug>-<version>-<hash8>.zip`,
//! and each is checked against its full hash before it's used, so a Game always plays the packages
//! it was made with.

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub mod bundled;
pub mod installed;

use serde::{Deserialize, Serialize};
use wanderdelve_source::manifest::{Kind, Manifest, Version};
use wanderdelve_source::release::hash_of;
use wanderdelve_source::{PackageSet, files::Folder};
use wanderdelve_world::World;

/// A Game's settings file, in its folder.
pub const GAME_FILE: &str = "game.toml";
/// A Game's save file, in its folder.
pub const SAVE_FILE: &str = "save.sqlite";
/// The file a running Game holds locked, in its folder.
pub const LOCK_FILE: &str = "game.lock";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    #[error("{0}: {1}")]
    Toml(String, String),
    #[error("{0}")]
    Package(#[from] wanderdelve_source::Error),
    #[error("{0}")]
    World(#[from] wanderdelve_world::Error),
    #[error("the Game needs {0}, which isn't in {1}")]
    Missing(String, String),
    #[error("{0} isn't the package the Game was made with: its hash is {1}")]
    Changed(String, String),
    #[error("{0}")]
    Invalid(String),
    #[error("the Game {0} is running")]
    Running(String),
}

/// A Game's lock, held while it runs; let go when dropped.
#[derive(Debug)]
pub struct Running {
    _file: std::fs::File,
}

pub type Result<T> = std::result::Result<T, Error>;

/// What `game.toml` holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameFile {
    pub name: String,
    /// Its World package's slug.
    pub world: String,
    /// Every package it's made from, its World among them.
    #[serde(default)]
    pub packages: Vec<Pin>,
}

/// A package a Game is made from: exactly this release.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub slug: String,
    pub version: Version,
    /// The release zip's SHA-256, in hex.
    pub hash: String,
}

impl Pin {
    /// The name its release is installed by.
    pub fn file_name(&self) -> String {
        format!(
            "{}-{}-{}.zip",
            self.slug,
            self.version,
            self.hash.get(..8).unwrap_or(&self.hash)
        )
    }
}

/// A Game, in its folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub folder: PathBuf,
    pub file: GameFile,
}

impl Game {
    /// The Game in folder `folder`.
    pub fn read(folder: &Path) -> Result<Game> {
        let path = folder.join(GAME_FILE);
        let text = std::fs::read_to_string(&path).map_err(|e| Error::Io(path.display().to_string(), e))?;
        let file: GameFile =
            toml::from_str(&text).map_err(|e| Error::Toml(path.display().to_string(), e.to_string()))?;
        if !file.packages.iter().any(|p| p.slug == file.world) {
            return Err(Error::Invalid(format!(
                "{}: its World {} isn't among its packages",
                path.display(),
                file.world
            )));
        }
        Ok(Game {
            folder: folder.to_path_buf(),
            file,
        })
    }

    /// Writes its `game.toml`, making its folder.
    pub fn write(&self) -> Result<()> {
        let shown = self.folder.display().to_string();
        std::fs::create_dir_all(&self.folder).map_err(|e| Error::Io(shown.clone(), e))?;
        let text =
            toml::to_string_pretty(&self.file).map_err(|e| Error::Toml(shown.clone(), e.to_string()))?;
        std::fs::write(self.folder.join(GAME_FILE), text).map_err(|e| Error::Io(shown, e))
    }

    /// Its save file.
    /// Locks the Game as running, for as long as the lock's kept: refused if it's running
    /// already, here or in another process.
    pub fn lock(&self) -> Result<Running> {
        let path = self.folder.join(LOCK_FILE);
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| Error::Io(path.display().to_string(), e))?;
        match file.try_lock() {
            Ok(()) => Ok(Running { _file: file }),
            Err(std::fs::TryLockError::WouldBlock) => Err(Error::Running(self.file.name.clone())),
            Err(std::fs::TryLockError::Error(e)) => Err(Error::Io(path.display().to_string(), e)),
        }
    }

    /// Whether the Game's running, here or in another process.
    pub fn is_running(&self) -> bool {
        matches!(self.lock(), Err(Error::Running(_)))
    }

    pub fn save(&self) -> PathBuf {
        self.folder.join(SAVE_FILE)
    }

    /// Where its packages are when nobody says: the `packages/` beside `games/`, two folders up.
    pub fn default_packages(&self) -> PathBuf {
        self.folder.join("..").join("..").join("packages")
    }

    /// Its packages' release zips in folder `packages`, each checked against its hash.
    pub fn releases(&self, packages: &Path) -> Result<Vec<PathBuf>> {
        let mut out = Vec::new();
        for pin in &self.file.packages {
            let path = packages.join(pin.file_name());
            if !path.is_file() {
                return Err(Error::Missing(pin.file_name(), packages.display().to_string()));
            }
            let hash = hash_of(&path)?;
            if hash != pin.hash {
                return Err(Error::Changed(path.display().to_string(), hash));
            }
            out.push(path);
        }
        Ok(out)
    }

    /// Each package it pins, and whether its release is in folder `packages`, by name: its
    /// hash is checked as it loads.
    pub fn installed(&self, packages: &Path) -> Vec<(Pin, bool)> {
        self.file
            .packages
            .iter()
            .map(|pin| (pin.clone(), packages.join(pin.file_name()).is_file()))
            .collect()
    }

    /// Installs into `packages` a release supplied for one of its packages that's missing,
    /// refusing one it doesn't pin: where it went.
    pub fn supply(&self, packages: &installed::Packages, bytes: &[u8]) -> Result<PathBuf> {
        let hash = wanderdelve_source::release::hash_of_bytes(bytes);
        let Some(pin) = self.file.packages.iter().find(|p| p.hash == hash) else {
            return Err(Error::Invalid(format!(
                "that zip isn't one of the packages {} is made from",
                self.file.name
            )));
        };
        let path = packages.install(bytes, Some(&pin.hash))?;
        Ok(path)
    }

    /// Its World, made from its packages in folder `packages`. It reads the whole world, so it's
    /// slow.
    pub fn load(&self, packages: &Path) -> Result<World> {
        let set = PackageSet::open(&self.releases(packages)?)?;
        Ok(World::read_package(Arc::new(set), &self.file.world)?)
    }

    /// A new Game named `name` in folder `folder`, of the World in release zip `world`: pinned to
    /// it and to the newest release in `packages` of each package it needs. Nothing's written.
    pub fn of_world(folder: &Path, name: &str, world: &Path, packages: &Path) -> Result<Game> {
        let manifest = Manifest::read(&Folder::open(world)?)?;
        if manifest.kind != Kind::World {
            return Err(Error::Invalid(format!("{} isn't a World", world.display())));
        }
        let mut pins = vec![pin_of(&manifest, world)?];
        let installed = installed(packages)?;
        let mut todo = manifest.dependencies.clone();
        while let Some(need) = todo.pop() {
            if pins.iter().any(|p| p.slug == need.slug) {
                continue;
            }
            let mut fits: Vec<&(Manifest, PathBuf)> = installed
                .iter()
                .filter(|(m, _)| m.slug == need.slug && need.version.is_none_or(|least| m.version >= least))
                .collect();
            fits.sort_by_key(|f| f.0.version);
            let mut found = None;
            for (m, path) in fits.into_iter().rev() {
                let pin = pin_of(m, path)?;
                if need.hash.as_ref().is_none_or(|h| *h == pin.hash) {
                    found = Some((m, pin));
                    break;
                }
            }
            let Some((m, pin)) = found else {
                return Err(Error::Missing(need.slug.clone(), packages.display().to_string()));
            };
            todo.extend(m.dependencies.iter().cloned());
            pins.push(pin);
        }
        pins.sort_by(|a, b| a.slug.cmp(&b.slug));
        Ok(Game {
            folder: folder.to_path_buf(),
            file: GameFile {
                name: name.to_string(),
                world: manifest.slug,
                packages: pins,
            },
        })
    }
}

fn pin_of(manifest: &Manifest, path: &Path) -> Result<Pin> {
    Ok(Pin {
        slug: manifest.slug.clone(),
        version: manifest.version,
        hash: hash_of(path)?,
    })
}

/// The release zips in folder `packages`, with their manifests; those that don't read are left
/// out.
fn installed(packages: &Path) -> Result<Vec<(Manifest, PathBuf)>> {
    let Ok(dir) = std::fs::read_dir(packages) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for entry in dir.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "zip") {
            continue;
        }
        if let Ok(m) = Folder::open(&path).and_then(|f| Manifest::read(&f)) {
            out.push((m, path));
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(out)
}

/// A folder in `games` for a new Game called `name`: its name in lowercase letters, digits and
/// `-`, with `-2`, `-3` and so on after it where that's taken.
pub fn free_folder(games: &Path, name: &str) -> PathBuf {
    let mut base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    while base.contains("--") {
        base = base.replace("--", "-");
    }
    let base = base.trim_matches('-');
    let base = if base.is_empty() { "game" } else { base };
    let mut folder = games.join(base);
    let mut n = 2;
    while folder.exists() {
        folder = games.join(format!("{base}-{n}"));
        n += 1;
    }
    folder
}
