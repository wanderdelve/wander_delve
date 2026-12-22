//! The worlds the app can play, behind one interface, [`Worlds`]: the Games in the data folder's
//! `games/`, and the World releases installed in its `packages/` from servers joined.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use wanderdelve_world::World;

/// A world the app found, as the list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldEntry {
    /// What the app knows it by: `games/<folder>` for a Game, or a World release's file name
    /// without `.zip`.
    pub id: String,
    /// Its name, as it gives it.
    pub name: String,
    /// Its `cover.png`, if it has one.
    pub cover: Option<Arc<[u8]>>,
    /// Why it can't be played, if it can't.
    pub problem: Option<String>,
    /// What's newer that's installed than a Game's packages, for Manage to upgrade it to.
    pub newer: Option<Newer>,
}

/// What's newer than a Game's packages: its World's version, or None where only what its World
/// needs is newer, and the Game's folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Newer {
    pub version: Option<String>,
    pub game: PathBuf,
}

/// What a world offers new characters, and what its classes and specializations are called.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldDetails {
    /// The origins characters can be made as, in the world's order.
    pub origins: Vec<OriginChoice>,
    /// Every class the world has, in its order.
    pub classes: Vec<ClassChoice>,
}

/// An origin a world offers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OriginChoice {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The body its characters have.
    pub body: String,
    /// How its characters may look, as rules over the person base's (see `look.rs`).
    pub look: serde_json::Map<String, serde_json::Value>,
    /// The classes its characters can take, by id.
    pub classes: Vec<String>,
}

/// A class a world has.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClassChoice {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Its specializations' names, by id.
    pub specializations: BTreeMap<String, String>,
}

impl WorldDetails {
    /// What a character is called in lists: its class, its specialization if it has one, and its
    /// level, as `Knight · Praesidium · level 24`.
    pub fn describe(&self, character: &CharacterEntry) -> String {
        let class = self
            .classes
            .iter()
            .find(|class| Some(&class.id) == character.class.as_ref());
        let class_name = match (class, &character.class) {
            (Some(class), _) => class.name.clone(),
            (None, Some(id)) => readable(id),
            (None, None) => "No class".to_owned(),
        };
        let mut parts = vec![class_name];
        if let Some(spec) = &character.specialization {
            let name = class
                .and_then(|class| class.specializations.get(spec))
                .cloned()
                .unwrap_or_else(|| readable(spec));
            parts.push(name);
        }
        parts.push(format!("level {}", character.level));
        parts.join(" · ")
    }
}

/// An id made readable when there's nothing better: `stock-gameplay:warrior` reads `Warrior`.
fn readable(id: &str) -> String {
    let last = id.rsplit(['/', ':']).next().unwrap_or(id);
    let mut chars = last.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// One of your characters in a world. Characters have no names: they're their class and level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterEntry {
    pub id: i64,
    pub class: Option<String>,
    pub specialization: Option<String>,
    pub level: i64,
}

/// Where the worlds come from.
pub trait Worlds: Send + Sync {
    /// Says where worlds go, for when there are none.
    fn where_they_go(&self) -> String;

    /// The worlds there are, by name.
    fn list(&self) -> Vec<WorldEntry>;

    /// Whether there's any world at all, quicker than listing them.
    fn has_any(&self) -> bool {
        !self.list().is_empty()
    }

    /// What a world offers. This reads the whole world, so it's slow: call it off the UI thread.
    fn details(&self, id: &str) -> Result<WorldDetails, String>;

    /// Your name in a world, if you've set one.
    fn player_name(&self, id: &str) -> Option<String>;

    /// Sets your name in a world.
    fn set_player_name(&self, id: &str, name: &str) -> Result<(), String>;

    /// The character you last entered a world with, if it keeps that.
    fn last_character(&self, id: &str) -> Option<i64>;

    /// Remembers you entered a world with `character`.
    fn set_last_character(&self, id: &str, character: i64) -> Result<(), String>;

    /// The characters of whoever has this name in a world.
    fn characters(&self, id: &str, name: &str) -> Result<Vec<CharacterEntry>, String>;

    /// The installed World release that hashes to `hash`, as a server's status gives it, if
    /// there's one here.
    fn by_hash(&self, hash: &str) -> Option<String>;

    /// Where a Game's folder and its save file are, for the app to run it. Only a Game can be
    /// played alone.
    fn files(&self, id: &str) -> Option<(PathBuf, PathBuf)>;

    /// Whether the package release with this hash is installed.
    fn has_release(&self, hash: &str) -> bool;

    /// Installs a package's release downloaded from a server, if it hashes to `hash` and passes
    /// the checks every release does.
    fn install_release(&self, zip: &[u8], hash: &str) -> Result<(), String>;
}

/// The Games in a folder, a folder each with its save file and what you've set for it, and the
/// packages installed beside them.
#[derive(Debug, Clone)]
pub struct AppWorlds {
    /// The Games' folder.
    games: PathBuf,
    /// The installed packages, whose World releases are found by hash to join a Game's server.
    packages: wanderdelve_game::installed::Packages,
}

/// The largest cover picture read.
const MAX_COVER: usize = 8 << 20;

/// What a Game's `you.toml` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    /// Your name in this world.
    name: Option<String>,
    /// The character you last entered it with.
    character: Option<i64>,
}

/// Writes what you've set for the Game in `folder`.
fn save_settings(folder: &Path, settings: &Settings) -> Result<(), String> {
    let text = toml::to_string_pretty(settings).map_err(|err| err.to_string())?;
    std::fs::write(folder.join("you.toml"), text).map_err(|err| err.to_string())
}

impl AppWorlds {
    /// The Games in folder `games`, each with the id `games/<its folder's name>`, and the
    /// packages installed in folder `packages`.
    pub fn new(games: impl Into<PathBuf>, packages: impl Into<PathBuf>) -> AppWorlds {
        AppWorlds {
            games: games.into(),
            packages: wanderdelve_game::installed::Packages::new(packages),
        }
    }

    /// Game `id`'s folder, if it's a Game's id.
    fn game(&self, id: &str) -> Option<PathBuf> {
        let name = id.strip_prefix(GAMES)?;
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            return None;
        }
        Some(self.games.join(name))
    }

    /// The Game at `folder`'s World, loaded from exactly the releases it pins.
    fn load_game(&self, folder: &Path) -> Result<World, String> {
        let game = wanderdelve_game::Game::read(folder).map_err(|e| e.to_string())?;
        game.load(self.packages.dir()).map_err(|e| e.to_string())
    }

    /// A Game's save file, which the server it plays on keeps.
    pub fn saves(&self, id: &str) -> Option<PathBuf> {
        Some(self.game(id)?.join(wanderdelve_game::SAVE_FILE))
    }

    fn settings(&self, id: &str) -> Settings {
        self.game(id)
            .and_then(|folder| std::fs::read_to_string(folder.join("you.toml")).ok())
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }
}

impl Worlds for AppWorlds {
    fn where_they_go(&self) -> String {
        "Make a Game in Manage".into()
    }

    fn list(&self) -> Vec<WorldEntry> {
        let packages = self.packages.dir().to_path_buf();
        let mut worlds: Vec<WorldEntry> = wanderdelve_game::game_folders(&self.games)
            .iter()
            .filter_map(|folder| {
                let id = format!("{GAMES}{}", folder.file_name()?.to_str()?);
                Some(game_entry(id, folder, &packages))
            })
            .collect();
        worlds.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        worlds
    }

    fn has_any(&self) -> bool {
        !wanderdelve_game::game_folders(&self.games).is_empty()
    }

    fn details(&self, id: &str) -> Result<WorldDetails, String> {
        if let Some(folder) = self.game(id) {
            return Ok(details_of(&self.load_game(&folder)?));
        }
        let release = self.packages.dir().join(format!("{id}.zip"));
        let world = World::open_among(&release, self.packages.dir()).map_err(|err| err.to_string())?;
        Ok(details_of(&world))
    }

    fn player_name(&self, id: &str) -> Option<String> {
        self.settings(id).name.filter(|name| !name.is_empty())
    }

    fn set_player_name(&self, id: &str, name: &str) -> Result<(), String> {
        let folder = self.game(id).ok_or("only a Game keeps your name")?;
        let mut settings = self.settings(id);
        let name = name.trim();
        settings.name = (!name.is_empty()).then(|| name.to_owned());
        save_settings(&folder, &settings)
    }

    fn last_character(&self, id: &str) -> Option<i64> {
        self.settings(id).character
    }

    fn set_last_character(&self, id: &str, character: i64) -> Result<(), String> {
        let folder = self.game(id).ok_or("only a Game keeps who you played")?;
        let mut settings = self.settings(id);
        settings.character = Some(character);
        save_settings(&folder, &settings)
    }

    fn characters(&self, id: &str, name: &str) -> Result<Vec<CharacterEntry>, String> {
        let Some(path) = self.saves(id) else {
            return Ok(Vec::new());
        };
        if name.trim().is_empty() || !path.exists() {
            return Ok(Vec::new());
        }
        let saves = wanderdelve_saves::ReadOnly::open(&path).map_err(|err| err.to_string())?;
        let listed = saves.characters_of(name.trim()).map_err(|err| err.to_string())?;
        Ok(listed
            .into_iter()
            .map(|c| CharacterEntry {
                id: c.id,
                class: c.class,
                specialization: c.specialization,
                level: c.level,
            })
            .collect())
    }

    fn files(&self, id: &str) -> Option<(PathBuf, PathBuf)> {
        let folder = self.game(id)?;
        let saves = folder.join(wanderdelve_game::SAVE_FILE);
        Some((folder, saves))
    }

    fn by_hash(&self, hash: &str) -> Option<String> {
        let release = self.packages.by_hash(hash)?;
        if !release.manifest.holds_world() {
            return None;
        }
        Some(release.path.file_stem()?.to_str()?.to_owned())
    }

    fn has_release(&self, hash: &str) -> bool {
        self.packages.by_hash(hash).is_some()
    }

    fn install_release(&self, zip: &[u8], hash: &str) -> Result<(), String> {
        self.packages
            .install(zip, Some(hash))
            .map(|_| ())
            .map_err(|e| format!("the download isn't a package this app takes: {e}"))
    }
}

/// The start of a Game's id.
const GAMES: &str = "games/";

/// A Game's entry: its name, and its World's cover from the World's release, or what's wrong
/// with it, such as a release it pins that isn't installed.
fn game_entry(id: String, folder: &Path, packages: &Path) -> WorldEntry {
    let read = wanderdelve_game::Game::read(folder).and_then(|game| {
        let releases = game.releases(packages)?;
        let version = game
            .newer_world(packages)
            .map(|newer| newer.manifest.version.to_string());
        // A newer World shows even where it can't be moved to: Manage says why.
        let newer = (version.is_some() || matches!(game.upgrade(packages), Ok(Some(_)))).then(|| Newer {
            version,
            game: folder.to_path_buf(),
        });
        let world = game
            .file
            .packages
            .iter()
            .position(|p| p.slug == game.file.world)
            .and_then(|i| releases.get(i).cloned());
        Ok((game, world, newer))
    });
    match read {
        Ok((game, world, newer)) => {
            let cover = world
                .and_then(|path| wanderdelve_source::files::Folder::open(&path).ok())
                .and_then(|folder| folder.read("cover.png").ok().flatten())
                .filter(|bytes| bytes.len() <= MAX_COVER)
                .map(Arc::from);
            WorldEntry {
                name: game.file.name.clone(),
                id,
                cover,
                problem: None,
                newer,
            }
        }
        Err(e) => WorldEntry {
            name: folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| id.clone()),
            id,
            cover: None,
            problem: Some(e.to_string()),
            newer: None,
        },
    }
}

/// What a world read offers new characters.
pub fn details_of(world: &World) -> WorldDetails {
    let classes: Vec<ClassChoice> = world
        .classes
        .iter()
        .map(|class| ClassChoice {
            id: class.id.clone(),
            name: class.name.clone(),
            description: class.description.clone(),
            specializations: class
                .specializations
                .iter()
                .map(|spec| (spec.id.clone(), spec.name.clone()))
                .collect(),
        })
        .collect();
    let origins = world
        .origins
        .iter()
        .filter_map(|offered| {
            let origin = world.origin(&offered.origin)?;
            let open: Vec<String> = classes
                .iter()
                .filter(|class| world.allows(&offered.origin, &class.id))
                .map(|class| class.id.clone())
                .collect();
            Some(OriginChoice {
                id: offered.origin.clone(),
                name: origin.name.clone(),
                description: origin.description.clone(),
                body: origin.body.clone(),
                look: origin.look.clone(),
                classes: open,
            })
        })
        .collect();
    WorldDetails { origins, classes }
}
