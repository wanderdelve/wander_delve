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
    /// How its rock varies, and how its stone's drawn.
    #[serde(flatten)]
    pub variation: Variation,
    /// What an editor's fill places over its networks' floors, ledges, walls and ceilings.
    #[serde(default)]
    pub scatters: Vec<CaveScatter>,
    /// The decals an editor's fill lays over its networks' rock.
    #[serde(default)]
    pub decals: Vec<CaveDecals>,
    /// The walk-through things drawn on its networks' floors, never stored.
    #[serde(default)]
    pub clutter: Vec<CaveClutter>,
}

/// One kind of walk-through thing on a cave theme's floors: `per` of it to a 4 ft square of floor
/// not too steep to walk, gathered into patches covering about `patches` of it where it says.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct CaveClutter {
    /// A variant set, `<package>:<collection>/<set>`, or one object as `<package>:<id>`.
    pub kind: String,
    pub per: f64,
    #[serde(default)]
    pub patches: f64,
}

/// Bands: [min, max] at full density, or [min, max, share] at that share of it.
pub type Bands = Vec<Vec<f64>>;

/// What a cave theme places when its networks are filled: objects from its variant sets, one to
/// each `spacing` × `spacing` feet of the surfaces it goes on, on average, scaled within `scale`,
/// where its bands say.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaveScatter {
    /// Variant sets, `<package>:<collection>/<set>`, or `<package>:<id>` for that object's set.
    pub objects: Vec<String>,
    pub spacing: f64,
    pub scale: Option<[f64; 2]>,
    #[serde(default, rename = "where")]
    pub conditions: CaveWhere,
}

/// Decals a cave theme lays when its networks are filled: each one of `marks`, one to each
/// `spacing` × `spacing` feet of the surfaces it goes on, on average, `size` feet across, where its
/// bands say, as a scatter's objects are placed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaveDecals {
    pub marks: Vec<String>,
    pub spacing: f64,
    pub size: Option<[f64; 2]>,
    #[serde(default, rename = "where")]
    pub conditions: CaveWhere,
}

/// The feet across a theme's decals are rolled between where it says nothing.
pub const DECAL_SIZE: [f64; 2] = [4.0, 8.0];

impl CaveDecals {
    /// Itself as a scatter whose objects are its marks, its scale its size, for the fill to plan.
    pub fn as_scatter(&self) -> CaveScatter {
        CaveScatter {
            objects: self.marks.clone(),
            spacing: self.spacing,
            scale: Some(self.size.unwrap_or(DECAL_SIZE)),
            conditions: self.conditions.clone(),
        }
    }
}

/// Where in a cave a scatter goes: on which surfaces, and within which bands, each feet.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaveWhere {
    /// `floor`, `ledge`, `wall` or `ceiling`: floors alone where it names none.
    #[serde(default)]
    pub surface: Vec<String>,
    /// From the floor to the ceiling over it.
    pub headroom: Option<Bands>,
    /// Across the passage, wall to wall or to a drop.
    pub width: Option<Bands>,
    /// From the nearest wall, along the floor.
    pub wall: Option<Bands>,
    /// From the nearest mouth open to the sky.
    pub mouth: Option<Bands>,
    /// From the nearest edge of a drop, a cliff's top.
    pub cliff_top: Option<Bands>,
    /// From the nearest foot of a rise, a cliff's foot.
    pub cliff_foot: Option<Bands>,
}

/// The surfaces a cave scatter can go on.
pub const SURFACES: [&str; 4] = ["floor", "ledge", "wall", "ceiling"];

/// How a cave theme's rock varies across it, and how its stone's drawn where the theme says.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variation {
    /// Level bands of another colour, as in sandstone or basalt flows.
    #[serde(default)]
    pub strata: Option<Strata>,
    /// Stains of another colour running down its walls, from seeps.
    #[serde(default)]
    pub streaks: Option<Streaks>,
    /// Blotches of another colour, such as lichen, soot or salt.
    #[serde(default)]
    pub patches: Option<Patches>,
    /// Thin lines of another mineral in the cracks between blocks of its rock, glowing or not.
    #[serde(default)]
    pub veins: Option<Veins>,
    /// How strongly its textures' light and dark show, as a power: 0.65 where it says none.
    #[serde(default)]
    pub contrast: Option<f64>,
    /// How much lighter rock a character can walk on is, worn: 1.2 where it says none.
    #[serde(default)]
    pub wear: Option<f64>,
    /// How wet its rock shines at glancing angles, 0 to 1: 1 for smooth grain, 0 for the rest,
    /// where it says none.
    #[serde(default)]
    pub sheen: Option<f64>,
}

/// Strata: bands `every` feet apart on average, `strength` of the way to their colour, sRGB.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Strata {
    pub color: [u8; 3],
    #[serde(default = "strata_every")]
    pub every: f64,
    #[serde(default = "half")]
    pub strength: f64,
}

/// Streaks: stains running down walls, `strength` of the way to their colour, sRGB.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Streaks {
    pub color: [u8; 3],
    #[serde(default = "half")]
    pub strength: f64,
}

/// Patches: blotches about `size` feet across over `share` of the rock, in their colour, sRGB.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Patches {
    pub color: [u8; 3],
    #[serde(default = "patch_size")]
    pub size: f64,
    #[serde(default = "patch_share")]
    pub share: f64,
}

/// Veins: lines in their colour, sRGB, `strength` of the way to it, round blocks about `size`
/// feet across, `width` of a block wide, with finer veins between them `fine` as strong; and how
/// they glow, if they do.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Veins {
    pub color: [u8; 3],
    #[serde(default = "vein_strength")]
    pub strength: f64,
    #[serde(default = "vein_size")]
    pub size: f64,
    #[serde(default = "vein_width")]
    pub width: f64,
    #[serde(default = "half")]
    pub fine: f64,
    #[serde(default)]
    pub glow: Option<VeinGlow>,
}

/// How veins glow: the colour they shine by themselves, sRGB, and how much of their light is
/// theirs rather than the cave's, 0 to 1.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VeinGlow {
    pub color: [u8; 3],
    #[serde(default = "vein_strength")]
    pub share: f64,
}

fn vein_strength() -> f64 {
    0.8
}

fn vein_size() -> f64 {
    24.0
}

fn vein_width() -> f64 {
    0.04
}

fn strata_every() -> f64 {
    6.0
}

fn half() -> f64 {
    0.5
}

fn patch_size() -> f64 {
    8.0
}

fn patch_share() -> f64 {
    0.3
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
            decals: Vec::new(),
            rock: [110, 110, 110],
            floor: [140, 140, 140],
            grain: if hewn { "mined" } else { "jagged" }.into(),
            rock_texture: None,
            floor_texture: None,
            atmosphere: None,
            variation: Variation::default(),
            scatters: Vec::new(),
            clutter: Vec::new(),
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

    #[test]
    fn a_theme_may_vary_its_rock_in_strata_streaks_and_patches() {
        let read = |json: &str| serde_json::from_str::<CaveTheme>(json).unwrap();
        let plain = read(r#"{"rock":[1,2,3],"floor":[4,5,6],"grain":"jagged"}"#);
        assert_eq!(plain.variation, Variation::default());
        let basalt = read(
            r#"{"rock":[1,2,3],"floor":[4,5,6],"grain":"jagged","strata":{"color":[60,20,18]},
            "streaks":{"color":[200,200,190],"strength":0.3},"patches":{"color":[90,90,40],"share":0.1},
            "contrast":0.9,"wear":1,"sheen":0.4}"#,
        );
        let v = basalt.variation;
        assert_eq!(
            v.strata,
            Some(Strata {
                color: [60, 20, 18],
                every: 6.0,
                strength: 0.5
            })
        );
        assert_eq!(v.streaks.unwrap().strength, 0.3);
        assert_eq!(v.patches.map(|p| (p.size, p.share)), Some((8.0, 0.1)));
        assert_eq!((v.contrast, v.wear, v.sheen), (Some(0.9), Some(1.0), Some(0.4)));
        let lava = read(
            r#"{"rock":[1,2,3],"floor":[4,5,6],"grain":"jagged",
            "veins":{"color":[120,30,10],"glow":{"color":[255,110,30]}}}"#,
        );
        let veins = lava.variation.veins.unwrap();
        assert_eq!(
            (veins.strength, veins.size, veins.width, veins.fine),
            (0.8, 24.0, 0.04, 0.5)
        );
        assert_eq!(
            veins.glow,
            Some(VeinGlow {
                color: [255, 110, 30],
                share: 0.8
            })
        );
    }
}
