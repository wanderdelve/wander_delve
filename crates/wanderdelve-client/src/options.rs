//! The app's options, for this machine: graphics, audio, the interface, the editor and the default keys. They're kept in
//! `options.toml` in the data folder, which people may edit by hand.

use std::fmt;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use wanderdelve_render::Settings;

use crate::keys::KeyBindings;

/// Every option. A file missing some of them, or holding ones we don't know, still reads.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub graphics: Graphics,
    pub audio: Audio,
    pub interface: Interface,
    pub gameplay: Gameplay,
    pub editor: Editor,
    /// The keys every character starts with. A character can change them in play.
    pub keys: KeyBindings,
}

/// How the game draws. The renderer can't use most of them yet, but they're kept anyway.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graphics {
    pub quality: Quality,
    pub window: WindowMode,
    /// The screen's resolution in full screen, or `None` for the desktop's.
    pub resolution: Option<Resolution>,
    pub frame_cap: FrameCap,
    /// How much the renderer draws and how finely: the quality's, or changed from it.
    pub detail: Settings,
}

impl Graphics {
    /// What a phone starts with: what it can draw at a steady 30 frames a second.
    pub fn for_a_phone() -> Graphics {
        Graphics {
            quality: Quality::Phone,
            detail: Settings::PHONE,
            frame_cap: FrameCap::Fps30,
            ..Graphics::default()
        }
    }
}

/// How much detail the game draws, traded for speed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// What a phone can draw smoothly: much left out.
    Phone,
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 5] = [
        Quality::Phone,
        Quality::Low,
        Quality::Medium,
        Quality::High,
        Quality::Ultra,
    ];

    /// What the renderer draws at this quality, before any change.
    pub fn settings(self) -> Settings {
        match self {
            Quality::Phone => Settings::PHONE,
            Quality::Low => Settings::LOW,
            Quality::Medium => Settings::MEDIUM,
            Quality::High => Settings::HIGH,
            Quality::Ultra => Settings::ULTRA,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Quality::Phone => "Phone",
            Quality::Low => "Low",
            Quality::Medium => "Medium",
            Quality::High => "High",
            Quality::Ultra => "Ultra",
        }
    }
}

/// How the game's window sits on the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    /// A window among others.
    #[default]
    Windowed,
    /// A window covering the screen, at the desktop's resolution.
    Borderless,
    /// The screen to itself, at the resolution chosen.
    Fullscreen,
}

impl WindowMode {
    pub const ALL: [WindowMode; 3] = [
        WindowMode::Windowed,
        WindowMode::Borderless,
        WindowMode::Fullscreen,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WindowMode::Windowed => "Window",
            WindowMode::Borderless => "Borderless full screen",
            WindowMode::Fullscreen => "Full screen",
        }
    }
}

/// A screen's size in pixels, kept as `1920x1080`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl fmt::Display for Resolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

impl std::str::FromStr for Resolution {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || format!("{text:?} isn't a resolution like 1920x1080");
        let (width, height) = text.split_once('x').ok_or_else(bad)?;
        Ok(Resolution {
            width: width.trim().parse().map_err(|_| bad())?,
            height: height.trim().parse().map_err(|_| bad())?,
        })
    }
}

impl Serialize for Resolution {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Resolution {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// The most frames a second the game draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameCap {
    /// As many as the display shows.
    #[default]
    #[serde(rename = "display")]
    Display,
    #[serde(rename = "30")]
    Fps30,
    #[serde(rename = "60")]
    Fps60,
    #[serde(rename = "120")]
    Fps120,
    #[serde(rename = "144")]
    Fps144,
    /// As many as the GPU can draw.
    #[serde(rename = "unlimited")]
    Unlimited,
}

impl FrameCap {
    /// The least time between frames, or None to draw as often as the display shows or faster.
    pub fn least_gap(self) -> Option<std::time::Duration> {
        let fps = match self {
            FrameCap::Display | FrameCap::Unlimited => return None,
            FrameCap::Fps30 => 30,
            FrameCap::Fps60 => 60,
            FrameCap::Fps120 => 120,
            FrameCap::Fps144 => 144,
        };
        Some(std::time::Duration::from_secs(1) / fps)
    }

    pub const ALL: [FrameCap; 6] = [
        FrameCap::Display,
        FrameCap::Fps30,
        FrameCap::Fps60,
        FrameCap::Fps120,
        FrameCap::Fps144,
        FrameCap::Unlimited,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FrameCap::Display => "Display rate",
            FrameCap::Fps30 => "30",
            FrameCap::Fps60 => "60",
            FrameCap::Fps120 => "120",
            FrameCap::Fps144 => "144",
            FrameCap::Unlimited => "Unlimited",
        }
    }
}

/// How the play screen's interface shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    /// Unit frames with no box behind them, smaller text and thin bars, hiding less of the world.
    pub minimal_frames: bool,
    /// The party grid, a small cell for each member, under the party frames.
    pub grid_frames: bool,
    /// Hides the party frames, as for the grid in their place.
    pub hide_party_frames: bool,
    /// Lays the grid down a column, not along a row.
    pub grid_vertical: bool,
    /// On a phone, flicking a cell of the party grid casts on its member.
    pub grid_flicks: bool,
    /// Keeps the action bars' slots where they are, but while the spellbook's open, so a drag in
    /// a fight doesn't move one.
    pub lock_bars: bool,
    /// Leaving the window, playing alone, opens the menu, which pauses the world.
    pub pause_on_leaving: bool,
    pub log: LogLook,
    /// Whether the combat meter's list is open.
    pub meter_open: bool,
    /// Bad words other players say show as asterisks.
    pub chat_filter: bool,
    /// The line at the top of the screen with the frame rate and memory, and Measure beside it.
    pub readout: bool,
    /// How big play's interface is, as a share of its size for the window's height.
    pub size: f32,
    /// Play's phone controls, with the mouse as a finger: always on a phone.
    pub phone: bool,
    /// How far a finger dragged on the view turns you and the camera, as a share of the usual.
    pub drag_speed: f32,
}

/// The least and most drag speed you can pick.
pub const DRAG_SPEEDS: [f32; 2] = [0.25, 3.0];

impl Interface {
    /// Whether play shows its phone controls.
    pub fn phone_mode(&self) -> bool {
        cfg!(target_os = "android") || self.phone
    }
}

impl Default for Interface {
    fn default() -> Interface {
        Interface {
            // A phone's small screen shows more of the world past minimal frames.
            minimal_frames: cfg!(target_os = "android"),
            grid_frames: false,
            hide_party_frames: false,
            grid_vertical: false,
            grid_flicks: false,
            lock_bars: false,
            pause_on_leaving: true,
            log: LogLook::default(),
            meter_open: false,
            chat_filter: true,
            readout: false,
            phone: false,
            size: 1.0,
            drag_speed: 1.0,
        }
    }
}

/// How play plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gameplay {
    /// Clicking the ground walks you there, the way round what's in it.
    pub walk_to_click: bool,
    /// Clicking a body or object you can loot takes all it holds, opening the Loot window only
    /// for what doesn't fit.
    pub auto_loot: bool,
}

impl Default for Gameplay {
    fn default() -> Gameplay {
        Gameplay {
            walk_to_click: false,
            auto_loot: true,
        }
    }
}

/// How the Land editor shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Editor {
    /// Paints ground too steep to walk red.
    pub show_steep: bool,
    /// Leaves the placed mobs' and NPCs' bodies out of the view, showing their markers alone.
    pub hide_bodies: bool,
}

/// The log's size and text, as you've set them in play.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogLook {
    /// Its lines' width and height, or None for what suits the screen.
    pub size: Option<[f32; 2]>,
    /// Its text's size, or None for the usual.
    pub text_px: Option<f32>,
}

/// How loud each kind of sound is, in percent, and which are muted. A muted one keeps its level
/// for when it's heard again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Audio {
    /// Every sound, over the rest.
    pub master: u8,
    pub music: u8,
    pub effects: u8,
    pub ambience: u8,
    pub master_muted: bool,
    pub music_muted: bool,
    pub effects_muted: bool,
    pub ambience_muted: bool,
}

impl Default for Audio {
    fn default() -> Self {
        Audio {
            master: 100,
            music: 60,
            effects: 100,
            ambience: 80,
            master_muted: false,
            music_muted: false,
            effects_muted: false,
            ambience_muted: false,
        }
    }
}

impl Audio {
    /// Each volume as it's heard, 0 while it's muted: master, music, effects and ambience.
    pub fn heard(&self) -> [u8; 4] {
        [
            (self.master, self.master_muted),
            (self.music, self.music_muted),
            (self.effects, self.effects_muted),
            (self.ambience, self.ambience_muted),
        ]
        .map(|(level, muted)| if muted { 0 } else { level })
    }

    /// Each volume's name, level and mute, to change.
    pub fn each(&mut self) -> [(&'static str, &mut u8, &mut bool); 4] {
        [
            ("Master", &mut self.master, &mut self.master_muted),
            ("Music", &mut self.music, &mut self.music_muted),
            ("Effects", &mut self.effects, &mut self.effects_muted),
            ("Ambience", &mut self.ambience, &mut self.ambience_muted),
        ]
    }

    /// Keeps every volume within 0 to 100.
    fn clamp(&mut self) {
        for volume in [
            &mut self.master,
            &mut self.music,
            &mut self.effects,
            &mut self.ambience,
        ] {
            *volume = (*volume).min(100);
        }
    }
}

/// What reading the options file found.
#[derive(Debug)]
pub struct Loaded {
    pub options: Options,
    /// What was wrong with the file, if anything: it's set aside beside the new one, and the
    /// options start from the defaults.
    pub problem: Option<String>,
}

impl Options {
    /// Reads the options from `path`. With no file there, they're the defaults. A file that
    /// doesn't read is moved aside to `<path>.broken`, so saving doesn't lose it.
    pub fn load(path: &Path) -> Loaded {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Loaded {
                    options: Options::default(),
                    problem: None,
                };
            }
            Err(err) => {
                return Loaded {
                    options: Options::default(),
                    problem: Some(format!("couldn't read {}: {err}", path.display())),
                };
            }
        };
        match toml::from_str::<Options>(&text) {
            Ok(mut options) => {
                options.audio.clamp();
                options.keys = KeyBindings::with_changes(options.keys.changes().clone());
                Loaded {
                    options,
                    problem: None,
                }
            }
            Err(err) => {
                let aside = path.with_extension("toml.broken");
                let moved = std::fs::rename(path, &aside);
                let problem = match moved {
                    Ok(()) => format!(
                        "{} didn't read, so it's now {}: {err}",
                        path.display(),
                        aside.display()
                    ),
                    Err(_) => format!("{} didn't read: {err}", path.display()),
                };
                Loaded {
                    options: Options::default(),
                    problem: Some(problem),
                }
            }
        }
    }

    /// Writes the options to `path`, whole or not at all.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(io::Error::other)?;
        let partial = path.with_extension("toml.partial");
        std::fs::write(&partial, text)?;
        std::fs::rename(&partial, path)
    }
}
