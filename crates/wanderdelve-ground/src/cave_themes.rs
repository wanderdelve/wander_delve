//! Cave themes, from packages' `cave-themes` assets: the colours a cave network's rock and its
//! floors are drawn in, and the grain its stone has. A network names its theme as `<slug>:<id>`,
//! or by bare id its own package's.

use serde::Deserialize;
use wanderdelve_source::PackageSet;

use crate::Ground;

/// The asset kind cave themes are.
pub const KIND: &str = "cave-themes";

/// The grains a cave's stone may have, as the cave shader draws them, by number.
pub const GRAINS: [&str; 4] = ["jagged", "smooth", "carved", "mined"];

/// A cave theme: its rock's colour and its floors', sRGB 0 to 255, and its stone's grain, one of
/// `GRAINS`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaveTheme {
    pub rock: [u8; 3],
    pub floor: [u8; 3],
    pub grain: String,
    /// The ground textures on its rock and its floors, by name, or None for its grain's.
    #[serde(default)]
    pub rock_texture: Option<String>,
    #[serde(default)]
    pub floor_texture: Option<String>,
    /// The light and fog in its networks' caves, or None for a cave's cool dark.
    #[serde(default)]
    pub atmosphere: Option<wanderdelve_world::atmospheres::Atmosphere>,
}

/// The ground textures on the rock and the floors of each of `GRAINS`, where a theme names none.
const GRAIN_TEXTURES: [[&str; 2]; 4] = [
    ["slab", "stony"],
    ["layered", "soil"],
    ["cliff-plates", "soil"],
    ["slab", "soil"],
];

impl CaveTheme {
    /// The plain theme a network without one, or naming one that isn't there, is drawn in: grey,
    /// mined where it's hewn, else jagged.
    pub fn plain(hewn: bool) -> CaveTheme {
        CaveTheme {
            rock: [110, 110, 110],
            floor: [140, 140, 140],
            grain: if hewn { "mined" } else { "jagged" }.into(),
            rock_texture: None,
            floor_texture: None,
            atmosphere: None,
        }
    }

    /// Its grain's number among `GRAINS`, the first for one that isn't.
    pub fn grain_number(&self) -> usize {
        GRAINS.iter().position(|g| *g == self.grain).unwrap_or(0)
    }

    /// The ground textures on its rock and on its floors, the best first: those it names, then its
    /// grain's.
    pub fn textures(&self) -> [[Option<&str>; 2]; 2] {
        let [rock, floor] = GRAIN_TEXTURES[self.grain_number()].map(Some);
        [
            [self.rock_texture.as_deref(), rock],
            [self.floor_texture.as_deref(), floor],
        ]
    }
}

/// Cave theme `name` in `set`, as package `own` names it, a bare id being its own. None for one
/// there isn't.
pub fn find(set: &PackageSet, own: &str, name: &str) -> Result<Option<CaveTheme>, String> {
    let Ok((slug, id)) = set.resolve(own, name) else {
        return Ok(None);
    };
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
        let world = &**self.source();
        let found = find(&world.set, &self.at.slug, name);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_may_name_its_textures_else_its_grains_are_used() {
        let read = |json: &str| serde_json::from_str::<CaveTheme>(json).unwrap();
        let plain = read(r#"{"rock":[1,2,3],"floor":[4,5,6],"grain":"mined"}"#);
        assert_eq!(plain.textures(), [[None, Some("slab")], [None, Some("soil")]]);
        let ice = read(r#"{"rock":[1,2,3],"floor":[4,5,6],"grain":"jagged","rockTexture":"ice"}"#);
        assert_eq!(
            ice.textures(),
            [[Some("ice"), Some("slab")], [None, Some("stony")]]
        );
    }
}
