//! The stock sounds, by name, from the asset packages that hold them: each of a sound's
//! recordings is an asset under `assets/sounds/`, its metadata naming its `file` and the `sound`
//! it's a recording of. A sound's recordings are read the first time it plays. A sound plays as an ability's JSON says it, at a
//! volume and pitch, the pitch varied a little each time.

use std::collections::HashMap;
use wanderdelve_source::PackageSet;
use wanderdelve_source::assets::list;
use wanderdelve_source::files::Folder;

use kira::sound::static_sound::StaticSoundData;
use serde::Deserialize;

/// A recording's metadata, as its package keeps it, beyond its file: the sound it's one of, or one
/// of its own named by its id.
#[derive(Debug, Clone, Deserialize)]
struct Meta {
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
    /// Each sound's recordings' files: their packages' folders and their paths in them.
    files: HashMap<String, Vec<(Folder, String)>>,
    /// Those read so far; empty for a sound whose recordings don't read.
    read: HashMap<String, Vec<StaticSoundData>>,
}

impl Library {
    /// The sounds of every package in set `set`. A package whose sounds' metadata doesn't read is
    /// passed over, with a warning.
    pub fn of(set: &PackageSet) -> Library {
        let mut files: HashMap<String, (String, Vec<(Folder, String)>)> = HashMap::new();
        for member in set.members() {
            let listed = match list(&member.folder, "sounds") {
                Ok(listed) => listed,
                Err(e) => {
                    tracing::warn!("{}'s sounds don't read: {e}", member.slug());
                    continue;
                }
            };
            for l in listed {
                let meta: Meta = match serde_json::from_value(serde_json::Value::Object(l.meta)) {
                    Ok(meta) => meta,
                    Err(e) => {
                        tracing::warn!("{}'s sound {} doesn't read: {e}", member.slug(), l.id);
                        continue;
                    }
                };
                let sound = meta.sound.unwrap_or(l.id);
                // The first package with a sound has it all.
                let (owner, list) = files
                    .entry(sound)
                    .or_insert_with(|| (member.slug().to_string(), Vec::new()));
                if owner == member.slug() {
                    list.push((member.folder.clone(), l.path));
                }
            }
        }
        let files = files
            .into_iter()
            .map(|(sound, (_, mut list))| {
                list.sort_by(|a, b| a.1.cmp(&b.1));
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
