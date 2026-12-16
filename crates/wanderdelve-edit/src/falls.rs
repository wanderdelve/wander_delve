//! Waterfalls where a stretch of river drops to the water at its foot: which of the packages'
//! falls fits the drop, and placing it there (`river.rs` finds the spot). A fall is an object tagged
//! `waterfall` and its shape, such as `plunge` or `curtain`.

use std::collections::BTreeSet;

use serde::Serialize;
use wanderdelve_source::placements::Placement;

use crate::Editing;
use crate::growing::Objects;
use crate::river::{LEAST_FALL_FT, River};

const FALL: &str = "waterfall";
/// What else a fall or a piece of one is tagged that's no shape.
const NOT_SHAPES: [&str; 5] = ["water", FALL, "mist", "lip", "splash"];
/// The tags of the pieces that dress a fall.
const PIECES: [&str; 3] = ["mist", "lip", "splash"];

/// A fall for a drop.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fall {
    pub kind: String,
    pub scale: f64,
}

impl Objects {
    /// The whole falls the packages have, in order.
    fn falls(&self) -> impl Iterator<Item = &str> {
        self.tagged(FALL)
            .into_iter()
            .filter(|k| self.height(k) > 0.0 && !self.tags(k).iter().any(|t| PIECES.contains(&t.as_str())))
    }

    /// The shapes of fall the packages have, in order.
    pub fn fall_shapes(&self) -> Vec<String> {
        let shapes: BTreeSet<&String> = self
            .falls()
            .flat_map(|k| self.tags(k))
            .filter(|t| !NOT_SHAPES.contains(&t.as_str()))
            .collect();
        shapes.into_iter().cloned().collect()
    }

    /// The fall of `shape` whose height's nearest `drop` feet, scaled to it.
    pub fn fall_for(&self, shape: &str, drop: f64) -> Option<Fall> {
        let off = |k: &str| (drop / self.height(k)).ln().abs();
        self.falls()
            .filter(|k| self.tags(k).iter().any(|t| t == shape))
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .map(|k| Fall {
                kind: k.to_string(),
                scale: (drop / self.height(k) * 100.0).round() / 100.0,
            })
    }
}

impl Editing {
    /// The fall of `shape` that would stand at the foot of `river`, or why none can. Changes
    /// nothing.
    pub fn fall_at(&mut self, river: &River, shape: &str) -> Result<Placement, String> {
        let spot = self.measure_river(river)?.fall.ok_or_else(|| {
            format!("the river doesn't drop {LEAST_FALL_FT} ft or more to water at its foot")
        })?;
        let objects = self.objects()?;
        let fall = objects
            .fall_for(shape, spot.drop)
            .ok_or_else(|| match objects.fall_shapes() {
                shapes if shapes.is_empty() => "the packages have no waterfalls".to_string(),
                shapes => format!("there's no {shape} fall: there's {}", shapes.join(", ")),
            })?;
        Ok(Placement {
            at: vec![spot.at[0], spot.level, spot.at[1]],
            turn: spot.turn,
            scale: fall.scale,
            ..Placement::new(&fall.kind, spot.at[0], spot.at[1])
        })
    }

    /// Places the fall `fall_at` gives.
    pub fn place_fall(&mut self, river: &River, shape: &str) -> Result<Placement, String> {
        let fall = self.fall_at(river, shape)?;
        self.place_object(fall)
    }
}
