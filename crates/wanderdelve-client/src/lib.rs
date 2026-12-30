//! The game app's screens: the start screen, Play, Options and the rest, drawn with egui. The
//! `wanderdelve` binary puts them in a window.

#[cfg(feature = "editor")]
pub mod ability_stage;
#[cfg(all(test, feature = "editor"))]
mod ability_stage_tests;
pub mod ahead;
pub mod app;
pub mod area_sheet;
#[cfg(test)]
mod area_sheet_tests;
pub mod arrange;
pub mod atmosphere_places;
#[cfg(test)]
mod atmosphere_places_tests;
pub mod audio;
pub mod bars;
pub mod bobber;
pub mod boss_track;
#[cfg(test)]
mod boss_track_tests;
pub mod bot;
pub mod bubbles;
pub mod camera_rig;
pub mod cast;
pub mod character_keys;
pub mod chat_filter;
pub mod clickables;
pub mod combat_text;
pub mod copies_view;
pub mod cursors;
pub mod cutouts;
pub mod death;
#[cfg(feature = "editor")]
pub mod editor;
pub mod fog_line;
pub mod folders;
pub mod footsteps;
#[cfg(feature = "editor")]
pub mod form;
#[cfg(test)]
mod form_tests;
pub mod get_worlds;
pub mod glows;
pub mod grid;
pub mod grid_spots;
pub mod grid_spots_view;
pub mod ground_ahead;
pub mod ground_areas;
#[cfg(test)]
mod ground_areas_tests;
pub mod hud;
pub mod icons;
pub mod import;
pub mod interface_sounds;
pub mod items;
pub mod items_view;
pub mod keyboard;
pub mod keychain;
pub mod keys;
pub mod keys_editor;
pub mod lan;
pub mod library;
pub mod library_view;
pub mod linkstones;
pub mod loading;
pub mod log;
pub mod log_view;
pub mod look;
pub mod looks;
pub mod loot;
pub mod loot_view;
pub mod mail;
pub mod mail_view;
pub mod plate_sight;
pub mod tavern_view;
pub use wanderdelve_server::manage;
pub mod hireling_bars;
pub mod map;
pub mod map_shapes;
pub mod map_view;
pub mod marker_menu;
pub mod menu;
pub mod meter;
pub mod motes;
pub mod music;
pub mod music_places;
pub mod music_shelf;
pub mod net;
#[cfg(test)]
mod net_tests;
pub mod node_lights;
pub mod objects;
pub mod objects_view;
pub mod options;
pub mod others;
pub mod packages;
pub mod pets;
pub mod phone_hud;
pub mod phone_windows;
pub mod pick;
pub mod pins;
pub mod portals;
pub mod problem_reports;
pub mod professions;
pub mod professions_view;
#[cfg(feature = "editor")]
pub mod projects;
pub mod quest_map;
pub mod quest_view;
pub mod quests;
pub mod recent_log;
pub mod reconnect;
pub mod records;
pub mod records_view;
pub mod registers;
pub mod remote_admin;
pub mod reports;
pub mod scene;
pub mod screen;
pub mod screens;
pub mod screenshot;
pub mod secrets;
pub mod servers;
pub mod social;
pub mod social_view;
pub mod solo;
pub mod sound_conditions;
pub mod sounds;
pub mod spellbook;
pub mod splashes;
#[cfg(test)]
mod splashes_tests;
pub mod stage;
pub mod synth;
pub mod system_actions;
pub mod talents_view;
#[cfg(test)]
mod talents_view_tests;
pub mod talk;
pub mod target_marks;
pub mod target_ring;
#[cfg(test)]
mod target_ring_tests;
pub mod targeting;
pub mod theme;
pub mod thumbnails;
pub mod timeline;
pub mod tips;
pub mod touch;
pub mod travel;
pub mod typing;
pub mod ui_scale;
pub mod usable;
pub mod veil;
pub mod vendor;
pub mod volume_view;
pub mod walk_to;
pub mod walker;
pub mod walking;
pub mod world_sounds;
pub mod worlds;

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod arrange_tests;
#[cfg(test)]
mod audio_tests;
#[cfg(test)]
mod bars_tests;
#[cfg(test)]
mod bubbles_tests;
#[cfg(test)]
mod camera_rig_tests;
#[cfg(test)]
mod cast_tests;
#[cfg(test)]
mod character_keys_tests;
#[cfg(test)]
mod clickables_tests;
#[cfg(test)]
mod combat_text_tests;
#[cfg(test)]
mod copies_view_tests;
#[cfg(test)]
mod credits_tests;
#[cfg(test)]
mod cursors_tests;
#[cfg(test)]
mod death_tests;
#[cfg(test)]
mod edit_screen_tests;
#[cfg(test)]
mod folders_tests;
#[cfg(test)]
mod footsteps_tests;
#[cfg(test)]
mod get_worlds_tests;
#[cfg(test)]
mod grid_spots_tests;
#[cfg(test)]
mod grid_spots_view_tests;
#[cfg(test)]
mod grid_tests;
#[cfg(test)]
mod hireling_bars_tests;
#[cfg(test)]
mod hud_tests;
#[cfg(test)]
mod icons_tests;
#[cfg(test)]
mod import_tests;
#[cfg(test)]
mod interface_sounds_tests;
#[cfg(test)]
mod items_tests;
#[cfg(test)]
mod items_view_tests;
#[cfg(test)]
mod join_screen_tests;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod lan_tests;
#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod log_tests;
#[cfg(test)]
mod log_view_tests;
#[cfg(test)]
mod loot_tests;
#[cfg(test)]
mod mail_tests;
#[cfg(test)]
mod manage_screen_tests;
#[cfg(test)]
mod map_shapes_tests;
#[cfg(test)]
mod map_tests;
#[cfg(test)]
mod map_view_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod meter_tests;
#[cfg(test)]
mod music_places_tests;
#[cfg(test)]
mod music_tests;
#[cfg(test)]
mod new_character_tests;
#[cfg(test)]
mod node_lights_tests;
#[cfg(test)]
mod objects_tests;
#[cfg(test)]
mod objects_view_tests;
#[cfg(test)]
mod options_screen_tests;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
mod others_tests;
#[cfg(test)]
mod packages_tests;
#[cfg(test)]
mod pets_tests;
#[cfg(test)]
mod phone_screens_tests;
#[cfg(test)]
mod pictures_tests;
#[cfg(test)]
mod play_screen_tests;
#[cfg(test)]
mod problem_reports_tests;
#[cfg(test)]
mod professions_tests;
#[cfg(test)]
mod professions_view_tests;
#[cfg(test)]
mod projects_tests;
#[cfg(test)]
mod quest_map_tests;
#[cfg(test)]
mod quest_view_tests;
#[cfg(test)]
mod quests_tests;
#[cfg(test)]
mod reconnect_tests;
#[cfg(test)]
mod records_screen_tests;
#[cfg(test)]
mod records_tests;
#[cfg(test)]
mod records_view_tests;
#[cfg(test)]
mod remote_admin_tests;
#[cfg(test)]
mod reports_tests;
#[cfg(test)]
mod scene_tests;
#[cfg(test)]
mod servers_tests;
#[cfg(test)]
mod social_tests;
#[cfg(test)]
mod sound_conditions_tests;
#[cfg(test)]
mod sounds_tests;
#[cfg(test)]
mod spellbook_tests;
#[cfg(test)]
mod stage_tests;
#[cfg(test)]
mod start_screen_tests;
#[cfg(test)]
pub(crate) mod synth_tests;
#[cfg(test)]
mod talk_tests;
#[cfg(test)]
mod targeting_tests;
#[cfg(test)]
mod tavern_view_tests;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod timeline_tests;
#[cfg(test)]
mod tips_tests;
#[cfg(test)]
mod ui_scale_tests;
pub mod unit_menu;
#[cfg(test)]
mod usable_tests;
#[cfg(test)]
mod vendor_tests;
#[cfg(test)]
mod walk_to_tests;
#[cfg(test)]
mod walker_tests;
#[cfg(test)]
mod walking_tests;
#[cfg(test)]
mod world_sounds_tests;
#[cfg(test)]
mod worlds_tests;

pub use app::App;
pub use folders::Folders;
pub use options::Options;
pub use screen::{Nav, Screen};

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use options::Resolution;
use worlds::{AppWorlds, Worlds};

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
    /// A server for Join to pick first, as `host:port`, with your password on it and its shared
    /// password filled in, as the command line gave them.
    pub server: Option<String>,
    pub password: String,
    pub shared_password: String,
    /// The servers the app knows, by their certificates.
    pub pins: Arc<pins::Pins>,
    /// Where logins are remembered: the OS's keychain in the app, memory in tests.
    pub keychain: Arc<dyn keychain::Keychain>,
    /// Whether Join looks for servers on the local network. Tests don't.
    pub find_lan: bool,
    /// What picks files where the OS's own window can't be waited on, as a phone's.
    pub files: Option<Arc<dyn pick::Files>>,
    /// What lets a phone hear the whole local network, held while Join shows.
    pub ear: Option<lan::Ear>,
    /// The port a game opened to the network listens on, if it's free. Tests take any.
    pub lan_port: u16,
    /// The folders of packages whose records were saved, for a screen with one of their Lands open
    /// to read it again.
    pub written: BTreeSet<PathBuf>,
    /// The world's view a screen wants drawn this frame, if one does.
    pub view: Option<WorldView>,
    /// The picture the window last drew the world's view into, for a screen to show.
    pub view_texture: Option<egui::TextureId>,
    /// Where a screen asks whether the world's view is ready around, (x, z), with the view it
    /// wants drawn, and what the window said once it drew that: None where no window draws.
    pub ready_at: Option<[f64; 2]>,
    pub view_ready: Option<bool>,
    /// Set to have the window read back the next world's view it draws into `screenshot`.
    pub screenshot_wanted: bool,
    pub screenshot: Option<image::RgbaImage>,
    /// Whether this is a phone, whose screens are laid out short and for fingers, with no editors
    /// and nothing opened to the network.
    pub phone: bool,
    /// The parts of a phone's screen its camera takes, in the screen's pixels as left, top,
    /// right and bottom, as the window last found them.
    pub cutouts: Vec<[f32; 4]>,
    /// How far down a phone's screen its keyboard starts, in the screen's pixels, while it shows.
    pub keyboard_top: Option<f32>,
    /// Objects' thumbnails, which the window draws as they're asked for.
    pub thumbnails: thumbnails::Thumbnails,
    /// The game's sound: the device's in the app, silent in tests.
    pub audio: audio::Audio,
    /// Where packages are published for anyone: each one's registry. And the World being got.
    pub published: wanderdelve_game::sources::Sources,
    pub getting: Option<get_worlds::Getting>,
}

/// The world's view a screen wants drawn: what the camera sees, in a picture `size` pixels, which
/// the window draws into `Shared::view_texture`.
pub struct WorldView {
    pub size: (u32, u32),
    pub camera: wanderdelve_render::Camera,
    /// The sky at this moment.
    pub sky: wanderdelve_render::sky::Sky,
    /// Whether far things fade into fog, as they do in play.
    pub fogged: bool,
    /// How far you see there, in feet, where it's less than the options say.
    pub sight_ft: Option<f64>,
    /// The scenery round a dungeon under its sky, or None.
    pub backdrop: Option<wanderdelve_render::scenery::Backdrop>,
    /// Whether work no frame should wait on is done behind, as in play (`Renderer::behind`).
    pub behind: bool,
    /// What the camera's in.
    pub within: wanderdelve_render::Within,
    /// The atmospheres it's drawn in.
    pub air: wanderdelve_render::frame::Air,
    /// The ground with what's on it, or None for none, as behind a character being made.
    pub ground: Option<wanderdelve_render::ground::loader::Shared>,
    /// Ability effects' particles, if any.
    pub particles: Option<wanderdelve_render::particles::SharedParticles>,
    /// Ability effects' shapes, if any.
    pub shapes: Option<wanderdelve_render::shapes::SharedShapes>,
    /// You and everyone near, if any.
    pub figures: Option<wanderdelve_render::characters::figures::SharedFigures>,
    /// The marks over NPCs' heads.
    pub marks: Vec<wanderdelve_render::passes::marks::Mark>,
    /// Passes left out, such as the ground under the editor's floor view.
    pub left_out: Vec<&'static str>,
}

/// The usual port for a game opened to the network: the server's own default.
pub const LAN_PORT: u16 = wanderdelve_protocol::DEFAULT_PORT;

impl Shared {
    /// What the screens share, with the app's files in `folders`.
    pub fn new(folders: Folders, options: Options) -> Shared {
        Shared {
            worlds: Arc::new(AppWorlds::new(folders.games(), folders.packages())),
            pins: Arc::new(pins::Pins::at(folders.known_servers())),
            folders,
            options,
            resolutions: Vec::new(),
            server: None,
            keychain: Arc::new(keychain::InMemory::default()),
            find_lan: true,
            files: None,
            ear: None,
            lan_port: LAN_PORT,
            password: String::new(),
            shared_password: String::new(),
            view: None,
            view_texture: None,
            ready_at: None,
            view_ready: None,
            screenshot_wanted: false,
            screenshot: None,
            phone: cfg!(target_os = "android"),
            cutouts: Vec::new(),
            keyboard_top: None,
            written: BTreeSet::new(),
            thumbnails: thumbnails::Thumbnails::default(),
            audio: audio::Audio::silent(),
            // Tests read no registry on the internet: each that needs one serves its own.
            published: if cfg!(test) {
                wanderdelve_game::sources::Sources::default()
            } else {
                wanderdelve_game::sources::Sources::built_in()
            },
            getting: None,
        }
    }

    /// Saves the options to the data folder.
    pub fn save_options(&self) -> std::io::Result<()> {
        self.options.save(&self.folders.options())
    }
}
