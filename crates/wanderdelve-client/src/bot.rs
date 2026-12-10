//! A bot playing one of your characters on a server (the Go server's cmd/bot): it logs in as the
//! app does, over TLS with the server's pinned certificate, and plays a strategy of
//! `wanderdelve-bots` till the strategy quits or the server closes the connection. It reads the
//! world the server runs for its ground and classes: the one given, or the app's copy, found by
//! the hash the server gives.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use wanderdelve_bots::{Config, Log, Runner, TICK, build};
use wanderdelve_ground::Ground;
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::login::Credentials;
use wanderdelve_world::World;

use crate::folders::Folders;
use crate::net::{self, Login};
use crate::pins::Pins;
use crate::worlds::{Worlds, ZipWorlds};

/// What the bot plays, and how.
#[derive(Debug, Clone, clap::Parser)]
#[command(about = "Plays one of your characters on a server as a bot, till its strategy quits")]
pub struct Args {
    /// The server, as host:port.
    #[arg(long)]
    pub server: String,
    /// Your name on the server.
    #[arg(long)]
    pub player: String,
    /// Your password, if the server asks for one or you've set one.
    #[arg(long, env = "WANDERDELVE_PASSWORD", hide_env_values = true)]
    pub password: Option<String>,
    /// The server's shared password, for a newcomer to an open server.
    #[arg(long, env = "WANDERDELVE_SHARED_PASSWORD", hide_env_values = true)]
    pub shared_password: Option<String>,
    /// Which of your characters to play, by id: your highest level one if not given.
    #[arg(long)]
    pub character: Option<i64>,
    /// The world the server runs, a folder or zip: the app's copy of it if not given.
    #[arg(long)]
    pub world: Option<PathBuf>,
    /// The strategy: null, follow, chat, fight or route.
    #[arg(long, default_value = "null")]
    pub strategy: String,
    /// The strategy's config, as JSON or a JSON file.
    #[arg(long, default_value = "{}")]
    pub config: String,
    /// A line typed with a slash to send on entering, such as "/invite Bob"; give it again for
    /// more.
    #[arg(long = "command")]
    pub commands: Vec<String>,
    /// Loot every body that holds something for the bot, greed on rolls, and log what it gets.
    #[arg(long)]
    pub loot: bool,
    /// Log what's sent and heard; twice, others' movement too.
    #[arg(short, action = clap::ArgAction::Count)]
    pub verbose: u8,
    /// The app's data folder, for the servers it knows and its worlds: the usual one if not given.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
}

/// Plays the bot till it's done, logging to `log`, and gives where it ended up.
pub fn run(args: &Args, folders: &Folders, log: Log) -> Result<[f64; 3], String> {
    let config = config(&args.config)?;
    let strategy = build(&args.strategy, &config).map_err(|e| e.to_string())?;
    let pins = Arc::new(Pins::at(folders.known_servers()));
    let logs_in = (args.password.is_some() || args.shared_password.is_some()).then(|| Credentials {
        name: args.player.clone(),
        password: args.password.clone().unwrap_or_default(),
        shared: args.shared_password.clone().unwrap_or_default(),
    });
    let (status, _) = net::status(&args.server, &pins)?;
    let world = match &args.world {
        Some(path) => path.clone(),
        None => {
            let worlds = ZipWorlds::new(folders.worlds()).with_packages(folders.packages());
            let id = worlds.by_hash(&status.world.hash).ok_or_else(|| {
                format!(
                    "you haven't got the world {} runs: join it in the app first, or give --world",
                    args.server
                )
            })?;
            worlds.files(&id).ok_or("that world can't be read")?.0
        }
    };
    // A world in world files finds its biomes among the installed packages.
    crate::packages::pool(&crate::packages::folder(&folders.packages()));
    let world = Arc::new(
        World::open_among(&world, &folders.packages()).map_err(|e| format!("can't read the world: {e}"))?,
    );
    let character = match args.character {
        Some(id) => id,
        None => net::characters(&args.server, &pins, &args.player, logs_in.as_ref())?
            .first()
            .map(|c| c.id)
            .ok_or_else(|| format!("{} has no characters on {}", args.player, args.server))?,
    };

    let mut runner = Runner::new(strategy);
    runner.log = log;
    runner.commands = args.commands.clone();
    runner.loot = args.loot;
    runner.ground = grounds(&world);
    let classes = world.classes.clone();
    runner.class = Box::new(move |id| classes.iter().find(|c| c.id == id).cloned());
    let login = Login::Player {
        name: args.player.clone(),
        character,
    };
    let mut conn = net::connect(&args.server, &pins, &login, logs_in.as_ref(), || {});
    let start = Instant::now();
    while !runner.done(&conn) {
        runner.step(&mut conn, start.elapsed().as_secs_f64());
        std::thread::sleep(Duration::from_secs_f64(TICK));
    }
    runner.shut_down(&mut conn, start.elapsed().as_secs_f64());
    Ok(runner.controls.at)
}

/// A strategy's config: JSON, or a file of it.
fn config(text: &str) -> Result<Config, String> {
    let json = if text.trim_start().starts_with('{') {
        text.to_string()
    } else {
        std::fs::read_to_string(text).map_err(|e| format!("can't read the config {text}: {e}"))?
    };
    match serde_json::from_str(&json) {
        Ok(Value::Object(config)) => Ok(config),
        _ => Err("the config must be a JSON object".into()),
    }
}

/// Each continent's ground, read the first time the bot's there.
fn grounds(world: &World) -> wanderdelve_bots::GroundOf {
    let read: Mutex<HashMap<String, Arc<dyn NavGround>>> = Mutex::new(HashMap::new());
    let source = world.source.clone();
    Box::new(move |continent| {
        let mut read = read.lock().unwrap_or_else(|e| e.into_inner());
        let ground = read
            .entry(continent.to_string())
            .or_insert_with(|| Arc::new(Ground::of(source.clone(), continent)));
        Some(ground.clone())
    })
}
