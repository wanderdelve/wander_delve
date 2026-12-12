//! Where a brush held down and dragged paints: once where it's pressed, then each time it's moved
//! a third of its radius, for any tool that paints in dabs.

/// A brush's dabs while it's held.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dabs {
    /// Where it last dabbed while it's held.
    last: Option<[f64; 2]>,
}

impl Dabs {
    /// Whether the brush held over `at`, `radius` ft, dabs there.
    pub fn dab(&mut self, at: [f64; 2], radius: f64) -> bool {
        let moved = self
            .last
            .is_none_or(|l| (l[0] - at[0]).hypot(l[1] - at[1]) >= radius / 3.0);
        if moved {
            self.last = Some(at);
        }
        moved
    }

    /// The brush is let go.
    pub fn lift(&mut self) {
        self.last = None;
    }
}
