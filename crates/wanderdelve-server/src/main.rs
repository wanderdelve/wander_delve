//! The game server's command line.

use anyhow::{Context, bail};
use clap::Parser;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;
use wanderdelve_server::cli::{Cli, Command, ImportCharacters, Serve};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
    match Cli::parse().command {
        Command::Serve(serve) => run(serve).await,
        Command::ImportCharacters(import) => import_characters(&import),
    }
}

fn import_characters(import: &ImportCharacters) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(&import.file)
        .with_context(|| format!("can't read {}", import.file.display()))?;
    let characters = wanderdelve_server::import::parse_export(&text)?;
    let mut saves = wanderdelve_saves::Saves::open(&import.saves)
        .with_context(|| format!("can't open the save file {}", import.saves.display()))?;
    let count = saves.import_characters(&characters)?;
    println!("imported {count} characters into {}", import.saves.display());
    Ok(())
}

async fn run(serve: Serve) -> anyhow::Result<()> {
    if !serve.world.exists() {
        bail!("there's no world at {}", serve.world.display());
    }
    let world = wanderdelve_world::World::open(&serve.world)
        .with_context(|| format!("can't read the world at {}", serve.world.display()))?;
    let saves = wanderdelve_saves::Saves::open(&serve.saves)
        .with_context(|| format!("can't open the save file {}", serve.saves.display()))?;
    let state = wanderdelve_server::AppState::start(std::sync::Arc::new(world), saves);
    let listener = TcpListener::bind((serve.host, serve.port))
        .await
        .with_context(|| format!("can't listen on {}:{}", serve.host, serve.port))?;
    tracing::info!(addr = %listener.local_addr()?, world = %serve.world.display(), "starting game server");
    wanderdelve_server::serve(listener, state, stop_asked()).await?;
    tracing::info!("stopped");
    Ok(())
}

/// Finishes on Ctrl-C, or on SIGTERM where there is one.
async fn stop_asked() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut term) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            term.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = term => {}
    }
}
