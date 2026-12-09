//! The game app's screens: the start screen, Play, Options and the rest, drawn with egui. The
//! `wanderdelve` binary puts them in a window.

pub mod app;
pub mod camera_rig;
pub mod folders;
pub mod keys;
pub mod lan;
pub mod loading;
pub mod look;
pub mod net;
pub mod options;
pub mod others;
pub mod pins;
pub mod reports;
pub mod scene;
pub mod screen;
pub mod screens;
pub mod solo;
pub mod theme;
pub mod walk_to;
pub mod walker;
pub mod walking;
pub mod worlds;

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod camera_rig_tests;
#[cfg(test)]
mod folders_tests;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod lan_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod net_tests;
#[cfg(test)]
mod new_character_tests;
#[cfg(test)]
mod options_screen_tests;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
mod others_tests;
#[cfg(test)]
mod pictures_tests;
#[cfg(test)]
mod play_screen_tests;
#[cfg(test)]
mod playing_screen_tests;
#[cfg(test)]
mod reports_tests;
#[cfg(test)]
mod scene_tests;
#[cfg(test)]
mod solo_tests;
#[cfg(test)]
mod start_screen_tests;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod walk_to_tests;
#[cfg(test)]
mod walker_tests;
#[cfg(test)]
mod worlds_tests;

pub use app::App;
pub use folders::Folders;
pub use options::Options;
pub use screen::{Nav, Screen};

use std::sync::Arc;

use options::Resolution;
use wanderdelve_protocol::login::Credentials;
use worlds::{Worlds, ZipWorlds};

/// What every screen can reach.
pub struct Shared {
    /// Where the app keeps its files.
    pub folders: Folders,
    /// The options, as the Options screen last changed them.
    pub options: Options,
    /// The resolutions the screen can show in full screen, biggest first, as the window found them.
    pub resolutions: Vec<Resolution>,
    /// The worlds there are to play.
    pub worlds: Arc<dyn Worlds>,
    /// The server to play on, as `host:port`, while the app can't find or start one itself.
    pub server: Option<String>,
    /// The servers the app knows, by their certificates.
    pub pins: Arc<pins::Pins>,
    /// Your password on that server, and its shared password, for a server that asks for them.
    pub password: String,
    pub shared_password: String,
    /// The world's view a screen wants drawn this frame, if one does.
    pub view: Option<WorldView>,
    /// The picture the window last drew the world's view into, for a screen to show.
    pub view_texture: Option<egui::TextureId>,
}

/// The world's view a screen wants drawn: what the camera sees of the ground, in a picture
/// `size` pixels, which the window draws into `Shared::view_texture`.
pub struct WorldView {
    pub size: (u32, u32),
    pub camera: wanderdelve_render::Camera,
    /// The sky at this moment.
    pub sky: wanderdelve_render::sky::Sky,
    pub ground: wanderdelve_render::ground::loader::Shared,
}

impl Shared {
    /// What the screens share, with the app's files in `folders`.
    pub fn new(folders: Folders, options: Options) -> Shared {
        Shared {
            worlds: Arc::new(ZipWorlds::new(folders.worlds())),
            pins: Arc::new(pins::Pins::at(folders.known_servers())),
            folders,
            options,
            resolutions: Vec::new(),
            server: None,
            password: String::new(),
            shared_password: String::new(),
            view: None,
            view_texture: None,
        }
    }

    /// The login to give the server as `name`, if you've a password for it.
    pub fn login_as(&self, name: &str) -> Option<Credentials> {
        (!self.password.is_empty()).then(|| Credentials {
            name: name.trim().into(),
            password: self.password.clone(),
            shared: self.shared_password.clone(),
        })
    }

    /// Saves the options to the data folder.
    pub fn save_options(&self) -> std::io::Result<()> {
        self.options.save(&self.folders.options())
    }
}
