//! The game app, for the programs that start it: `wanderdelve` on a computer, and
//! `wanderdelve-android` on a phone.

pub mod crashes;
mod display;
mod frame_times;
mod icon;
pub mod installing;
mod measure;
pub mod readout;
pub mod shell;

use anyhow::Context as _;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;
use wanderdelve_client::{Folders, Options, Shared};

/// What this build is: its version and commit.
pub const BUILD: &str = env!("WANDERDELVE_BUILD");

/// Makes the app's folders and starts its log there, which runs until the guard drops.
pub fn keep_in(folders: &Folders) -> anyhow::Result<WorkerGuard> {
    wanderdelve_source::written::set_build(BUILD);
    folders
        .create()
        .with_context(|| format!("couldn't make {}", folders.root().display()))?;
    let log = log_to(folders)?;
    tracing::info!(root = %folders.root().display(), build = BUILD, "keeping files in");
    Ok(log)
}

/// What the screens share: the options, the keychain and the sound, for an app keeping its files
/// in `folders`. Old derived data is cleared out as it starts.
pub fn shared(folders: Folders) -> Shared {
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
    shared
}

/// Takes the app's sounds and music from the packages installed.
pub fn hear_packages(shared: &mut Shared) {
    let packages = wanderdelve_client::packages::folder(&shared.folders.packages());
    wanderdelve_client::packages::hear_from(
        &mut shared.audio,
        &wanderdelve_client::packages::pool(&packages),
        None,
    );
}

/// Logs to the terminal and to a file a day in the logs folder, keeping a week of them, and keeps
/// the recent warnings and errors for problem reports. Logs reach the file until the guard drops.
pub fn log_to(folders: &Folders) -> anyhow::Result<WorkerGuard> {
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
