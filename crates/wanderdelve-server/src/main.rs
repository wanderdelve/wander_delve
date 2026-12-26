//! The game server's command line.

use anyhow::{Context, bail};
use clap::Parser;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;
use wanderdelve_protocol::login::Mode;
use wanderdelve_server::cli::{
    Cli, Command, Compact, ImportCharacters, Invite, LoadTestArgs, Logins, Password, Serve, Unpack,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    wanderdelve_source::written::set_build(env!("WANDERDELVE_BUILD"));
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
    match Cli::parse().command {
        Command::Serve(serve) => run(serve).await,
        Command::ImportCharacters(import) => import_characters(&import),
        Command::LoadTest(args) => load_test(args).await,
        Command::Logins(logins) => set_logins(logins),
        Command::Invite(invite) => make_invite(&invite),
        Command::Password(password) => set_password(&password),
        Command::Compact(compact) => build_release(&compact),
        Command::Unpack(unpack) => unpack_release(&unpack),
        Command::Release(args) => release_package(&args),
        Command::Publish(publish) => {
            let index = wanderdelve_game::index::publish(&publish.releases, &publish.out)
                .map_err(anyhow::Error::msg)?;
            let worlds = index.worlds().len();
            println!(
                "{}: {} packages, {worlds} of them Worlds to get",
                publish.out.display(),
                index.packages.len()
            );
            Ok(())
        }
        Command::Game(game) => {
            println!(
                "{}",
                wanderdelve_server::manage_cli::game(&game).map_err(anyhow::Error::msg)?
            );
            Ok(())
        }
        Command::Cache(cache) => {
            println!(
                "{}",
                wanderdelve_server::manage_cli::cache(&cache).map_err(anyhow::Error::msg)?
            );
            Ok(())
        }
        Command::Players(players) => {
            println!(
                "{}",
                wanderdelve_server::manage_cli::players(&players).map_err(anyhow::Error::msg)?
            );
            Ok(())
        }
    }
}

fn build_release(args: &Compact) -> anyhow::Result<()> {
    let compacted = wanderdelve_server::compact::compact(&args.package, &args.packages);
    for problem in &compacted.problems {
        eprintln!("{problem}");
    }
    let Some(release) = compacted.release else {
        let n = compacted.problems.len();
        bail!(
            "{} has {n} problem{}; no release was built",
            args.package.display(),
            if n == 1 { "" } else { "s" }
        );
    };
    let path = release.write_to(&args.out)?;
    println!(
        "{}: {}, SHA-256 {}",
        path.display(),
        wanderdelve_server::manage::megabytes(release.bytes.len() as u64),
        release.hash
    );
    Ok(())
}

fn release_package(args: &wanderdelve_server::cli::Release) -> anyhow::Result<()> {
    use wanderdelve_server::release::{Releasing, by_hand, on_github, release};
    let how = Releasing {
        package: &args.package,
        repo: args.repo.as_deref(),
        out: &args.out,
        packages: &args.packages,
        address: args.address.as_deref(),
    };
    let publish = if args.github { on_github } else { by_hand };
    let done = release(&how, &publish).map_err(anyhow::Error::msg)?;
    println!(
        "{}: {}, SHA-256 {}\n  listed at {}",
        done.tag,
        wanderdelve_server::manage::megabytes(done.size),
        done.hash,
        done.url
    );
    if !args.github {
        println!("  put {} there", done.zip.display());
    }
    Ok(())
}

fn unpack_release(args: &Unpack) -> anyhow::Result<()> {
    let manifest = wanderdelve_source::release::unpack(&args.release, &args.out)?;
    println!(
        "{}: {} {}'s source",
        args.out.display(),
        manifest.slug,
        manifest.version
    );
    Ok(())
}

fn set_logins(logins: Logins) -> anyhow::Result<()> {
    let mode = Mode::parse(&logins.mode).context("no such mode")?;
    let saves = open_saves(&logins.saves)?;
    let shared = match (mode, logins.shared_password) {
        (Mode::Open, None) => {
            eprint!("The server's shared password: ");
            let mut line = String::new();
            std::io::stdin().read_line(&mut line)?;
            Some(line.trim_end_matches(['\r', '\n']).to_string())
        }
        (_, shared) => shared,
    };
    wanderdelve_server::auth::set_mode(&saves, mode, shared.as_deref()).map_err(anyhow::Error::msg)?;
    println!(
        "players log in to {} as {} now",
        logins.saves.display(),
        mode.as_str()
    );
    Ok(())
}

fn set_password(password: &Password) -> anyhow::Result<()> {
    let saves = open_saves(&password.saves)?;
    let (secret, made_up) = match &password.password {
        Some(given) => (given.clone(), false),
        None => (
            wanderdelve_server::auth::passphrase().map_err(anyhow::Error::msg)?,
            true,
        ),
    };
    wanderdelve_server::auth::set_password(&saves, &password.player, &secret).map_err(anyhow::Error::msg)?;
    if made_up {
        println!("{} logs in with {secret} now.", password.player.trim());
    } else {
        println!("{} has a new password.", password.player.trim());
    }
    Ok(())
}

fn make_invite(invite: &Invite) -> anyhow::Result<()> {
    let saves = open_saves(&invite.saves)?;
    if wanderdelve_server::auth::mode(&saves).map_err(anyhow::Error::msg)? != Mode::Invite {
        eprintln!("this server isn't invite-only, so the invite does nothing till it is (see logins)");
    }
    let since_epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    let nanos = i64::try_from(since_epoch.as_nanos()).unwrap_or(i64::MAX);
    let made_at = wanderdelve_server::stamps::stamp(wanderdelve_combat::Time(nanos));
    let code = wanderdelve_server::auth::invite(&saves, &made_at).map_err(anyhow::Error::msg)?;
    let identity = wanderdelve_server::tls::identity(&saves).map_err(anyhow::Error::msg)?;
    let link = wanderdelve_server::auth::invite_link(&invite.address, &code, &identity.fingerprint());
    println!("{link}");
    println!("They join with any name they like and {code} as their password.");
    Ok(())
}

async fn load_test(args: LoadTestArgs) -> anyhow::Result<()> {
    let test = wanderdelve_server::load_test::LoadTest {
        world: args.world,
        bots: args.bots,
        secs: args.secs,
        port: args.port,
        level: args.level,
        server: std::env::current_exe()?,
        server_log: args.server_log,
        packages: args.packages,
        lag: std::time::Duration::from_millis(args.lag_ms),
        spam: args.spam.map(|ability| (ability, args.spam_rate)),
        casts: args.casts,
    };
    let report = wanderdelve_server::load_test::run(&test).await?;
    print!("{report}");
    Ok(())
}

fn import_characters(import: &ImportCharacters) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(&import.file)
        .with_context(|| format!("can't read {}", import.file.display()))?;
    let characters = wanderdelve_server::import::parse_export(&text)?;
    let mut saves = open_saves(&import.saves)?;
    let count = saves.import_characters(&characters)?;
    println!("imported {count} characters into {}", import.saves.display());
    Ok(())
}

/// What `world_of` found to serve.
struct Serving {
    world: wanderdelve_world::World,
    saves: std::path::PathBuf,
    /// What its Game's called.
    game: String,
    /// What to log it as.
    shown: String,
    /// A Game's packages, and its World's hash among them.
    packages: Vec<wanderdelve_server::status::Served>,
    world_hash: Option<String>,
    /// A Game's lock, held while it runs.
    running: Option<wanderdelve_game::Running>,
    /// A Game, whose save has to be matched against its World.
    of_game: Option<wanderdelve_game::Game>,
    /// The folder a Game loads its packages from.
    packages_dir: std::path::PathBuf,
    /// Where a Game keeps what's derived from its ground, and its key.
    derived: Option<(wanderdelve_ground::derived::Cache, String)>,
}

/// The world to serve and its save file, from a Game's folder or a world and save file.
fn world_of(serve: &Serve) -> anyhow::Result<Serving> {
    if let Some(folder) = &serve.game {
        let game = wanderdelve_game::Game::read(folder)?;
        let running = game.lock()?;
        match wanderdelve_server::manage::clean_cache(&game.data_folder()) {
            Ok(cleaned) if cleaned.bytes > 0 => {
                tracing::info!(bytes = cleaned.bytes, "cleaned the derived-data cache")
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("couldn't clean the derived-data cache: {e}"),
        }
        let dir = serve.packages.clone().unwrap_or_else(|| game.default_packages());
        let world = game
            .load(&dir)
            .with_context(|| format!("can't load the Game at {}", folder.display()))?;
        let (packages, world_hash) = wanderdelve_server::manage::served_of(&game, &dir);
        return Ok(Serving {
            world,
            saves: game.save(),
            game: game.file.name.clone(),
            shown: folder.display().to_string(),
            packages,
            world_hash,
            running: Some(running),
            of_game: Some(game.clone()),
            packages_dir: dir,
            derived: Some(wanderdelve_server::manage::derived_of(&game)),
        });
    }
    let (Some(path), Some(saves)) = (&serve.world, &serve.saves) else {
        bail!("serve a Game with --game, or a world with --world and --saves");
    };
    if !path.exists() {
        bail!("there's no world at {}", path.display());
    }
    let world = match &serve.packages {
        Some(dir) => wanderdelve_world::World::open_among(path, dir),
        None => wanderdelve_world::World::open(path),
    }
    .with_context(|| format!("can't read the world at {}", path.display()))?;
    let name = saves
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Serving {
        world,
        saves: saves.clone(),
        game: name,
        shown: path.display().to_string(),
        packages: Vec::new(),
        world_hash: None,
        running: None,
        of_game: None,
        packages_dir: serve.packages.clone().unwrap_or_default(),
        derived: None,
    })
}

/// The game and saver for what `world_of` read, on save file `saves`, started as `serve` says,
/// with its Game's lock where it's a Game.
fn start_serving(
    serve: &Serve,
    serving: Serving,
    saves: wanderdelve_saves::Saves,
) -> (wanderdelve_server::AppState, Option<wanderdelve_game::Running>) {
    let logging = wanderdelve_server::game::meter::Logging {
        dir: serve.combat_log_dir.clone(),
        meter: serve.combat_meter.as_deref().is_some_and(|m| !m.is_empty()),
    };
    let mut about = wanderdelve_server::status::About::of(&serving.world, &serving.game);
    about.packages = serving.packages;
    if let Some(hash) = serving.world_hash {
        about.world_hash = hash;
    }
    if !serve.name.is_empty() {
        about.name = serve.name.clone();
    }
    about.message = serve.message.clone();
    about.max_players = serve.max_players;
    about.downloads = !serve.no_downloads;
    let state = wanderdelve_server::AppState::start_derived(
        std::sync::Arc::new(serving.world),
        saves,
        &logging,
        about,
        serving.derived,
    );
    (state, serving.running)
}

/// What starts the Game `serve` runs again, as it started first.
fn starter(serve: &Serve) -> wanderdelve_server::server::Starter {
    let serve = serve.clone();
    std::sync::Arc::new(move || {
        let serving = world_of(&serve).map_err(|e| format!("{e:#}"))?;
        let saves = open_saves(&serving.saves).map_err(|e| format!("{e:#}"))?;
        if let Some(game) = &serving.of_game {
            wanderdelve_server::manage::check_matched(game, &saves)?;
        }
        let (state, running) = start_serving(&serve, serving, saves);
        let lock = running.ok_or("it isn't a Game")?;
        tracing::info!("started the Game again");
        Ok((state, lock))
    })
}

async fn run(mut serve: Serve) -> anyhow::Result<()> {
    let reached_at = serve.reached_at().map_err(anyhow::Error::msg)?;
    if let Some(zip) = serve.export.take() {
        let folder = wanderdelve_server::export::ready(&serve.root, &zip).map_err(anyhow::Error::msg)?;
        serve.game = Some(folder);
    }
    let serving = world_of(&serve)?;
    let shown = serving.shown.clone();
    let packages = serving.packages_dir.clone();
    let saves = open_saves(&serving.saves)?;
    if let Some(game) = &serving.of_game {
        wanderdelve_server::manage::check_matched(game, &saves).map_err(anyhow::Error::msg)?;
    }
    let tls = if serve.no_tls {
        None
    } else {
        let identity = wanderdelve_server::tls::identity(&saves).map_err(anyhow::Error::msg)?;
        tracing::info!(
            fingerprint = %wanderdelve_protocol::tls::short(&identity.fingerprint()),
            "speaking TLS with the server's own certificate"
        );
        Some(identity.server_config().map_err(anyhow::Error::msg)?)
    };
    let (state, running) = start_serving(&serve, serving, saves);
    let announce = (!serve.host.is_loopback() && !serve.no_announce)
        .then(|| (state.about.name.clone(), state.about.world_hash.clone()));
    let listener = TcpListener::bind((serve.host, serve.port))
        .await
        .with_context(|| format!("can't listen on {}:{}", serve.host, serve.port))?;
    tracing::info!(addr = %listener.local_addr()?, world = %shown, "starting game server");
    let port = listener.local_addr()?.port();
    let _announcer = announce.map(|(name, hash)| {
        let ips = wanderdelve_server::lan::interfaces();
        let addrs: Vec<String> = ips.iter().map(|(ip, _)| format!("{ip}:{port}")).collect();
        tracing::info!(addresses = %addrs.join(", "), "announcing the server on the local network; players can also type one of these addresses");
        wanderdelve_server::lan::Announcer::start(&name, &hash, port, wanderdelve_server::lan::Targets::Broadcast)
    });
    let server = match running {
        Some(lock) => wanderdelve_server::server::Server::of_game(state, lock, starter(&serve)),
        None => wanderdelve_server::server::Server::running(state),
    };
    let server = match &serve.game {
        Some(folder) => server.in_game(folder.clone(), packages),
        None => server,
    }
    .reached_at(reached_at);
    // Admins log in from elsewhere only over TLS, as their password comes with each request.
    let server = if serve.game.is_some() && tls.is_some() {
        tracing::info!("admins can log in on this port");
        server.with_admin_logins()
    } else {
        server
    };
    let _admin = match &serve.game {
        Some(folder) => {
            let admin = wanderdelve_server::admin::serve(server.clone(), folder)
                .await
                .map_err(anyhow::Error::msg)?;
            tracing::info!(addr = %admin.addr, "admin routes for this machine, its token in the Game's admin.json");
            Some(admin)
        }
        None => None,
    };
    match tls {
        Some(config) => {
            let listener = wanderdelve_server::tls::TlsListener::new(listener, config)?;
            wanderdelve_server::serve(listener, server.clone(), stop_asked(server)).await?;
        }
        None => wanderdelve_server::serve(listener, server.clone(), stop_asked(server)).await?,
    }
    tracing::info!("stopped");
    Ok(())
}

/// Finishes at once on Ctrl-C. On SIGTERM, where there is one, as a deploy sends, it warns
/// everyone playing and finishes a minute later, or at a second signal; with no one playing, at
/// once.
async fn stop_asked(server: wanderdelve_server::server::Server) {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async move {
        let Ok(mut term) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) else {
            return std::future::pending().await;
        };
        term.recv().await;
        let warn = wanderdelve_server::game::restart::RESTART_WARNING_SECS;
        let Some(state) = server.playing() else { return };
        let playing = state.game.restarting(warn).await;
        if playing == 0 {
            return;
        }
        tracing::info!(playing, wait = warn, "stopping: warning everyone playing first");
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_secs(warn as u64)) => {}
            _ = term.recv() => {}
        }
    };
    #[cfg(not(unix))]
    let term = {
        let _ = server;
        std::future::pending::<()>()
    };
    tokio::select! {
        () = ctrl_c => {}
        () = term => {}
    }
}

fn open_saves(path: &std::path::Path) -> anyhow::Result<wanderdelve_saves::Saves> {
    wanderdelve_saves::Saves::open(path)
        .with_context(|| format!("can't open the save file {}", path.display()))
}
