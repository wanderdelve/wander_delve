//! Changing a Land's ground with undo: each change is a stroke, the heights, terrain, seeds,
//! water, paint, placements, records and caves it changed before and after, and a history keeps the strokes done and undone.
//!
//! Heights are by corner, quarter feet, terrain by cell, and seeds and water by 64 ft square, as
//! `Ground` keeps them. A
//! stroke is built as a tool works, a frame at a time, and kept whole when it ends, so undo takes
//! back the whole stroke.

use std::collections::BTreeMap;

use crate::caves::{Cave, Caves};
use crate::grid::{CELLS, Flows, SMALL, Water};
use crate::land::{Ground, SquarePaint};
use crate::placements::{Placement, Placements};
use crate::records::Records;
use serde_json::{Map, Value};

/// A corner, (gx, gz), from the Land's origin.
pub type Corner = (i64, i64);

/// A 64 ft square, (sx, sz), from the Land's origin.
pub type Square = (i64, i64);

/// The cells a 64 ft square is a side.
pub const SQUARE_CELLS: i64 = (CELLS / SMALL) as i64;

/// The corners a side of a block of a stroke's heights.
const BLOCK: i64 = 32;
const BLOCK_CORNERS: usize = (BLOCK * BLOCK) as usize;

/// The heights or terrains a stroke set in a block of corners or cells, `BLOCK` a side, before it
/// and after it, dense, so a stroke over a whole Land stays small.
#[derive(Debug, Clone, PartialEq)]
struct Block<T> {
    before: Box<[T]>,
    after: Box<[T]>,
    set: [u64; BLOCK_CORNERS / 64],
}

impl<T: Copy + Default + PartialEq> Block<T> {
    fn new() -> Block<T> {
        Block {
            before: vec![T::default(); BLOCK_CORNERS].into(),
            after: vec![T::default(); BLOCK_CORNERS].into(),
            set: [0; BLOCK_CORNERS / 64],
        }
    }

    /// Keeps `before` the first time place `k` is set, and `after` each time.
    fn keep(&mut self, k: usize, before: T, after: T) {
        if !self.is_set(k) {
            self.set[k / 64] |= 1 << (k % 64);
            self.before[k] = before;
        }
        self.after[k] = after;
    }

    /// The places it set, each with its value before and after.
    fn pairs(&self, (bx, bz): (i64, i64)) -> impl Iterator<Item = (Corner, T, T)> + '_ {
        (0..BLOCK_CORNERS).filter(|&k| self.is_set(k)).map(move |k| {
            let at = (bx * BLOCK + k as i64 / BLOCK, bz * BLOCK + k as i64 % BLOCK);
            (at, self.before[k], self.after[k])
        })
    }

    fn is_set(&self, k: usize) -> bool {
        self.set[k / 64] & (1 << (k % 64)) != 0
    }
}

/// The block corner `at` is in, and where in it, column by column.
fn block_of(at: Corner) -> ((i64, i64), usize) {
    let (bx, bz) = (at.0.div_euclid(BLOCK), at.1.div_euclid(BLOCK));
    let k = (at.0 - bx * BLOCK) * BLOCK + (at.1 - bz * BLOCK);
    ((bx, bz), k as usize)
}

/// What a stroke changed: each corner's height, each cell's terrain, and each square's seed and
/// water, before it and after it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stroke {
    heights: BTreeMap<(i64, i64), Block<i32>>,
    terrain: BTreeMap<(i64, i64), Block<u16>>,
    seeds: BTreeMap<Square, (u16, u16)>,
    water: BTreeMap<Square, (Water, Water)>,
    /// How each square's water runs; None where it's still.
    flows: BTreeMap<Square, (Option<Flows>, Option<Flows>)>,
    paint: BTreeMap<Square, (SquarePaint, SquarePaint)>,
    /// Each 4096 ft chunk's placements it changed, before and after.
    placed: BTreeMap<(i32, i32), (Vec<Placement>, Vec<Placement>)>,
    /// The Land's records it changed, by kind and id, before and after; None where there was none.
    rows: BTreeMap<(String, String), Row>,
    /// The cave networks it changed, before and after; None where there was none.
    caves: BTreeMap<String, (Option<Cave>, Option<Cave>)>,
    /// The Land's settings, before and after, where it changed them.
    settings: Option<(Map<String, Value>, Map<String, Value>)>,
}

/// A record a stroke changed, before and after; None where there was none.
type Row = (Option<Map<String, Value>>, Option<Map<String, Value>>);

impl Stroke {
    /// Sets corner `at`'s height on `ground`, keeping what it was the first time the stroke
    /// changes it; false off the ground.
    pub fn set(&mut self, ground: &mut Ground, at: Corner, height: i32) -> bool {
        let Some(before) = ground.height(at.0, at.1) else {
            return false;
        };
        ground.set_height(at.0, at.1, height);
        let (key, k) = block_of(at);
        self.heights
            .entry(key)
            .or_insert_with(Block::new)
            .keep(k, before, height);
        true
    }

    /// Sets cell `at`'s terrain on `ground`, keeping what it was the first time the stroke changes
    /// it; false off the ground.
    pub fn set_terrain(&mut self, ground: &mut Ground, at: Corner, terrain: u16) -> bool {
        let Some(before) = ground.terrain(at.0, at.1) else {
            return false;
        };
        if before != terrain {
            ground.set_terrain(at.0, at.1, terrain);
        }
        let (key, k) = block_of(at);
        self.terrain
            .entry(key)
            .or_insert_with(Block::new)
            .keep(k, before, terrain);
        true
    }

    /// Paints square `at` with `seed` on `ground`, keeping what it was the first time the stroke
    /// changes it; false off the ground.
    pub fn set_seed(&mut self, ground: &mut Ground, at: Square, seed: u16) -> bool {
        let Some(before) = ground.seed(at.0, at.1) else {
            return false;
        };
        ground.set_seed(at.0, at.1, seed);
        self.seeds.entry(at).or_insert((before, seed)).1 = seed;
        true
    }

    /// Sets square `at`'s water on `ground`, keeping what it was the first time the stroke
    /// changes it; false off the ground. Cells it dries run no more.
    pub fn set_water(&mut self, ground: &mut Ground, at: Square, water: Water) -> bool {
        let Some(before) = ground.water(at.0, at.1) else {
            return false;
        };
        ground.set_water(at.0, at.1, water);
        self.water.entry(at).or_insert((before, water)).1 = water;
        if let Some(mut flows) = ground.flows(at.0, at.1) {
            for (k, flow) in flows.iter_mut().enumerate() {
                if water.kind == 0 || water.wet >> k & 1 == 0 {
                    *flow = 0;
                }
            }
            self.set_flows(ground, at, Some(flows));
        }
        true
    }

    /// Sets how square `at`'s water runs on `ground`, None for still, keeping what it was the first
    /// time the stroke changes it; false off the ground.
    pub fn set_flows(&mut self, ground: &mut Ground, at: Square, flows: Option<Flows>) -> bool {
        let before = ground.flows(at.0, at.1);
        if !ground.set_flows(at.0, at.1, flows) {
            return false;
        }
        self.flows.entry(at).or_insert((before, None)).1 = ground.flows(at.0, at.1);
        true
    }

    /// Sets square `at`'s paint on `ground`, keeping what it was the first time the stroke
    /// changes it; false off the ground.
    pub fn set_paint(&mut self, ground: &mut Ground, at: Square, paint: SquarePaint) -> bool {
        let Some(before) = ground.paint(at.0, at.1) else {
            return false;
        };
        ground.set_paint(at.0, at.1, &paint);
        let kept = self.paint.entry(at).or_insert_with(|| (before, paint.clone()));
        kept.1 = paint;
        true
    }

    /// Sets chunk `at`'s placements in `placements`, keeping what they were the first time the
    /// stroke changes them.
    pub fn set_placements(&mut self, placements: &mut Placements, at: (i32, i32), now: Vec<Placement>) {
        let before = placements.chunk(at.0, at.1).to_vec();
        *placements.chunk_mut(at.0, at.1) = now.clone();
        self.placed.entry(at).or_insert_with(|| (before, Vec::new())).1 = now;
    }

    /// Sets record `id` of kind `kind` in `records` to `now`, or takes it away with None, keeping
    /// what it was the first time the stroke changes it.
    pub fn set_row(
        &mut self,
        records: &mut Records,
        kind: &str,
        id: &str,
        now: Option<Map<String, Value>>,
    ) -> Result<(), crate::Error> {
        let before = records.get(kind, id).cloned();
        match &now {
            Some(r) => records.insert(kind, id, r.clone())?,
            None => drop(records.remove(kind, id)),
        }
        self.rows
            .entry((kind.to_string(), id.to_string()))
            .or_insert_with(|| (before, None))
            .1 = now;
        Ok(())
    }

    /// Puts cave network `net` in `caves` as `now`, or takes it away with None, keeping what it was
    /// the first time the stroke changes it.
    pub fn set_cave(&mut self, caves: &mut Caves, net: &str, now: Option<Cave>) -> Result<(), crate::Error> {
        let before = caves.get(net).cloned();
        match &now {
            Some(cave) => caves.insert(net, cave.clone())?,
            None => drop(caves.remove(net)),
        }
        self.caves
            .entry(net.to_string())
            .or_insert_with(|| (before, None))
            .1 = now;
        Ok(())
    }

    /// The slugs of the cave networks it changed.
    pub fn changed_caves(&self) -> impl Iterator<Item = &str> {
        self.caves
            .iter()
            .filter(|(_, (before, now))| before != now)
            .map(|(net, _)| net.as_str())
    }

    /// Puts each cave network it set back as it was before, or with `after` as it left it.
    pub fn put_caves(&self, caves: &mut Caves, after: bool) {
        for (net, (before, now)) in self.caves.iter().filter(|(_, c)| c.0 != c.1) {
            match if after { now } else { before } {
                Some(cave) => {
                    let _ = caves.insert(net, cave.clone());
                }
                None => drop(caves.remove(net)),
            }
        }
    }

    /// Sets the Land's settings `settings` to `now`, keeping what they were the first time the
    /// stroke changes them.
    pub fn set_settings(&mut self, settings: &mut Map<String, Value>, now: Map<String, Value>) {
        let before = std::mem::replace(settings, now.clone());
        self.settings.get_or_insert((before, Map::new())).1 = now;
    }

    /// Whether it changed the Land's settings.
    pub fn changed_settings(&self) -> bool {
        self.settings.as_ref().is_some_and(|(b, a)| b != a)
    }

    /// Puts the Land's settings back as they were before it, or with `after` as it left them.
    pub fn put_settings(&self, settings: &mut Map<String, Value>, after: bool) {
        if let Some((before, now)) = self.settings.as_ref().filter(|(b, a)| b != a) {
            *settings = if after { now } else { before }.clone();
        }
    }

    /// Whether it changed any records.
    pub fn rows(&self) -> bool {
        self.rows.values().any(|(b, a)| b != a)
    }

    /// The records it changed, by kind and id, with what they were before and after.
    pub fn changed_rows(&self) -> impl Iterator<Item = (&(String, String), &Row)> {
        self.rows.iter().filter(|(_, r)| r.0 != r.1)
    }

    /// Puts each record it set back as it was before, or with `after` as it left it.
    pub fn put_rows(&self, records: &mut Records, after: bool) {
        for ((kind, id), (before, now)) in self.changed_rows() {
            match if after { now } else { before } {
                Some(r) => {
                    let _ = records.insert(kind, id, r.clone());
                }
                None => drop(records.remove(kind, id)),
            }
        }
    }

    /// Whether it changed any placements.
    pub fn placed(&self) -> bool {
        self.placed.values().any(|(b, a)| b != a)
    }

    /// Puts each chunk's placements it set back as they were before, or with `after` as it left
    /// them; the corners of the tiles they're in.
    pub fn put_placed(&self, placements: &mut Placements, after: bool) -> Vec<Corner> {
        let tiles = crate::grid::CELLS as i64 / 64;
        let mut changed = Vec::new();
        for (&(cx, cz), (before, now)) in self.placed.iter().filter(|(_, p)| p.0 != p.1) {
            *placements.chunk_mut(cx, cz) = if after { now.clone() } else { before.clone() };
            for t in 0..tiles * tiles {
                let (tx, tz) = (
                    i64::from(cx) * tiles + t % tiles,
                    i64::from(cz) * tiles + t / tiles,
                );
                changed.push((tx * 64, tz * 64));
            }
        }
        changed
    }

    /// The squares whose paint it changed.
    pub fn painted(&self) -> impl Iterator<Item = Square> + '_ {
        self.paint.iter().filter(|(_, p)| p.0 != p.1).map(|(&at, _)| at)
    }

    /// Whether it changed cell `at`'s terrain.
    pub fn retextured(&self, at: Corner) -> bool {
        let (key, k) = block_of(at);
        self.terrain
            .get(&key)
            .is_some_and(|b| b.is_set(k) && b.before[k] != b.after[k])
    }

    /// Whether it changed square `at`'s water.
    pub fn watered(&self, at: Square) -> bool {
        self.water.get(&at).is_some_and(|w| w.0 != w.1)
    }

    /// The corners from and to which it changed anything but paint, which paint by hand might
    /// be left over from; None where it changed nothing else.
    pub fn reshaped(&self) -> Option<(Corner, Corner)> {
        let terrain = self
            .terrains()
            .filter(|(_, b, a)| b != a)
            .map(|((x, z), _, _)| ((x, z), (x + 1, z + 1)));
        let shaped = self.shaped();
        terrain
            .chain(shaped)
            .reduce(|(a0, a1), (b0, b1)| ((a0.0.min(b0.0), a0.1.min(b0.1)), (a1.0.max(b1.0), a1.1.max(b1.1))))
    }

    /// Whether it changed nothing: every corner and square it set is back as it was.
    pub fn is_empty(&self) -> bool {
        self.pairs().all(|(_, before, after)| before == after)
            && self.terrains().all(|(_, before, after)| before == after)
            && self.seeds.values().all(|(before, after)| before == after)
            && self.water.values().all(|(before, after)| before == after)
            && self.flows.values().all(|(before, after)| before == after)
            && self.paint.values().all(|(before, after)| before == after)
            && !self.placed()
            && !self.rows()
            && self.changed_caves().next().is_none()
            && !self.changed_settings()
    }

    /// The corners from and to which it changed heights or water, a square's water by its
    /// corners; None where it changed neither.
    pub fn shaped(&self) -> Option<(Corner, Corner)> {
        let heights = self.pairs().filter(|(_, b, a)| b != a).map(|(at, _, _)| (at, at));
        let water = self
            .water
            .iter()
            .filter(|(_, w)| w.0 != w.1)
            .map(|(&(sx, sz), _)| {
                let at = (sx * SQUARE_CELLS, sz * SQUARE_CELLS);
                (at, (at.0 + SQUARE_CELLS, at.1 + SQUARE_CELLS))
            });
        heights
            .chain(water)
            .reduce(|(a0, a1), (b0, b1)| ((a0.0.min(b0.0), a0.1.min(b0.1)), (a1.0.max(b1.0), a1.1.max(b1.1))))
    }

    /// Corner `at`'s height before it, quarter feet, if it set it.
    pub fn before(&self, at: Corner) -> Option<i32> {
        let (key, k) = block_of(at);
        self.heights
            .get(&key)
            .filter(|b| b.is_set(k))
            .map(|b| b.before[k])
    }

    /// The corners whose heights it changed, each with its height before and after, quarter feet.
    pub fn changed_heights(&self) -> impl Iterator<Item = (Corner, i32, i32)> + '_ {
        self.pairs().filter(|(_, before, after)| before != after)
    }

    /// The corners it set, a block at a time, each with its height before and after.
    fn pairs(&self) -> impl Iterator<Item = (Corner, i32, i32)> + '_ {
        self.heights.iter().flat_map(|(&key, block)| block.pairs(key))
    }

    /// The cells whose terrain it set, a block at a time, each with its terrain before and after.
    fn terrains(&self) -> impl Iterator<Item = (Corner, u16, u16)> + '_ {
        self.terrain.iter().flat_map(|(&key, block)| block.pairs(key))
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
        let mut changed: Vec<Corner> = self
            .pairs()
            .filter(|(_, before, now)| before != now)
            .map(|(at, before, now)| {
                ground.set_height(at.0, at.1, if after { now } else { before });
                at
            })
            .collect();
        for (at, before, now) in self.terrains().filter(|(_, before, now)| before != now) {
            ground.set_terrain(at.0, at.1, if after { now } else { before });
            changed.push(at);
        }
        for (&(sx, sz), &(before, now)) in self.seeds.iter().filter(|(_, s)| s.0 != s.1) {
            ground.set_seed(sx, sz, if after { now } else { before });
            changed.push((sx * SQUARE_CELLS, sz * SQUARE_CELLS));
        }
        for (&(sx, sz), &(before, now)) in self.water.iter().filter(|(_, w)| w.0 != w.1) {
            ground.set_water(sx, sz, if after { now } else { before });
            changed.push((sx * SQUARE_CELLS, sz * SQUARE_CELLS));
        }
        for (&(sx, sz), &(before, now)) in self.flows.iter().filter(|(_, f)| f.0 != f.1) {
            ground.set_flows(sx, sz, if after { now } else { before });
            changed.push((sx * SQUARE_CELLS, sz * SQUARE_CELLS));
        }
        for (&(sx, sz), (before, now)) in self.paint.iter().filter(|(_, p)| p.0 != p.1) {
            ground.set_paint(sx, sz, if after { now } else { before });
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
    pub fn undo(
        &mut self,
        ground: &mut Ground,
        placements: &mut Placements,
        records: &mut Records,
        caves: &mut Caves,
        settings: &mut Map<String, Value>,
    ) -> Vec<Corner> {
        let Some(stroke) = self.done.pop() else {
            return Vec::new();
        };
        let mut changed = stroke.undo(ground);
        changed.extend(stroke.put_placed(placements, false));
        stroke.put_rows(records, false);
        stroke.put_caves(caves, false);
        stroke.put_settings(settings, false);
        self.undone.push(stroke);
        changed
    }

    /// Does again the latest stroke undone: the corners it changed, or none when there's nothing
    /// to redo.
    pub fn redo(
        &mut self,
        ground: &mut Ground,
        placements: &mut Placements,
        records: &mut Records,
        caves: &mut Caves,
        settings: &mut Map<String, Value>,
    ) -> Vec<Corner> {
        let Some(stroke) = self.undone.pop() else {
            return Vec::new();
        };
        let mut changed = stroke.redo(ground);
        changed.extend(stroke.put_placed(placements, true));
        stroke.put_rows(records, true);
        stroke.put_caves(caves, true);
        stroke.put_settings(settings, true);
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
        assert_eq!(s.pairs().collect::<Vec<_>>(), [((3, 4), 40, 60)]);
        assert_eq!(s.before((3, 4)), Some(40));
        assert_eq!(s.before((3, 5)), None);
    }

    #[test]
    fn a_stroke_says_where_it_shaped_the_ground() {
        let mut g = ground();
        let mut s = Stroke::default();
        assert_eq!(s.shaped(), None);
        s.set_terrain(&mut g, (5, 5), 16);
        assert_eq!(s.shaped(), None, "terrain doesn't shape it");
        s.set(&mut g, (3, 9), 60);
        s.set(&mut g, (7, 2), 60);
        s.set(&mut g, (100, 100), 40);
        assert_eq!(
            s.shaped(),
            Some(((3, 2), (7, 9))),
            "a corner set as it was isn't counted"
        );
        s.set_water(
            &mut g,
            (2, 0),
            Water {
                kind: 2,
                level: 50,
                wet: 1,
            },
        );
        assert_eq!(s.shaped(), Some(((3, 0), (24, 9))));
    }

    #[test]
    fn a_stroke_takes_back_paint_and_says_where_it_painted_and_reshaped() {
        let mut g = ground();
        let mut s = Stroke::default();
        let mut painted = SquarePaint::none();
        painted.paint.looks[0] = 3;
        painted.blends.insert(0, [2; 16]);
        assert!(s.set_paint(&mut g, (70, 1), painted.clone()));
        assert!(!s.set_paint(&mut g, (-1, 1), painted.clone()), "off the ground");
        assert_eq!(s.painted().collect::<Vec<_>>(), [(70, 1)]);
        assert_eq!(s.reshaped(), None, "paint alone");
        s.set_terrain(&mut g, (30, 30), 16);
        s.set_water(
            &mut g,
            (2, 2),
            Water {
                kind: 1,
                wet: 1,
                level: 40,
            },
        );
        assert!(s.retextured((30, 30)) && !s.retextured((30, 31)));
        assert!(s.watered((2, 2)) && !s.watered((2, 3)));
        assert_eq!(s.reshaped(), Some(((16, 16), (31, 31))));
        assert!(!s.is_empty());
        s.undo(&mut g);
        assert_eq!(g.paint(70, 1), Some(SquarePaint::none()));
        s.redo(&mut g);
        assert_eq!(g.paint(70, 1), Some(painted));
    }

    #[test]
    fn a_history_takes_back_placements_with_the_rest() {
        let mut g = ground();
        let mut placements = Placements::default();
        let tree: Placement = serde_json::from_value(serde_json::json!({
            "kind": "stock-objects:oak", "at": [100.0, 200.0], "turn": 0.0, "scale": 1.0
        }))
        .unwrap();
        let mut s = Stroke::default();
        s.set_placements(&mut placements, (0, 0), vec![tree.clone()]);
        assert!(s.placed() && !s.is_empty());
        let mut h = History::default();
        h.push(s);
        let changed = h.undo(
            &mut g,
            &mut placements,
            &mut Records::default(),
            &mut Caves::default(),
            &mut Map::new(),
        );
        assert!(placements.is_empty());
        assert!(
            changed.contains(&(0, 0)) && changed.contains(&(448, 448)),
            "its chunk's tiles"
        );
        h.redo(
            &mut g,
            &mut placements,
            &mut Records::default(),
            &mut Caves::default(),
            &mut Map::new(),
        );
        assert_eq!(placements.chunk(0, 0), [tree]);
    }

    #[test]
    fn a_stroke_takes_back_terrain_and_seeds() {
        let mut g = ground();
        let mut s = Stroke::default();
        assert!(s.set_terrain(&mut g, (600, 7), 32));
        assert!(s.set_terrain(&mut g, (600, 7), 48));
        assert!(s.set_seed(&mut g, (70, 1), 16));
        assert!(!s.set_terrain(&mut g, (-1, 0), 16), "off the ground");
        assert!(!s.set_seed(&mut g, (-1, 0), 16), "off the ground");
        assert_eq!((g.terrain(600, 7), g.seed(70, 1)), (Some(48), Some(16)));
        assert!(!s.is_empty());
        assert_eq!(s.undo(&mut g), vec![(600, 7), (560, 8)]);
        assert_eq!(
            (g.terrain(600, 7), g.seed(70, 1)),
            (Some(0), Some(crate::land::UNPAINTED))
        );
        s.redo(&mut g);
        assert_eq!((g.terrain(600, 7), g.seed(70, 1)), (Some(48), Some(16)));
        let mut back = Stroke::default();
        back.set_terrain(&mut g, (600, 7), 48);
        back.set_seed(&mut g, (70, 1), 16);
        assert!(back.is_empty(), "set as they were");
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

        assert_eq!(
            h.undo(
                &mut g,
                &mut Placements::default(),
                &mut Records::default(),
                &mut Caves::default(),
                &mut Map::new()
            ),
            vec![(1, 1)]
        );
        assert_eq!((g.height(1, 1), g.height(2, 1)), (Some(80), Some(80)));
        assert_eq!(
            h.undo(
                &mut g,
                &mut Placements::default(),
                &mut Records::default(),
                &mut Caves::default(),
                &mut Map::new()
            ),
            vec![(1, 1), (2, 1)]
        );
        assert_eq!((g.height(1, 1), g.height(2, 1)), (Some(40), Some(40)));
        assert!(!h.can_undo());
        assert!(
            h.undo(
                &mut g,
                &mut Placements::default(),
                &mut Records::default(),
                &mut Caves::default(),
                &mut Map::new()
            )
            .is_empty()
        );

        assert_eq!(
            h.redo(
                &mut g,
                &mut Placements::default(),
                &mut Records::default(),
                &mut Caves::default(),
                &mut Map::new()
            ),
            vec![(1, 1), (2, 1)]
        );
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
        h.undo(
            &mut g,
            &mut Placements::default(),
            &mut Records::default(),
            &mut Caves::default(),
            &mut Map::new(),
        );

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
        h.undo(
            &mut g,
            &mut Placements::default(),
            &mut Records::default(),
            &mut Caves::default(),
            &mut Map::new(),
        );
        for (cx, i) in [(0, crate::grid::CELLS), (1, 0)] {
            let c = g.chunk(cx, 0).unwrap();
            assert_eq!(*c.heights.get(7 * crate::grid::CORNERS + i), 40, "chunk {cx}");
        }
    }

    #[test]
    fn a_stroke_over_many_blocks_undoes_every_corner_it_set() {
        let mut g = ground();
        let mut h = History::default();
        let mut s = Stroke::default();
        for gx in 20..700 {
            for gz in [0, 31, 32, 200] {
                s.set(&mut g, (gx, gz), 99);
            }
        }
        h.push(s);
        assert_eq!(
            h.undo(
                &mut g,
                &mut Placements::default(),
                &mut Records::default(),
                &mut Caves::default(),
                &mut Map::new()
            )
            .len(),
            680 * 4
        );
        assert!((20..700).all(|gx| g.height(gx, 32) == Some(40)));
        assert_eq!(
            h.redo(
                &mut g,
                &mut Placements::default(),
                &mut Records::default(),
                &mut Caves::default(),
                &mut Map::new()
            )
            .len(),
            680 * 4
        );
        assert_eq!(g.height(699, 200), Some(99));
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
        assert_eq!(
            h.undo(
                &mut g,
                &mut Placements::default(),
                &mut Records::default(),
                &mut Caves::default(),
                &mut Map::new()
            ),
            [(72, 8)],
            "the square's northwest corner"
        );
        assert_eq!(g.water(9, 1), Some(Water::default()));
        h.redo(
            &mut g,
            &mut Placements::default(),
            &mut Records::default(),
            &mut Caves::default(),
            &mut Map::new(),
        );
        assert_eq!(g.water(9, 1), Some(lake));

        let mut back = Stroke::default();
        back.set_water(&mut g, (9, 1), Water { kind: 3, ..lake });
        back.set_water(&mut g, (9, 1), lake);
        assert!(back.is_empty(), "set back as it was");
    }

    #[test]
    fn water_runs_till_its_cells_dry_and_undo_sets_it_running_again() {
        let mut g = ground();
        let river = Water {
            kind: 5,
            level: 60,
            wet: 0b11,
        };
        let mut runs = [0u16; 64];
        (runs[0], runs[1]) = (16 * 64 + 8, 8);
        let mut s = Stroke::default();
        s.set_water(&mut g, (9, 1), river);
        assert!(s.set_flows(&mut g, (9, 1), Some(runs)));
        assert!(!s.set_flows(&mut g, (-1, 0), Some(runs)), "off the ground");
        assert_eq!(g.flows(9, 1), Some(runs));

        let mut dry = Stroke::default();
        dry.set_water(&mut g, (9, 1), Water { wet: 0b10, ..river });
        let mut left = runs;
        left[0] = 0;
        assert_eq!(g.flows(9, 1), Some(left));
        dry.set_water(&mut g, (9, 1), Water::default());
        assert_eq!(g.flows(9, 1), None);
        dry.undo(&mut g);
        assert_eq!((g.water(9, 1), g.flows(9, 1)), (Some(river), Some(runs)));
        dry.redo(&mut g);
        assert_eq!(g.flows(9, 1), None);
        dry.undo(&mut g);

        let mut still = Stroke::default();
        assert!(
            still.set_flows(&mut g, (9, 1), Some([64; 64])),
            "a way with no speed"
        );
        assert_eq!(g.flows(9, 1), None);
        assert!(!still.is_empty());
        still.set_flows(&mut g, (9, 1), Some(runs));
        assert!(still.is_empty(), "set back as it was");
    }

    #[test]
    fn a_history_takes_back_caves_with_the_rest() {
        use crate::caves::Voxels;
        let cave = |tall| Cave {
            decals: Vec::new(),
            regions: Vec::new(),
            voxels: Voxels::empty([0; 3], [0; 3], [4, tall, 4]),
            objects: Vec::new(),
        };
        let (mut g, mut p, mut r) = (ground(), Placements::default(), Records::default());
        let (mut caves, mut h) = (Caves::default(), History::default());
        let mut dig = Stroke::default();
        dig.set_cave(&mut caves, "mine", Some(cave(4))).unwrap();
        dig.set_cave(&mut caves, "mine", Some(cave(8))).unwrap();
        assert_eq!(dig.changed_caves().collect::<Vec<_>>(), ["mine"]);
        h.push(dig);
        let mut fill = Stroke::default();
        fill.set_cave(&mut caves, "mine", None).unwrap();
        h.push(fill);
        assert!(caves.get("mine").is_none());
        h.undo(&mut g, &mut p, &mut r, &mut caves, &mut Map::new());
        assert_eq!(caves.get("mine"), Some(&cave(8)));
        h.undo(&mut g, &mut p, &mut r, &mut caves, &mut Map::new());
        assert!(caves.get("mine").is_none());
        h.redo(&mut g, &mut p, &mut r, &mut caves, &mut Map::new());
        assert_eq!(caves.get("mine"), Some(&cave(8)));
        let mut same = Stroke::default();
        same.set_cave(&mut caves, "mine", Some(cave(8))).unwrap();
        assert!(same.is_empty());
    }
}
