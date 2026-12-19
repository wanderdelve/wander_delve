//! Importing packages from release zips picked by hand: they're installed, and what's new to play
//! is offered, a Game of each new World and an upgrade of each Game they move on.

use std::path::{Path, PathBuf};

use wanderdelve_game::Game;
use wanderdelve_game::installed::{Installed, Packages, read_games};
use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::Manifest;

use crate::manage;

/// What importing some zips came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Imported {
    /// The packages now installed, each by its name and version.
    pub installed: Vec<String>,
    pub offers: Vec<Offer>,
    /// What didn't go in, or can't be played yet, and why.
    pub problems: Vec<String>,
}

/// Something to do with what was imported.
#[derive(Debug, Clone, PartialEq)]
pub enum Offer {
    /// Making the first Game of the World whose release is at `world`.
    Make { name: String, world: PathBuf },
    /// Upgrading the Game `name`, in `folder`, with a line for each package that moves.
    Upgrade {
        name: String,
        folder: PathBuf,
        moved: Vec<String>,
    },
}

/// Installs the releases at `zips` in data folder `root`, all of them before any is looked at,
/// since one may need another. It hashes releases, so it's slow.
pub fn import(root: &Path, zips: &[PathBuf]) -> Imported {
    let packages = Packages::new(manage::packages_dir(root));
    let mut out = Imported::default();
    let mut new: Vec<Installed> = Vec::new();
    for zip in zips {
        let file = zip.file_name().unwrap_or_default().to_string_lossy();
        if wanderdelve_server::export::is_one(zip) {
            out.problems.push(format!(
                "{file} is an exported Game, not a package. Open it in Manage."
            ));
            continue;
        }
        let installed = packages
            .install_file(zip)
            .map_err(|e| e.to_string())
            .and_then(|path| {
                let manifest = Folder::open(&path)
                    .and_then(|folder| Manifest::read(&folder))
                    .map_err(|e| e.to_string())?;
                Ok(Installed { manifest, path })
            });
        match installed {
            Ok(package) => {
                out.installed.push(named(&package.manifest));
                new.push(package);
            }
            Err(why) => out
                .problems
                .push(format!("{file} isn't a package this app takes: {why}")),
        }
    }
    if new.is_empty() {
        return out;
    }
    let games = read_games(&manage::games_dir(root));
    for world in new.iter().filter(|p| p.manifest.holds_world()) {
        if !games.iter().any(|g| g.file.world == world.manifest.slug) {
            make(&packages, world, &mut out);
        }
    }
    for game in &games {
        upgrade(root, &packages, game, &new, &mut out);
    }
    out
}

/// Offers to make a Game of `world`, or says what it lacks.
fn make(packages: &Packages, world: &Installed, out: &mut Imported) {
    let name = &world.manifest.name;
    match packages.lacking(&world.manifest) {
        Ok(lacking) if !lacking.is_empty() => {
            out.problems.push(format!(
                "{name} can't be played yet. Import what it needs too: {}.",
                lacking.join(", ")
            ));
            return;
        }
        Err(e) => {
            out.problems.push(format!("{name} can't be played yet: {e}."));
            return;
        }
        Ok(_) => {}
    }
    // Nothing's written till it's asked for.
    match Game::of_world(Path::new(""), name, &world.path, packages.dir()) {
        Ok(_) => out.offers.push(Offer::Make {
            name: name.clone(),
            world: world.path.clone(),
        }),
        Err(e) => out.problems.push(format!("{name} can't be played yet: {e}.")),
    }
}

/// Offers to upgrade `game` if what's `new` moves it on, or says why it can't be.
fn upgrade(root: &Path, packages: &Packages, game: &Game, new: &[Installed], out: &mut Imported) {
    let name = &game.file.name;
    let its = |p: &&Installed| game.file.packages.iter().any(|pin| pin.slug == p.manifest.slug);
    if !new.iter().any(|p| its(&p)) {
        return;
    }
    // A newer World may need what isn't here.
    let lacking = game
        .newer_world(packages.dir())
        .and_then(|world| packages.lacking(&world.manifest).ok())
        .unwrap_or_default();
    if !lacking.is_empty() {
        out.problems.push(format!(
            "{name} can't be upgraded yet. Import what it needs too: {}.",
            lacking.join(", ")
        ));
        return;
    }
    match manage::upgrade_of(root, &game.folder) {
        Ok(Some(up)) => out.offers.push(Offer::Upgrade {
            name: name.clone(),
            folder: game.folder.clone(),
            moved: up.moved.iter().map(ToString::to_string).collect(),
        }),
        Ok(None) => {
            let another = new.iter().filter(its).find(|p| {
                game.file.packages.iter().any(|pin| {
                    pin.slug == p.manifest.slug
                        && pin.version == p.manifest.version
                        && pin.file_name() != p.path.file_name().unwrap_or_default().to_string_lossy()
                })
            });
            if let Some(p) = another {
                out.problems.push(format!(
                    "{name} has another build of {}. To upgrade it, give the package a higher version.",
                    named(&p.manifest)
                ));
            }
        }
        Err(why) => out.problems.push(format!("{name} can't be upgraded: {why}.")),
    }
}

fn named(manifest: &Manifest) -> String {
    format!("{} {}", manifest.name, manifest.version)
}

/// Does what's offered, giving what to say of it.
pub fn take_up(root: &Path, offer: &Offer) -> Result<String, String> {
    match offer {
        Offer::Make { name, world } => {
            manage::make(root, name, world).map(|game| format!("{} is ready to play.", game.file.name))
        }
        Offer::Upgrade { name, folder, .. } => {
            manage::upgrade(root, folder).map(|_| format!("{name} is upgraded."))
        }
    }
}
