//! The stock scores and soundfonts, from the asset packages that hold them: a score's
//! `assets/scores/<name>.json` names its `score.json`, its pieces beside it in
//! `assets/scores/<name>/`, and a font's `assets/soundfonts/<name>.json` names its SF2. The first
//! package to hold a name has it. A font is big, so it's read on a thread of its own the first time
//! a score asks for it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Deserialize;

use crate::music::Score;
use crate::synth::Font;

#[derive(Deserialize)]
struct Meta {
    file: String,
}

/// A font being read, then read or not.
type Loading = Arc<Mutex<Option<Result<Font, String>>>>;

/// The stock scores and soundfonts the packages hold.
#[derive(Default)]
pub struct Shelf {
    /// Each score's `score.json`, by name.
    scores: HashMap<String, PathBuf>,
    /// Each font's SF2, by name.
    fonts: HashMap<String, PathBuf>,
    loading: HashMap<String, Loading>,
}

/// Each asset's file in `kind` of the packages in `packages`, by its id, the first package's.
fn assets(packages: &Path, kind: &str) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    let Ok(dirs) = std::fs::read_dir(packages) else {
        return out;
    };
    let mut dirs: Vec<PathBuf> = dirs
        .flatten()
        .map(|d| d.path().join("assets").join(kind))
        .collect();
    dirs.sort();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let id = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let meta = std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|b| serde_json::from_slice::<Meta>(&b).map_err(|e| e.to_string()));
            match meta {
                Ok(meta) => {
                    out.entry(id).or_insert_with(|| dir.join(meta.file));
                }
                Err(e) => tracing::warn!("{kind} {} doesn't read: {e}", path.display()),
            }
        }
    }
    out
}

impl Shelf {
    /// The scores and fonts of every package in `packages`.
    pub fn of(packages: &Path) -> Shelf {
        Shelf {
            scores: assets(packages, "scores"),
            fonts: assets(packages, "soundfonts"),
            loading: HashMap::new(),
        }
    }

    /// How many stock scores it holds.
    pub fn len(&self) -> usize {
        self.scores.len()
    }

    pub fn is_empty(&self) -> bool {
        self.scores.is_empty()
    }

    /// The stock score `name`, read, as places call it (`stock/<name>`); none where it isn't
    /// held or doesn't read.
    pub fn score(&self, name: &str) -> Option<Score> {
        let path = self.scores.get(name)?;
        let dir = path.parent()?.join(name);
        let json = std::fs::read(path)
            .map_err(|e| tracing::warn!("score {name} doesn't read: {e}"))
            .ok()?;
        Score::read(&format!("stock/{name}"), &json, |file| {
            std::fs::read(dir.join(file)).ok()
        })
        .map_err(|e| tracing::warn!("score {name} doesn't read: {e}"))
        .ok()
    }

    /// Whether font `name` is being read.
    pub fn reading(&self, name: &str) -> bool {
        self.loading
            .get(name)
            .is_some_and(|l| l.lock().expect("a font's lock").is_none())
    }

    /// The font `name`, once it's read: the first ask starts reading it on a thread, and it's
    /// none till that's done, or for good where it isn't held or doesn't read.
    pub fn font(&mut self, name: &str) -> Option<Font> {
        let loading = match self.loading.get(name) {
            Some(loading) => loading.clone(),
            None => {
                let loading: Loading = Arc::default();
                self.loading.insert(name.to_string(), loading.clone());
                let Some(path) = self.fonts.get(name).cloned() else {
                    tracing::warn!("no soundfont {name} in the packages");
                    *loading.lock().expect("a font's lock") = Some(Err("not held".into()));
                    return None;
                };
                let into = loading.clone();
                let name = name.to_string();
                std::thread::spawn(move || {
                    let read = std::fs::read(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|bytes| Font::read(&bytes));
                    if let Err(e) = &read {
                        tracing::warn!("soundfont {name} doesn't read: {e}");
                    }
                    *into.lock().expect("a font's lock") = Some(read);
                });
                loading
            }
        };
        let read = loading.lock().expect("a font's lock");
        read.as_ref().and_then(|r| r.as_ref().ok()).cloned()
    }
}
