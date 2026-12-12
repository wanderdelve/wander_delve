//! Changing a Land's ground with undo: each change is a stroke, the heights and water it changed
//! before and after, and a history keeps the strokes done and undone.
//!
//! Heights are by corner, quarter feet, and water by 64 ft square, as `Ground` keeps them. A
//! stroke is built as a tool works, a frame at a time, and kept whole when it ends, so undo takes
//! back the whole stroke.

use std::collections::BTreeMap;

use crate::grid::{CELLS, SMALL, Water};
use crate::land::Ground;

/// A corner, (gx, gz), from the Land's origin.
pub type Corner = (i64, i64);

/// A 64 ft square, (sx, sz), from the Land's origin.
pub type Square = (i64, i64);

/// The cells a 64 ft square is a side.
pub const SQUARE_CELLS: i64 = (CELLS / SMALL) as i64;

/// What a stroke changed: each corner's height and each square's water, before it and after it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stroke {
    heights: BTreeMap<Corner, (i32, i32)>,
    water: BTreeMap<Square, (Water, Water)>,
}

impl Stroke {
    /// Sets corner `at`'s height on `ground`, keeping what it was the first time the stroke
    /// changes it; false off the ground.
    pub fn set(&mut self, ground: &mut Ground, at: Corner, height: i32) -> bool {
        let Some(before) = ground.height(at.0, at.1) else {
            return false;
        };
        ground.set_height(at.0, at.1, height);
        self.heights.entry(at).or_insert((before, height)).1 = height;
        true
    }

    /// Sets square `at`'s water on `ground`, keeping what it was the first time the stroke
    /// changes it; false off the ground.
    pub fn set_water(&mut self, ground: &mut Ground, at: Square, water: Water) -> bool {
        let Some(before) = ground.water(at.0, at.1) else {
            return false;
        };
        ground.set_water(at.0, at.1, water);
        self.water.entry(at).or_insert((before, water)).1 = water;
        true
    }

    /// Whether it changed nothing: every corner and square it set is back as it was.
    pub fn is_empty(&self) -> bool {
        self.heights.values().all(|(before, after)| before == after)
            && self.water.values().all(|(before, after)| before == after)
    }

    /// Corner `at`'s height before it, quarter feet, if it set it.
    pub fn before(&self, at: Corner) -> Option<i32> {
        self.heights.get(&at).map(|h| h.0)
    }

    /// The corners it set, in order.
    pub fn corners(&self) -> impl Iterator<Item = Corner> + '_ {
        self.heights.keys().copied()
    }

    /// Puts each corner and square it set back as it was before; the corners changed, a square
    /// by its northwest corner.
    pub fn undo(&self, ground: &mut Ground) -> Vec<Corner> {
        self.put(ground, false)
    }

    /// Puts each corner and square it set as it left it; the corners changed.
    pub fn redo(&self, ground: &mut Ground) -> Vec<Corner> {
        self.put(ground, true)
    }

    fn put(&self, ground: &mut Ground, after: bool) -> Vec<Corner> {
        let pick = |pair: (i32, i32)| if after { pair.1 } else { pair.0 };
        let mut changed: Vec<Corner> = self
            .heights
            .iter()
            .filter(|(_, h)| h.0 != h.1)
            .map(|(&at, &h)| {
                ground.set_height(at.0, at.1, pick(h));
                at
            })
            .collect();
        for (&(sx, sz), &(before, now)) in self.water.iter().filter(|(_, w)| w.0 != w.1) {
            ground.set_water(sx, sz, if after { now } else { before });
            changed.push((sx * SQUARE_CELLS, sz * SQUARE_CELLS));
        }
        changed
    }
}

/// The strokes done, which undo takes back latest first, and those undone, which redo does again.
/// A new stroke clears what's undone.
#[derive(Debug, Clone, Default)]
pub struct History {
    done: Vec<Stroke>,
    undone: Vec<Stroke>,
}

impl History {
    /// Keeps stroke `stroke`, already made, as the latest done. One that changed nothing isn't kept.
    pub fn push(&mut self, stroke: Stroke) {
        if stroke.is_empty() {
            return;
        }
        self.done.push(stroke);
        self.undone.clear();
    }

    /// Takes back the latest stroke done: the corners it changed, or none when there's nothing to
    /// undo.
    pub fn undo(&mut self, ground: &mut Ground) -> Vec<Corner> {
        let Some(stroke) = self.done.pop() else {
            return Vec::new();
        };
        let changed = stroke.undo(ground);
        self.undone.push(stroke);
        changed
    }

    /// Does again the latest stroke undone: the corners it changed, or none when there's nothing
    /// to redo.
    pub fn redo(&mut self, ground: &mut Ground) -> Vec<Corner> {
        let Some(stroke) = self.undone.pop() else {
            return Vec::new();
        };
        let changed = stroke.redo(ground);
        self.done.push(stroke);
        changed
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Chunk;

    fn ground() -> Ground {
        let mut g = Ground::default();
        g.insert(0, 0, Chunk::flat(40));
        g.insert(1, 0, Chunk::flat(40));
        g
    }

    #[test]
    fn a_stroke_keeps_each_corners_first_height_and_its_last() {
        let mut g = ground();
        let mut s = Stroke::default();
        assert!(s.set(&mut g, (3, 4), 50));
        assert!(s.set(&mut g, (3, 4), 60));
        assert!(!s.set(&mut g, (-1, 0), 60), "off the ground");
        assert_eq!(g.height(3, 4), Some(60));
        assert_eq!(s.heights, BTreeMap::from([((3, 4), (40, 60))]));
    }

    #[test]
    fn undo_and_redo_take_back_and_do_again_whole_strokes_latest_first() {
        let mut g = ground();
        let mut h = History::default();
        let mut first = Stroke::default();
        first.set(&mut g, (1, 1), 80);
        first.set(&mut g, (2, 1), 80);
        h.push(first);
        let mut second = Stroke::default();
        second.set(&mut g, (1, 1), 120);
        h.push(second);

        assert_eq!(h.undo(&mut g), vec![(1, 1)]);
        assert_eq!((g.height(1, 1), g.height(2, 1)), (Some(80), Some(80)));
        assert_eq!(h.undo(&mut g), vec![(1, 1), (2, 1)]);
        assert_eq!((g.height(1, 1), g.height(2, 1)), (Some(40), Some(40)));
        assert!(!h.can_undo());
        assert!(h.undo(&mut g).is_empty());

        assert_eq!(h.redo(&mut g), vec![(1, 1), (2, 1)]);
        assert_eq!(g.height(1, 1), Some(80));
        assert!(h.can_redo());
    }

    #[test]
    fn a_new_stroke_clears_what_was_undone_and_one_changing_nothing_isnt_kept() {
        let mut g = ground();
        let mut h = History::default();
        let mut s = Stroke::default();
        s.set(&mut g, (1, 1), 80);
        h.push(s);
        h.undo(&mut g);

        let mut back = Stroke::default();
        back.set(&mut g, (5, 5), 90);
        back.set(&mut g, (5, 5), 40);
        assert!(back.is_empty());
        h.push(back);
        assert!(
            h.can_redo(),
            "a stroke that changed nothing leaves redo as it was"
        );

        let mut s = Stroke::default();
        s.set(&mut g, (5, 5), 90);
        h.push(s);
        assert!(!h.can_redo());
    }

    #[test]
    fn a_corner_on_a_chunks_edge_is_undone_in_each_chunk_its_in() {
        let mut g = ground();
        let mut h = History::default();
        let edge = (crate::grid::CELLS as i64, 7);
        let mut s = Stroke::default();
        s.set(&mut g, edge, 200);
        h.push(s);
        h.undo(&mut g);
        for (cx, i) in [(0, crate::grid::CELLS), (1, 0)] {
            let c = g.chunk(cx, 0).unwrap();
            assert_eq!(*c.heights.get(7 * crate::grid::CORNERS + i), 40, "chunk {cx}");
        }
    }

    #[test]
    fn a_stroke_undoes_and_redoes_the_water_it_changed_too() {
        let mut g = ground();
        let mut h = History::default();
        let mut s = Stroke::default();
        let lake = Water {
            kind: 2,
            level: 60,
            wet: 0b11,
        };
        assert!(s.set_water(&mut g, (9, 1), lake));
        assert!(!s.set_water(&mut g, (-1, 0), lake), "off the ground");
        assert_eq!(g.water(9, 1), Some(lake));
        h.push(s);
        assert_eq!(h.undo(&mut g), [(72, 8)], "the square's northwest corner");
        assert_eq!(g.water(9, 1), Some(Water::default()));
        h.redo(&mut g);
        assert_eq!(g.water(9, 1), Some(lake));

        let mut back = Stroke::default();
        back.set_water(&mut g, (9, 1), Water { kind: 3, ..lake });
        back.set_water(&mut g, (9, 1), lake);
        assert!(back.is_empty(), "set back as it was");
    }
}
