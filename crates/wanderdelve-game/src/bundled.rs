//! The packages bundled with the app: release zips in its `bundled/` folder, copied into the
//! installed packages when they aren't there yet. One is never replaced or taken away, so the
//! Worlds and Games people have stay as they were. Each bundled World copied in comes with a
//! first Game, in `games/<slug>/`.

use std::path::{Path, PathBuf};

use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::{Kind, Manifest};

use crate::installed::Packages;
use crate::{Game, Result};

/// What copying one bundled package in came to.
#[derive(Debug)]
pub enum Copied {
    /// Installed, at this path, with the Game made for it if it's a World.
    Installed(PathBuf, Option<Game>),
    /// It didn't install.
    Failed(PathBuf, crate::Error),
}

/// Copies each release in folder `bundled` that `packages` hasn't got (by its file name, which
/// names its hash) into it, making a first Game in folder `games` for each World. Those already
/// installed are left alone and not reported.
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
            Ok((path, game)) => Copied::Installed(path, game),
            Err(e) => Copied::Failed(zip, e),
        });
    }
    out
}

fn copy_one(zip: &Path, packages: &Packages, games: &Path) -> Result<(PathBuf, Option<Game>)> {
    let path = packages.install_file(zip)?;
    let manifest = Manifest::read(&Folder::open(&path)?)?;
    if manifest.kind != Kind::World {
        return Ok((path, None));
    }
    // Its own folder, by its slug, unless that's taken.
    let mut folder = games.join(&manifest.slug);
    let mut n = 2;
    while folder.exists() {
        folder = games.join(format!("{}-{n}", manifest.slug));
        n += 1;
    }
    let game = Game::of_world(&folder, &manifest.name, &path, packages.dir())?;
    game.write()?;
    Ok((path, Some(game)))
}
