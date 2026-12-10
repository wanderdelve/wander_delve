//! What the `game` and `players` commands do, over `manage`, each giving back the text to print.

use std::path::{Path, PathBuf};

use crate::cli::{GameAction, GameArgs};
use crate::manage;

/// Does a `game` command.
pub fn game(args: &GameArgs) -> Result<String, String> {
    let root = &args.root.root;
    match &args.action {
        GameAction::List => Ok(list(root)),
        GameAction::New { name, world } => {
            let world = world_release(root, world)?;
            let game = manage::make(root, name, &world)?;
            Ok(format!("Made {} in {}.", game.file.name, game.folder.display()))
        }
        GameAction::Show { game } => Ok(show(root, &game_folder(root, game)?)),
        GameAction::Supply { game, zip } => {
            let folder = game_folder(root, game)?;
            manage::supply(root, &folder, zip)?;
            Ok(format!("Supplied it. {}", manage::row(root, &folder).summary()))
        }
    }
}

fn list(root: &Path) -> String {
    let rows = manage::games(root);
    if rows.is_empty() {
        return format!("No Games in {}.", manage::games_in(root).display());
    }
    let mut out = String::new();
    for row in rows {
        let folder = row
            .folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push_str(&format!("{folder}: {} · {}", row.name, row.summary()));
        match row.missing() {
            0 => {}
            1 => out.push_str(" · missing 1 package"),
            n => out.push_str(&format!(" · missing {n} packages")),
        }
        out.push('\n');
    }
    out.trim_end().to_string()
}

fn show(root: &Path, folder: &Path) -> String {
    let row = manage::row(root, folder);
    let mut out = format!("{}\n{}\n{}", row.name, folder.display(), row.summary());
    if let Err(why) = &row.game {
        out.push_str(&format!("\n{why}"));
    }
    for (pin, have) in &row.packages {
        let state = if *have { "installed" } else { "MISSING" };
        out.push_str(&format!(
            "\n  {} {} {} {state}",
            pin.slug,
            pin.version,
            &pin.hash[..pin.hash.len().min(8)]
        ));
    }
    out
}

/// The folder of Game `game`, a folder in `games/`.
pub fn game_folder(root: &Path, game: &str) -> Result<PathBuf, String> {
    let folder = manage::games_in(root).join(game);
    let is_name = !game.is_empty() && !game.contains(['/', '\\']) && game != "." && game != "..";
    if is_name && folder.join(wanderdelve_game::GAME_FILE).is_file() {
        return Ok(folder);
    }
    let known: Vec<String> = manage::games(root)
        .iter()
        .filter_map(|r| r.folder.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    Err(if known.is_empty() {
        format!(
            "There's no Game {game}, nor any in {}.",
            manage::games_in(root).display()
        )
    } else {
        format!("There's no Game {game}. The Games are: {}.", known.join(", "))
    })
}

/// The release of World `world`: an installed World's slug, its newest version, or a zip's path.
fn world_release(root: &Path, world: &str) -> Result<PathBuf, String> {
    let path = Path::new(world);
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    manage::worlds(root)
        .into_iter()
        .filter(|w| w.manifest.slug == world)
        .max_by(|a, b| a.manifest.version.cmp(&b.manifest.version))
        .map(|w| w.path)
        .ok_or_else(|| {
            format!(
                "There's no World {world} installed in {}.",
                manage::packages_in(root).display()
            )
        })
}
