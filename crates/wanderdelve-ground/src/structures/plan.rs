//! A structure's plan, as structures/<id>.json holds it (.agents/formats.md#structures), and the
//! thicknesses its themes give the walls, floors and roofs that don't give their own.

use serde::{Deserialize, Serialize};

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
    /// Feet its walls lean out for every foot up, as drawn; walking keeps the plan.
    pub lean: f64,
    /// Feet over its ground floor its lean stops, its ground floor's height if none.
    #[serde(rename = "leanTop")]
    pub lean_top: Option<f64>,
    #[serde(deserialize_with = "null_default")]
    pub floors: Vec<StructureFloor>,
    #[serde(deserialize_with = "null_default")]
    pub connections: Vec<StructureConnection>,
    #[serde(deserialize_with = "null_default")]
    pub roofs: Vec<StructureRoof>,
    /// It may overlap other placed structures that say so too, as a wall's pieces do.
    pub overlaps: bool,
    /// The structure it's an older version of, kept for what uses it; empty for the latest.
    #[serde(rename = "revisionOf")]
    pub revision_of: String,
    /// Where the latest version's anchor is, [x, y, z] in this one's feet.
    pub shift: Option<[f64; 3]>,
    /// The structure looks its themes, opening styles and hull name (`wear`); None for one read
    /// without any, which wears plain and has no hull.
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
    /// Outlines of its areas drawn open but walked on as floor, that objects poke up through.
    #[serde(deserialize_with = "null_default")]
    pub clear: Vec<Vec<Vec<f64>>>,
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
    /// Radians it's turned about the vertical.
    pub yaw: f64,
    /// Radians it leans forward about its own side-to-side axis, after its spin, before its yaw.
    pub tilt: f64,
    /// Radians about its own upright axis, as built.
    pub spin: f64,
    pub scale: f64,
    /// Its own colours, in place of its kind's `param` ones.
    #[serde(deserialize_with = "null_default")]
    pub colors: Vec<String>,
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
    /// What's been put on it: frescoes, blood, cracks and so on.
    #[serde(deserialize_with = "null_default")]
    pub marks: Vec<StructureMark>,
}

/// A mark put on a wall's side, `left` or `right`: its near edge's feet along the wall, its
/// bottom's over the floor's top, and its size.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct StructureMark {
    pub kind: String,
    pub side: String,
    pub along: f64,
    pub up: f64,
    pub width: f64,
    pub height: f64,
    /// The image it shows in place of its kind's own look.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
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
    /// Glazed with glass that lets light through but not sight.
    pub translucent: bool,
    /// The color its glass shines by itself, `#rrggbb`, when it's translucent.
    pub shines: Option<String>,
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
    /// Feet a gable's or hip's ridge dips at its middle, as drawn; walking keeps its planes.
    pub sag: f64,
    /// Feet of slope over its eaves eased to `kick_pitch`, as drawn: no more than its overhang.
    pub kick: f64,
    /// Degrees its kicked eaves slope at: less than its pitch turns them up, more rolls them down.
    #[serde(rename = "kickPitch")]
    pub kick_pitch: Option<f64>,
    /// Feet its eaves rise at each outside corner, easing back to none over `upsweep_reach` ft
    /// from it, as drawn.
    pub upsweep: f64,
    /// Feet from each corner its upsweep eases over: three times its overhang, 4 at least, if none.
    #[serde(rename = "upsweepReach")]
    pub upsweep_reach: Option<f64>,
    /// Feet long the horn curving up and out from each end of its ridge is, as drawn; none if 0.
    pub horns: f64,
    /// Feet up from the anchor a gable's or hip's slopes stop, open above: a skirt round a story
    /// set back on it, or round a wall.
    pub top: Option<f64>,
    pub thickness: Option<f64>,
    pub edge: String,
    /// What it wears in place of its theme's roof, as a slab's surface is written.
    pub surface: Option<serde_json::Value>,
}

/// A theme's thicknesses: a wall's, a floor's and a roof's that don't give their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ThemeThickness {
    pub(super) wall: f64,
    pub(super) floor: f64,
    pub(super) roof: f64,
}

const fn theme(wall: f64, floor: f64, roof: f64) -> ThemeThickness {
    ThemeThickness { wall, floor, roof }
}

/// The plain thicknesses a theme that isn't there, or doesn't say, has.
const PLAIN: ThemeThickness = theme(1.0, 1.0, 1.0);

impl Structure {
    /// It wears `looks`: its themes and opening styles are theirs, and its hull's shape.
    pub fn wear(&mut self, looks: Option<&'static StructureLooks>) {
        self.looks = looks;
        if let Some(hull) = &mut self.hull {
            hull.found = looks.and_then(|l| l.hulls.get(&hull.shape).cloned());
            if hull.found.is_none() {
                tracing::warn!("structure {}: no hull shape {}", self.id, hull.shape);
            }
        }
    }

    /// Theme `id`'s thicknesses, as its looks have it: walls and roofs take the structure's theme,
    /// and a floor its own. A theme its looks haven't got, or a structure without looks, is plain.
    fn theme_of(&self, id: &str) -> ThemeThickness {
        let Some(t) = self
            .looks
            .and_then(|looks| looks.themes.get(id))
            .map(|v| &v["thickness"])
        else {
            return PLAIN;
        };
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

/// The convex hull of points, counter-clockwise, without repeats.
pub fn convex_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted: Vec<[f64; 2]> = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let cross =
        |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let half = |list: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut out: Vec<[f64; 2]> = Vec::new();
        for p in list {
            while out.len() >= 2 && cross(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut out = half(&mut sorted.iter().copied());
    out.extend(half(&mut sorted.iter().rev().copied()));
    out
}
