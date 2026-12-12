//! The game app: `wanderdelve` opens a window on the start screen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod display;
mod frame_times;
mod shell;

use std::path::PathBuf;

use anyhow::{Context as _, anyhow};
use clap::Parser;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;
use wanderdelve_client::screens::edit::EditScreen;
use wanderdelve_client::screens::start::Start;
use wanderdelve_client::{App, Folders, Options, Shared};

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
    wanderdelve_source::written::set_build(env!("WANDERDELVE_BUILD"));
    let args = Args::parse();
    let folders = args.folders()?;
    folders
        .create()
        .with_context(|| format!("couldn't make {}", folders.root().display()))?;
    let _log = log_to(&folders)?;
    tracing::info!(root = %folders.root().display(), "keeping files in");
    let program = std::env::current_exe().unwrap_or_default();
    if let Some(bundled) =
        wanderdelve_client::folders::bundled(std::env::var_os("DELVE_BUNDLED").map(Into::into), &program)
    {
        folders.copy_in_bundled(&bundled);
    }
    {
        // Off the start of the window: it reads each Game, and may take away a lot.
        let root = folders.root().to_path_buf();
        std::thread::spawn(move || {
            if let Err(e) = wanderdelve_client::manage::clean_cache(&root) {
                tracing::warn!("couldn't clean the derived-data cache: {e}");
            }
        });
    }
    let loaded = Options::load(&folders.options());
    if let Some(problem) = loaded.problem {
        tracing::warn!("{problem}");
    }
    let mut shared = Shared::new(folders, loaded.options);
    shared.keychain = wanderdelve_client::keychain::Os::or_in_memory();
    shared.audio = wanderdelve_client::audio::Audio::open();
    let packages = wanderdelve_client::packages::folder(&shared.folders.packages());
    wanderdelve_client::packages::hear_from(
        &mut shared.audio,
        &wanderdelve_client::packages::pool(&packages),
        None,
    );
    shared.server = args.server;
    shared.password = args.password.unwrap_or_default();
    shared.shared_password = args.shared_password.unwrap_or_default();
    let mut app = App::new(Start::default(), shared);
    if let Some(folder) = args.edit {
        app.open(EditScreen::open(&folder, args.land));
    }
    shell::run(app)
}

/// Logs to the terminal and to a file a day in the logs folder, keeping a week of them, and keeps
/// the recent warnings and errors for problem reports. Logs reach the file until the guard drops.
fn log_to(folders: &Folders) -> anyhow::Result<WorkerGuard> {
    let files = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("wanderdelve")
        .filename_suffix("log")
        .max_log_files(7)
        .build(folders.logs())
        .context("couldn't start the log file")?;
    let (file, guard) = tracing_appender::non_blocking(files);
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(file),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(wanderdelve_client::recent_log::Keeper::default)
                .with_filter(tracing_subscriber::filter::LevelFilter::WARN),
        )
        .init();
    Ok(guard)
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

    #[test]
    fn log_files_land_in_the_logs_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folders = Folders::at(dir.path());
        folders.create().unwrap();
        let guard = log_to(&folders).unwrap();
        tracing::info!("a line for the file");
        drop(guard);
        let logs: Vec<_> = std::fs::read_dir(folders.logs()).unwrap().collect();
        assert_eq!(logs.len(), 1);
        let text = std::fs::read_to_string(logs[0].as_ref().unwrap().path()).unwrap();
        assert!(text.contains("a line for the file"));
    }
}
