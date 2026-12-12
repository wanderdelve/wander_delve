//! The Object tool, as the old browser editor's was: the object chosen, from a strip of those used
//! last or the library, placed a click each, its size set or rolled within a range and its turn
//! set or rolled; a kind in a variant set gives way to another of its set after each.

use wanderdelve_source::placements::{Placement, TURN_STEP};

/// How many kinds the strip of those used last keeps.
pub const RECENT: usize = 12;
/// The least and most size it places at.
pub const SIZES: (f64, f64) = (0.25, 5.0);
/// How much `[` and `]` shrink and grow the size, as a factor.
pub const SIZE_STEP: f64 = 1.16;

/// The Object tool's state.
pub struct ObjectTool {
    /// The kind it places, `<slug>:<id>`.
    pub kind: Option<String>,
    /// The kinds used last, newest first, one to a variant set.
    pub recent: Vec<String>,
    /// The size it places at, or the least of the range it rolls within.
    pub scale: f64,
    /// Whether it rolls each one's size between `scale` and `scale_to`.
    pub vary: bool,
    pub scale_to: f64,
    /// Whether each one's turned at random.
    pub random_turn: bool,
    /// The next one's turn, degrees.
    pub turn: f64,
    /// The next one's size, rolled ahead so the ghost shows it.
    next: f64,
    /// Whether the library's open.
    pub library_open: bool,
    rolls: u64,
}

impl Default for ObjectTool {
    fn default() -> ObjectTool {
        let mut tool = ObjectTool {
            kind: None,
            recent: Vec::new(),
            scale: 1.0,
            vary: false,
            scale_to: 1.2,
            random_turn: true,
            turn: 0.0,
            next: 1.0,
            library_open: false,
            rolls: 0x9e37_79b9_7f4a_7c15,
        };
        tool.turn = tool.rolled_turn();
        tool
    }
}

impl ObjectTool {
    /// A number from 0 to 1, the next of its own.
    fn roll(&mut self) -> f64 {
        // xorshift64*
        self.rolls ^= self.rolls >> 12;
        self.rolls ^= self.rolls << 25;
        self.rolls ^= self.rolls >> 27;
        (self.rolls.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn rolled_turn(&mut self) -> f64 {
        (self.roll() * 64.0).floor() * TURN_STEP
    }

    /// Chooses kind `kind` to place, at its own size, as the old editor did.
    pub fn arm(&mut self, kind: &str) {
        self.kind = Some(kind.to_string());
        (self.scale, self.vary) = (1.0, false);
        self.resized();
    }

    /// Rolls the next one's size again, after the size or its range changed.
    pub fn resized(&mut self) {
        self.next = self.size();
    }

    /// Grows the size, and the range's other end, by `steps` steps, shrinking for fewer than 0.
    pub fn grow(&mut self, steps: i32) {
        let by = SIZE_STEP.powi(steps);
        self.scale = (self.scale * by).clamp(SIZES.0, SIZES.1);
        self.scale_to = (self.scale_to * by).clamp(SIZES.0, SIZES.1);
        self.resized();
    }

    /// Turns the next one by `deg` degrees.
    pub fn turn_by(&mut self, deg: f64) {
        self.turn = (self.turn + deg).rem_euclid(360.0);
    }

    /// The size the next one's placed at: `scale`, or rolled within the range.
    fn size(&mut self) -> f64 {
        let (lo, hi) = (self.scale.min(self.scale_to), self.scale.max(self.scale_to));
        let size = if self.vary {
            // Even on a log scale, as the slider is.
            (lo.ln() + (hi.ln() - lo.ln()) * self.roll()).exp()
        } else {
            self.scale
        };
        ((size * 100.0).round() / 100.0).clamp(SIZES.0, SIZES.1)
    }

    /// What a click at [x, z] places, as the ghost under the pointer shows it, its kind named as
    /// package `own` names it, or None with no kind chosen.
    pub fn placement(&self, at: [f64; 2], own: &str) -> Option<Placement> {
        let kind = self.kind.clone()?;
        let named = kind
            .strip_prefix(own)
            .and_then(|k| k.strip_prefix(':'))
            .unwrap_or(&kind);
        let mut p = Placement::new(named, at[0], at[1]);
        p.scale = self.next;
        p.turn = self.turn;
        Some(p)
    }

    /// After one's placed: its kind leads the strip, a kind in a variant set, whose kinds are
    /// `variants`, gives way to another of its set at random, and a turn's rolled for the next
    /// where they're turned at random.
    pub fn placed(&mut self, variants: &[String]) {
        let Some(kind) = self.kind.clone() else {
            return;
        };
        let first = variants.first().cloned().unwrap_or_else(|| kind.clone());
        self.recent.retain(|k| *k != first);
        self.recent.insert(0, first);
        self.recent.truncate(RECENT);
        let others: Vec<&String> = variants.iter().filter(|k| **k != kind).collect();
        if !others.is_empty() {
            let pick = (self.roll() * others.len() as f64) as usize;
            self.kind = Some(others[pick.min(others.len() - 1)].clone());
        }
        if self.random_turn {
            self.turn = self.rolled_turn();
        }
        self.resized();
    }
}
