//! The ground as an operation would leave it, worked out before any of it's changed: the ground as
//! it is, with the heights and water the operation has set so far. The sea follows the ground
//! (`Draft::settle_sea`).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use wanderdelve_ground::{CELL_FT, face_height, splits_down};
use wanderdelve_source::edit::{Corner, SQUARE_CELLS, Square};
use wanderdelve_source::grid::{Flows, Water};
use wanderdelve_source::land::Ground;

use crate::erosion::sea_level;
use crate::ops::Changes;

/// A cell, (gx, gz), from the Land's origin.
pub type Cell = (i64, i64);

/// The kind of water that's sea.
pub const SEA: u8 = 1;

/// The square a cell's in, and its bit there.
pub fn square_of((gx, gz): Cell) -> (Square, u32) {
    let (sx, sz) = (gx.div_euclid(SQUARE_CELLS), gz.div_euclid(SQUARE_CELLS));
    let bit = gz.rem_euclid(SQUARE_CELLS) * SQUARE_CELLS + gx.rem_euclid(SQUARE_CELLS);
    ((sx, sz), bit as u32)
}

/// The cell at (x, z) in feet.
pub fn cell_at([x, z]: [f64; 2]) -> Cell {
    ((x / CELL_FT).floor() as i64, (z / CELL_FT).floor() as i64)
}

/// The middle of a cell, feet.
pub fn middle((gx, gz): Cell) -> [f64; 2] {
    [(gx as f64 + 0.5) * CELL_FT, (gz as f64 + 0.5) * CELL_FT]
}

/// The cells beside a cell, side to side.
pub fn beside((gx, gz): Cell) -> [Cell; 4] {
    [(gx - 1, gz), (gx + 1, gz), (gx, gz - 1), (gx, gz + 1)]
}

pub struct Draft<'a> {
    ground: &'a Ground,
    heights: HashMap<Corner, i32>,
    water: BTreeMap<Square, Water>,
    flows: BTreeMap<Square, Option<Flows>>,
}

impl<'a> Draft<'a> {
    pub fn new(ground: &'a Ground) -> Draft<'a> {
        Draft {
            ground,
            heights: HashMap::new(),
            water: BTreeMap::new(),
            flows: BTreeMap::new(),
        }
    }

    /// A corner's height, quarter feet, or None off the ground.
    pub fn height(&self, at: Corner) -> Option<i32> {
        match self.heights.get(&at) {
            Some(&h) => Some(h),
            None => self.ground.height(at.0, at.1),
        }
    }

    /// Sets a corner's height, quarter feet; nothing off the ground.
    pub fn set_height(&mut self, at: Corner, height: i32) {
        if self.ground.height(at.0, at.1).is_some() {
            self.heights.insert(at, height);
        }
    }

    /// A cell's corners' heights, quarter feet, northwest, northeast, southwest and southeast, or
    /// None off the ground.
    pub fn corners(&self, (gx, gz): Cell) -> Option<[i32; 4]> {
        Some([
            self.height((gx, gz))?,
            self.height((gx + 1, gz))?,
            self.height((gx, gz + 1))?,
            self.height((gx + 1, gz + 1))?,
        ])
    }

    /// A cell's lowest corner, quarter feet, or None off the ground.
    pub fn lowest(&self, cell: Cell) -> Option<i32> {
        self.corners(cell)?.into_iter().min()
    }

    /// The ground's height at (x, z) in feet, on its cell's face, or None off the ground.
    pub fn height_at(&self, at: [f64; 2]) -> Option<f64> {
        let cell = cell_at(at);
        let [nw, ne, sw, se] = self.corners(cell)?.map(|h| f64::from(h) / 4.0);
        let (u, v) = (at[0] / CELL_FT - cell.0 as f64, at[1] / CELL_FT - cell.1 as f64);
        Some(face_height(nw, ne, sw, se, u, v, splits_down(cell.0, cell.1)))
    }

    /// A square's water, dry off the ground.
    pub fn water(&self, at: Square) -> Water {
        match self.water.get(&at) {
            Some(&w) => w,
            None => self.ground.water(at.0, at.1).unwrap_or_default(),
        }
    }

    /// A cell's water, its level and kind, or None where it's dry.
    pub fn wet(&self, cell: Cell) -> Option<Water> {
        let (square, bit) = square_of(cell);
        let w = self.water(square);
        (w.kind > 0 && w.wet >> bit & 1 == 1).then_some(w)
    }

    /// Sets a square's water, one with none wet being dry. Cells it dries run no more.
    pub fn set_water(&mut self, at: Square, water: Water) {
        let water = if water.wet == 0 { Water::default() } else { water };
        self.water.insert(at, water);
        if let Some(mut flows) = self.flows(at) {
            for (k, flow) in flows.iter_mut().enumerate() {
                if water.wet >> k & 1 == 0 {
                    *flow = 0;
                }
            }
            self.set_flows(at, Some(flows));
        }
    }

    /// How a square's water runs, or None where it's still.
    pub fn flows(&self, at: Square) -> Option<Flows> {
        match self.flows.get(&at) {
            Some(&f) => f,
            None => self.ground.flows(at.0, at.1),
        }
    }

    /// Sets how a square's water runs, None for still.
    pub fn set_flows(&mut self, at: Square, flows: Option<Flows>) {
        let flows = flows.filter(|f| f.iter().any(|&c| c != 0));
        self.flows.insert(at, flows);
    }

    /// Brings the sea to the ground it sets: ground raised out of the sea dries, and ground lowered
    /// under the sea's level floods where the sea's beside it, running on over any dry ground under
    /// its level that it opens. A cell's under the sea where its corners are on the whole. The sea's
    /// all round the Land, and never spreads into a square with other water.
    pub fn settle_sea(&mut self) {
        let moved: Vec<Corner> = self
            .heights
            .iter()
            .filter(|&(&(gx, gz), &h)| self.ground.height(gx, gz) != Some(h))
            .map(|(&at, _)| at)
            .collect();
        let Some(&first) = moved.first() else { return };
        let (mut lo, mut hi) = (first, first);
        for &(gx, gz) in &moved {
            lo = (lo.0.min(gx), lo.1.min(gz));
            hi = (hi.0.max(gx), hi.1.max(gz));
        }
        let cells: HashSet<Cell> = moved
            .iter()
            .flat_map(|&(gx, gz)| [(gx - 1, gz - 1), (gx, gz - 1), (gx - 1, gz), (gx, gz)])
            .collect();
        let off = |d: &Draft, c: Cell| d.corners(c).is_none();
        // The level of the sea round it, or 0 past the Land's edge.
        let box_ft = [
            (lo.0 - SQUARE_CELLS) as f64 * CELL_FT,
            (lo.1 - SQUARE_CELLS) as f64 * CELL_FT,
            (hi.0 + SQUARE_CELLS) as f64 * CELL_FT,
            (hi.1 + SQUARE_CELLS) as f64 * CELL_FT,
        ];
        let Some(level) = sea_level(self.ground, box_ft).or_else(|| {
            cells
                .iter()
                .any(|&c| beside(c).into_iter().any(|n| off(self, n)))
                .then_some(0)
        }) else {
            return;
        };
        let sum = |all: [i32; 4]| all.iter().map(|&h| i64::from(h)).sum::<i64>();
        let line = 4 * i64::from(level);
        let before = |(gx, gz): Cell| {
            let h = |x: i64, z: i64| self.ground.height(x, z);
            Some(sum([
                h(gx, gz)?,
                h(gx + 1, gz)?,
                h(gx, gz + 1)?,
                h(gx + 1, gz + 1)?,
            ]))
        };
        let under = |d: &Draft, c: Cell| d.corners(c).is_some_and(|all| sum(all) < line);
        let mut dried: BTreeMap<Square, u64> = BTreeMap::new();
        let mut next = VecDeque::new();
        let sea = |d: &Draft, c: Cell| d.wet(c).is_some_and(|w| w.kind == SEA);
        let open = |d: &Draft, c: Cell| {
            under(d, c) && d.wet(c).is_none() && {
                let w = d.water(square_of(c).0);
                w.kind == 0 || w.kind == SEA
            }
        };
        for &c in &cells {
            let Some(was) = before(c) else { continue };
            if was < line && !under(self, c) && sea(self, c) {
                let (square, bit) = square_of(c);
                *dried.entry(square).or_default() |= 1 << bit;
            } else if self.corners(c).is_some_and(|all| sum(all) < was)
                && open(self, c)
                && beside(c).into_iter().any(|n| off(self, n) || sea(self, n))
            {
                next.push_back(c);
            }
        }
        let mut reached: HashSet<Cell> = next.iter().copied().collect();
        while let Some(c) = next.pop_front() {
            for n in beside(c) {
                if !reached.contains(&n) && open(self, n) {
                    reached.insert(n);
                    next.push_back(n);
                }
            }
        }
        for (square, bits) in dried {
            let was = self.water(square);
            self.set_water(
                square,
                Water {
                    wet: was.wet & !bits,
                    ..was
                },
            );
        }
        let mut flooded: BTreeMap<Square, u64> = BTreeMap::new();
        for c in reached {
            let (square, bit) = square_of(c);
            *flooded.entry(square).or_default() |= 1 << bit;
        }
        for (square, bits) in flooded {
            let was = self.water(square);
            let now = if was.kind == SEA {
                Water {
                    wet: was.wet | bits,
                    ..was
                }
            } else {
                Water {
                    kind: SEA,
                    level,
                    wet: bits,
                }
            };
            self.set_water(square, now);
        }
    }

    /// What it changes of the ground, its heights row by row.
    pub fn changes(self) -> Changes {
        let ground = self.ground;
        let mut heights: Vec<(Corner, i32)> = self
            .heights
            .into_iter()
            .filter(|&((gx, gz), h)| ground.height(gx, gz) != Some(h))
            .collect();
        heights.sort_unstable_by_key(|&((gx, gz), _)| (gz, gx));
        Changes {
            heights,
            water: self
                .water
                .into_iter()
                .filter(|&((sx, sz), w)| ground.water(sx, sz).is_some_and(|was| was != w))
                .collect(),
            flows: self
                .flows
                .into_iter()
                .filter(|&((sx, sz), f)| ground.flows(sx, sz) != f)
                .collect(),
        }
    }
}
