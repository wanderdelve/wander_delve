//! The palette of light settings, as the old client's `lighting/lighting.js` sets it each frame
//! (applyClock): each entry is a light setting's colour times how bright it is right now, steady,
//! flickering in one of three patterns out of step, or swelling slowly, and night lights only in
//! the dark. Its fourth number is 1 for lights the day outshines on the surface.

use std::collections::HashMap;

use super::sources::{Motion, Source};
use crate::objects::build::linear;

/// A light setting's place in the palette; 0 is no light.
pub type Index = u16;
/// The most light settings the palette holds, entry 0 for no light among them: one for every
/// index, more than a world has settings, so no two settings ever share an entry.
pub const PALETTE: usize = Index::MAX as usize + 1;
/// How deep a flicker goes, and how often a pulsing light swells and fades, in seconds.
const FLICKER_DEPTH: f64 = 0.5;
const PULSE_S: f64 = 4.0;

/// Brightness patterns played at 10 steps a second, blended between steps: "m" is normal, each
/// letter a twelfth more or less.
const PATTERNS: [&str; 2] = ["mmnmmommommnonmmonqnmmo", "nmonqnmomnmomomno"];
/// Each flicker pattern: which of PATTERNS, and how many steps it's played ahead.
const FLICKER_PLAYS: [(usize, f64); 3] = [(0, 0.0), (1, 5.0), (0, 11.0)];

/// One light setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub index: Index,
    /// Linear.
    pub color: [f64; 3],
    pub motion: Motion,
    pub night: bool,
    pub variant: i64,
}

/// The light settings seen so far, each with its palette entry.
#[derive(Debug, Clone, Default)]
pub struct Palette {
    entries: HashMap<String, Entry>,
}

/// How much of a light the day leaves showing on the surface, at `dark` (0 by day to 1 at night).
pub fn dim(dark: f64) -> f64 {
    0.25 + 0.75 * dark
}

/// Pattern `p` played at step `t`, blended between steps.
fn play(p: usize, offset: f64, now_ms: f64) -> f64 {
    let pattern: Vec<f64> = PATTERNS[p]
        .bytes()
        .map(|c| 1.0 + (f64::from(c) - 109.0) / 12.0)
        .collect();
    let n = pattern.len() as f64;
    let t = (now_ms / 100.0 + offset) % n;
    let i = t.floor() as usize;
    pattern[i] + (pattern[(i + 1) % pattern.len()] - pattern[i]) * (t - i as f64)
}

impl Palette {
    /// `source`'s settings' entry, made the first time they're seen.
    pub fn entry_of(&mut self, source: &Source) -> &Entry {
        let index =
            Index::try_from(self.entries.len() + 1).expect("fewer light settings than the palette holds");
        self.entries.entry(source.key()).or_insert_with(|| Entry {
            index,
            color: linear(&source.color).to_array(),
            motion: source.motion,
            night: source.night,
            variant: source.variant,
        })
    }

    /// Every entry, in no order.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values()
    }
}

/// An entry's value at `now_ms` with darkness `dark`.
pub fn value(e: &Entry, now_ms: f64, dark: f64, on: bool, strength: f64) -> [f32; 4] {
    let day = e.motion == Motion::Day;
    let mut amount = if e.night {
        dark
    } else if day {
        1.0 - dark
    } else {
        1.0
    };
    match e.motion {
        Motion::Flicker => {
            let (p, offset) = FLICKER_PLAYS[e.variant as usize % FLICKER_PLAYS.len()];
            amount *= 1.0 + (play(p, offset, now_ms) - 1.0) * FLICKER_DEPTH;
        }
        Motion::Pulse => amount *= 0.8 + 0.2 * (now_ms / 1000.0 / PULSE_S * std::f64::consts::TAU).sin(),
        Motion::Steady | Motion::Day | Motion::Shift => {}
    }
    let shown = if day {
        amount
    } else if on {
        amount * strength
    } else {
        0.0
    };
    let [r, g, b] = e.color.map(|c| (c * shown) as f32);
    // The day dims all but night lights and its own; and 2 more says it shifts, its patches
    // rolled in the shaders (frame.wgsl's light_entry).
    let dims = if e.night || day { 0.0 } else { 1.0 };
    let shifts = if e.motion == Motion::Shift { 2.0 } else { 0.0 };
    [r, g, b, dims + shifts]
}
