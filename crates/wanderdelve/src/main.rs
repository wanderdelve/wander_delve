//! The game app: `wanderdelve` opens a window on the start screen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use anyhow::anyhow;
use clap::Parser;
use wanderdelve::shell;
use wanderdelve_client::screens::edit::EditScreen;
use wanderdelve_client::screens::start::Start;
use wanderdelve_client::{App, Folders};

/// WanderDelve, the game.
#[derive(Parser, Debug)]
#[command(version)]
struct Args {
    /// The folder to keep everything in, in place of the standard one for this OS.
    #[arg(long, env = "WANDERDELVE_DATA_DIR", value_name = "FOLDER")]
    data_dir: Option<PathBuf>,

    /// A game server for Join to pick first, as host:port.
    #[arg(long, env = "WANDERDELVE_SERVER", value_name = "ADDRESS")]
    server: Option<String>,

    /// Your password, filled in on Join.
    #[arg(long, env = "WANDERDELVE_PASSWORD", hide_env_values = true)]
    password: Option<String>,

    /// A server's shared password, which a newcomer gives once on a server open to them, filled
    /// in on Join.
    #[arg(long, env = "WANDERDELVE_SHARED_PASSWORD", hide_env_values = true)]
    shared_password: Option<String>,

    /// Where packages to download come from, in place of the usual: a JSON file like the repo's
    /// `registries.json`, giving each package's registry address.
    #[arg(long, env = "DELVE_SOURCES", value_name = "FILE")]
    sources: Option<PathBuf>,

    /// Opens the editor on the package source in this folder, at its only Land or the one
    /// `--land` names.
    #[arg(long, value_name = "FOLDER")]
    edit: Option<PathBuf>,

    /// The Land to edit, by its key, when the package has more than one.
    #[arg(long, value_name = "KEY", requires = "edit")]
    land: Option<String>,
}

impl Args {
    fn folders(&self) -> anyhow::Result<Folders> {
        match &self.data_dir {
            Some(dir) => Ok(Folders::at(dir)),
            None => Folders::standard().ok_or_else(|| anyhow!("found no home folder; pass --data-dir")),
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let folders = args.folders()?;
    let _log = wanderdelve::keep_in(&folders)?;
    let program = std::env::current_exe().unwrap_or_default();
    if let Some(bundled) =
        wanderdelve_client::folders::bundled(std::env::var_os("DELVE_BUNDLED").map(Into::into), &program)
    {
        folders.copy_in_bundled(&bundled);
    }
    let mut shared = wanderdelve::shared(folders);
    wanderdelve::hear_packages(&mut shared);
    shared.server = args.server;
    if let Some(file) = args.sources {
        let shown = file.display();
        let bytes = std::fs::read(&file).map_err(|e| anyhow!("{shown}: {e}"))?;
        shared.published =
            wanderdelve_game::sources::Sources::read(&bytes).map_err(|e| anyhow!("{shown}: {e}"))?;
    }
    shared.password = args.password.unwrap_or_default();
    shared.shared_password = args.shared_password.unwrap_or_default();
    let mut app = App::new(Start::default(), shared);
    if let Some(folder) = args.edit {
        app.open(EditScreen::open(&folder, args.land));
    }
    shell::run(app, shell::event_loop()?, shell::Extras::from_env())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_moves_every_folder() {
        let args = Args::try_parse_from(["wanderdelve", "--data-dir", "/games/wd"]).unwrap();
        let folders = args.folders().unwrap();
        assert_eq!(folders.root(), PathBuf::from("/games/wd"));
        assert_eq!(folders.games(), PathBuf::from("/games/wd/games"));
    }

    #[test]
    fn without_data_dir_the_folders_are_the_standard_ones() {
        let args = Args::try_parse_from(["wanderdelve"]).unwrap();
        assert_eq!(args.folders().unwrap(), Folders::standard().unwrap());
    }
}
