//! The packages you're making: those in the app's `projects/` folder, and those in folders
//! elsewhere you've added, kept in `projects.toml`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wanderdelve_source::files::{Folder, is_package};
use wanderdelve_source::manifest::{Holds, Manifest};

use crate::Folders;

/// One of your packages, as far as a list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub folder: PathBuf,
    /// Whether it's in a folder elsewhere, so the list can forget it.
    pub added: bool,
    /// What it is and the kinds of things it holds, or why it can't be opened.
    pub found: Result<(Manifest, Holds), String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    folders: Vec<PathBuf>,
}

/// The folders elsewhere in the file at `path`; none if there's no file.
fn load(path: &Path) -> Result<Vec<PathBuf>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("couldn't read {}: {e}", path.display())),
    };
    toml::from_str::<File>(&text)
        .map(|f| f.folders)
        .map_err(|e| format!("{} doesn't read: {e}", path.display()))
}

fn save(path: &Path, folders: Vec<PathBuf>) -> Result<(), String> {
    toml::to_string_pretty(&File { folders })
        .map_err(|e| e.to_string())
        .and_then(|text| std::fs::write(path, text).map_err(|e| e.to_string()))
        .map_err(|e| format!("couldn't save {}: {e}", path.display()))
}

/// The packages in the folders right in `dir`, in order.
fn within(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            !p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .filter(|p| p.is_dir() && is_package(p))
        .collect();
    out.sort();
    out
}

/// What the package in `folder` is and holds.
pub fn look(folder: &Path) -> Result<(Manifest, Holds), String> {
    let at = Folder::open(folder).map_err(|e| e.to_string())?;
    let manifest = Manifest::read(&at).map_err(|e| e.to_string())?;
    let holds = wanderdelve_edit::packages::holds(&at, &manifest)?;
    Ok((manifest, holds))
}

/// Your packages, those in `projects/` first, and what's wrong with the list of the others, if
/// anything.
pub fn list(folders: &Folders) -> (Vec<Project>, Option<String>) {
    let own = within(&folders.projects());
    let (elsewhere, problem) = match load(&folders.projects_file()) {
        Ok(elsewhere) => (elsewhere, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    let of = |folder: PathBuf, added| Project {
        found: look(&folder),
        folder,
        added,
    };
    let list = own
        .into_iter()
        .map(|f| of(f, false))
        .chain(elsewhere.into_iter().map(|f| of(f, true)))
        .collect();
    (list, problem)
}

/// Adds the package in `folder` to the list, unless it's there already.
pub fn add(folders: &Folders, folder: &Path) -> Result<(), String> {
    let folder = folder
        .canonicalize()
        .map_err(|e| format!("{}: {e}", folder.display()))?;
    if !folder.is_dir() || !is_package(&folder) {
        return Err(format!(
            "{} isn't a package's folder: it has no package.json.",
            folder.display()
        ));
    }
    look(&folder)?;
    let mut elsewhere = load(&folders.projects_file())?;
    let same = |p: &PathBuf| p.canonicalize().is_ok_and(|p| p == folder);
    if elsewhere.iter().any(same) || within(&folders.projects()).iter().any(same) {
        return Ok(());
    }
    elsewhere.push(folder);
    save(&folders.projects_file(), elsewhere)
}

/// Takes `folder` off the list, leaving the folder itself as it is.
pub fn forget(folders: &Folders, folder: &Path) -> Result<(), String> {
    let mut elsewhere = load(&folders.projects_file())?;
    elsewhere.retain(|p| p != folder);
    save(&folders.projects_file(), elsewhere)
}
