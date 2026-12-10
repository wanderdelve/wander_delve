//! What Manage shows and does for the Games on this machine: each Game with its World and
//! packages, the Worlds a new one can be made of, making one, and supplying a missing package's
//! zip. It never changes a running Game.

use std::path::{Path, PathBuf};

use wanderdelve_game::installed::{Installed, Packages};
use wanderdelve_game::{Game, Pin};

use crate::Folders;

/// A Game on this machine, as Manage lists it.
#[derive(Debug, Clone)]
pub struct GameRow {
    pub folder: PathBuf,
    /// Its name, or its folder's where it doesn't read.
    pub name: String,
    /// The Game, or why it doesn't read.
    pub game: Result<Game, String>,
    pub running: bool,
    /// Each package it pins, and whether it's installed.
    pub packages: Vec<(Pin, bool)>,
}

impl GameRow {
    /// Its World's pin, if it reads.
    pub fn world(&self) -> Option<&Pin> {
        let game = self.game.as_ref().ok()?;
        game.file.packages.iter().find(|p| p.slug == game.file.world)
    }

    /// A line on how it stands: running or stopped, with its World and version.
    pub fn summary(&self) -> String {
        let state = if self.running { "Running" } else { "Stopped" };
        match (&self.game, self.world()) {
            (Err(_), _) => "Doesn't read".into(),
            (Ok(_), Some(world)) => format!("{state} · {} {}", world.slug, world.version),
            (Ok(_), None) => state.into(),
        }
    }

    /// How many of its packages are missing.
    pub fn missing(&self) -> usize {
        self.packages.iter().filter(|(_, have)| !have).count()
    }
}

/// The Games in the app's `games/`, by name.
pub fn games(folders: &Folders) -> Vec<GameRow> {
    let Ok(read) = std::fs::read_dir(folders.games()) else {
        return Vec::new();
    };
    let mut rows: Vec<GameRow> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join(wanderdelve_game::GAME_FILE).is_file())
        .map(|folder| row(folders, &folder))
        .collect();
    rows.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.folder.cmp(&b.folder))
    });
    rows
}

/// The Game in `folder`, as Manage lists it.
pub fn row(folders: &Folders, folder: &Path) -> GameRow {
    let shown = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match Game::read(folder) {
        Ok(game) => GameRow {
            folder: folder.to_path_buf(),
            name: game.file.name.clone(),
            running: game.is_running(),
            packages: game.installed(&folders.packages()),
            game: Ok(game),
        },
        Err(e) => GameRow {
            folder: folder.to_path_buf(),
            name: shown,
            game: Err(e.to_string()),
            running: false,
            packages: Vec::new(),
        },
    }
}

/// The installed Worlds a Game can be made of, by name, newest version first.
pub fn worlds(folders: &Folders) -> Vec<Installed> {
    let mut worlds = Packages::new(folders.packages()).of_kind(wanderdelve_source::Kind::World);
    worlds.sort_by(|a, b| {
        a.manifest
            .name
            .to_lowercase()
            .cmp(&b.manifest.name.to_lowercase())
            .then(b.manifest.version.cmp(&a.manifest.version))
    });
    worlds
}

/// Makes a Game called `name` of the World release at `world`, pinned to it and the newest
/// installed of what it needs.
pub fn make(folders: &Folders, name: &str, world: &Path) -> Result<Game, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give it a name.".into());
    }
    let folder = wanderdelve_game::free_folder(&folders.games(), name);
    let game = Game::of_world(&folder, name, world, &folders.packages()).map_err(|e| e.to_string())?;
    game.write().map_err(|e| e.to_string())?;
    Ok(game)
}

/// Installs the zip at `zip` for one of the Game at `folder`'s missing packages. Refused while
/// it's running.
pub fn supply(folders: &Folders, folder: &Path, zip: &Path) -> Result<(), String> {
    let game = Game::read(folder).map_err(|e| e.to_string())?;
    let _running = game.lock().map_err(|e| e.to_string())?;
    let bytes = std::fs::read(zip).map_err(|e| format!("couldn't read {}: {e}", zip.display()))?;
    game.supply(&Packages::new(folders.packages()), &bytes)
        .map(|_| ())
        .map_err(|e| e.to_string())
}
