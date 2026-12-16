//! The shortest way from one place to another on foot or swimming, after the old editor's path tool
//! (`create/walk.js`): an A* search over the ground's 8 ft cells, no longer than a most it's given.
//!
//! A step's to one of the 8 cells round a cell. It's walked onto a cell whose face is no steeper
//! than the walkable slope, whichever way it's crossed, climbing or dropping no more than such a
//! face would across a cell. It's swum where both cells' water is deeper than `SWIM_FT`: swimmers
//! are at its surface, so getting out wants a bank near its level, and they can swim down a falls
//! but not up one. Off the ground is open sea. Slabs, structures and caves aren't looked at.
//!
//! It's searched some cells at a time, so a window can go on drawing, and spreads from the start
//! leaning toward the end. It gives up past `MOST_TILES`.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use serde::Serialize;
use wanderdelve_ground::{CELL_FT, TILE_CELLS};

use crate::Editing;
use crate::terrain::Terrain;

/// Water deeper than this is swum in, ft.
pub(crate) const SWIM_FT: f64 = 4.0;
/// As steep as a character walks, degrees.
pub(crate) const WALK_DEG: f64 = 50.0;
/// How steeply running water falls at least, ft a foot, to be too steep to swim up.
const FALLS_STEEP: f64 = 1.0 / 8.0;
/// The most tiles it reaches before it gives up.
pub const MOST_TILES: usize = 8000;
/// The longest way looked for when it isn't said, ft: 2 miles.
pub const MOST_FT: f64 = 2.0 * 5280.0;

const CELLS: usize = TILE_CELLS * TILE_CELLS;
/// Distances are kept in half feet: a cell straight, and one across its corners.
const STRAIGHT: u32 = 16;
const ACROSS: u32 = 23;
const STEPS: [(i64, i64, u32); 8] = [
    (1, 0, STRAIGHT),
    (-1, 0, STRAIGHT),
    (0, 1, STRAIGHT),
    (0, -1, STRAIGHT),
    (1, 1, ACROSS),
    (-1, -1, ACROSS),
    (1, -1, ACROSS),
    (-1, 1, ACROSS),
];
/// The way into the cell it starts in, which no step leads to.
const START: u8 = 8;

/// A cell as the search keeps it.
#[derive(Clone, Copy)]
struct Cell {
    /// Its ground's height, or its water's surface where it's swum in, ft.
    height: f32,
    deep: bool,
    steep: bool,
    /// How far it is from the start, half feet.
    far: u32,
    /// Which of STEPS came into it.
    way: u8,
    done: bool,
}

/// Open sea.
const SEA: Cell = Cell {
    height: 0.0,
    deep: true,
    steep: false,
    far: u32::MAX,
    way: START,
    done: false,
};

/// How a search stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Search {
    Searching,
    Found,
    /// There's no way as short as it was asked for.
    None,
    /// It reached too much ground, and gave up.
    TooFar,
}

/// A place the way turns, or starts or stops swimming.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Turn {
    /// [x, z] ft.
    pub at: [f64; 2],
    pub swum: bool,
}

/// The way found.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Way {
    pub points: Vec<Turn>,
    pub ft: f64,
    /// How much of it is swum, ft.
    pub swum: f64,
}

/// A cell reached: its place in cells from the Land's origin, how far it is on foot, ft, and
/// whether it's swum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reached {
    pub cell: [i64; 2],
    pub ft: f64,
    pub swum: bool,
}

/// A search from one place to another.
pub struct WalkSearch {
    most: u32,
    start: [i64; 2],
    end: [i64; 2],
    tiles: HashMap<(i64, i64), Box<[Cell]>>,
    /// The cells to look at, nearest first: how long a way through each would be at least, then
    /// the cell.
    open: BinaryHeap<Reverse<(u32, i64, i64)>>,
    pub state: Search,
    /// How many cells it's reached.
    pub reached: usize,
    /// The way, once it's found.
    pub way: Option<Way>,
}

fn half(ft: f64) -> u32 {
    (ft * 2.0).round().clamp(0.0, f64::from(u32::MAX / 4)) as u32
}

impl WalkSearch {
    /// A search from `from` to `to`, [x, z] ft, for a way of `most` ft at most.
    pub fn new(from: [f64; 2], to: [f64; 2], most: f64) -> WalkSearch {
        let cell = |p: [f64; 2]| p.map(|v| (v / CELL_FT).floor() as i64);
        let mut search = WalkSearch {
            most: half(most),
            start: cell(from),
            end: cell(to),
            tiles: HashMap::new(),
            open: BinaryHeap::new(),
            state: Search::Searching,
            reached: 0,
            way: None,
        };
        let [i, j] = search.start;
        search.open.push(Reverse((search.left(i, j), i, j)));
        search
    }

    /// How far cell (i, j) is from the end at least, half feet.
    fn left(&self, i: i64, j: i64) -> u32 {
        let (di, dj) = (i.abs_diff(self.end[0]) as u32, j.abs_diff(self.end[1]) as u32);
        STRAIGHT * di.max(dj) + (ACROSS - STRAIGHT) * di.min(dj)
    }

    /// Cell (i, j), its tile read from `terrain` the first time.
    fn cell(&mut self, terrain: &Terrain, i: i64, j: i64) -> &mut Cell {
        let n = TILE_CELLS as i64;
        let key = (i.div_euclid(n), j.div_euclid(n));
        let tile = self.tiles.entry(key).or_insert_with(|| read_tile(terrain, key));
        &mut tile[(j.rem_euclid(n) * n + i.rem_euclid(n)) as usize]
    }

    /// Searches `count` cells more at most, calling `reach` for each it reaches, and says how it
    /// stands.
    pub fn step(&mut self, terrain: &Terrain, count: usize, mut reach: impl FnMut(Reached)) -> Search {
        if self.state != Search::Searching {
            return self.state;
        }
        let steepest = WALK_DEG.to_radians().tan();
        let most_step = (CELL_FT * steepest) as f32;
        let [i, j] = self.start;
        if self.reached == 0 {
            self.cell(terrain, i, j).far = 0;
        }
        for _ in 0..count {
            let Some(Reverse((_, i, j))) = self.open.pop() else {
                self.state = Search::None;
                return self.state;
            };
            let here = self.cell(terrain, i, j);
            if here.done {
                continue;
            }
            here.done = true;
            let here = *here;
            self.reached += 1;
            reach(Reached {
                cell: [i, j],
                ft: f64::from(here.far) / 2.0,
                swum: here.deep,
            });
            if [i, j] == self.end {
                self.way = Some(self.trace(terrain));
                self.state = Search::Found;
                return self.state;
            }
            for (way, (di, dj, cost)) in STEPS.into_iter().enumerate() {
                let (to, guess) = (here.far + cost, self.left(i + di, j + dj));
                let most = self.most;
                let next = self.cell(terrain, i + di, j + dj);
                let climb = next.height - here.height;
                let goes = if here.deep && next.deep {
                    f64::from(climb) <= f64::from(cost) / 2.0 * FALLS_STEEP
                } else {
                    !next.steep && climb.abs() <= most_step
                };
                if next.done || !goes || to >= next.far || to + guess > most {
                    continue;
                }
                next.far = to;
                next.way = way as u8;
                self.open.push(Reverse((to + guess, i + di, j + dj)));
            }
            if self.tiles.len() > MOST_TILES {
                self.state = Search::TooFar;
                return self.state;
            }
        }
        self.state
    }

    /// The way from the start to the end, once the end's reached.
    fn trace(&mut self, terrain: &Terrain) -> Way {
        let [mut i, mut j] = self.end;
        let ft = f64::from(self.cell(terrain, i, j).far) / 2.0;
        let mut cells = Vec::new();
        loop {
            let c = *self.cell(terrain, i, j);
            cells.push((i, j, c.deep, c.way));
            if c.way == START {
                break;
            }
            let (di, dj, _) = STEPS[c.way as usize];
            (i, j) = (i - di, j - dj);
        }
        cells.reverse();
        let swum = cells
            .windows(2)
            .filter(|w| w[0].2 && w[1].2)
            .map(|w| STEPS[w[1].3 as usize].2)
            .sum::<u32>();
        let last = cells.len() - 1;
        let points = cells
            .iter()
            .enumerate()
            .filter(|&(k, c)| {
                k == 0 || k == last || c.3 != cells[k + 1].3 || c.2 != cells[k - 1].2 || c.2 != cells[k + 1].2
            })
            .map(|(_, &(i, j, swum, _))| Turn {
                at: [i, j].map(|v| (v as f64 + 0.5) * CELL_FT),
                swum,
            })
            .collect();
        Way {
            points,
            ft,
            swum: f64::from(swum) / 2.0,
        }
    }
}

/// Tile `key`'s cells, or open sea off the ground.
fn read_tile(terrain: &Terrain, (tx, tz): (i64, i64)) -> Box<[Cell]> {
    let Some(heights) = terrain.tile_heights(tx, tz) else {
        return vec![SEA; CELLS].into();
    };
    let water = terrain.tile_water(tx, tz);
    let steepest = WALK_DEG.to_radians().tan();
    (0..CELLS)
        .map(|k| {
            let corner = k / TILE_CELLS * (TILE_CELLS + 1) + k % TILE_CELLS;
            let [nw, ne, sw, se] =
                [0, 1, TILE_CELLS + 1, TILE_CELLS + 2].map(|d| f64::from(heights[corner + d]));
            let ground = (nw + ne + sw + se) / 4.0;
            let level = water.as_ref().map_or(f64::NAN, |(level, _)| f64::from(level[k]));
            let deep = level - ground > SWIM_FT;
            let slope = (ne + se - nw - sw).hypot(sw + se - nw - ne) / (2.0 * CELL_FT);
            Cell {
                height: if deep { level } else { ground } as f32,
                deep,
                steep: !deep && slope > steepest,
                ..SEA
            }
        })
        .collect()
}

impl Editing {
    /// The shortest way on foot or swimming from `from` to `to`, [x, z] ft, no longer than `most`
    /// ft: how the search ended, and the way when there is one.
    pub fn walk(&self, from: [f64; 2], to: [f64; 2], most: f64) -> Result<(Search, Option<Way>), String> {
        if !(most > 0.0 && most.is_finite()) {
            return Err("give a most over 0 ft".into());
        }
        for [x, z] in [from, to] {
            if self.terrain.height_at(x, z).is_none() {
                return Err(format!("there's no ground at {x},{z}"));
            }
        }
        let mut search = WalkSearch::new(from, to, most);
        while search.step(&self.terrain, 100_000, |_| {}) == Search::Searching {}
        Ok((search.state, search.way))
    }
}

#[cfg(test)]
#[path = "walking_tests.rs"]
mod tests;
