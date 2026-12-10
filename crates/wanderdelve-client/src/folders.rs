//! Where the app keeps its files: one root folder per user, and a cache that's safe to delete.

use std::io;
use std::path::{Path, PathBuf};

/// The root folder's name, inside the OS's folder for apps' data.
#[cfg(target_os = "linux")]
pub const FOLDER_NAME: &str = "wanderdelve";
/// The root folder's name, inside the OS's folder for apps' data.
#[cfg(not(target_os = "linux"))]
pub const FOLDER_NAME: &str = "WanderDelve";

/// The app's folders. The root holds everything people keep: options, worlds, logs and later
/// packages and Games. The cache holds what can be built or fetched again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    root: PathBuf,
    cache: PathBuf,
}

impl Folders {
    /// The standard place for this user: `~/Library/Application Support/WanderDelve` on macOS,
    /// `%LOCALAPPDATA%\WanderDelve` on Windows, `$XDG_DATA_HOME/wanderdelve` on Linux (by default
    /// `~/.local/share/wanderdelve`). The cache goes in the OS's cache folder, or in the root's
    /// `cache/` on Windows, where the two are the same folder.
    ///
    /// `None` only where the OS gives no home folder.
    pub fn standard() -> Option<Folders> {
        let base = directories::BaseDirs::new()?;
        let root = base.data_local_dir().join(FOLDER_NAME);
        let cache = if base.cache_dir() == base.data_local_dir() {
            root.join("cache")
        } else {
            base.cache_dir().join(FOLDER_NAME)
        };
        Some(Folders { root, cache })
    }

    /// Everything in `root`, the cache in its `cache/`: for portable installs and tests.
    pub fn at(root: impl Into<PathBuf>) -> Folders {
        let root = root.into();
        Folders {
            cache: root.join("cache"),
            root,
        }
    }

    /// Makes the folders that don't exist yet.
    pub fn create(&self) -> io::Result<()> {
        for dir in [
            &self.root,
            &self.cache,
            &self.logs(),
            &self.worlds(),
            &self.packages(),
            &self.games(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// The root folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The cache folder: downloads in progress, thumbnails and built caches.
    pub fn cache(&self) -> &Path {
        &self.cache
    }

    /// The options file.
    pub fn options(&self) -> PathBuf {
        self.root.join("options.toml")
    }

    /// The packages installed: release zips, and package folders such as stock-objects.
    pub fn packages(&self) -> PathBuf {
        self.root.join("packages")
    }

    /// The Games, a folder each.
    pub fn games(&self) -> PathBuf {
        self.root.join("games")
    }

    /// Copies in the packages bundled with the app that aren't installed yet, each World with a
    /// first Game, logging what it did.
    pub fn copy_in_bundled(&self, bundled: &Path) {
        let packages = wanderdelve_game::installed::Packages::new(self.packages());
        for copied in wanderdelve_game::bundled::copy_in(bundled, &packages, &self.games()) {
            match copied {
                wanderdelve_game::bundled::Copied::Installed(path, game) => tracing::info!(
                    package = %path.display(),
                    game = %game.map(|g| g.folder.display().to_string()).unwrap_or_default(),
                    "installed a bundled package"
                ),
                wanderdelve_game::bundled::Copied::Failed(path, e) => {
                    tracing::warn!("couldn't install the bundled {}: {e}", path.display())
                }
            }
        }
    }
    /// The world zips Play lists, with their save files, until Games replace them.
    pub fn worlds(&self) -> PathBuf {
        self.root.join("worlds")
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
