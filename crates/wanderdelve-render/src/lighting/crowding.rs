//! Where too many kinds of light meet, as the old client's `create/lightWarnings.js` marks them:
//! the lights left with no channel of their own (`channels`), which look like another light there
//! instead of themselves. For editors to warn of.

use std::collections::{BTreeSet, HashMap};

use super::caves::CaveAir;
use super::channels::{Lit, areas_of, assign_channels};
use super::palette::Palette;
use super::sources::Source;
use super::window::{each_source, spreads};
use crate::ground::tiles::TileSource;

/// How far past where they're looked for lights are counted, so those at the edge get the channels
/// their neighbours leave them.
const ROUND_FT: f64 = 256.0;

/// What a light belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner<'a> {
    /// A placed object, by its kind.
    Object(&'a str),
    /// A placed structure, by its placement's id: one of its fixtures, or the sky's light in it.
    Structure(&'a str),
    /// A placed object's glowing pieces, by its kind.
    Glow(&'a str),
}

/// A light that looks like another.
#[derive(Debug, Clone, PartialEq)]
pub struct Crowded {
    pub source: Source,
    /// The kind of the object it's on, or the id of the placed structure it's in. Neither for the
    /// day at a cave's mouth.
    pub object: Option<String>,
    pub structure: Option<String>,
    /// How many kinds of light reach the 32 ft areas it does, its own among them.
    pub kinds: usize,
}

/// Which of `lights` look like another, by their place in it, and how many kinds of light reach
/// where each does. Each light comes with how far from its middle it lights, where that's past its
/// radius.
pub fn crowded_of(lights: &[(Source, Option<f64>)]) -> Vec<(usize, usize)> {
    let mut palette = Palette::default();
    let lits: Vec<Lit> = lights
        .iter()
        .enumerate()
        .map(|(k, (s, reach))| {
            let entry = palette.entry_of(s);
            Lit {
                id: k.to_string(),
                at: s.at,
                radius: s.radius,
                reach: *reach,
                strength: s.strength,
                palette: entry.index,
                color: entry.color,
            }
        })
        .collect();
    let colors: HashMap<_, _> = palette.entries().map(|e| (e.index, e.color)).collect();
    let channels = assign_channels(&lits, &|p| colors.get(&p).copied(), &HashMap::new());
    if !channels.borrowed.contains(&true) {
        return Vec::new();
    }
    let mut reaching: HashMap<(i64, i64), BTreeSet<_>> = HashMap::new();
    for light in &lits {
        for area in areas_of(light) {
            reaching.entry(area).or_default().insert(light.palette);
        }
    }
    (0..lits.len())
        .filter(|&k| channels.borrowed[k])
        .map(|k| {
            let kinds: BTreeSet<_> = areas_of(&lits[k]).iter().flat_map(|a| &reaching[a]).collect();
            (k, kinds.len())
        })
        .collect()
}

/// The lights within `reach` of (x, z) that look like another, as play shares its channels out to
/// lights it hasn't drawn before, the day at cave mouths among them. And how many placed lights
/// there are there.
pub fn crowded(source: &dyn TileSource, x: f64, z: f64, reach: f64) -> (Vec<Crowded>, usize) {
    let mut caves = CaveAir::default();
    let mut lights = Vec::new();
    let mut owners = Vec::new();
    each_source(source, x, z, reach + ROUND_FT, &mut caves, &mut |s, owner| {
        lights.push((s, None));
        owners.push(match owner {
            Owner::Object(kind) | Owner::Glow(kind) => (Some(kind.to_owned()), None),
            Owner::Structure(id) => (None, Some(id.to_owned())),
        });
    });
    let within = |s: &Source| (s.at[0] - x).hypot(s.at[2] - z) < reach;
    let count = lights.iter().filter(|(s, _)| within(s)).count();
    let placed = owners.len();
    let (from, shines) = spreads(&mut caves, source, x, z, reach + ROUND_FT);
    lights.extend(shines.into_iter().zip(&from).map(|(s, m)| (s, Some(m.reach))));
    let found = crowded_of(&lights)
        .into_iter()
        .filter(|&(k, _)| within(&lights[k].0))
        .map(|(k, kinds)| {
            let (object, structure) = if k < placed {
                owners[k].clone()
            } else {
                (None, None)
            };
            Crowded {
                source: lights[k].0.clone(),
                object,
                structure,
                kinds,
            }
        })
        .collect();
    (found, count)
}
