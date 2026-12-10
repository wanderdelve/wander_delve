//! The stock scores and soundfonts, from the asset packages that hold them: a score's
//! `assets/scores/<name>.json` names its `score.json`, its pieces beside it in
//! `assets/scores/<name>/`, and a font's `assets/soundfonts/<name>.json` names its SF2. The first
//! package to hold a name has it. A font is big, so it's read on a thread of its own the first time
//! a score asks for it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use wanderdelve_source::PackageSet;
use wanderdelve_source::assets::list_top;
use wanderdelve_source::files::Folder;

use crate::music::Score;
use crate::synth::Font;

/// A font being read, then read or not.
type Loading = Arc<Mutex<Option<Result<Font, String>>>>;

/// An asset's file: its package's folder and its path there.
type At = (Folder, String);

/// The stock scores and soundfonts the packages hold.
#[derive(Default)]
pub struct Shelf {
    /// Each score's `score.json`, by name.
    scores: HashMap<String, At>,
    /// Each font's SF2, by name.
    fonts: HashMap<String, At>,
    loading: HashMap<String, Loading>,
}

/// Each asset's file of kind `kind` in set `set`'s packages, by its id, the first package's. Only
/// those whose ids have no folders are read: a score's pieces are assets of their own, in a folder
/// named for it, read by name as the score's played. A
/// package whose metadata of the kind doesn't read is passed over, with a warning.
fn assets(set: &PackageSet, kind: &str) -> HashMap<String, At> {
    let mut out = HashMap::new();
    for member in set.members() {
        match list_top(&member.folder, kind) {
            Ok(listed) => {
                for l in listed {
                    out.entry(l.id).or_insert_with(|| (member.folder.clone(), l.path));
                }
            }
            Err(e) => tracing::warn!("{}'s {kind} don't read: {e}", member.slug()),
        }
    }
    out
}

/// A file in a package, or why not.
fn read((folder, path): &At) -> Result<Vec<u8>, String> {
    folder
        .read(path)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{path} isn't there"))
}

impl Shelf {
    /// The scores and fonts of every package in set `set`.
    pub fn of(set: &PackageSet) -> Shelf {
        Shelf {
            scores: assets(set, "scores"),
            fonts: assets(set, "soundfonts"),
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
        let (folder, path) = self.scores.get(name)?;
        // Its pieces are in the folder named for it, beside its score.json.
        let dir = match path.rsplit_once('/') {
            Some((dirs, _)) => format!("{dirs}/{name}"),
            None => name.to_string(),
        };
        let json = read(&(folder.clone(), path.clone()))
            .map_err(|e| tracing::warn!("score {name} doesn't read: {e}"))
            .ok()?;
        Score::read(&format!("stock/{name}"), &json, |file| {
            read(&(folder.clone(), format!("{dir}/{file}"))).ok()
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
                let Some(at) = self.fonts.get(name).cloned() else {
                    tracing::warn!("no soundfont {name} in the packages");
                    *loading.lock().expect("a font's lock") = Some(Err("not held".into()));
                    return None;
                };
                let into = loading.clone();
                let name = name.to_string();
                std::thread::spawn(move || {
                    let read = read(&at).and_then(|bytes| Font::read(&bytes));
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
