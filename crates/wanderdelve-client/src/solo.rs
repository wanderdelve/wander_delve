//! Playing alone: the app runs the game server inside itself, on the world's own save file, and
//! plays on it over channels in memory. It can open to the local network for friends to join.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use wanderdelve_protocol::create::{CharacterKeys, NewCharacter};
use wanderdelve_protocol::login::Mode;
use wanderdelve_protocol::messages::ServerMessage;
use wanderdelve_server::connection::{Frame, in_memory};
use wanderdelve_server::lan::{self, Announcer, Targets};
use wanderdelve_server::status::About;
use wanderdelve_server::{AppState, auth, tls};
use wanderdelve_world::World;
use wanderdelve_world::dungeons::{Dungeon, Place, test_copy};

use crate::net::{Connection, Far, Heard, Login};

/// The player a play-test's character is, and its id, the first in a save file of its own.
pub const TESTER: &str = "Tester";
const TESTER_ID: i64 = 1;

/// The game server, running in the app. Dropping it stops the game, saving everyone.
pub struct Host {
    runtime: Option<tokio::runtime::Runtime>,
    state: AppState,
    /// The save file, which opening to the network sets up for logins; none for a play-test's,
    /// kept in memory.
    saves: Option<PathBuf>,
    /// A Game's lock, held while it runs.
    _running: Option<wanderdelve_game::Running>,
}

/// The app's game open to the local network, till it's dropped.
pub struct Lan {
    /// Where friends can reach it, one for each of this machine's networks.
    pub addresses: Vec<String>,
    /// The password friends give the first time they join.
    pub password: String,
    /// The start of its certificate's fingerprint, for friends to check.
    pub fingerprint: String,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    _announcer: Announcer,
}

#[cfg(test)]
impl Lan {
    /// One nobody can reach.
    pub fn unheard() -> Lan {
        Lan {
            addresses: Vec::new(),
            password: String::new(),
            fingerprint: String::new(),
            stop: None,
            _announcer: Announcer::start("Unheard", "", 1, Targets::Only(Vec::new())),
        }
    }
}

impl Drop for Lan {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

/// The way into `dungeon` a play-test takes: its first portal, or with none, its first Linkstone.
fn way_into(world: &World, dungeon: &Dungeon) -> Option<wanderdelve_saves::CameIn> {
    let portal = dungeon.ways.first().map(|w| (w.id().to_string(), false));
    let stone = || {
        let all = wanderdelve_world::linkstones::linkstones(&world.source).into_iter();
        let mut inside = all.filter(|s| matches!(&s.place, Place::Dungeon(id) if *id == dungeon.id));
        inside.next().map(|s| (s.name, true))
    };
    let (way, stone) = portal.or_else(stone)?;
    Some(wanderdelve_saves::CameIn {
        dungeon: dungeon.id.clone(),
        way,
        stone,
    })
}

impl Host {
    /// Runs the Game in folder `game` on the save file at `saves`, which it makes if there's none.
    /// Its World is loaded from exactly the releases it pins, in the `packages/` beside its
    /// `games/`. This reads the whole world, so it's slow: call it off the UI thread.
    pub fn start(game: &Path, saves: &Path) -> Result<Host, String> {
        let game = wanderdelve_game::Game::read(game).map_err(|e| format!("couldn't read the Game: {e}"))?;
        let running = Some(game.lock().map_err(|e| e.to_string())?);
        let world = game
            .load(&game.default_packages())
            .map_err(|e| format!("couldn't load the Game: {e}"))?;
        let derived = Some(wanderdelve_server::manage::derived_of(&game));
        let (packages, world_hash) = wanderdelve_server::manage::served_of(&game, &game.default_packages());
        let world = Arc::new(world);
        let path = saves.to_path_buf();
        let saves =
            wanderdelve_saves::Saves::open(saves).map_err(|e| format!("couldn't open the save file: {e}"))?;
        wanderdelve_server::manage::check_matched(&game, &saves)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("host")
            .enable_all()
            .build()
            .map_err(|e| format!("couldn't start the server: {e}"))?;
        let mut about = About::of(&world, "");
        about.packages = packages;
        if let Some(hash) = world_hash {
            about.world_hash = hash;
        }
        // Alone, there's no one to hand it out to till it's open to the network.
        about.downloads = false;
        let state = AppState::start_derived(world, saves, &Default::default(), about, derived);
        Ok(Host {
            runtime: Some(runtime),
            state,
            saves: Some(path),
            _running: running,
        })
    }

    /// Plays `world` to try it out, as the editor does: on a save file in memory, where the one
    /// character, the player `TESTER`'s, stands at `at` (feet) on `place`, of the World's first
    /// origin and the first class that origin can take. `place` is a continent, or a dungeon by
    /// what its ground goes by, an instanced Land's key: it's in a copy of that, at the lowest level that's let in, having come by its
    /// first portal, or with none, its first Linkstone. Log in as `Host::tester`.
    pub fn play_test(world: World, place: &str, at: [f64; 3]) -> Result<Host, String> {
        let dungeon = world.dungeons.values().find(|d| d.ground() == place);
        let saves =
            wanderdelve_saves::Saves::in_memory().map_err(|e| format!("couldn't make a save file: {e}"))?;
        let origin = world
            .origins
            .first()
            .map(|o| o.origin.clone())
            .unwrap_or_default();
        let class = world
            .classes
            .iter()
            .find(|c| world.allows(&origin, &c.id))
            .map(|c| c.id.clone())
            .unwrap_or_default();
        let new = NewCharacter {
            player: TESTER.into(),
            origin,
            class,
            look: serde_json::Map::new(),
        };
        let id = saves
            .create_character(&new)
            .map_err(|e| format!("couldn't make a character: {e}"))?;
        let at = wanderdelve_protocol::rails::Position {
            continent: dungeon.map_or(place.to_string(), |d| test_copy(&d.id)),
            at,
            yaw: 0.0,
        };
        saves
            .save_position(id, &at)
            .map_err(|e| format!("couldn't place the character: {e}"))?;
        if let Some(dungeon) = dungeon {
            let progress = wanderdelve_saves::Progress {
                level: dungeon.levels[0],
                ..Default::default()
            };
            let mut kept = saves.save_progress(id, &progress).map(drop);
            if let (Ok(()), Some(came_in)) = (&kept, way_into(&world, dungeon)) {
                kept = saves.save_came_in(id, &came_in);
            }
            kept.map_err(|e| format!("couldn't put the character in the dungeon: {e}"))?;
        }
        if id != TESTER_ID {
            return Err(format!("the play-test's character is {id}, not {TESTER_ID}"));
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("play-test")
            .enable_all()
            .build()
            .map_err(|e| format!("couldn't start the server: {e}"))?;
        let mut about = About::of(&world, "");
        about.downloads = false;
        let state = AppState::start_about(Arc::new(world), saves, &Default::default(), about);
        Ok(Host {
            runtime: Some(runtime),
            state,
            saves: None,
            _running: None,
        })
    }

    /// How a play-test's character logs in.
    pub fn tester() -> Login {
        Login::Player {
            name: TESTER.into(),
            character: TESTER_ID,
        }
    }

    /// Opens the game to the local network as `name`, on `port` (any free one if it's 0), for
    /// friends to join with `password` the first time and one of their own after. Those already
    /// in the save file stay yours: no one can claim their names. The game goes on when it closes.
    pub fn open_to_lan(&self, name: &str, password: &str, port: u16) -> Result<Lan, String> {
        let Some(runtime) = &self.runtime else {
            return Err("the server has stopped".into());
        };
        let Some(saves) = &self.saves else {
            return Err("a play-test can't open to the network".into());
        };
        let saves =
            wanderdelve_saves::Saves::open(saves).map_err(|e| format!("couldn't open the save file: {e}"))?;
        auth::lock_players(&saves)?;
        auth::set_mode(&saves, Mode::Open, Some(password))?;
        let identity = tls::identity(&saves)?;
        let config = identity.server_config()?;
        let mut about = (*self.state.about).clone();
        about.name = name.to_string();
        about.login = Mode::Open;
        about.downloads = true;
        let hash = about.world_hash.clone();
        let mut state = self.state.clone();
        state.about = Arc::new(about);

        let _in = runtime.enter();
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)))
            .map_err(|e| format!("couldn't listen on the network: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("couldn't listen on the network: {e}"))?
            .port();
        let listener = tls::TlsListener::new(listener, config)
            .map_err(|e| format!("couldn't listen on the network: {e}"))?;
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        runtime.spawn(async move {
            let stopped = async {
                let _ = stopped.await;
            };
            if let Err(e) = wanderdelve_server::serve_until(listener, state, stopped).await {
                tracing::warn!("the game stopped listening on the network: {e}");
            }
        });
        let mut addresses: Vec<String> = lan::interfaces()
            .into_iter()
            .map(|(ip, _)| format!("{ip}:{port}"))
            .collect();
        if addresses.is_empty() {
            addresses.push(format!("127.0.0.1:{port}"));
        }
        Ok(Lan {
            addresses,
            password: password.to_string(),
            fingerprint: wanderdelve_protocol::tls::short(&identity.fingerprint()),
            stop: Some(stop),
            _announcer: Announcer::start(name, &hash, port, Targets::Broadcast),
        })
    }

    /// Makes a character from a player's choices, giving its id.
    pub fn create(&self, new: NewCharacter) -> Result<i64, String> {
        let Some(runtime) = &self.runtime else {
            return Err("the server has stopped".into());
        };
        runtime.block_on(wanderdelve_server::create::create(&self.state, new))
    }

    /// Saves everyone, and stops the world and its clock till `resume`.
    pub fn pause(&self) {
        self.state.game.pause();
    }

    /// Goes on from where `pause` stopped.
    pub fn resume(&self) {
        self.state.game.resume();
    }

    /// A player's character's own keys, after keeping `set` if given.
    pub fn keys(&self, player: &str, id: i64, set: Option<CharacterKeys>) -> Result<CharacterKeys, String> {
        let Some(runtime) = &self.runtime else {
            return Err("the server has stopped".into());
        };
        runtime.block_on(self.state.saver.keys(player, id, set))
    }

    /// What files problem reports as `player`, which may wait on the save file.
    pub fn filer(&self, player: &str) -> crate::problem_reports::Filer {
        let handle = self.runtime.as_ref().map(|r| r.handle().clone());
        let saver = self.state.saver.clone();
        let player = player.to_string();
        Box::new(move |sent| {
            let handle = handle.ok_or("the server has stopped")?;
            let (report, screenshot) = wanderdelve_server::reports::check(&player, sent)?;
            handle.block_on(saver.file_report(report, screenshot, wanderdelve_server::reports::PER_HOUR))
        })
    }

    /// The world it runs, which the app draws from too.
    pub fn world(&self) -> &Arc<World> {
        &self.state.world
    }

    /// Plays as `login` says. `wake` is called whenever there's something new to hear. Dropping
    /// the connection leaves the game.
    pub fn connect(&self, login: &Login, wake: impl Fn() + Send + 'static) -> Connection {
        let (near, far) = Connection::pair();
        let Some(runtime) = &self.runtime else { return near };
        let Far { rx: said, tx: heard } = far;
        let client = {
            let _in = runtime.enter();
            in_memory(self.state.clone(), login.clone())
        };
        let (to_server, mut from_server) = (client.tx, client.rx);

        runtime.spawn(async move {
            // The last error the server gave, which is why it closes.
            let mut refused = None;
            while let Some(frame) = from_server.recv().await {
                let Frame::Text(text) = frame else { continue };
                let Ok(message) = serde_json::from_str::<ServerMessage>(&text) else {
                    continue;
                };
                if let ServerMessage::Error(e) = &message {
                    refused = Some(e.message.clone());
                }
                if heard.send(Heard::Message(Box::new(message))).is_err() {
                    return;
                }
                wake();
            }
            let _ = heard.send(Heard::Closed(refused.unwrap_or_else(|| "the game ended".into())));
            wake();
        });
        std::thread::spawn(move || {
            // Till the screen lets go of the connection, which leaves the game.
            while let Ok(message) = said.recv() {
                let Ok(text) = serde_json::to_string(&message) else {
                    continue;
                };
                if to_server.blocking_send(Frame::Text(text)).is_err() {
                    return;
                }
            }
        });
        near
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.block_on(self.state.game.stop());
            runtime.shutdown_timeout(Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_play_test_comes_into_a_dungeon_by_its_portal_or_with_none_its_linkstone() {
        let id = wanderdelve_source::testing::DUNGEON;
        let mut package = wanderdelve_source::testing::dungeon_world();
        let way = |package: &mut wanderdelve_source::Package| {
            let (_dir, _, set) = wanderdelve_source::testing::set_with(package);
            let world = World::read_package(set, &package.manifest.slug).unwrap();
            way_into(&world, &world.dungeons[id]).map(|c| (c.way, c.stone))
        };
        let deep = serde_json::json!({"id": "deep", "name": "deep", "at": [116, 10, 112]});
        let inside = &mut package.dungeons.get_mut(id).unwrap().records;
        inside
            .insert("linkstones", "deep", deep.as_object().unwrap().clone())
            .unwrap();
        assert_eq!(way(&mut package), Some(("door".into(), false)));
        package
            .dungeons
            .get_mut(id)
            .unwrap()
            .records
            .remove("portals", "door");
        package
            .lands
            .get_mut("main")
            .unwrap()
            .records
            .remove("portals", "door");
        assert_eq!(way(&mut package), Some(("deep".into(), true)));
        package
            .dungeons
            .get_mut(id)
            .unwrap()
            .records
            .remove("linkstones", "deep");
        assert_eq!(way(&mut package), None);
    }
}
