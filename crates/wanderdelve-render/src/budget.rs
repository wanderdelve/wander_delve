//! How a frame's time for making what's drawn is shared: the ground, trees and objects, clutter,
//! mobs' meshes and the rest. Each is a part with a weight (`Budget::share`). Each frame, every part
//! that had work the frame before earns its weighted share of the frame, and a part with nothing
//! to do earns none, so the busy ones share its time. A part takes a turn when it has work, and asks
//! before each piece whether it may start it: it may while it has credit, and the first piece of a
//! turn always may when its credit's above nothing, so no part waits for good behind others. What a
//! turn takes comes off its credit, pieces running past it too, so a part that ran over sits out
//! till it's paid that back. Credit's kept to two frames' share, so no part saves up a long frame.
//! Outside the frame loop, as in tests and tools, every part may always go on.

use std::time::Instant;

/// A frame's time for making what's drawn, in milliseconds.
pub const FRAME_MS: f64 = 12.0;
/// The most frames' share a busy part keeps.
const SAVED_FRAMES: f64 = 2.0;

/// The parts sharing frames, and the clock they're timed by.
pub struct Budget {
    clock: Box<dyn Fn() -> f64 + Send>,
    /// Whether a frame's begun: until one has, there's no limit.
    framed: bool,
    /// How many times their usual time frames get, more while play's loading.
    scale: f64,
    parts: Vec<Share>,
}

struct Share {
    name: &'static str,
    weight: f64,
    credit: f64,
    busy: bool,
}

/// A part, as `Budget::share` gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part(usize);

/// A part's turn: `more` says whether it may start another piece. What the turn took comes off
/// the part's credit as it's dropped.
pub struct Turn<'a> {
    budget: &'a mut Budget,
    part: usize,
    start: f64,
    pieces: u32,
}

impl Default for Budget {
    fn default() -> Self {
        let began = Instant::now();
        Budget::with_clock(move || began.elapsed().as_secs_f64() * 1000.0)
    }
}

impl Budget {
    /// A budget timed by `clock`, in milliseconds.
    pub fn with_clock(clock: impl Fn() -> f64 + Send + 'static) -> Budget {
        Budget {
            clock: Box::new(clock),
            framed: false,
            scale: 1.0,
            parts: Vec::new(),
        }
    }

    /// A part named `name`, sharing frames by `weight`.
    pub fn share(&mut self, name: &'static str, weight: f64) -> Part {
        self.parts.push(Share {
            name,
            weight,
            credit: 0.0,
            busy: false,
        });
        Part(self.parts.len() - 1)
    }

    /// The part's name.
    pub fn name(&self, part: Part) -> &'static str {
        self.parts[part.0].name
    }

    /// Gives frames `times` their usual time, or their usual time again with 1.
    pub fn scale(&mut self, times: f64) {
        self.scale = times;
    }

    /// Starts a frame: each part earns its share.
    pub fn begin_frame(&mut self) {
        self.framed = true;
        let busy_weight: f64 = self
            .parts
            .iter()
            .filter(|part| part.busy)
            .map(|part| part.weight)
            .sum();
        let frame = FRAME_MS * self.scale;
        for part in &mut self.parts {
            // A part with nothing to do earns what it would joining those busy, and keeps no more.
            let (share, most) = if part.busy {
                (frame * part.weight / busy_weight, SAVED_FRAMES)
            } else {
                (frame * part.weight / (busy_weight + part.weight), 1.0)
            };
            part.credit = (part.credit + share).min(most * share);
            part.busy = false;
        }
    }

    /// A turn of `part`'s.
    pub fn turn(&mut self, part: Part) -> Turn<'_> {
        let start = (self.clock)();
        Turn {
            budget: self,
            part: part.0,
            start,
            pieces: 0,
        }
    }
}

impl Turn<'_> {
    /// Whether the part may start another piece.
    pub fn more(&mut self) -> bool {
        if !self.budget.framed {
            return true;
        }
        let now = (self.budget.clock)();
        let part = &mut self.budget.parts[self.part];
        part.busy = true;
        let may = if self.pieces == 0 {
            part.credit > 0.0
        } else {
            part.credit - (now - self.start) > 0.0
        };
        if may {
            self.pieces += 1;
        }
        may
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if self.budget.framed {
            let took = (self.budget.clock)() - self.start;
            self.budget.parts[self.part].credit -= took;
        }
    }
}
