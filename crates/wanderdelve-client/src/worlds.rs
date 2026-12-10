//! The worlds the app can play, behind one interface, [`Worlds`]: the Games in the data folder's
//! `games/`, and world zips and folders in its `worlds/`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use wanderdelve_world::World;
use wanderdelve_world::files::Files;

/// A world the app found, as the list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldEntry {
    /// What the app knows it by: `games/<folder>` for a Game, or a world zip's name without `.zip`.
    pub id: String,
    /// Its name, as it gives it.
    pub name: String,
    /// Its `cover.png`, if it has one.
    pub cover: Option<Arc<[u8]>>,
    /// Why it can't be played, if it can't.
    pub problem: Option<String>,
    /// A newer version of a Game's World that's installed, for Manage to upgrade it to.
    pub newer: Option<Newer>,
}

/// A newer version of a Game's World: the version, and the Game's folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Newer {
    pub version: String,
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

/// An id made readable when there's nothing better: `stock/knight` reads `Knight`.
fn readable(id: &str) -> String {
    let last = id.rsplit('/').next().unwrap_or(id);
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

    /// The characters of whoever has this name in a world.
    fn characters(&self, id: &str, name: &str) -> Result<Vec<CharacterEntry>, String>;

    /// The world whose files hash to `hash`, as a server's status gives it, if there's one here.
    /// This reads every world not read before, so it's slow: call it off the UI thread.
    fn by_hash(&self, hash: &str) -> Option<String>;

    /// Where a world's files and its save file are, for the app to run it, if it can.
    fn files(&self, id: &str) -> Option<(PathBuf, PathBuf)>;

    /// Adds the world `name` from a zip downloaded from a server, if its files hash to `hash`,
    /// giving its id. A zip with paths out of its folder, or too many or too big files, is
    /// refused as reading any world is.
    fn install(&self, name: &str, zip: &[u8], hash: &str) -> Result<String, String>;

    /// Whether the package release with this hash is installed.
    fn has_release(&self, _hash: &str) -> bool {
        false
    }

    /// Installs a package's release downloaded from a server, if it hashes to `hash` and passes
    /// the checks every release does.
    fn install_release(&self, _zip: &[u8], _hash: &str) -> Result<(), String> {
        Err("this app keeps no packages".into())
    }
}

/// The worlds as zips in a folder, and World packages as folders there. Beside each `<id>.zip`
/// or `<id>/` are its save file, `<id>.sqlite`, and what you've set for it, `<id>.toml`.
#[derive(Debug, Clone)]
pub struct ZipWorlds {
    dir: PathBuf,
    /// The installed packages, whose World releases are found by hash to join a Game's server.
    packages: Option<wanderdelve_game::installed::Packages>,
    /// The Games' folder: where there is one, Play lists its Games in place of the world zips.
    games: Option<PathBuf>,
    /// Each zip's hash, as it was when last changed and how long it was then.
    hashes: Arc<Mutex<HashMap<PathBuf, Hashed>>>,
}

/// A zip's hash, with when it last changed and how long it was then.
type Hashed = (SystemTime, u64, String);

/// The largest cover picture read.
const MAX_COVER: usize = 8 << 20;

/// What `<id>.toml` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    /// Your name in this world.
    name: Option<String>,
}

impl ZipWorlds {
    /// The world zips in `dir`.
    pub fn new(dir: impl Into<PathBuf>) -> ZipWorlds {
        ZipWorlds {
            dir: dir.into(),
            packages: None,
            games: None,
            hashes: Arc::default(),
        }
    }

    /// The same, listing the Games in folder `games` in place of the world zips, each with the
    /// id `games/<its folder's name>`. A Game's save and what you've set for it are in its folder.
    pub fn with_games(mut self, games: impl Into<PathBuf>) -> ZipWorlds {
        self.games = Some(games.into());
        self
    }

    /// Game `id`'s folder, if it's a Game's id.
    fn game(&self, id: &str) -> Option<PathBuf> {
        let name = id.strip_prefix(GAMES)?;
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            return None;
        }
        Some(self.games.as_ref()?.join(name))
    }

    /// The Games, by name.
    fn games(&self) -> Vec<WorldEntry> {
        let Some(dir) = &self.games else {
            return Vec::new();
        };
        let packages = self.packages.as_ref().map(|p| p.dir().to_path_buf());
        wanderdelve_game::game_folders(dir)
            .iter()
            .filter_map(|folder| {
                let id = format!("{GAMES}{}", folder.file_name()?.to_str()?);
                Some(game_entry(id, folder, packages.as_deref()))
            })
            .collect()
    }

    /// The Game at `folder`'s World, loaded from exactly the releases it pins.
    fn load_game(&self, folder: &Path) -> Result<World, String> {
        let game = wanderdelve_game::Game::read(folder).map_err(|e| e.to_string())?;
        let packages = self
            .packages
            .as_ref()
            .map_or_else(|| game.default_packages(), |p| p.dir().to_path_buf());
        game.load(&packages).map_err(|e| e.to_string())
    }

    /// The same, finding installed World releases in `packages` too, by their release's hash.
    /// One's id is its file name without `.zip`.
    pub fn with_packages(mut self, packages: impl Into<PathBuf>) -> ZipWorlds {
        self.packages = Some(wanderdelve_game::installed::Packages::new(packages));
        self
    }

    /// The hash of a zip's files, read once for as long as it stays the same.
    fn hash(&self, path: &Path) -> Option<String> {
        let meta = std::fs::metadata(path).ok()?;
        let stamp = (meta.modified().ok()?, meta.len());
        let hashes = self.hashes.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((modified, len, hash)) = hashes.get(path)
            && (*modified, *len) == stamp
        {
            return Some(hash.clone());
        }
        drop(hashes);
        let hash = Files::open(path).ok()?.hash().ok()?;
        self.hashes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(path.to_owned(), (stamp.0, stamp.1, hash.clone()));
        Some(hash)
    }

    /// The world zips and package folders in the folder, by id.
    fn zips(&self) -> Vec<(String, PathBuf)> {
        let Ok(dir) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        dir.filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter_map(|path| {
                let id = if is_zip(&path) {
                    path.file_stem()?
                } else if is_package(&path) {
                    path.file_name()?
                } else {
                    return None;
                };
                Some((id.to_str()?.to_owned(), path))
            })
            .collect()
    }

    /// World `id`'s package folder, if it has one, or its zip, or else its installed release; a
    /// Game's folder for a Game.
    fn zip(&self, id: &str) -> PathBuf {
        if let Some(folder) = self.game(id) {
            return folder;
        }
        let folder = self.dir.join(id);
        if is_package(&folder) {
            return folder;
        }
        let zip = self.dir.join(format!("{id}.zip"));
        if let Some(packages) = &self.packages
            && !zip.exists()
        {
            let release = packages.dir().join(format!("{id}.zip"));
            if release.is_file() {
                return release;
            }
        }
        zip
    }

    fn settings_path(&self, id: &str) -> PathBuf {
        if let Some(folder) = self.game(id) {
            return folder.join("you.toml");
        }
        self.dir.join(format!("{id}.toml"))
    }

    /// A world's save file, which the server it plays on keeps.
    pub fn saves(&self, id: &str) -> PathBuf {
        if let Some(folder) = self.game(id) {
            return folder.join(wanderdelve_game::SAVE_FILE);
        }
        self.dir.join(format!("{id}.sqlite"))
    }

    fn settings(&self, id: &str) -> Settings {
        std::fs::read_to_string(self.settings_path(id))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn entry(&self, id: String, path: &Path) -> WorldEntry {
        if is_package(path) {
            return package_entry(id, path);
        }
        let files = match Files::open(path) {
            Ok(files) => files,
            Err(err) => {
                return WorldEntry {
                    name: id.clone(),
                    id,
                    cover: None,
                    problem: Some(err.to_string()),
                    newer: None,
                };
            }
        };
        let (name, problem) = match files.json::<serde_json::Value>("world.json") {
            Ok(Some(info)) => {
                let name = info["name"].as_str().unwrap_or_default().trim().to_owned();
                let problem = match info["version"].as_i64() {
                    Some(2) => None,
                    version => Some(format!(
                        "it's a version {} world, and this app reads version 2",
                        version.map_or("unknown".to_owned(), |v| v.to_string())
                    )),
                };
                (name, problem)
            }
            Ok(None) => (String::new(), Some("it has no world.json".to_owned())),
            Err(err) => (String::new(), Some(err.to_string())),
        };
        let cover = files
            .read("cover.png")
            .ok()
            .flatten()
            .filter(|bytes| bytes.len() <= MAX_COVER)
            .map(Arc::from);
        WorldEntry {
            name: if name.is_empty() { id.clone() } else { name },
            id,
            cover,
            problem,
            newer: None,
        }
    }
}

impl Worlds for ZipWorlds {
    fn where_they_go(&self) -> String {
        if self.games.is_some() {
            return "Make a Game in Manage".into();
        }
        format!("Put world zips in {}", self.dir.display())
    }

    fn list(&self) -> Vec<WorldEntry> {
        let mut worlds: Vec<WorldEntry> = if self.games.is_some() {
            self.games()
        } else {
            self.zips()
                .into_iter()
                .map(|(id, path)| self.entry(id, &path))
                .collect()
        };
        worlds.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        worlds
    }

    fn has_any(&self) -> bool {
        if let Some(games) = &self.games {
            return !wanderdelve_game::game_folders(games).is_empty();
        }
        std::fs::read_dir(&self.dir).is_ok_and(|mut dir| {
            dir.any(|entry| entry.is_ok_and(|entry| is_zip(&entry.path()) || is_package(&entry.path())))
        })
    }

    fn details(&self, id: &str) -> Result<WorldDetails, String> {
        if let Some(folder) = self.game(id) {
            return Ok(details_of(&self.load_game(&folder)?));
        }
        let world = World::open(&self.zip(id)).map_err(|err| err.to_string())?;
        Ok(details_of(&world))
    }

    fn player_name(&self, id: &str) -> Option<String> {
        self.settings(id).name.filter(|name| !name.is_empty())
    }

    fn set_player_name(&self, id: &str, name: &str) -> Result<(), String> {
        let mut settings = self.settings(id);
        let name = name.trim();
        settings.name = (!name.is_empty()).then(|| name.to_owned());
        let text = toml::to_string_pretty(&settings).map_err(|err| err.to_string())?;
        std::fs::write(self.settings_path(id), text).map_err(|err| err.to_string())
    }

    fn characters(&self, id: &str, name: &str) -> Result<Vec<CharacterEntry>, String> {
        let path = self.saves(id);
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
        Some((self.zip(id), self.saves(id)))
    }

    fn install(&self, name: &str, zip: &[u8], hash: &str) -> Result<String, String> {
        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let slug = slug.trim_matches('-');
        let short = hash.get(..8).ok_or("the server gave no hash")?;
        let id = if slug.is_empty() {
            format!("world-{short}")
        } else {
            format!("{slug}-{short}")
        };
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("couldn't make the worlds folder: {e}"))?;
        let part = self.dir.join(format!(".{id}.part"));
        std::fs::write(&part, zip).map_err(|e| format!("couldn't save the download: {e}"))?;
        let checked = Files::open(&part)
            .map_err(|e| format!("the download isn't a world: {e}"))
            .and_then(|files| {
                files
                    .hash()
                    .map_err(|e| format!("the download isn't a world: {e}"))
            })
            .and_then(|got| {
                if got == hash {
                    Ok(())
                } else {
                    Err("the download isn't what the server said it was".to_string())
                }
            });
        if let Err(e) = checked {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        std::fs::rename(&part, self.zip(&id)).map_err(|e| format!("couldn't keep the download: {e}"))?;
        Ok(id)
    }

    fn by_hash(&self, hash: &str) -> Option<String> {
        let mut zips = self.zips();
        zips.sort();
        let zipped = zips
            .into_iter()
            .find(|(_, path)| self.hash(path).as_deref() == Some(hash))
            .map(|(id, _)| id);
        zipped.or_else(|| {
            let release = self.packages.as_ref()?.by_hash(hash)?;
            if release.manifest.kind != wanderdelve_source::manifest::Kind::World {
                return None;
            }
            Some(release.path.file_stem()?.to_str()?.to_owned())
        })
    }

    fn has_release(&self, hash: &str) -> bool {
        self.packages.as_ref().is_some_and(|p| p.by_hash(hash).is_some())
    }

    fn install_release(&self, zip: &[u8], hash: &str) -> Result<(), String> {
        let packages = self.packages.as_ref().ok_or("this app keeps no packages")?;
        packages
            .install(zip, Some(hash))
            .map(|_| ())
            .map_err(|e| format!("the download isn't a package this app takes: {e}"))
    }
}

/// The start of a Game's id.
const GAMES: &str = "games/";

/// A Game's entry: its name, and its World's cover from the World's release, or what's wrong
/// with it, such as a release it pins that isn't installed.
fn game_entry(id: String, folder: &Path, packages: Option<&Path>) -> WorldEntry {
    let read = wanderdelve_game::Game::read(folder).and_then(|game| {
        let packages = packages.map_or_else(|| game.default_packages(), Path::to_path_buf);
        let releases = game.releases(&packages)?;
        let newer = game.newer_world(&packages).map(|newer| Newer {
            version: newer.manifest.version.to_string(),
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

/// Whether `path` is a package's folder or release zip.
fn is_package(path: &Path) -> bool {
    wanderdelve_source::files::is_package(path)
}

/// A World package's entry: its name from its settings.
fn package_entry(id: String, path: &Path) -> WorldEntry {
    let read = wanderdelve_source::PackageSet::open(&[path.to_path_buf()])
        .map_err(|e| e.to_string())
        .and_then(|set| {
            let slug = set.members()[0].slug().to_string();
            wanderdelve_world::source::Source::package(Arc::new(set), &slug).map_err(|e| e.to_string())
        })
        .and_then(|source| source.settings().map_err(|e| e.to_string()));
    let (name, problem) = match read {
        Ok(settings) => (
            settings
                .as_ref()
                .and_then(|s| s["name"].as_str())
                .unwrap_or_default()
                .trim()
                .to_owned(),
            None,
        ),
        Err(e) => (String::new(), Some(e)),
    };
    WorldEntry {
        name: if name.is_empty() { id.clone() } else { name },
        id,
        cover: None,
        problem,
        newer: None,
    }
}

/// Whether `path` is a zip file.
fn is_zip(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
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
