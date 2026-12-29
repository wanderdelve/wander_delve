//! The cave tools' settings and what's picked with them: an entrance's details, the cave being
//! worked on, and the dots and lines entrances are picked by and drawn with.

use std::sync::Arc;

use wanderdelve_edit::cave_joins::Make;
use wanderdelve_edit::cave_ops::Entrance;
use wanderdelve_edit::drawn_caves::{DrawnCave, DrawnJoin};
use wanderdelve_ground::Doorway;
use wanderdelve_ground::joins::{Join, Piece};

use super::view::{View, distance};

/// How near the pointer a dot's picked, points.
pub const PICK_PX: f32 = 14.0;
/// How far in from its mouth an entrance is held by the pointer, feet.
const HOLD_FT: f64 = 10.0;
pub const LENGTHS: [u32; 4] = [16, 32, 48, 64];

/// Where something is, x, y and z in feet.
pub type Place = [f64; 3];

/// What an entrance placed next is like.
#[derive(Clone, Debug, PartialEq)]
pub struct Details {
    pub style: String,
    pub width: f64,
    pub length: u32,
    pub slope: String,
}

impl Default for Details {
    fn default() -> Details {
        Details {
            style: "natural".into(),
            width: 18.0,
            length: 48,
            slope: "level".into(),
        }
    }
}

impl From<&Entrance> for Details {
    fn from(e: &Entrance) -> Details {
        Details {
            style: e.style.clone(),
            width: e.width,
            length: e.length,
            slope: e.slope.clone(),
        }
    }
}

/// Doorways, with their buildings' ids.
pub type Doors = Arc<Vec<(String, Doorway)>>;

/// The join the pointer would place.
#[derive(Clone, Debug)]
pub struct JoinHover {
    /// The operation that places it, and the edit it was worked out at.
    pub op: serde_json::Value,
    pub edits: u64,
    /// The join, with why it can't go there, or why there's none.
    pub shown: Result<(Join, Option<String>), String>,
}

#[derive(Default)]
pub struct CaveTool {
    /// The entrance picked, by its id.
    pub picked: Option<String>,
    /// The cave you're in, or were last in or picked.
    pub current: Option<String>,
    pub details: Details,
    /// Degrees the next entrance is turned from the way the camera looks.
    pub turn: f64,
    /// The cave the next entrance joins, or None for a new one.
    pub joining: Option<String>,
    /// The entrance the pointer would place, and why it can't go there.
    pub hover: Option<(Entrance, Option<String>)>,
    /// The caverns and passages laid out, not yet carved, and the cavern the pointer would add.
    pub draft: super::cave_draft::CaveDraft,
    pub draft_hover: Option<super::cave_draft::Placed>,
    /// The tools that work rock by hand, and the rock they're aimed at.
    pub hands: super::cave_hands::Hands,
    /// How the caves are shown while a cave tool's chosen: as played, or only their floors.
    pub floors: super::cave_floors::CaveFloors,
    /// The seed the next fill of a cave with its theme's scatters is laid out from.
    pub scatter_seed: i32,
    /// The theme the next region's drawn in, and how far round you it reaches, feet.
    pub region_theme: Option<String>,
    pub region_radius: f64,
    /// Where the camera was last, for flooding a cave from there.
    pub eye: Option<[f64; 3]>,
    pub aimed: Option<wanderdelve_edit::drawn_caves::CaveHit>,
    /// The join picked, by its id, what the next is like, and the one the pointer would place: the
    /// operation, where it'd go, and why it can't.
    pub join: Option<String>,
    pub join_make: Make,
    pub join_hover: Option<JoinHover>,
    /// The doorways that open into the ground, with their buildings' ids, as of an edit.
    pub doors: Option<(u64, Doors)>,
    /// What the last thing done said, and whether it was refused.
    pub says: String,
    pub refused: bool,
}

impl CaveTool {
    pub fn say(&mut self, says: impl Into<String>) {
        (self.says, self.refused) = (says.into(), false);
    }

    pub fn refuse(&mut self, why: impl Into<String>) {
        let why = why.into();
        (self.says, self.refused) = (format!("It can't: {why}."), true);
    }

    /// The entrance the pointer at `ground` would place, with the camera heading `heading`.
    pub fn entrance(&self, ground: Place, heading: f64) -> Entrance {
        let d = &self.details;
        let mut e = Entrance {
            mouth: ground,
            yaw: (heading + self.turn).round().rem_euclid(360.0),
            width: d.width,
            length: d.length,
            style: d.style.clone(),
            slope: d.slope.clone(),
        };
        e.mouth = e.along(-HOLD_FT);
        e
    }
}

/// The dot at `pointer` of `dots`, each with its id, nearest the pointer.
pub fn dot_at(view: &impl View, dots: &[(String, Place)], pointer: [f32; 2]) -> Option<String> {
    let off = |(id, at): &(String, Place)| {
        let seen = view.screen([at[0], at[2]], at[1])?;
        Some((distance(seen, pointer), id.clone()))
    };
    let near = dots.iter().filter_map(off).filter(|(d, _)| *d <= PICK_PX);
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
}

/// The entrances' dots, at their mouths.
pub fn entrance_dots(caves: &[Arc<DrawnCave>]) -> Vec<(String, Place)> {
    let laid = caves.iter().flat_map(|c| &c.laid);
    laid.map(|l| (l.id.clone(), l.entrance.mouth)).collect()
}

/// The joins' dots, in the middles of their ways through, over the floor.
pub fn join_dots(joins: &[DrawnJoin]) -> Vec<(String, Place)> {
    joins
        .iter()
        .map(|j| (j.piece.join.id.clone(), join_middle(&j.piece.join)))
        .collect()
}

/// The middle of `join`'s way through.
pub fn join_middle(join: &Join) -> Place {
    let [a, b] = [join.ends[0].at, join.ends[1].at];
    let up = [0.0, join.height / 2.0, 0.0];
    std::array::from_fn(|k| (a[k] + b[k]) / 2.0 + up[k])
}

/// A join's lines: the outline of its block.
pub fn join_lines(join: &Join) -> Vec<Vec<Place>> {
    Piece::of(join.clone()).map(|p| p.lines()).unwrap_or_default()
}

/// An entrance's lines: the ring round its mouth, and its tube's top and sides.
pub fn entrance_lines(e: &Entrance) -> Vec<Vec<Place>> {
    let mut ring = e.ring();
    let (from, to) = (e.mouth, e.end());
    let quarter = ring.len() / 4;
    let tube = [1, 2, 3].map(|n| {
        let p = ring[n * quarter];
        vec![p, std::array::from_fn(|k| p[k] + to[k] - from[k])]
    });
    ring.push(ring[0]);
    std::iter::once(ring).chain(tube).collect()
}
