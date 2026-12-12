//! Objects copied, to paste elsewhere as many times as wanted: each where it stands from their
//! middle, those kept at a height of their own by how far over the ground at their middle they
//! were, so a copy pasted on other ground stands as high over it.

use wanderdelve_source::placements::Placement;

/// Objects copied, each `at` from their middle, and the ground's height there for those with a
/// height of their own.
#[derive(Clone, Debug, PartialEq)]
pub struct Copied {
    pub pieces: Vec<Placement>,
}

impl Copied {
    /// A copy of `picked`, where the ground's height at x, z is `ground`'s; None for nothing.
    pub fn of(picked: &[Placement], ground: impl Fn(f64, f64) -> Option<f64>) -> Option<Copied> {
        if picked.is_empty() {
            return None;
        }
        let n = picked.len() as f64;
        let sum = picked
            .iter()
            .fold([0.0, 0.0], |s, p| [s[0] + p.x(), s[1] + p.z()]);
        let middle = [sum[0] / n, sum[1] / n];
        let under = ground(middle[0], middle[1]).unwrap_or(0.0);
        let pieces = picked
            .iter()
            .map(|p| {
                let mut p = p.clone();
                let (dx, dz) = (p.x() - middle[0], p.z() - middle[1]);
                p.at = match p.y() {
                    Some(y) => vec![dx, y - under, dz],
                    None => vec![dx, dz],
                };
                p
            })
            .collect();
        Some(Copied { pieces })
    }

    /// The copies, their middle at `anchor`, turned `turn` degrees about it as a placement's
    /// turn turns, over ground `under` ft high there.
    pub fn at(&self, anchor: [f64; 2], turn: f64, under: f64) -> Vec<Placement> {
        let (c, s) = (turn.to_radians().cos(), turn.to_radians().sin());
        self.pieces
            .iter()
            .map(|p| {
                let mut p = p.clone();
                let (dx, dz) = (p.at[0], *p.at.last().expect("x and z"));
                let (x, z) = (anchor[0] + dx * c + dz * s, anchor[1] - dx * s + dz * c);
                p.at = match p.at.len() {
                    3 => vec![x, under + p.at[1], z],
                    _ => vec![x, z],
                };
                p.turn = (p.turn + turn).rem_euclid(360.0);
                p
            })
            .collect()
    }
}
