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

/// A stopped Game's players, as its save file has them, and how they join.
#[derive(Debug, Clone, PartialEq)]
pub struct Users {
    pub mode: wanderdelve_protocol::login::Mode,
    pub players: Vec<wanderdelve_saves::PlayerRow>,
}

/// A change Manage makes to a stopped Game's players and characters.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    DeletePlayer(i64),
    RestorePlayer(i64),
    Ban(i64),
    Unban(i64),
    /// Clears a player's password, so they set a new one as they next log in.
    ResetPassword(i64),
    DeleteCharacter(i64),
    RestoreCharacter(i64),
    /// Anyone joins by name alone.
    Trusted,
    /// Newcomers join with this shared password, then their own.
    Open(String),
}

/// The Game at `folder`'s save file, opened while the Game's locked, so it isn't running.
fn with_saves<T>(
    folder: &Path,
    then: impl FnOnce(&wanderdelve_saves::Saves) -> Result<T, String>,
) -> Result<T, String> {
    let game = Game::read(folder).map_err(|e| e.to_string())?;
    let _running = game.lock().map_err(|e| e.to_string())?;
    let saves = wanderdelve_saves::Saves::open(game.save()).map_err(|e| e.to_string())?;
    then(&saves)
}

/// The Game at `folder`'s players and how they join. Refused while it's running.
pub fn users(folder: &Path) -> Result<Users, String> {
    with_saves(folder, |saves| {
        Ok(Users {
            mode: wanderdelve_server::auth::mode(saves)?,
            players: saves.players().map_err(|e| e.to_string())?,
        })
    })
}

/// A player's characters in the Game at `folder`. Refused while it's running.
pub fn characters(folder: &Path, player: i64) -> Result<Vec<wanderdelve_saves::ManagedCharacter>, String> {
    with_saves(folder, |saves| {
        saves.characters_of_player(player).map_err(|e| e.to_string())
    })
}

/// Makes `change` to the Game at `folder`. Refused while it's running.
pub fn change(folder: &Path, change: &Change) -> Result<(), String> {
    let now = wanderdelve_server::stamps::now();
    with_saves(folder, |saves| {
        let done = match change {
            Change::DeletePlayer(id) => saves.set_player_deleted(*id, Some(&now)),
            Change::RestorePlayer(id) => saves.set_player_deleted(*id, None),
            Change::Ban(id) => saves.set_player_banned(*id, Some(&now)),
            Change::Unban(id) => saves.set_player_banned(*id, None),
            Change::ResetPassword(id) => saves.clear_password(*id),
            Change::DeleteCharacter(id) => saves.set_character_deleted(*id, Some(&now)),
            Change::RestoreCharacter(id) => saves.set_character_deleted(*id, None),
            Change::Trusted => {
                return wanderdelve_server::auth::set_mode(
                    saves,
                    wanderdelve_protocol::login::Mode::Trusted,
                    None,
                );
            }
            Change::Open(shared) => {
                return wanderdelve_server::auth::set_mode(
                    saves,
                    wanderdelve_protocol::login::Mode::Open,
                    Some(shared),
                );
            }
        };
        done.map_err(|e| e.to_string())
    })
}

/// A character's class, specialization and level, as Manage heads it.
pub fn character_title(c: &wanderdelve_saves::ManagedCharacter) -> String {
    let mut parts: Vec<String> = [&c.class, &c.specialization]
        .into_iter()
        .flatten()
        .map(|id| shown_id(id))
        .collect();
    parts.push(format!("level {}", c.level));
    parts.join(" · ")
}

/// Where a character stands, its money and how many items it has, and whether it's deleted.
pub fn character_line(c: &wanderdelve_saves::ManagedCharacter) -> String {
    let at = match (&c.continent, c.at) {
        (Some(continent), Some((x, z))) => format!("{continent} at {x:.0}, {z:.0}"),
        _ => "not entered yet".into(),
    };
    let mut line = format!("{at} · {} · {} items", money(c.copper), c.items);
    if c.deleted_at.is_some() {
        line.push_str(" · deleted");
    }
    line
}

/// An id as a name: its last part, capitalised, dashes as spaces.
fn shown_id(id: &str) -> String {
    let last = id.rsplit('/').next().unwrap_or(id).replace('-', " ");
    let mut chars = last.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Copper as gold, silver and copper.
fn money(copper: i64) -> String {
    let (g, s, c) = (copper / 10_000, copper / 100 % 100, copper % 100);
    match (g, s) {
        (0, 0) => format!("{c}c"),
        (0, _) => format!("{s}s {c}c"),
        _ => format!("{g}g {s}s {c}c"),
    }
}
