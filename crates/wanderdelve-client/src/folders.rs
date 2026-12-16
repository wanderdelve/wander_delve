//! Where the app keeps its files: one root folder per user, and a cache that's safe to delete.

use std::io;
use std::path::{Path, PathBuf};

/// The root folder's name, inside the OS's folder for apps' data.
#[cfg(target_os = "linux")]
pub const FOLDER_NAME: &str = "wanderdelve";
/// The root folder's name, inside the OS's folder for apps' data.
#[cfg(not(target_os = "linux"))]
pub const FOLDER_NAME: &str = "WanderDelve";

/// The app's folders, all in its root: options, worlds, logs, packages and Games, and in `cache/`
/// what can be derived again (`manage::cache_in`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    root: PathBuf,
}

impl Folders {
    /// The standard place for this user: `~/Library/Application Support/WanderDelve` on macOS,
    /// `%LOCALAPPDATA%\WanderDelve` on Windows, `$XDG_DATA_HOME/wanderdelve` on Linux (by default
    /// `~/.local/share/wanderdelve`).
    ///
    /// `None` only where the OS gives no home folder.
    pub fn standard() -> Option<Folders> {
        let base = directories::BaseDirs::new()?;
        Some(Folders::at(base.data_local_dir().join(FOLDER_NAME)))
    }

    /// Everything in `root`: for portable installs and tests.
    pub fn at(root: impl Into<PathBuf>) -> Folders {
        Folders { root: root.into() }
    }

    /// Makes the folders that don't exist yet.
    pub fn create(&self) -> io::Result<()> {
        for dir in [&self.root, &self.logs(), &self.packages(), &self.games()] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// The root folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The options file.
    pub fn options(&self) -> PathBuf {
        self.root.join("options.toml")
    }

    /// The packages installed: release zips, and package folders such as stock-objects.
    pub fn packages(&self) -> PathBuf {
        wanderdelve_game::packages_dir(&self.root)
    }

    /// The packages you make, a source folder each. It's made with the first one.
    pub fn projects(&self) -> PathBuf {
        self.root.join("projects")
    }

    /// The packages you make in folders elsewhere.
    pub fn projects_file(&self) -> PathBuf {
        self.root.join("projects.toml")
    }

    /// The Games, a folder each.
    pub fn games(&self) -> PathBuf {
        wanderdelve_game::games_dir(&self.root)
    }

    /// Copies in the packages bundled with the app that aren't installed yet, each new World with
    /// a first Game and each release a Game pins another build of in its place, logging what it
    /// did.
    pub fn copy_in_bundled(&self, bundled: &Path) {
        let packages = wanderdelve_game::installed::Packages::new(self.packages());
        for copied in wanderdelve_game::bundled::copy_in(bundled, &packages, &self.games()) {
            match copied {
                wanderdelve_game::bundled::Copied::Installed { path, game, swapped } => tracing::info!(
                    package = %path.display(),
                    game = %game.map(|g| g.folder.display().to_string()).unwrap_or_default(),
                    swapped = ?swapped.iter().map(|g| g.folder.display().to_string()).collect::<Vec<_>>(),
                    "installed a bundled package"
                ),
                wanderdelve_game::bundled::Copied::Failed(path, e) => {
                    tracing::warn!("couldn't install the bundled {}: {e}", path.display())
                }
            }
        }
    }
    /// The servers you've saved to join.
    pub fn servers(&self) -> PathBuf {
        self.root.join("servers.toml")
    }

    /// The servers the app knows, by their certificates' fingerprints.
    pub fn known_servers(&self) -> PathBuf {
        self.root.join("known_servers")
    }

    /// What you've typed in play's log lately, a line each.
    pub fn typed(&self) -> PathBuf {
        self.root.join("typed.txt")
    }

    /// The app's logs.
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
}

/// Where the packages bundled with the app are: `DELVE_BUNDLED`, or else the `bundled/` beside the
/// app's program, or in a macOS app's `Resources/`.
pub fn bundled(env: Option<PathBuf>, program: &Path) -> Option<PathBuf> {
    if env.is_some() {
        return env;
    }
    let dir = program.parent()?;
    [dir.join("bundled"), dir.join("../Resources/bundled")]
        .into_iter()
        .find(|d| d.is_dir())
}
