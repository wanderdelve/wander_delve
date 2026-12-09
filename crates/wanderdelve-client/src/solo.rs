//! Playing alone: the app runs the game server inside itself, on the world's own save file, and
//! plays on it over channels in memory.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use wanderdelve_protocol::create::NewCharacter;
use wanderdelve_protocol::messages::ServerMessage;
use wanderdelve_server::AppState;
use wanderdelve_server::connection::{Frame, in_memory};
use wanderdelve_server::status::About;
use wanderdelve_world::World;

use crate::net::{Connection, Far, Heard, Login};

/// The game server, running in the app. Dropping it stops the game, saving everyone.
pub struct Host {
    runtime: Option<tokio::runtime::Runtime>,
    state: AppState,
}

impl Host {
    /// Runs the world at `world`, a zip or folder, on the save file at `saves`, which it makes if
    /// there's none. This reads the whole world, so it's slow: call it off the UI thread.
    pub fn start(world: &Path, saves: &Path) -> Result<Host, String> {
        let world = Arc::new(World::open(world).map_err(|e| format!("couldn't read the world: {e}"))?);
        let saves =
            wanderdelve_saves::Saves::open(saves).map_err(|e| format!("couldn't open the save file: {e}"))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("host")
            .enable_all()
            .build()
            .map_err(|e| format!("couldn't start the server: {e}"))?;
        let about = About::of(&world, "");
        let state = AppState::start_about(world, saves, &Default::default(), about);
        Ok(Host {
            runtime: Some(runtime),
            state,
        })
    }

    /// Makes a character from a player's choices, giving its id.
    pub fn create(&self, new: NewCharacter) -> Result<i64, String> {
        let Some(runtime) = &self.runtime else {
            return Err("the server has stopped".into());
        };
        runtime.block_on(wanderdelve_server::create::create(&self.state, new))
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
