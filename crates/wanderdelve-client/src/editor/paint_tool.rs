//! The Paint tool as the editor's view runs it: the look it paints, or none to erase painting by
//! hand, and how strongly. Its brush's size is the view's. The painting is `wanderdelve_edit`'s.

use wanderdelve_edit::painting::Reach;

use super::dabs::Dabs;

/// The Paint tool.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintTool {
    /// The look painted, by name; None erases painting by hand.
    pub look: Option<String>,
    /// How much of the way each dab moves the ground, over 0 and at most 1.
    pub strength: f64,
    dabs: Dabs,
}

impl Default for PaintTool {
    fn default() -> PaintTool {
        PaintTool {
            look: Some("grass".into()),
            strength: 0.5,
            dabs: Dabs::default(),
        }
    }
}

impl PaintTool {
    /// Where the brush held over `at`, `radius` ft, paints, as `Dabs` says.
    pub fn dab(&mut self, at: [f64; 2], radius: f64) -> Option<Reach> {
        self.dabs.dab(at, radius).then(|| Reach::brush(at, radius))
    }

    /// The brush is let go.
    pub fn lift(&mut self) {
        self.dabs.lift();
    }

    /// The looks to pick from: `first`, the biome's under the cursor, then the rest of `all`.
    pub fn choices(first: &[String], all: &[String]) -> Vec<String> {
        let rest = all.iter().filter(|l| !first.contains(l));
        first.iter().chain(rest).cloned().collect()
    }
}
