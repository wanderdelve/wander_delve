//! Ground clutter: small walk-through plants and stones, worked out for each cell of a tile from
//! its ground and water where it's drawn, never stored, so it's the same every time. Its kinds
//! (`kinds.json`, the old client's `world/clutter.js` CLUTTER) are each one or more parts, each a
//! simple shape with a range of colours; every instance gets its own size, turn and colours from
//! those ranges. Where each grows is `place.rs`.

pub mod cells;
pub mod covers;
pub mod mouths;
pub mod place;
pub mod shapes;

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[cfg(test)]
mod tests;

/// A colour range, [[h0, h1], [s0, s1], [l0, l1]] in HSL, 0 to 1.
pub type ColorRange = [[f64; 2]; 3];

/// A kind of clutter.
#[derive(Debug, Deserialize)]
pub struct Kind {
    /// Its height, [least, most], in feet: or its width, for those that lie flat; or its fronds'
    /// length, for ferns.
    pub size: [f64; 2],
    /// Lies along the ground's slope, not upright.
    #[serde(default)]
    pub lie: bool,
    pub parts: Vec<Part>,
}

#[derive(Debug, Deserialize)]
pub struct Part {
    pub shape: String,
    /// The share of instances that have it, or all.
    pub chance: Option<f64>,
    /// The ranges its colour is picked from, one picked first.
    pub colors: Vec<ColorRange>,
}

/// Every kind, by name.
pub static KINDS: LazyLock<HashMap<String, Kind>> =
    LazyLock::new(|| serde_json::from_str(include_str!("kinds.json")).expect("the clutter kinds"));
