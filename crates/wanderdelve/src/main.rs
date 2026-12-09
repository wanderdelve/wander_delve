//! The game app: `wanderdelve` opens a window on the start screen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod shell;

use clap::Parser;
use tracing_subscriber::EnvFilter;
use wanderdelve_client::screens::start::Start;
use wanderdelve_client::{App, Shared};

/// WanderDelve, the game.
#[derive(Parser)]
#[command(version)]
struct Args {}

fn main() -> anyhow::Result<()> {
    let Args {} = Args::parse();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
    shell::run(App::new(Start, Shared::default()))
}
