//! The palette of light settings, as the old client's `lighting/lighting.js` sets it each frame
//! (applyClock): each entry is a light setting's colour times how bright it is right now, steady,
//! flickering in one of three patterns out of step, or swelling slowly, and night lights only in
//! the dark. Its fourth number is 1 for lights the day outshines on the surface.

use std::collections::HashMap;

use super::sources::{Motion, Source};
use crate::objects::build::linear;

/// Light settings shown at once; entry 0 is no light, and past the last, the last is shared.
pub const PALETTE: usize = 64;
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
    pub index: u8,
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
        let key = source.key();
        let size = self.entries.len();
        let index = (size + 1).min(PALETTE - 1) as u8;
        if index as usize != size + 1 {
            // Full: they share the last.
            return self
                .entries
                .values()
                .find(|e| e.index as usize == PALETTE - 1)
                .expect("the last entry");
        }
        self.entries.entry(key).or_insert_with(|| Entry {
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

    /// The palette as the shaders take it, at `now_ms` with darkness `dark`, the lights `on` or
    /// not, and `strength` times as bright.
    pub fn values(&self, now_ms: f64, dark: f64, on: bool, strength: f64) -> [[f32; 4]; PALETTE] {
        let mut out = [[0.0; 4]; PALETTE];
        for e in self.entries.values() {
            out[e.index as usize] = value(e, now_ms, dark, on, strength);
        }
        out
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
        Motion::Steady | Motion::Day => {}
    }
    let shown = if day {
        amount
    } else if on {
        amount * strength
    } else {
        0.0
    };
    let [r, g, b] = e.color.map(|c| (c * shown) as f32);
    // The day dims all but night lights and its own.
    [r, g, b, if e.night || day { 0.0 } else { 1.0 }]
}
