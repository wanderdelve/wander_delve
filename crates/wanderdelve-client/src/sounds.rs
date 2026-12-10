//! The stock sounds, by name, from the asset packages that hold them: each of a sound's
//! recordings is an asset under `assets/sounds/`, its metadata naming its `file` and the `sound`
//! it's a recording of. A sound's recordings are read the first time it plays. A sound plays as an ability's JSON says it, at a
//! volume and pitch, the pitch varied a little each time.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use kira::sound::static_sound::StaticSoundData;
use serde::Deserialize;

/// A recording's metadata, as its package keeps it: its file, and the sound it's one of, or one
/// of its own named by its id.
#[derive(Debug, Clone, Deserialize)]
struct Meta {
    file: String,
    #[serde(default)]
    sound: Option<String>,
}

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
        }
    }

    /// The pitch to play it at, given a roll from -1 to 1.
    pub fn pitch_at(&self, roll: f64) -> f64 {
        (self.pitch * (1.0 + self.pitch_variation * roll.clamp(-1.0, 1.0))).max(0.01)
    }
}

/// The stock sounds the packages hold, by name.
#[derive(Default)]
pub struct Library {
    /// Each sound's recordings' files.
    files: HashMap<String, Vec<PathBuf>>,
    /// Those read so far; empty for a sound whose recordings don't read.
    read: HashMap<String, Vec<StaticSoundData>>,
}

impl Library {
    /// The sounds of every package in `packages`. A package without sounds, or a sound whose
    /// metadata doesn't read, is passed over.
    pub fn of(packages: &Path) -> Library {
        let mut files = HashMap::new();
        let Ok(dirs) = std::fs::read_dir(packages) else {
            return Library::default();
        };
        let mut dirs: Vec<PathBuf> = dirs.flatten().map(|d| d.path().join("assets/sounds")).collect();
        dirs.sort();
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "json") {
                    continue;
                }
                let meta: Meta = match std::fs::read(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))
                {
                    Ok(meta) => meta,
                    Err(e) => {
                        tracing::warn!("sound {} doesn't read: {e}", path.display());
                        continue;
                    }
                };
                let id = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let sound = meta.sound.unwrap_or(id);
                // The first package with a sound has it all.
                let (owner, list) = files.entry(sound).or_insert_with(|| (dir.clone(), Vec::new()));
                if *owner == dir {
                    list.push(dir.join(&meta.file));
                }
            }
        }
        let files = files
            .into_iter()
            .map(|(sound, (_, mut list))| {
                list.sort();
                (sound, list)
            })
            .collect();
        Library {
            files,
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

    /// Sound `name`'s recordings, read the first time they're asked for: none for a sound it
    /// doesn't hold or whose recordings don't read.
    pub fn recordings(&mut self, name: &str) -> &[StaticSoundData] {
        if !self.read.contains_key(name) {
            let read = self
                .files
                .get(name)
                .into_iter()
                .flatten()
                .filter_map(|path| match StaticSoundData::from_file(path) {
                    Ok(data) => Some(data),
                    Err(e) => {
                        tracing::warn!("sound {} doesn't read: {e}", path.display());
                        None
                    }
                })
                .collect();
            self.read.insert(name.to_string(), read);
        }
        &self.read[name]
    }
}
