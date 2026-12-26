//! What the command line takes.

use clap::{Parser, Subcommand};
use std::net::IpAddr;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "wanderdelve-server",
    version,
    about = "Runs a WanderDelve world for players to join"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Runs the game for one world, keeping characters in a SQLite save file.
    Serve(Serve),
    /// Adds characters from Rails' export (`bin/rails 'native:export_characters[owner/repo,path]'`) to
    /// a save file, or updates those it has.
    ImportCharacters(ImportCharacters),
    /// Plays bots against a server run from this program, and reports the CPU, memory and bytes
    /// sent each player costs it.
    LoadTest(LoadTestArgs),
    /// Sets how players log in to the server a save file is for. Run it while the server's
    /// stopped.
    Logins(Logins),
    /// Makes an invite for a friend to join an invite-only server, and prints it.
    Invite(Invite),
    /// Gives a player a password, as for one who never set one before the server stopped
    /// trusting names. Run it while the server's stopped.
    Password(Password),
    /// Checks a package's source as fully as the game can, printing every problem with where it
    /// is, and builds its release zip, named for its hash, only when there are none.
    Compact(Compact),
    /// Unpacks a release zip into a package source folder, which building again gives the same
    /// release.
    Unpack(Unpack),
    /// Releases a package kept in a `TYPE/NAME` folder of its repo: checks and builds it as
    /// compact does, publishes it, and lists it in the repo's `registry.json`, which it commits.
    Release(Release),
    /// Lays release zips out to be published for the app to download: a folder to put on a web
    /// server, with the index of them.
    Publish(Publish),
    /// Lists, makes and fixes the Games in a data folder, as the app's Manage does. A Game's
    /// changed only while it's stopped.
    Game(GameArgs),
    /// Lists and changes a stopped Game's players and characters, and how players join it, as
    /// the app's Manage does.
    Players(PlayersArgs),
    /// Shows, cleans or clears the cache of what's derived from the Games' ground, kept in the data
    /// folder's `cache/derived`.
    Cache(CacheArgs),
}

#[derive(Debug, clap::Args)]
pub struct CacheArgs {
    #[command(flatten)]
    pub root: Root,
    #[command(subcommand)]
    pub action: CacheAction,
}

#[derive(Debug, Subcommand)]
pub enum CacheAction {
    /// How much it holds.
    Size,
    /// Takes away what no Game needs, what's derived the old way, and the least recently used
    /// past its cap. Each Game's server does this as it starts.
    Clean,
    /// Takes away everything in it. It's always safe: it's derived again as it's needed.
    Clear,
}

#[derive(Debug, clap::Args)]
pub struct PlayersArgs {
    #[command(flatten)]
    pub root: Root,
    #[command(subcommand)]
    pub action: PlayersAction,
}

/// A Game and one of its players.
#[derive(Debug, clap::Args)]
pub struct GamePlayer {
    /// The Game's folder in `games/`.
    pub game: String,
    /// The player's name.
    pub player: String,
}

/// A Game and one of its characters.
#[derive(Debug, clap::Args)]
pub struct GameCharacter {
    /// The Game's folder in `games/`.
    pub game: String,
    /// The character's number, as `players characters` lists it.
    pub character: i64,
}

#[derive(Debug, Subcommand)]
pub enum PlayersAction {
    /// Lists a Game's players and how they join it.
    List {
        /// The Game's folder in `games/`.
        game: String,
    },
    /// Lists a player's characters, each with its number.
    Characters(GamePlayer),
    /// Bans a player: they can't log in till they're unbanned.
    Ban(GamePlayer),
    Unban(GamePlayer),
    /// Deletes a player: they can't log in or play till they're restored. Their characters and
    /// name are kept.
    Delete(GamePlayer),
    Restore(GamePlayer),
    /// Clears a player's password, so they set a new one as they next log in.
    ResetPassword(GamePlayer),
    /// Makes a player an admin of the Game, adding them if they're new: they can manage it from
    /// another machine, logging in with their password, and their characters use the admin
    /// commands in play. One with no password gets one made up, which it prints.
    Admin {
        #[command(flatten)]
        player: GamePlayer,
        /// A password to give them, in place of the one they have.
        #[arg(long, env = "WANDERDELVE_ADMIN_PASSWORD", hide_env_values = true)]
        password: Option<String>,
    },
    /// Stops a player being an admin of the Game.
    Unadmin(GamePlayer),
    /// Takes back an invite no one has claimed, by its number in `list`.
    RevokeInvite {
        /// The Game's folder in `games/`.
        game: String,
        /// The invite's number.
        invite: i64,
    },
    /// Deletes a character: it can't be played till it's restored.
    DeleteCharacter(GameCharacter),
    RestoreCharacter(GameCharacter),
    /// Sets how players join: trusted, by name alone; open, newcomers giving a shared password,
    /// then their own; or invite, newcomers joining with an invite's code (the `invite` command
    /// makes them, and a server's admins in Manage).
    Joining {
        /// The Game's folder in `games/`.
        game: String,
        #[arg(value_parser = ["trusted", "open", "invite"])]
        mode: String,
        /// An open Game's shared password; one is made up and printed if it's not given.
        #[arg(long, env = "WANDERDELVE_SHARED_PASSWORD", hide_env_values = true)]
        shared_password: Option<String>,
    },
}

/// A data folder: one that holds `games/` and `packages/`, as the app's does.
#[derive(Debug, clap::Args)]
pub struct Root {
    /// The data folder, holding `games/` and `packages/`.
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
}

#[derive(Debug, clap::Args)]
pub struct GameArgs {
    #[command(flatten)]
    pub root: Root,
    #[command(subcommand)]
    pub action: GameAction,
}

#[derive(Debug, Subcommand)]
pub enum GameAction {
    /// Lists the Games, each with whether it's running, its World, and any packages it's missing.
    List,
    /// Makes a Game of an installed World.
    New {
        /// The Game's name; its folder in `games/` is named from it.
        name: String,
        /// The World: an installed one's slug, its newest version, or a release zip's path.
        #[arg(long)]
        world: String,
    },
    /// Shows a Game and each package it pins, installed or missing.
    Show {
        /// The Game's folder in `games/`.
        game: String,
    },
    /// Works out what's slow to derive from a stopped Game's ground, each plate's navmesh, into
    /// the data folder's cache, so its server never waits on it.
    Warm {
        /// The Game's folder in `games/`.
        game: String,
    },
    /// Says whether a Game's server has it running, stopping, stopped or starting.
    State {
        /// The Game's folder in `games/`.
        game: String,
    },
    /// Stops a Game its server's running, warning everyone playing first, and waits till it's
    /// stopped. The server keeps listening, and Manage can change the Game.
    Stop {
        /// The Game's folder in `games/`.
        game: String,
        /// How long everyone playing has, in seconds.
        #[arg(long = "in", default_value_t = crate::admin::STOP_IN)]
        secs: i64,
    },
    /// Starts a stopped Game on its server again, reading it afresh, and waits till it's running.
    Start {
        /// The Game's folder in `games/`.
        game: String,
    },
    /// Writes a stopped Game as one zip, with every package it uses, to move it to another data
    /// folder, such as a server's.
    Export {
        /// The Game's folder in `games/`.
        game: String,
        /// Where to write the zip.
        zip: PathBuf,
    },
    /// Unpacks a Game's export into the data folder: its Game into `games/` and the packages it
    /// uses into `packages/`. Refused if its Game's folder is there already.
    Import {
        /// The export's zip.
        zip: PathBuf,
    },
    /// Upgrades a stopped Game: to this app's formats, if any of it is in an older one, or else
    /// to the newest installed version of its World and of each package that needs. Moving to a
    /// newer World first says what it would do to the characters, and does it only with --yes:
    /// what the World no longer has is set aside till it has it again, and characters where it
    /// has no place go home. A copy of it as it was goes in its `before-upgrade/`.
    Upgrade {
        /// The Game's folder in `games/`.
        game: String,
        /// Moves it to a newer World, as it says it would.
        #[arg(long)]
        yes: bool,
    },
    /// Installs a release zip for one of a Game's missing packages.
    Supply {
        /// The Game's folder in `games/`.
        game: String,
        /// The release zip.
        zip: PathBuf,
    },
}

#[derive(Debug, clap::Args)]
pub struct Compact {
    /// The package's source folder.
    pub package: PathBuf,
    /// The folder to put the release in.
    pub out: PathBuf,
    /// The installed packages it's checked among: the newest of each it depends on.
    #[arg(long, default_value = "packages")]
    pub packages: PathBuf,
}

#[derive(Debug, clap::Args)]
pub struct Release {
    /// The package's source folder, such as `worlds/fragment` in its repo.
    pub package: PathBuf,
    /// The repo, if it isn't the nearest folder over the package with a registry or `.git`.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Where releases are served, with `{tag}` and `{file}` in it, such as
    /// `https://github.com/OWNER/REPO/releases/download/{tag}/{file}`. Needed for the repo's first
    /// release, and given again to move them.
    #[arg(long)]
    pub address: Option<String>,
    /// Publishes it as a GitHub release with `gh`, tagged `TYPE/NAME-VERSION` at the repo's
    /// commit, which has to be pushed. Without it, put the zip where the address says yourself.
    #[arg(long)]
    pub github: bool,
    /// Where its zip's kept here too.
    #[arg(long, default_value = "packages")]
    pub out: PathBuf,
    /// The installed packages it's checked among: the newest of each it depends on.
    #[arg(long, default_value = "packages")]
    pub packages: PathBuf,
}

#[derive(Debug, clap::Args)]
pub struct Publish {
    /// The folder of release zips: the Worlds to offer, and the packages they need.
    pub releases: PathBuf,
    /// The folder to lay them out in, each at `<package>/<version>.zip` beside `index.json`.
    pub out: PathBuf,
}

#[derive(Debug, clap::Args)]
pub struct Unpack {
    /// The release zip.
    pub release: PathBuf,
    /// The folder to put the package's source in, made if it isn't there. It mustn't hold
    /// anything yet.
    pub out: PathBuf,
}

#[derive(Debug, clap::Args)]
pub struct Password {
    /// The SQLite save file.
    #[arg(long)]
    pub saves: PathBuf,
    /// The player's name.
    #[arg(long)]
    pub player: String,
    /// Their new password; one is made up and printed if it's not given.
    #[arg(long, env = "WANDERDELVE_PASSWORD", hide_env_values = true)]
    pub password: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct Logins {
    /// The SQLite save file, made if there's none.
    #[arg(long)]
    pub saves: PathBuf,
    /// trusted: by name alone, till a player sets a password. open: newcomers give the server's shared password once, and their
    /// own after that. invite: newcomers join with an invite's code.
    #[arg(long, value_parser = ["trusted", "open", "invite"])]
    pub mode: String,
    /// The shared password for an open server, read from here rather than typed in.
    #[arg(long, env = "WANDERDELVE_SHARED_PASSWORD", hide_env_values = true)]
    pub shared_password: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct Invite {
    /// The SQLite save file.
    #[arg(long)]
    pub saves: PathBuf,
    /// Where friends reach the server, as host:port.
    #[arg(long)]
    pub address: String,
}

#[derive(Debug, clap::Args)]
pub struct LoadTestArgs {
    /// The world: its folder, or a world.zip, or a World package's folder or release.
    #[arg(long)]
    pub world: PathBuf,
    /// How many bots play.
    #[arg(long, default_value_t = 20)]
    pub bots: usize,
    /// How long to measure, in seconds, once they've entered.
    #[arg(long, default_value_t = 60)]
    pub secs: u64,
    /// The bots' level.
    #[arg(long, default_value_t = 10)]
    pub level: i64,
    /// Where to write the server's log, as RUST_LOG asks for it.
    #[arg(long)]
    pub server_log: Option<PathBuf>,
    /// A folder of the packages a World package depends on, such as a data folder's `packages/`.
    #[arg(long)]
    pub packages: Option<PathBuf>,
    /// The port the server it runs listens on.
    #[arg(long, env = "DELVE_GAME_PORT", default_value_t = wanderdelve_protocol::DEFAULT_PORT)]
    pub port: u16,
    /// Milliseconds each message is held back each way between a bot and the server, as a server
    /// far off holds them.
    #[arg(long, default_value_t = 0)]
    pub lag_ms: u64,
    /// Has the bots fight with only this ability, pressing it over and over.
    #[arg(long)]
    pub spam: Option<String>,
    /// How many times a second they press it.
    #[arg(long, default_value_t = 8.0)]
    pub spam_rate: f64,
    /// Where to write each bot's presses and what it heard of its casts, a line each.
    #[arg(long)]
    pub casts: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct ImportCharacters {
    /// The export: a character's JSON a line.
    pub file: PathBuf,
    /// The SQLite save file, made if there's none.
    #[arg(long)]
    pub saves: PathBuf,
}

#[derive(Debug, Clone, clap::Args)]
pub struct Serve {
    /// The Game to run: its folder, with its game.toml and its save.sqlite.
    #[arg(long, conflicts_with_all = ["world", "saves"])]
    pub game: Option<PathBuf>,
    /// Instead, a Game's export to run: unpacked into `--root` the first time, and after that
    /// the Game it unpacked is run as it is, whatever the zip holds.
    #[arg(long, conflicts_with_all = ["game", "world", "saves", "packages"])]
    pub export: Option<PathBuf>,
    /// With `--export`, the data folder it's unpacked into, holding `games/` and `packages/`.
    #[arg(long, requires = "export", default_value = ".")]
    pub root: PathBuf,
    /// Where the Game's packages are; by default the `packages/` beside the `games/` it's in. With
    /// a World package, where the packages it needs are.
    #[arg(long)]
    pub packages: Option<PathBuf>,
    /// Instead of a Game, a World package's folder or release.
    /// For trying out a world as it's made.
    #[arg(long, required_unless_present_any = ["game", "export"], requires = "saves")]
    pub world: Option<PathBuf>,
    /// With `--world`, the SQLite save file, made if there's none.
    #[arg(long, requires = "world")]
    pub saves: Option<PathBuf>,
    /// The port players connect to.
    #[arg(long, env = "DELVE_GAME_PORT", default_value_t = wanderdelve_protocol::DEFAULT_PORT)]
    pub port: u16,
    /// The name friends reach the server by, such as play.example.com or an IP address, for the
    /// invites it makes. Needed to serve a Game over TLS.
    #[arg(long, env = "DELVE_HOSTNAME")]
    pub hostname: Option<String>,
    /// The address to listen on. Only this machine by default: while logins are trusted (see
    /// `logins`), anyone who can reach the server can play as anyone.
    #[arg(long, default_value = "127.0.0.1")]
    pub host: IpAddr,
    /// Where to log fights, a file a day, or nowhere.
    #[arg(long, env = "COMBAT_LOG_DIR")]
    pub combat_log_dir: Option<PathBuf>,
    /// Tell players how each fight went, for play's combat meter: on when set to anything.
    #[arg(long, env = "COMBAT_METER")]
    pub combat_meter: Option<String>,
    /// The server's name in players' server lists; the world's when blank.
    #[arg(long, default_value = "")]
    pub name: String,
    /// A line shown under its name.
    #[arg(long, default_value = "")]
    pub message: String,
    /// The most players it takes at once.
    #[arg(long, default_value_t = crate::status::MAX_PLAYERS)]
    pub max_players: usize,
    /// Speak plain HTTP and WebSockets rather than TLS, for the browser client and the load
    /// test's bots. Passwords then cross the network as they are.
    #[arg(long)]
    pub no_tls: bool,
    /// Don't tell the local network the server's here. It does by mDNS and a broadcast beacon
    /// when it listens beyond this machine.
    #[arg(long)]
    pub no_announce: bool,
    /// Don't hand out the world to players who haven't got it.
    #[arg(long)]
    pub no_downloads: bool,
}

impl Serve {
    /// Where friends reach it, as host:port: needed to serve a Game over TLS, where invites are
    /// made, and refused when it's missing there.
    pub fn reached_at(&self) -> Result<Option<String>, String> {
        let game = self.game.is_some() || self.export.is_some();
        match self.hostname.as_deref().map(str::trim).filter(|h| !h.is_empty()) {
            Some(host) => Ok(Some(format!("{host}:{}", self.port))),
            None if game && !self.no_tls => Err(
                "serving a Game over TLS needs the name friends reach it by: give --hostname or DELVE_HOSTNAME".into(),
            ),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_served_over_tls_needs_its_hostname() {
        let serve = |args: &[&str]| {
            let Command::Serve(serve) = parse(args).unwrap().command else {
                panic!("not serve")
            };
            serve.reached_at()
        };
        assert!(
            serve(&["serve", "--game", "g"])
                .unwrap_err()
                .contains("--hostname")
        );
        assert!(serve(&["serve", "--export", "e.zip"]).is_err());
        assert_eq!(
            serve(&[
                "serve",
                "--game",
                "g",
                "--hostname",
                "play.example.com",
                "--port",
                "5001"
            ]),
            Ok(Some("play.example.com:5001".into()))
        );
        assert_eq!(serve(&["serve", "--game", "g", "--no-tls"]), Ok(None));
        assert_eq!(serve(&["serve", "--world", "w", "--saves", "s"]), Ok(None));
    }

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("wanderdelve-server").chain(args.iter().copied()))
    }

    #[test]
    fn serve_takes_a_world_and_saves() {
        let cli = parse(&["serve", "--world", "w", "--saves", "s.sqlite", "--port", "5001"]).unwrap();
        let Command::Serve(serve) = cli.command else {
            panic!("not serve")
        };
        assert_eq!(serve.world, Some(PathBuf::from("w")));
        assert_eq!(serve.saves, Some(PathBuf::from("s.sqlite")));
        assert_eq!(serve.port, 5001);
        assert_eq!(serve.host, "127.0.0.1".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn serve_takes_a_game_or_a_world_and_saves() {
        let cli = parse(&["serve", "--game", "games/mine"]).unwrap();
        let Command::Serve(serve) = cli.command else {
            panic!("not serve")
        };
        assert_eq!(
            (serve.game, serve.packages),
            (Some(PathBuf::from("games/mine")), None)
        );
        assert!(parse(&["serve", "--game", "g", "--packages", "p"]).is_ok());
        assert!(parse(&["serve"]).is_err(), "a Game or a world");
        assert!(parse(&["serve", "--world", "w"]).is_err(), "a world needs saves");
        assert!(parse(&["serve", "--game", "g", "--world", "w", "--saves", "s"]).is_err());
        assert!(
            parse(&["serve", "--world", "w", "--saves", "s", "--packages", "p"]).is_ok(),
            "a World package finds the packages it needs among them"
        );
    }

    #[test]
    fn import_characters_takes_a_file_and_saves() {
        let cli = parse(&["import-characters", "out.jsonl", "--saves", "s.sqlite"]).unwrap();
        let Command::ImportCharacters(import) = cli.command else {
            panic!("not import-characters")
        };
        assert_eq!(import.file, PathBuf::from("out.jsonl"));
        assert_eq!(import.saves, PathBuf::from("s.sqlite"));
    }

    #[test]
    fn serve_needs_both_a_world_and_saves() {
        assert!(parse(&["serve", "--world", "w"]).is_err());
        assert!(parse(&["serve", "--saves", "s.sqlite"]).is_err());
    }

    #[test]
    fn logins_take_a_mode_it_knows() {
        let cli = parse(&["logins", "--saves", "s.sqlite", "--mode", "open"]).unwrap();
        let Command::Logins(logins) = cli.command else {
            panic!("not logins")
        };
        assert_eq!(logins.mode, "open");
        assert!(parse(&["logins", "--saves", "s.sqlite", "--mode", "nobody"]).is_err());
    }

    #[test]
    fn password_names_its_player_and_may_make_one_up() {
        let cli = parse(&["password", "--saves", "s.sqlite", "--player", "Nev"]).unwrap();
        let Command::Password(password) = cli.command else {
            panic!("not password")
        };
        assert_eq!(password.player, "Nev");
        assert!(parse(&["password", "--saves", "s.sqlite"]).is_err());
    }

    #[test]
    fn the_arguments_are_consistent() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }
}
