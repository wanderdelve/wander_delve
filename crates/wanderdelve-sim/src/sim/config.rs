//! A sim's setup as a file has it (the botsim command, and the balance scenarios).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use wanderdelve_combat::typical::Typical;
use wanderdelve_rules::items::Item;
use wanderdelve_world::World;

use super::{Layout, Member, Setup, Unit};
use wanderdelve_bots::Config as BotConfig;

/// A sim's setup as a file has it, with its world by path, relative to the file.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub world: String,
    pub name: String,
    pub class: String,
    pub level: i64,
    pub specialization: String,
    pub talents: BTreeMap<String, String>,
    pub gear: Option<Vec<Item>>,
    pub typical: Typical,
    pub creature: String,
    pub creature_level: i64,
    pub distance: f64,
    pub arena: f64,
    pub limit: f64,
    pub bot: BotConfig,
    pub sloppiness: String,
    pub bags: BTreeMap<String, i64>,
    pub extra: BTreeMap<String, f64>,
    pub classification: String,
    pub units: Vec<Unit>,
    pub layout: Option<Layout>,
    pub group: Vec<Member>,
    pub role: String,
    pub targeting: String,
}

/// Reads a sim's config from a file, and the world it names.
pub fn read_config(path: &Path) -> Result<Setup, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let c: Config = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    c.setup(path.parent().unwrap_or(Path::new(".")))
}

impl Config {
    /// The config's setup, its world read from dir when it's relative.
    pub fn setup(self, dir: &Path) -> Result<Setup, String> {
        if self.world.is_empty() || self.class.is_empty() || self.creature.is_empty() {
            return Err("a sim needs a world, a class and a creature".into());
        }
        let world = dir.join(&self.world);
        let world = load_once(&world).map_err(|e| format!("reading the world: {e}"))?;
        Ok(Setup {
            name: self.name,
            class: self.class,
            level: self.level.max(1),
            specialization: self.specialization,
            talents: self.talents,
            gear: self.gear,
            typical: self.typical,
            extra: self.extra,
            creature: self.creature,
            creature_level: self.creature_level,
            classification: self.classification,
            distance: self.distance,
            units: self.units,
            layout: self.layout,
            group: self.group,
            role: self.role,
            targeting: self.targeting,
            arena: self.arena,
            bot: self.bot,
            sloppiness: self.sloppiness,
            bags: self.bags,
            limit: self.limit,
            ..Setup::new(world)
        })
    }
}

/// Worlds already read, by path, so many configs naming one read it once.
static WORLDS_READ: Mutex<BTreeMap<PathBuf, Arc<World>>> = Mutex::new(BTreeMap::new());

/// The folders of packages a world is read among: the one `DELVE_PACKAGES` names, or else this
/// repo's stock items, creatures and System and the test set's asset packages.
fn package_folders() -> Vec<PathBuf> {
    match std::env::var_os("DELVE_PACKAGES") {
        Some(dir) => vec![PathBuf::from(dir)],
        None => {
            let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            vec![repo.join("stock"), repo.join("testdata/packages")]
        }
    }
}

/// The world at `path`, read among the package folders in `package_folders` other than Worlds.
fn read_among(path: &Path) -> Result<World, String> {
    let mut paths = vec![path.to_path_buf()];
    for dir in package_folders() {
        let mut found: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("package.json").is_file() && !p.join("records/world").is_dir())
            .collect();
        found.sort();
        paths.extend(found);
    }
    let set = wanderdelve_source::PackageSet::open(&paths).map_err(|e| e.to_string())?;
    let folder = wanderdelve_source::files::Folder::open(path).map_err(|e| e.to_string())?;
    let slug = wanderdelve_source::Manifest::read(&folder)
        .map_err(|e| e.to_string())?
        .slug;
    World::read_package(Arc::new(set), &slug).map_err(|e| e.to_string())
}

/// The world at a path, read once, as `read_among` reads it.
pub fn load_once(path: &Path) -> Result<Arc<World>, String> {
    let abs = std::path::absolute(path).map_err(|e| e.to_string())?;
    let mut read = WORLDS_READ.lock().map_err(|e| e.to_string())?;
    if let Some(w) = read.get(&abs) {
        return Ok(w.clone());
    }
    let w = Arc::new(read_among(&abs)?);
    read.insert(abs, w.clone());
    Ok(w)
}
