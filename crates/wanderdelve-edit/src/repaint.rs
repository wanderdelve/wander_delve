//! Paint by hand near where a stroke changed the ground, as the old browser editor repainted it
//! (`v2/paintFeatures.js`'s `repaintTile`): a painted square is given back to its features where
//! ground moved over an area `REPAINT_CELLS` or more across, or its biomes or water changed within
//! `SHORE_CELLS`, where they change the shore. Smaller edits and painting by hand keep it.

use std::collections::{HashSet, VecDeque};

use wanderdelve_source::edit::{SQUARE_CELLS, Square, Stroke};
use wanderdelve_source::land::{Ground, SquarePaint};

use crate::Editing;

/// A cell whose corners all moved less than this, quarter feet, has the ground it had.
const MOVED: i32 = 4;
/// Ground moved over an area narrower than this, 72 ft, keeps its paint.
pub const REPAINT_CELLS: i64 = 9;
/// How far, in cells, a change of biome or water reaches the paint round it.
const SHORE_CELLS: i64 = 2;

impl Editing {
    /// Gives the squares painted by hand that the stroke being made changed the ground near back
    /// to their features, as part of it.
    pub(crate) fn repaint_changed(&mut self) {
        let Some(stroke) = self.stroke.as_mut() else {
            return;
        };
        let Some((from, to)) = stroke.reshaped() else {
            return;
        };
        // The squares a change there could reach.
        let square = |c: i64| c.div_euclid(SQUARE_CELLS);
        let (s0, s1) = (
            (square(from.0 - SHORE_CELLS), square(from.1 - SHORE_CELLS)),
            (square(to.0 + SHORE_CELLS), square(to.1 + SHORE_CELLS)),
        );
        let gone: Vec<Square> = self.terrain.read(|ground| {
            let mut near = Vec::new();
            for sz in s0.1..=s1.1 {
                for sx in s0.0..=s1.0 {
                    if ground.paint(sx, sz).is_some_and(|p| !p.is_none())
                        && changed_near(ground, stroke, (sx, sz))
                    {
                        near.push((sx, sz));
                    }
                }
            }
            near
        });
        if gone.is_empty() {
            return;
        }
        self.terrain.edit(|ground| {
            gone.iter()
                .filter(|&&at| stroke.set_paint(ground, at, SquarePaint::none()))
                .map(|&(sx, sz)| (sx * SQUARE_CELLS, sz * SQUARE_CELLS))
                .collect()
        });
    }
}

/// Whether `stroke` changed the ground near square `at` enough to repaint it.
fn changed_near(ground: &Ground, stroke: &Stroke, (sx, sz): Square) -> bool {
    let (x0, z0) = (sx * SQUARE_CELLS, sz * SQUARE_CELLS);
    let reach = || {
        (z0 - SHORE_CELLS..z0 + SQUARE_CELLS + SHORE_CELLS)
            .flat_map(move |z| (x0 - SHORE_CELLS..x0 + SQUARE_CELLS + SHORE_CELLS).map(move |x| (x, z)))
    };
    if reach().any(|cell| stroke.retextured(cell)) {
        return true;
    }
    let squares = |(x, z): (i64, i64)| (x.div_euclid(SQUARE_CELLS), z.div_euclid(SQUARE_CELLS));
    if reach().map(squares).any(|s| stroke.watered(s)) {
        return true;
    }
    let mut seen = HashSet::new();
    (z0..z0 + SQUARE_CELLS)
        .flat_map(|z| (x0..x0 + SQUARE_CELLS).map(move |x| (x, z)))
        .any(|cell| {
            !seen.contains(&cell) && moved(ground, stroke, cell) && wide(ground, stroke, cell, &mut seen)
        })
}

/// Whether cell `at` has a corner that moved.
fn moved(ground: &Ground, stroke: &Stroke, (x, z): (i64, i64)) -> bool {
    [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
        .into_iter()
        .any(|c| {
            let (Some(before), Some(now)) = (stroke.before(c), ground.height(c.0, c.1)) else {
                return false;
            };
            (now - before).abs() >= MOVED
        })
}

/// Whether the cells that moved joined to `start` spread `REPAINT_CELLS` or more across, marking
/// those it looks at `seen`. It stops looking as soon as they do.
fn wide(ground: &Ground, stroke: &Stroke, start: (i64, i64), seen: &mut HashSet<(i64, i64)>) -> bool {
    let mut queue = VecDeque::from([start]);
    seen.insert(start);
    let (mut lo, mut hi) = (start, start);
    while let Some((x, z)) = queue.pop_front() {
        lo = (lo.0.min(x), lo.1.min(z));
        hi = (hi.0.max(x), hi.1.max(z));
        if (hi.0 - lo.0).max(hi.1 - lo.1) + 1 >= REPAINT_CELLS {
            return true;
        }
        for next in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
            if !seen.contains(&next) && moved(ground, stroke, next) {
                seen.insert(next);
                queue.push_back(next);
            }
        }
    }
    false
}
