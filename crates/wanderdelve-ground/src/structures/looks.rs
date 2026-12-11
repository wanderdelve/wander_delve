//! A package World's structure looks: the themes, opening styles and hull shapes in its set, each by
//! `<slug>:<id>` and its own by bare id too, as its structures name them. World files' structures
//! wear the installed packages' (`world_files`), a bare id the first package's that has it.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex};

use serde_json::Value;
use wanderdelve_source::PackageSet;

use super::hulls::HullShape;

/// The kinds of asset structure looks are.
pub const KINDS: [&str; 3] = ["themes", "openings", "hulls"];

/// Themes and opening styles as their files have them, and hull shapes, each by every key a
/// structure may name it by.
#[derive(Debug, Default, PartialEq)]
pub struct StructureLooks {
    pub themes: BTreeMap<String, Value>,
    pub openings: BTreeMap<String, Value>,
    pub(crate) hulls: BTreeMap<String, Arc<HullShape>>,
}

impl StructureLooks {
    /// Set `set`'s structure looks as package `own` names them, each set of them kept once for
    /// as long as the program runs, so every structure can hold them.
    pub fn of(set: &PackageSet, own: &str) -> &'static StructureLooks {
        Self::gather(set, |slug| slug == own)
    }

    /// Set `set`'s structure looks as world files name them: by bare id, the first package's,
    /// in order of slug, that has it.
    pub fn installed(set: &PackageSet) -> &'static StructureLooks {
        Self::gather(set, |_| true)
    }

    /// The looks given as the stock data files have them: `themes`, a file of `themes` and
    /// `styles`, and `hulls`, of `hulls`, each by bare id. What fixture tests stand world files'
    /// structures in (`world_files::use_looks`).
    pub fn of_files(themes: &str, hulls: &str) -> &'static StructureLooks {
        let themes: Value = serde_json::from_str(themes).unwrap_or_default();
        let hulls: Value = serde_json::from_str(hulls).unwrap_or_default();
        let mut texts = BTreeMap::new();
        for (kind, file, field) in [
            ("themes", &themes, "themes"),
            ("openings", &themes, "styles"),
            ("hulls", &hulls, "hulls"),
        ] {
            for v in file[field].as_array().into_iter().flatten() {
                if let Some(id) = v["id"].as_str() {
                    texts.insert(format!("{kind}/{id}"), v.clone());
                }
            }
        }
        Self::kept(texts)
    }

    /// Set `set`'s structure looks, each by `<slug>:<id>`, and by bare id the first package's that
    /// has it among those `bare` says.
    fn gather(set: &PackageSet, bare: impl Fn(&str) -> bool) -> &'static StructureLooks {
        let mut texts: BTreeMap<String, Value> = BTreeMap::new();
        for member in set.members() {
            let slug = member.slug();
            let Ok(assets) = set.assets(slug, &KINDS) else {
                tracing::warn!("structure looks: {slug}'s don't read");
                continue;
            };
            for kind in KINDS {
                for (id, asset) in assets.of(kind) {
                    match serde_json::from_slice::<Value>(&asset.bytes) {
                        Ok(v) => {
                            texts.insert(format!("{kind}/{slug}:{id}"), v.clone());
                            if bare(slug) {
                                texts.entry(format!("{kind}/{id}")).or_insert(v);
                            }
                        }
                        Err(e) => tracing::warn!("structure looks: {slug}'s {kind} {id}: {e}"),
                    }
                }
            }
        }
        Self::kept(texts)
    }

    /// The looks `texts` holds, keyed `<kind>/<name>`, each set of them kept once for as long as
    /// the program runs.
    fn kept(texts: BTreeMap<String, Value>) -> &'static StructureLooks {
        static KEPT: LazyLock<Mutex<HashMap<String, &'static StructureLooks>>> =
            LazyLock::new(Default::default);
        let key = serde_json::to_string(&texts).unwrap_or_default();
        let mut kept = KEPT.lock().expect("no one panics holding it");
        if let Some(looks) = kept.get(&key) {
            return looks;
        }
        let mut looks = StructureLooks::default();
        for (key, v) in texts {
            let Some((kind, name)) = key.split_once('/') else {
                continue;
            };
            match kind {
                "themes" => {
                    looks.themes.insert(name.to_string(), v);
                }
                "openings" => {
                    looks.openings.insert(name.to_string(), v);
                }
                _ => match serde_json::from_value::<HullShape>(v) {
                    Ok(h) => {
                        looks.hulls.insert(name.to_string(), Arc::new(h));
                    }
                    Err(e) => tracing::warn!("structure looks: hull {name}: {e}"),
                },
            }
        }
        let looks: &'static StructureLooks = Box::leak(Box::new(looks));
        kept.insert(key, looks);
        looks
    }
}
