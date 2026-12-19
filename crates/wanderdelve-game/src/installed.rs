//! The installed packages: release zips in one folder, `packages/`, each named
//! `<slug>-<version>-<hash8>.zip` and never changed once there. A package from anywhere (bundled
//! with the app, or downloaded from a server) gets in only through `install`, which checks it
//! first: its hash, the zip's safety checks, its manifest and its records file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::Manifest;
use wanderdelve_source::release::hash_of;

use crate::{Error, Game, Result};

/// An installed package: its manifest, and where its release is.
#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub manifest: Manifest,
    pub path: PathBuf,
}

/// The installed packages' folder.
#[derive(Debug, Clone)]
pub struct Packages {
    dir: PathBuf,
    /// Each release's full hash, read once: an installed release never changes.
    hashes: Arc<Mutex<HashMap<PathBuf, String>>>,
}

impl Packages {
    pub fn new(dir: impl Into<PathBuf>) -> Packages {
        Packages {
            dir: dir.into(),
            hashes: Arc::default(),
        }
    }

    /// The installed release with this hash, if there is one. Only those whose names end in
    /// the hash's first 8 digits are read, and each just once.
    pub fn by_hash(&self, hash: &str) -> Option<Installed> {
        let short = hash.get(..8)?;
        let ending = format!("-{short}.zip");
        let dir = std::fs::read_dir(&self.dir).ok()?;
        let mut candidates: Vec<PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with(&ending))
            })
            .collect();
        candidates.sort();
        for path in candidates {
            let known = self
                .hashes
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&path)
                .cloned();
            let full = match known {
                Some(full) => full,
                None => {
                    let Ok(full) = hash_of(&path) else { continue };
                    self.hashes
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(path.clone(), full.clone());
                    full
                }
            };
            if full == hash
                && let Ok(manifest) = Folder::open(&path).and_then(|f| Manifest::read(&f))
            {
                return Some(Installed { manifest, path });
            }
        }
        None
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Installs release `bytes`, which must hash to `hash` when it's given: where it went. One
    /// already installed is left as it is.
    pub fn install(&self, bytes: &[u8], hash: Option<&str>) -> Result<PathBuf> {
        let have = wanderdelve_source::release::hash_of_bytes(bytes);
        if let Some(want) = hash
            && want != have
        {
            return Err(Error::Changed("the package".into(), have));
        }
        let shown = self.dir.display().to_string();
        std::fs::create_dir_all(&self.dir).map_err(|e| Error::Io(shown.clone(), e))?;
        let part = self.dir.join(format!("{}.part", &have[..8]));
        std::fs::write(&part, bytes).map_err(|e| Error::Io(part.display().to_string(), e))?;
        let checked = check(&part);
        let manifest = match checked {
            Ok(m) => m,
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                return Err(e);
            }
        };
        let path = self.dir.join(wanderdelve_source::release::file_name(
            &manifest.slug,
            manifest.version,
            &have,
        ));
        if path.is_file() {
            let _ = std::fs::remove_file(&part);
            return Ok(path);
        }
        let mut read_only = std::fs::metadata(&part)
            .map_err(|e| Error::Io(shown.clone(), e))?
            .permissions();
        read_only.set_readonly(true);
        std::fs::set_permissions(&part, read_only).map_err(|e| Error::Io(shown.clone(), e))?;
        std::fs::rename(&part, &path).map_err(|e| Error::Io(shown, e))?;
        Ok(path)
    }

    /// Installs the release at `path`, as `install` does.
    pub fn install_file(&self, path: &Path) -> Result<PathBuf> {
        let bytes = std::fs::read(path).map_err(|e| Error::Io(path.display().to_string(), e))?;
        self.install(&bytes, None)
    }

    /// The installed packages, in order of slug then version; those that don't read are left
    /// out, with a warning.
    pub fn list(&self) -> Vec<Installed> {
        let Ok(dir) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out: Vec<Installed> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "zip"))
            .filter_map(
                |path| match Folder::open(&path).and_then(|f| Manifest::read(&f)) {
                    Ok(manifest) => Some(Installed { manifest, path }),
                    Err(e) => {
                        tracing::warn!("packages: skipping {}: {e}", path.display());
                        None
                    }
                },
            )
            .collect();
        out.sort_by(|a, b| {
            (&a.manifest.slug, a.manifest.version, &a.path).cmp(&(
                &b.manifest.slug,
                b.manifest.version,
                &b.path,
            ))
        });
        out
    }

    /// The installed Worlds: the releases that hold a `world` record.
    pub fn worlds(&self) -> Vec<Installed> {
        self.list()
            .into_iter()
            .filter(|p| p.manifest.holds_world())
            .collect()
    }

    /// The newest installed release of each package, in order of slug.
    pub fn newest(&self) -> Vec<Installed> {
        let mut out: Vec<Installed> = Vec::new();
        for p in self.list() {
            match out.last_mut() {
                Some(last) if last.manifest.slug == p.manifest.slug => *last = p,
                _ => out.push(p),
            }
        }
        out
    }

    /// The installed releases to play something needing `needs` among: what they need and what
    /// that needs in turn, one version of each, the newest that meets what's needed of it
    /// (`wanderdelve_source::set::choose`), in order of slug.
    pub fn for_needs(&self, needs: &[wanderdelve_source::manifest::Dependency]) -> Vec<Installed> {
        let list = self.list();
        let candidates = list
            .iter()
            .map(|p| (p.manifest.clone(), p.path.clone()))
            .collect();
        let chosen = wanderdelve_source::set::choose(candidates, Some(needs));
        list.into_iter().filter(|p| chosen.contains(&p.path)).collect()
    }

    /// What the package `manifest` needs, and what that needs in turn, that no installed release
    /// meets: each by its slug, with the version it has to meet.
    pub fn lacking(&self, manifest: &Manifest) -> Result<Vec<String>> {
        let list = self.list();
        let mut todo = manifest.dependencies.clone();
        let mut seen = std::collections::BTreeSet::new();
        let mut lacking = std::collections::BTreeSet::new();
        while let Some(need) = todo.pop() {
            if !seen.insert((need.slug.clone(), need.version, need.hash.clone())) {
                continue;
            }
            match (newest_fitting(&list, &need)?, need.version) {
                (Some((found, _)), _) => todo.extend(found.manifest.dependencies),
                (None, Some(version)) => {
                    lacking.insert(format!("{} {version}", need.slug));
                }
                (None, None) => {
                    lacking.insert(need.slug);
                }
            }
        }
        Ok(lacking.into_iter().collect())
    }

    /// Deletes an installed release, unless it's a World a Game in folder `games` is made from.
    pub fn delete(&self, path: &Path, games: &Path) -> Result<()> {
        let hash = hash_of(path)?;
        for game in read_games(games) {
            if game.world_pin().is_some_and(|p| p.hash == hash) {
                return Err(Error::Invalid(format!(
                    "{} is the World of the Game {}",
                    path.display(),
                    game.file.name
                )));
            }
        }
        let mut writable = std::fs::metadata(path)
            .map_err(|e| Error::Io(path.display().to_string(), e))?
            .permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        writable.set_readonly(false);
        let _ = std::fs::set_permissions(path, writable);
        std::fs::remove_file(path).map_err(|e| Error::Io(path.display().to_string(), e))
    }
}

/// The newest release in `list`, from `Packages::list`, that meets dependency `need`, with its hash:
/// of its package, a version that meets its version (`Version::meets`), and of its hash where it
/// names one.
pub(crate) fn newest_fitting(
    list: &[Installed],
    need: &wanderdelve_source::manifest::Dependency,
) -> Result<Option<(Installed, String)>> {
    let fits = list.iter().rev().filter(|p| {
        p.manifest.slug == need.slug && need.version.is_none_or(|least| p.manifest.version.meets(least))
    });
    for p in fits {
        let hash = hash_of(&p.path)?;
        if need.hash.as_ref().is_none_or(|h| *h == hash) {
            return Ok(Some((p.clone(), hash)));
        }
    }
    Ok(None)
}

/// The Games in folder `games`, each a folder with a game.toml; those that don't read are left
/// out.
pub fn read_games(games: &Path) -> Vec<Game> {
    crate::game_folders(games)
        .iter()
        .filter_map(|folder| Game::read(folder).ok())
        .collect()
}

/// A release's manifest, once the zip, its manifest and its records file are checked.
fn check(path: &Path) -> Result<Manifest> {
    let folder = Folder::open(path)?;
    let manifest = Manifest::read(&folder)?;
    if let Some(contents) = folder.release_contents() {
        contents?;
    }
    Ok(manifest)
}
