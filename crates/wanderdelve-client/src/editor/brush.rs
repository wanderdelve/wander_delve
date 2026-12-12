//! The ground brushes as the editor's view runs them: which tool, its size in feet and its
//! strength, each frame's dab while the button's held, and a ramp's two clicks. The operations
//! are `wanderdelve_edit::brushes`'.

use wanderdelve_edit::brushes::{MOST_FT, Op};
use wanderdelve_ground::CELL_FT;

/// A ground tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Raise,
    Lower,
    Smooth,
    Flatten,
    Ramp,
}

impl Tool {
    pub const ALL: [Tool; 5] = [Tool::Raise, Tool::Lower, Tool::Smooth, Tool::Flatten, Tool::Ramp];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Raise => "Raise",
            Tool::Lower => "Lower",
            Tool::Smooth => "Smooth",
            Tool::Flatten => "Flatten",
            Tool::Ramp => "Ramp",
        }
    }

    /// What it does, said where it's chosen.
    pub fn tip(self) -> &'static str {
        match self {
            Tool::Raise => "Hold the left button to raise the ground in a soft dome",
            Tool::Lower => "Hold the left button to lower the ground in a soft bowl",
            Tool::Smooth => "Hold the left button to even out bumps",
            Tool::Flatten => "Hold the left button to flatten to the height where you started",
            Tool::Ramp => "Click where a ramp starts, then where it ends: it's as wide as the brush",
        }
    }
}

/// The brush: its tool, radius in feet and strength, 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Brush {
    pub tool: Tool,
    pub radius: f64,
    pub strength: f64,
    /// The height a flattening stroke flattens to: where it started.
    pub flat_to: Option<f64>,
    /// Where a ramp starts, once clicked: x, y, z in feet.
    pub ramp_from: Option<[f64; 3]>,
}

impl Default for Brush {
    fn default() -> Brush {
        Brush {
            tool: Tool::Raise,
            radius: 64.0,
            strength: 0.5,
            flat_to: None,
            ramp_from: None,
        }
    }
}

/// The radii the brush's size offers when the screen shows ground `across` feet wide where it
/// is: across about a thirtieth of the screen to about a third, never under 3 cells across, and
/// a mile at most.
pub fn radii(across: f64) -> (f64, f64) {
    let least = (across / 60.0).clamp(1.5 * CELL_FT, MOST_FT / 2.0);
    (least, (across / 6.0).max(least * 2.0).min(MOST_FT))
}

/// How fast raise and lower move the brush's middle, feet a second for each foot of radius at
/// full strength.
const RAISE_PER_FT: f64 = 1.0;
/// How much of the way to the average smoothing moves the ground each second at full strength.
const SMOOTH_PER_S: f64 = 6.0;

impl Brush {
    /// Picks tool `tool`, forgetting a ramp half made.
    pub fn pick(&mut self, tool: Tool) {
        self.tool = tool;
        self.ramp_from = None;
    }

    /// Starts a stroke at `at` (x, y, z in feet).
    pub fn start(&mut self, at: [f64; 3]) {
        self.flat_to = Some(at[1]);
    }

    /// What the brush does over `dt` seconds held at `at`, or None for the ramp, which clicks.
    pub fn dab(&self, at: [f64; 3], dt: f64) -> Option<Op> {
        let (at, radius) = ([at[0], at[2]], self.radius.clamp(1.5 * CELL_FT, MOST_FT));
        let height = self.strength * radius * RAISE_PER_FT * dt;
        match self.tool {
            Tool::Raise => Some(Op::Raise { at, radius, height }),
            Tool::Lower => Some(Op::Lower { at, radius, height }),
            Tool::Smooth => Some(Op::Smooth {
                at,
                radius,
                share: (self.strength * SMOOTH_PER_S * dt).min(1.0),
            }),
            Tool::Flatten => self.flat_to.map(|to| Op::Flatten { at, radius, to }),
            Tool::Ramp => None,
        }
    }

    /// A click at `at` with the ramp: the first marks its start, the second gives the ramp from
    /// there, as wide as the brush's radius, so with its fading sides it's the brush across.
    pub fn click(&mut self, at: [f64; 3]) -> Option<Op> {
        if self.tool != Tool::Ramp {
            return None;
        }
        let Some(from) = self.ramp_from.take() else {
            self.ramp_from = Some(at);
            return None;
        };
        Some(Op::Ramp {
            from: [from[0], from[2]],
            to: [at[0], at[2]],
            width: self.radius,
            from_height: Some(from[1]),
            to_height: Some(at[1]),
        })
    }
}
