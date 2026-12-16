//! The packages bundled with the app: release zips in its `bundled/` folder, copied into the
//! installed packages when they aren't there yet. One is never replaced or taken away, so the
//! Worlds and Games people have stay as they were. A bundled World no Game is made from yet comes
//! with a first Game, in `games/<slug>/`. A release of the same version as one a Game pins, as a
//! build made in development is, takes its place in the Game; a newer version is only installed,
//! for the Game to be upgraded to in Manage.

use std::path::{Path, PathBuf};

use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::Manifest;

use crate::installed::Packages;
use crate::{Game, Result};
use wanderdelve_source::release::hash_of;

/// What copying one bundled package in came to.
#[derive(Debug)]
pub enum Copied {
    /// Installed: the release, the Game made for it if it's a World with none yet, and the Games
    /// moved onto it from another release of its version.
    Installed {
        path: PathBuf,
        game: Option<Game>,
        swapped: Vec<Game>,
    },
    /// It didn't install.
    Failed(PathBuf, crate::Error),
}

/// Copies each release in folder `bundled` that `packages` hasn't got (by its file name, which
/// names its hash) into it, making a first Game in folder `games` for each World no Game there is
/// made from. Those already installed are left alone and not reported. Worlds come last, so what
/// they need is there to make their Games with, and one that fails is tried again after the rest,
/// since it may need another World. One whose Game still can't be made isn't installed, so it's
/// tried again the next time.
pub fn copy_in(bundled: &Path, packages: &Packages, games: &Path) -> Vec<Copied> {
    let Ok(dir) = std::fs::read_dir(bundled) else {
        return Vec::new();
    };
    let mut zips: Vec<PathBuf> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "zip"))
        .collect();
    zips.retain(|zip| {
        zip.file_name()
            .is_some_and(|name| !packages.dir().join(name).is_file())
    });
    zips.sort_by_cached_key(|zip| (holds_world(zip), zip.clone()));
    let mut out = Vec::new();
    loop {
        let trying = zips.len();
        let mut failed = Vec::new();
        for zip in zips {
            match copy_one(&zip, packages, games) {
                Ok((path, game, swapped)) => out.push(Copied::Installed { path, game, swapped }),
                Err(e) => failed.push((zip, e)),
            }
        }
        if failed.is_empty() || failed.len() == trying {
            out.extend(failed.into_iter().map(|(zip, e)| Copied::Failed(zip, e)));
            return out;
        }
        zips = failed.into_iter().map(|(zip, _)| zip).collect();
    }
}

/// Whether the release at `zip` is a World, as far as it can be read.
fn holds_world(zip: &Path) -> bool {
    Folder::open(zip)
        .and_then(|f| Manifest::read(&f))
        .is_ok_and(|m| m.holds_world())
}

type Done = (PathBuf, Option<Game>, Vec<Game>);

fn copy_one(zip: &Path, packages: &Packages, games: &Path) -> Result<Done> {
    let manifest = Manifest::read(&Folder::open(zip)?)?;
    let has_game = crate::installed::read_games(games)
        .iter()
        .any(|g| g.file.world == manifest.slug);
    // Worked out before the World's installed, since one that's installed isn't tried again.
    let game = if manifest.holds_world() && !has_game {
        let folder = crate::free_folder(games, &manifest.slug);
        Some(Game::of_world(&folder, &manifest.name, zip, packages.dir())?)
    } else {
        None
    };
    let path = packages.install_file(zip)?;
    let swapped = swap_in(&manifest, &hash_of(&path)?, games)?;
    if let Some(game) = &game {
        game.write()?;
    }
    Ok((path, game, swapped))
}

/// Moves each Game in folder `games` that pins another release of `manifest`'s package and
/// version onto this one, `hash`, leaving those running alone: the Games moved.
fn swap_in(manifest: &Manifest, hash: &str, games: &Path) -> Result<Vec<Game>> {
    let mut swapped = Vec::new();
    for mut game in crate::installed::read_games(games) {
        let Some(pin) = game
            .file
            .packages
            .iter_mut()
            .find(|p| p.slug == manifest.slug && p.version == manifest.version && p.hash != hash)
        else {
            continue;
        };
        pin.hash = hash.to_owned();
        if game.is_running() {
            continue;
        }
        game.write()?;
        swapped.push(game);
    }
    Ok(swapped)
}
