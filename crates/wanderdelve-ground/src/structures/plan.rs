//! A structure's plan, as structures/<id>.json holds it (.agents/formats.md#structures), and the
//! stock themes' thicknesses its walls, floors and roofs take when they don't give their own.

use serde::Deserialize;

use super::hulls::StructureHull;
use super::looks::StructureLooks;
use super::roofs::RAIL_FT;

pub(crate) use crate::things::null_default;
pub use crate::things::{Footprint, Thing};

/// A structure's plan, as structures/<id>.json holds it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Structure {
    pub id: String,
    pub theme: String,
    pub foundation: String,
    /// "ship", or empty for a building.
    pub kind: String,
    /// A ship's (hulls.rs).
    pub hull: Option<StructureHull>,
    #[serde(deserialize_with = "null_default")]
    pub stilts: Stilts,
    pub plinth: Option<Plinth>,
    #[serde(deserialize_with = "null_default")]
    pub floors: Vec<StructureFloor>,
    #[serde(deserialize_with = "null_default")]
    pub connections: Vec<StructureConnection>,
    #[serde(deserialize_with = "null_default")]
    pub roofs: Vec<StructureRoof>,
    /// A package World's structure looks, which its themes and opening styles name; None in world
    /// files, whose structures wear the stock ones.
    #[serde(skip)]
    pub looks: Option<&'static StructureLooks>,
}

/// How wide a structure's stilts are and how far apart, when it gives them.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Stilts {
    pub width: Option<f64>,
    pub spacing: Option<f64>,
}

/// How far a structure's plinth reaches out past its ground floor, and how deep its steps are, when
/// it gives them.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Plinth {
    pub out: Option<f64>,
    pub tread: Option<f64>,
}

/// One of a structure's floors.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureFloor {
    pub id: String,
    pub y: f64,
    pub theme: String,
    pub thickness: Option<f64>,
    pub height: f64,
    #[serde(deserialize_with = "null_default")]
    pub areas: Vec<Vec<Vec<f64>>>,
    #[serde(deserialize_with = "null_default")]
    pub holes: Vec<Vec<Vec<f64>>>,
    #[serde(deserialize_with = "null_default")]
    pub walls: Vec<StructureWall>,
    #[serde(deserialize_with = "null_default")]
    pub objects: Vec<StructureObject>,
    #[serde(deserialize_with = "null_default")]
    pub doors: Vec<StructureObject>,
    /// The rooms its walls close that are drawn, the latest holding where they overlap.
    #[serde(deserialize_with = "null_default")]
    pub rooms: Vec<StructureRoom>,
    /// Its light fixtures.
    #[serde(deserialize_with = "null_default")]
    pub lights: Vec<StructureLight>,
    /// How much of the sky's light a spot in it the day doesn't reach keeps, by name
    /// ("pitch-dark", "dark", "dim" or "lit"), or None for the default.
    pub ambient: Option<String>,
}

/// A light fixture on a floor: a sconce, chandelier, brazier, candle or lamp, at [x, z], `up` over
/// the floor's top, facing `yaw` degrees (0 faces +z, 90 +x), with its own light over its kind's.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureLight {
    pub kind: String,
    pub at: [f64; 2],
    pub up: f64,
    pub yaw: f64,
    pub light: Option<serde_json::Value>,
}

/// A room drawn on a floor: its outline, as an area's, and its own theme, or "" for the floor's.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureRoom {
    #[serde(deserialize_with = "null_default")]
    pub outline: Vec<Vec<f64>>,
    pub theme: String,
    /// Its own ambient light, over its floor's.
    pub ambient: Option<String>,
}

/// What a wall's sides are painted, each a surface as a slab's is written, in place of their
/// themes' walls.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WallPaint {
    pub left: Option<serde_json::Value>,
    pub right: Option<serde_json::Value>,
}

/// An object built into a floor, a fireplace or an altar, kept as a placed file keeps one, in the
/// structure's feet, `up` over the floor's top (client/src/world/structures/decor.js).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureObject {
    /// Its type, "type" in the file.
    #[serde(rename = "type")]
    pub kind: String,
    pub at: [f64; 2],
    pub up: f64,
    pub yaw: f64,
    pub scale: f64,
    pub footprint: Option<Footprint>,
    pub height: Option<f64>,
    /// A door's leaf's opening: [wall, n], the nth opening in the floor's wall.
    pub opening: Option<[usize; 2]>,
}

/// A wall on a floor.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureWall {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub arc: f64,
    pub thickness: Option<f64>,
    pub height: Option<f64>,
    pub rail: bool,
    #[serde(deserialize_with = "null_default")]
    pub openings: Vec<StructureOpening>,
    pub paint: Option<WallPaint>,
}

/// An opening through a wall.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureOpening {
    pub kind: String,
    pub along: f64,
    pub width: f64,
    pub sill: f64,
    pub height: f64,
    pub glass: bool,
    /// The floor whose top its sill is from, when it isn't its wall's.
    pub floor: String,
    /// Its style, over its wall's theme's.
    pub style: String,
    /// How its door hangs, when its style has one.
    pub door: Option<OpeningDoor>,
}

/// How a door hangs in its opening: the side of its wall it swings to, the end of the opening it's
/// hung from (`start` or `end`), and how far it's open.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct OpeningDoor {
    pub side: String,
    pub hinge: String,
    pub open: Option<f64>,
}

/// Stairs, a ramp or a drop.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureConnection {
    pub kind: String,
    pub lower: String,
    pub upper: String,
    pub foot: [f64; 2],
    pub head: [f64; 2],
    pub width: f64,
    pub floor: String,
    #[serde(deserialize_with = "null_default")]
    pub outline: Vec<Vec<f64>>,
    pub rail: bool,
    pub steps: i64,
    /// Its shape's: a switchback's landing, a spiral's centre, radii and radials (slopes.rs).
    pub shape: String,
    pub landing: [f64; 2],
    pub centre: [f64; 2],
    pub inner: f64,
    pub outer: f64,
    pub start: f64,
    pub sweep: f64,
}

/// A roof.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructureRoof {
    #[serde(deserialize_with = "null_default")]
    pub outline: Vec<Vec<f64>>,
    pub y: f64,
    pub style: String,
    pub pitch: f64,
    pub ridge: f64,
    pub overhang: f64,
    pub clip: f64,
    pub thickness: Option<f64>,
    pub edge: String,
    /// What it wears in place of its theme's roof, as a slab's surface is written.
    pub surface: Option<serde_json::Value>,
}

/// A stock theme's thicknesses: a wall's, a floor's and a roof's that don't give their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ThemeThickness {
    pub(super) wall: f64,
    pub(super) floor: f64,
    pub(super) roof: f64,
}

const fn theme(wall: f64, floor: f64, roof: f64) -> ThemeThickness {
    ThemeThickness { wall, floor, roof }
}

const PLAIN_THEME: &str = "plain";

/// The stock structure themes' thicknesses, as client/src/world/structures/themes.json has them (a
/// test holds them to it). Walls and roofs take the structure's theme, and a floor its own; a theme
/// the game hasn't got is plain.
pub(super) const STRUCTURE_THEMES: [(&str, ThemeThickness); 25] = [
    ("plain", theme(1.0, 1.0, 1.0)),
    ("cottage", theme(1.0, 1.0, 1.0)),
    ("timber", theme(1.0, 1.0, 1.0)),
    ("brick", theme(1.0, 1.0, 1.0)),
    ("cabin", theme(1.0, 1.0, 1.0)),
    ("stone", theme(2.0, 1.5, 1.0)),
    ("dungeon", theme(2.0, 1.5, 1.5)),
    ("cathedral", theme(2.0, 1.5, 1.0)),
    ("keep", theme(3.0, 1.5, 1.5)),
    ("temple", theme(2.0, 1.5, 1.0)),
    ("hewn", theme(3.0, 1.5, 2.0)),
    ("adobe", theme(1.5, 1.0, 1.0)),
    ("ruin", theme(2.0, 1.5, 1.0)),
    ("burned", theme(1.5, 1.0, 1.0)),
    ("burned-brick", theme(1.5, 1.0, 1.0)),
    ("crypt", theme(2.0, 1.5, 1.5)),
    ("mine", theme(3.0, 1.5, 2.0)),
    ("abbey", theme(2.0, 1.0, 1.0)),
    ("terrace", theme(2.0, 1.5, 1.0)),
    ("deck", theme(1.0, 1.0, 1.0)),
    ("yard", theme(1.0, 1.0, 1.0)),
    ("barn", theme(1.0, 1.0, 1.0)),
    ("reed", theme(1.0, 1.0, 1.0)),
    ("savage", theme(1.5, 1.0, 1.0)),
    ("ship", theme(0.5, 1.0, 0.5)),
];

pub(super) fn theme_of(id: &str) -> ThemeThickness {
    let find = |id: &str| STRUCTURE_THEMES.iter().find(|(k, _)| *k == id).map(|(_, t)| *t);
    find(id)
        .or_else(|| find(PLAIN_THEME))
        .unwrap_or(theme(1.0, 1.0, 1.0))
}

impl Structure {
    /// Theme `id`'s thicknesses: one of its looks' in a package World, else a stock one's; a theme
    /// it hasn't got is plain.
    fn theme_of(&self, id: &str) -> ThemeThickness {
        let Some(looks) = self.looks else {
            return theme_of(id);
        };
        let t = &looks.themes.get(id).unwrap_or(&serde_json::Value::Null)["thickness"];
        let ft = |k: &str| t[k].as_f64().unwrap_or(1.0);
        theme(ft("wall"), ft("floor"), ft("roof"))
    }

    pub fn wall_thickness(&self, w: &StructureWall) -> f64 {
        if let Some(t) = w.thickness {
            return t;
        }
        if w.rail {
            return RAIL_FT;
        }
        self.theme_of(&self.theme).wall
    }

    pub fn floor_thickness(&self, f: &StructureFloor) -> f64 {
        if let Some(t) = f.thickness {
            return t;
        }
        let theme = if f.theme.is_empty() { &self.theme } else { &f.theme };
        self.theme_of(theme).floor
    }

    pub fn roof_thickness(&self, r: &StructureRoof) -> f64 {
        if let Some(t) = r.thickness {
            return t;
        }
        self.theme_of(&self.theme).roof
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game server's theme thicknesses are themes.json's.
    #[test]
    fn themes_are_the_clients() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/stock/themes.json");
        let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let themes = file["themes"].as_array().unwrap();
        assert_eq!(themes.len(), STRUCTURE_THEMES.len());
        for th in themes {
            let id = th["id"].as_str().unwrap();
            let t = &th["thickness"];
            let want = theme(
                t["wall"].as_f64().unwrap_or(0.0),
                t["floor"].as_f64().unwrap_or(0.0),
                t["roof"].as_f64().unwrap_or(0.0),
            );
            let got = STRUCTURE_THEMES.iter().find(|(k, _)| *k == id).map(|(_, t)| *t);
            assert_eq!(got, Some(want), "{id}");
        }
    }
}
