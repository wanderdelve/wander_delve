//! The sounds the packages hold, each named with its package as `<package>:<name>`: each of a
//! sound's recordings is an asset under `assets/sounds/`, its metadata naming its `file` and the
//! `sound` it's a recording of. A bare name is the World's own sound, and nothing else: with no
//! World, there are none. The interface's own sounds are built into the app. A sound's
//! recordings are read the first time it plays. A sound plays as an ability's JSON says it, at a
//! volume and pitch, the pitch varied a little each time.

use std::collections::HashMap;
use wanderdelve_source::PackageSet;
use wanderdelve_source::assets::list;
use wanderdelve_source::files::Folder;

use kira::sound::static_sound::StaticSoundData;
use serde::Deserialize;

/// A stock sound to play: its name, how loud as a share of its bus, its pitch as a rate, and
/// how far either way the pitch varies each time.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    pub sound: String,
    #[serde(default = "one")]
    pub volume: f64,
    #[serde(default = "one")]
    pub pitch: f64,
    #[serde(default)]
    pub pitch_variation: f64,
    /// One of the interface's own sounds, built into the app, not a package's: no record can ask
    /// for one.
    #[serde(skip)]
    pub built_in: bool,
}

fn one() -> f64 {
    1.0
}

impl Sound {
    /// Sound `name` as it is.
    pub fn named(name: &str) -> Sound {
        Sound {
            sound: name.into(),
            volume: 1.0,
            pitch: 1.0,
            pitch_variation: 0.0,
            built_in: false,
        }
    }

    /// The interface's own sound `name`, built into the app, as it is.
    pub fn built_in(name: &str) -> Sound {
        Sound {
            built_in: true,
            ..Sound::named(name)
        }
    }

    /// The pitch to play it at, given a roll from -1 to 1.
    pub fn pitch_at(&self, roll: f64) -> f64 {
        (self.pitch * (1.0 + self.pitch_variation * roll.clamp(-1.0, 1.0))).max(0.01)
    }
}

/// The interface's own sounds, built into the app, by name.
const BUILT_IN: [(&str, &[u8]); 4] = [
    (
        "ui-click",
        include_bytes!("../../../data/stock/interface/ui-click.mp3"),
    ),
    (
        "ui-open",
        include_bytes!("../../../data/stock/interface/ui-open.mp3"),
    ),
    (
        "ui-close",
        include_bytes!("../../../data/stock/interface/ui-close.mp3"),
    ),
    (
        "ui-error",
        include_bytes!("../../../data/stock/interface/ui-error.mp3"),
    ),
];

/// The recording of the interface's own sound `name`: none for a name it hasn't got.
pub fn built_in(name: &str) -> &'static [StaticSoundData] {
    static READ: std::sync::OnceLock<HashMap<&'static str, StaticSoundData>> = std::sync::OnceLock::new();
    let read = READ.get_or_init(|| {
        BUILT_IN
            .iter()
            .map(|(name, bytes)| {
                let data = StaticSoundData::from_cursor(std::io::Cursor::new(bytes.to_vec()))
                    .expect("the interface's sounds read");
                (*name, data)
            })
            .collect()
    });
    read.get(name).map_or(&[], std::slice::from_ref)
}

/// The sounds the packages hold, by `<package>:<name>`.
#[derive(Default)]
pub struct Library {
    /// Each sound's recordings' files: their package's folder and their paths in it.
    files: HashMap<String, Vec<(Folder, String)>>,
    /// The sound each bare name plays, `<package>:<name>`: the World's own.
    bare: HashMap<String, String>,
    /// Those read so far; empty for a sound whose recordings don't read.
    read: HashMap<String, Vec<StaticSoundData>>,
}

impl Library {
    /// The sounds of every package in set `set`, a bare name World `world`'s own. A package whose
    /// sounds' metadata doesn't read is passed over, with a warning.
    pub fn of(set: &PackageSet, world: Option<&str>) -> Library {
        let mut files: HashMap<String, Vec<(Folder, String)>> = HashMap::new();
        let mut bare: HashMap<String, String> = HashMap::new();
        for member in set.members() {
            let listed = match list(&member.folder, "sounds") {
                Ok(listed) => listed,
                Err(e) => {
                    tracing::warn!("{}'s sounds don't read: {e}", member.slug());
                    continue;
                }
            };
            let own = world == Some(member.slug());
            for l in listed {
                let sound = l.name("sounds").to_string();
                let key = format!("{}:{sound}", member.slug());
                if own {
                    bare.insert(sound, key.clone());
                }
                files
                    .entry(key)
                    .or_default()
                    .push((member.folder.clone(), l.path));
            }
        }
        for list in files.values_mut() {
            list.sort_by(|a, b| a.1.cmp(&b.1));
        }
        Library {
            files,
            bare,
            read: HashMap::new(),
        }
    }

    /// How many sounds it holds.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Sound `name`'s recordings, `<package>:<name>` or a bare name, read the first time they're
    /// asked for: none for a sound it doesn't hold or whose recordings don't read.
    pub fn recordings(&mut self, name: &str) -> &[StaticSoundData] {
        let name = match name.contains(':') {
            true => name,
            false => self.bare.get(name).map_or(name, String::as_str),
        };
        if !self.read.contains_key(name) {
            let read = self
                .files
                .get(name)
                .into_iter()
                .flatten()
                .filter_map(|(folder, path)| {
                    let read = folder
                        .read(path)
                        .map_err(|e| e.to_string())
                        .and_then(|b| b.ok_or_else(|| "it isn't there".to_string()))
                        .and_then(|b| {
                            StaticSoundData::from_cursor(std::io::Cursor::new(b)).map_err(|e| e.to_string())
                        });
                    read.map_err(|e| tracing::warn!("sound {path} doesn't read: {e}"))
                        .ok()
                })
                .collect();
            self.read.insert(name.to_string(), read);
        }
        &self.read[name]
    }
}
