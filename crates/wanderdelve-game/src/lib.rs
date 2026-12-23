//! A Game: a World and the packages it's made from, with its save, in a folder of its own.
//!
//! The folder is laid out the same on a player's machine and on a server: `games/<name>/` beside
//! `packages/`, holding `game.toml` (what people may edit by hand: its name, its World, and every
//! package it's made from, pinned by version and the release zip's full hash) and `save.sqlite`.
//! The packages are release zips in the packages folder, each named `<slug>-<version>-<hash8>.zip`,
//! and each is checked against its full hash before it's used, so a Game always plays the packages
//! it was made with.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub mod bundled;
#[cfg(test)]
mod game_file_tests;
pub mod index;
pub mod installed;
pub mod matching;
#[cfg(test)]
mod matching_tests;
mod pinning;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod upgrading_tests;

use serde::{Deserialize, Serialize};
use wanderdelve_source::manifest::{Manifest, Version};
use wanderdelve_source::release::hash_of;
use wanderdelve_source::{PackageSet, files::Folder};
use wanderdelve_world::World;

pub use wanderdelve_formats::GAME_FORMAT;

/// A Game's settings file, in its folder.
pub const GAME_FILE: &str = "game.toml";
/// A Game's save file, in its folder.
pub const SAVE_FILE: &str = "save.sqlite";
/// The folder in a Game's where its last upgrade kept its game.toml and save as they were.
pub const BEFORE_UPGRADE: &str = "before-upgrade";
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
    #[error("these packages don't fit together: {0}")]
    Unfit(String),
    #[error("{0}")]
    Invalid(String),
    #[error("the Game {0} is running")]
    Running(String),
    #[error("{0} is in an older format: upgrade the Game in Manage to open it")]
    Older(String),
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
    /// The format it's in (`wanderdelve_formats::GAME_FORMAT`); 1 where it says none.
    #[serde(default = "first_format")]
    pub format: u32,
    pub name: String,
    /// Its World package's slug.
    pub world: String,
    /// Every package it's made from, its World among them.
    #[serde(default)]
    pub packages: Vec<Pin>,
}

fn first_format() -> u32 {
    1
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
        wanderdelve_source::release::file_name(&self.slug, self.version, &self.hash)
    }
}

/// A package an upgrade moves: the version it's at, or None for one it brings in, and the one it
/// goes to, or None for one nothing needs now. Both are the same for another build of a version.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub slug: String,
    pub from: Option<Version>,
    pub to: Option<Version>,
}

impl std::fmt::Display for Moved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let slug = &self.slug;
        match (self.from, self.to) {
            (Some(from), Some(to)) if from == to => write!(f, "{slug} {to}, another build"),
            (Some(from), Some(to)) => write!(f, "{slug} {from} to {to}"),
            (None, Some(to)) => write!(f, "{slug} {to}, new"),
            (Some(from), None) => write!(f, "{slug} {from}, no longer needed"),
            (None, None) => write!(f, "{slug}"),
        }
    }
}

/// What a Game would be, upgraded, and what moves, by slug. Nothing's written.
#[derive(Debug, Clone, PartialEq)]
pub struct Upgrade {
    pub game: Game,
    pub moved: Vec<Moved>,
}

/// What upgrading a Game to this app's formats would upgrade. Nothing's written.
#[derive(Debug, Clone, PartialEq)]
pub struct FormatUpgrade {
    /// Its game.toml is in an older format.
    pub game_file: bool,
    /// The releases it's made from that are in an older format.
    pub packages: Vec<installed::Old>,
    /// Its save is from an older server.
    pub save: bool,
}

impl std::fmt::Display for FormatUpgrade {
    /// What's upgraded, as a list: "its game.toml, small 0.1, kit 1.0 and its save".
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut parts: Vec<String> = Vec::new();
        if self.game_file {
            parts.push(format!("its {GAME_FILE}"));
        }
        parts.extend(self.packages.iter().map(|o| format!("{} {}", o.slug, o.version)));
        if self.save {
            parts.push("its save".into());
        }
        match parts.split_last() {
            Some((last, [])) => write!(f, "{last}"),
            Some((last, rest)) => write!(f, "{} and {last}", rest.join(", ")),
            None => Ok(()),
        }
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
        let shown = || path.display().to_string();
        let table: toml::Table = toml::from_str(&text).map_err(|e| Error::Toml(shown(), e.to_string()))?;
        // The format first, so a newer or older file says so rather than failing on a field it
        // changed.
        let format =
            wanderdelve_formats::game_format_of(&table).map_err(|e| Error::Toml(shown(), e.to_string()))?;
        if format > wanderdelve_formats::GAME_FORMAT {
            return Err(Error::Toml(
                shown(),
                format!(
                    "is in format {format}, newer than this app's {}: upgrade the app to open it",
                    wanderdelve_formats::GAME_FORMAT
                ),
            ));
        }
        if format < wanderdelve_formats::GAME_FORMAT {
            return Err(Error::Older(shown()));
        }
        let file: GameFile = table
            .try_into()
            .map_err(|e| Error::Toml(shown(), e.to_string()))?;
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

    /// The Game in folder `folder`, its game.toml upgraded in memory if it's in an older format,
    /// and whether it was. One newer than this app is refused, as `read` refuses it.
    pub fn read_any(folder: &Path) -> Result<(Game, bool)> {
        let path = folder.join(GAME_FILE);
        let shown = || path.display().to_string();
        let text = std::fs::read_to_string(&path).map_err(|e| Error::Io(shown(), e))?;
        let table: toml::Table = toml::from_str(&text).map_err(|e| Error::Toml(shown(), e.to_string()))?;
        let format =
            wanderdelve_formats::game_format_of(&table).map_err(|e| Error::Toml(shown(), e.to_string()))?;
        if format >= wanderdelve_formats::GAME_FORMAT {
            return Ok((Game::read(folder)?, false));
        }
        let table =
            wanderdelve_formats::upgrade_game_file(table).map_err(|e| Error::Toml(shown(), e.to_string()))?;
        let file: GameFile = table
            .try_into()
            .map_err(|e| Error::Toml(shown(), e.to_string()))?;
        Ok((
            Game {
                folder: folder.to_path_buf(),
                file,
            },
            true,
        ))
    }

    /// What upgrading it to this app's formats would upgrade, given whether its game.toml is in
    /// an older one (from `read_any`), or None if it's in this app's already.
    pub fn format_upgrade(
        &self,
        game_file: bool,
        packages: &installed::Packages,
    ) -> Result<Option<FormatUpgrade>> {
        let old: Vec<installed::Old> = self
            .file
            .packages
            .iter()
            .filter_map(|pin| packages.old_with_hash(&pin.hash))
            .collect();
        let save = wanderdelve_saves::Saves::needs_upgrade(self.save())
            .map_err(|e| Error::Invalid(format!("{}: {e}", self.save().display())))?;
        let up = FormatUpgrade {
            game_file,
            packages: old,
            save,
        };
        Ok((up.game_file || up.save || !up.packages.is_empty()).then_some(up))
    }

    /// Writes its `game.toml`, making its folder.
    pub fn write(&self) -> Result<()> {
        let shown = self.folder.display().to_string();
        std::fs::create_dir_all(&self.folder).map_err(|e| Error::Io(shown.clone(), e))?;
        let text =
            toml::to_string_pretty(&self.file).map_err(|e| Error::Toml(shown.clone(), e.to_string()))?;
        // In one step, so one that's interrupted leaves the file as it was.
        let part = self.folder.join(format!(".{GAME_FILE}.part"));
        std::fs::write(&part, text)
            .and_then(|()| std::fs::rename(&part, self.folder.join(GAME_FILE)))
            .map_err(|e| Error::Io(shown, e))
    }

    /// Locks the Game as running, for as long as the lock's kept: refused if it's running
    /// already, here or in another process.
    pub fn lock(&self) -> Result<Running> {
        lock(&self.folder, &self.file.name)
    }

    /// Whether the Game's running, here or in another process.
    pub fn is_running(&self) -> bool {
        matches!(self.lock(), Err(Error::Running(_)))
    }

    /// Its save file.
    pub fn save(&self) -> PathBuf {
        self.folder.join(SAVE_FILE)
    }

    /// The data folder its `games/` is in, two folders up.
    pub fn data_folder(&self) -> PathBuf {
        self.folder.join("..").join("..")
    }

    /// Where its packages are when nobody says: the data folder's `packages/`.
    pub fn default_packages(&self) -> PathBuf {
        packages_dir(&self.data_folder())
    }

    /// Its World's pin, which every Game that reads has.
    pub fn world_pin(&self) -> Option<&Pin> {
        self.file.packages.iter().find(|p| p.slug == self.file.world)
    }

    /// The newest release of its World installed in folder `packages`, if it's a newer version
    /// than the one it's made from, for it to be upgraded to.
    pub fn newer_world(&self, packages: &Path) -> Option<installed::Installed> {
        let pin = self.world_pin()?;
        installed::Packages::new(packages)
            .list()
            .into_iter()
            .rfind(|p| p.manifest.slug == pin.slug && p.manifest.version > pin.version)
    }

    /// The Game moved to the newest release of its World installed in folder `packages`, or its own
    /// where none's newer, and the newest of each package that needs, or None if it has them
    /// already. Refused when they don't fit together, or one isn't installed. It hashes releases,
    /// so it's slow.
    pub fn upgrade(&self, packages: &Path) -> Result<Option<Upgrade>> {
        let newer = self.newer_world(packages).map(|newer| newer.path);
        let world = newer.or_else(|| Some(packages.join(self.world_pin()?.file_name())));
        let world = world
            .filter(|path| path.is_file())
            .ok_or_else(|| Error::Missing(self.file.world.clone(), packages.display().to_string()))?;
        let game = Game::of_world(&self.folder, &self.file.name, &world, packages)?;
        if let Some((pin, _)) = game.pins_installed(packages).iter().find(|(_, have)| !have) {
            return Err(Error::Missing(pin.file_name(), packages.display().to_string()));
        }
        let pin_in = |g: &Game, slug: &str| g.file.packages.iter().find(|p| p.slug == slug).cloned();
        let slugs: BTreeSet<&String> = [self, &game]
            .iter()
            .flat_map(|g| g.file.packages.iter().map(|p| &p.slug))
            .collect();
        let moved: Vec<Moved> = slugs
            .into_iter()
            .map(|slug| (slug, pin_in(self, slug), pin_in(&game, slug)))
            .filter(|(_, from, to)| from != to)
            .map(|(slug, from, to)| Moved {
                slug: slug.clone(),
                from: from.map(|p| p.version),
                to: to.map(|p| p.version),
            })
            .collect();
        Ok((!moved.is_empty()).then_some(Upgrade { game, moved }))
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
    pub fn pins_installed(&self, packages: &Path) -> Vec<(Pin, bool)> {
        self.file
            .packages
            .iter()
            .map(|pin| (pin.clone(), packages.join(pin.file_name()).is_file()))
            .collect()
    }

    /// Installs into `packages` a release supplied for one of its packages that's missing,
    /// refusing one it doesn't pin: where it went.
    /// What it needs in turn is pinned too, and the Game written, where it wasn't yet.
    pub fn supply(&mut self, packages: &installed::Packages, bytes: &[u8]) -> Result<PathBuf> {
        let hash = wanderdelve_source::release::hash_of_bytes(bytes);
        let Some(pin) = self.file.packages.iter().find(|p| p.hash == hash) else {
            return Err(Error::Invalid(format!(
                "that zip isn't one of the packages {} is made from",
                self.file.name
            )));
        };
        let path = packages.install(bytes, Some(&pin.hash))?;
        let supplied = Manifest::read(&Folder::open(&path)?)?;
        let before = self.file.packages.len();
        // What doesn't fit is told when the Game's loaded: it's made already.
        pinning::pin_needs(&mut self.file.packages, &supplied, packages)?;
        if self.file.packages.len() != before {
            self.write()?;
        }
        Ok(path)
    }

    /// Its World, made from its packages in folder `packages`. It reads the whole world, so it's
    /// slow.
    pub fn load(&self, packages: &Path) -> Result<World> {
        let set = PackageSet::open(&self.releases(packages)?)?;
        Ok(World::read_package(Arc::new(set), &self.file.world)?)
    }

    /// A new Game named `name` in folder `folder`, of the World in release zip `world`: pinned to
    /// it and to the newest release in `packages` of each package it needs. Refused when those
    /// don't fit together, since it wouldn't load. Nothing's written.
    pub fn of_world(folder: &Path, name: &str, world: &Path, packages: &Path) -> Result<Game> {
        let manifest = Manifest::read(&Folder::open(world)?)?;
        if !manifest.holds_world() {
            return Err(Error::Invalid(format!("{} isn't a World", world.display())));
        }
        let mut pins = vec![pin_of(&manifest, world)?];
        let installed = installed::Packages::new(packages);
        let unfit = pinning::pin_needs(&mut pins, &manifest, &installed)?;
        if !unfit.is_empty() {
            return Err(Error::Unfit(unfit.join("; ")));
        }
        Ok(Game {
            folder: folder.to_path_buf(),
            file: GameFile {
                format: wanderdelve_formats::GAME_FORMAT,
                name: name.to_string(),
                world: manifest.slug,
                packages: pins,
            },
        })
    }
}

/// Locks the Game in `folder`, called `name`, as [`Game::lock`] does.
fn lock(folder: &Path, name: &str) -> Result<Running> {
    let path = folder.join(LOCK_FILE);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| Error::Io(path.display().to_string(), e))?;
    match file.try_lock() {
        Ok(()) => Ok(Running { _file: file }),
        Err(std::fs::TryLockError::WouldBlock) => Err(Error::Running(name.to_owned())),
        Err(std::fs::TryLockError::Error(e)) => Err(Error::Io(path.display().to_string(), e)),
    }
}

/// Deletes the Game in `folder`, one of those in folder `games`, with its save and all else in its
/// folder. There's no getting it back. Refused while it's running, and for a folder that isn't a
/// Game's. Its packages stay installed. One whose game.toml doesn't read can be deleted too.
pub fn delete(games: &Path, folder: &Path) -> Result<()> {
    if !game_folders(games).iter().any(|game| game == folder) {
        return Err(Error::Invalid(format!(
            "{} isn't a Game in {}",
            folder.display(),
            games.display()
        )));
    }
    let io = |path: &Path, e| Error::Io(path.display().to_string(), e);
    let shown = folder
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let name = Game::read(folder).map_or_else(|_| shown.clone(), |game| game.file.name);
    let running = lock(folder, &name)?;
    // Windows won't move a folder while a file in it is open, which keeps a Game that starts just
    // now safe there instead.
    let _running = (!cfg!(windows)).then_some(running);
    // Out of the list in one step, so one that's interrupted doesn't leave half a Game there.
    let going = games.join(format!(".{shown}.deleting"));
    if going.exists() {
        std::fs::remove_dir_all(&going).map_err(|e| io(&going, e))?;
    }
    std::fs::rename(folder, &going).map_err(|e| io(folder, e))?;
    std::fs::remove_dir_all(&going).map_err(|e| io(&going, e))
}

fn pin_of(manifest: &Manifest, path: &Path) -> Result<Pin> {
    Ok(Pin {
        slug: manifest.slug.clone(),
        version: manifest.version,
        hash: hash_of(path)?,
    })
}

/// The `games/` in data folder `root`.
pub fn games_dir(root: &Path) -> PathBuf {
    root.join("games")
}

/// The `packages/` in data folder `root`.
pub fn packages_dir(root: &Path) -> PathBuf {
    root.join("packages")
}

/// The Game folders in folder `games`, those with a game.toml, in order: whether each reads is
/// for the caller to find out. Those whose names start with a dot are being unpacked or deleted,
/// and aren't Games.
pub fn game_folders(games: &Path) -> Vec<PathBuf> {
    let Ok(dir) = std::fs::read_dir(games) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            !p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .filter(|p| p.join(GAME_FILE).is_file())
        .collect();
    out.sort();
    out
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
