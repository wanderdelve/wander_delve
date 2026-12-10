//! The packages bundled with the app: release zips in its `bundled/` folder, copied into the
//! installed packages when they aren't there yet. One is never replaced or taken away, so the
//! Worlds and Games people have stay as they were. A bundled World no Game is made from yet comes
//! with a first Game, in `games/<slug>/`. A release of the same version as one a Game pins, as a
//! build made in development is, takes its place in the Game; a newer version is only installed,
//! for the Game to be upgraded to in Manage.

use std::path::{Path, PathBuf};

use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::{Kind, Manifest};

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
/// made from. Those already installed are left alone and not reported.
pub fn copy_in(bundled: &Path, packages: &Packages, games: &Path) -> Vec<Copied> {
    let Ok(dir) = std::fs::read_dir(bundled) else {
        return Vec::new();
    };
    let mut zips: Vec<PathBuf> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "zip"))
        .collect();
    zips.sort();
    let mut out = Vec::new();
    for zip in zips {
        let Some(name) = zip.file_name() else { continue };
        if packages.dir().join(name).is_file() {
            continue;
        }
        out.push(match copy_one(&zip, packages, games) {
            Ok((path, game, swapped)) => Copied::Installed { path, game, swapped },
            Err(e) => Copied::Failed(zip, e),
        });
    }
    out
}

type Done = (PathBuf, Option<Game>, Vec<Game>);

fn copy_one(zip: &Path, packages: &Packages, games: &Path) -> Result<Done> {
    let path = packages.install_file(zip)?;
    let manifest = Manifest::read(&Folder::open(&path)?)?;
    let swapped = swap_in(&manifest, &hash_of(&path)?, games)?;
    let has_game = crate::installed::read_games(games)
        .iter()
        .any(|g| g.file.world == manifest.slug);
    if manifest.kind != Kind::World || has_game {
        return Ok((path, None, swapped));
    }
    let folder = crate::free_folder(games, &manifest.slug);
    let game = Game::of_world(&folder, &manifest.name, &path, packages.dir())?;
    game.write()?;
    Ok((path, Some(game), swapped))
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
