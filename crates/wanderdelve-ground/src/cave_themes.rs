//! Cave themes, from packages' `cave-themes` assets: the colours a cave network's rock and its
//! floors are drawn in, and the grain its stone has. A network names its theme as `<slug>:<id>`,
//! or by bare id its own package's; world files' networks find a bare id among the installed
//! packages, the first that has it.

use serde::Deserialize;
use wanderdelve_source::PackageSet;

use crate::Ground;
use crate::Source;

/// The asset kind cave themes are.
pub const KIND: &str = "cave-themes";

/// The grains a cave's stone may have, as the cave shader draws them, by number.
pub const GRAINS: [&str; 4] = ["jagged", "smooth", "carved", "mined"];

/// A cave theme: its rock's colour and its floors', sRGB 0 to 255, and its stone's grain, one of
/// `GRAINS`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CaveTheme {
    pub rock: [u8; 3],
    pub floor: [u8; 3],
    pub grain: String,
}

impl CaveTheme {
    /// The plain theme a network without one, or naming one that isn't there, is drawn in: grey,
    /// mined where it's hewn, else jagged.
    pub fn plain(hewn: bool) -> CaveTheme {
        CaveTheme {
            rock: [110, 110, 110],
            floor: [140, 140, 140],
            grain: if hewn { "mined" } else { "jagged" }.into(),
        }
    }

    /// Its grain's number among `GRAINS`, the first for one that isn't.
    pub fn grain_number(&self) -> usize {
        GRAINS.iter().position(|g| *g == self.grain).unwrap_or(0)
    }
}

/// Cave theme `name` in `set`, as package `own` names it: by bare id its own, or with `own` None,
/// the first package's that has it. None for one there isn't.
pub fn find(set: &PackageSet, own: Option<&str>, name: &str) -> Result<Option<CaveTheme>, String> {
    let read = |slug: &str, id: &str| -> Result<Option<CaveTheme>, String> {
        let Some(member) = set.get(slug) else {
            return Ok(None);
        };
        let Some(asset) =
            wanderdelve_source::assets::read_one(&member.folder, KIND, id).map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        serde_json::from_slice(&asset.bytes)
            .map(Some)
            .map_err(|e| format!("cave theme {slug}:{id}: {e}"))
    };
    match (name.split_once(':'), own) {
        (Some((slug, id)), _) => read(slug, id),
        (None, Some(own)) => read(own, name),
        (None, None) => {
            for m in set.members() {
                if let Some(t) = read(m.slug(), name)? {
                    return Ok(Some(t));
                }
            }
            Ok(None)
        }
    }
}

impl Ground {
    /// The theme cave network `slug` is drawn in: the one it names, or plain where it names none
    /// or one that isn't there.
    pub fn cave_theme(&self, slug: &str) -> CaveTheme {
        let Ok(boxes) = self.cave_boxes() else {
            return CaveTheme::plain(false);
        };
        let Some(b) = boxes.iter().find(|b| b.slug == slug) else {
            return CaveTheme::plain(false);
        };
        let Some(name) = &b.theme else {
            return CaveTheme::plain(b.hewn);
        };
        let found = match &**self.source() {
            Source::Package(world) => find(&world.set, Some(&world.slug), name),
            Source::Files(_) => match crate::world_files::packages() {
                Some(set) => find(&set, None, name),
                None => Ok(None),
            },
        };
        match found {
            Ok(Some(theme)) => theme,
            Ok(None) => {
                tracing::warn!("cave network {slug}: no cave theme {name}");
                CaveTheme::plain(b.hewn)
            }
            Err(e) => {
                tracing::warn!("cave network {slug}: {e}");
                CaveTheme::plain(b.hewn)
            }
        }
    }
}
