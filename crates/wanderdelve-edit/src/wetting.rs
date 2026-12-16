//! Water set at a level inside an area, as the old browser editor's `waterOps.js` sets it: the
//! cells inside whose lowest corner is under the level, joined side to side to where it starts, go
//! wet, and any other water inside but the sea dries. Rivers, pools and lakes held inside an outline
//! all set their water through here. Water never moves the ground.
//!
//! A 64 ft square has one level and one kind of water, so water that would share a square with the
//! sea, or with other water outside the area, is refused, or gives way to it (`Wetting::yields`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use wanderdelve_ground::CELL_FT;
use wanderdelve_source::edit::{SQUARE_CELLS, Square};
use wanderdelve_source::grid::Water;

use crate::draft::{Cell, Draft, SEA, beside, cell_at, middle, square_of};
use crate::water_flow;

pub type Point = [f64; 2];

/// What the kinds of water are called, by number.
pub const KINDS: [&str; 6] = ["none", "sea", "lake", "pond", "swamp", "river"];

/// The most cells the box round an area may hold: four miles square.
const MOST_CELLS: i64 = 7_000_000;

/// Where water can be.
#[derive(Clone, Debug)]
pub enum Area<'a> {
    /// Inside an outline.
    Ring(&'a [Point]),
    /// Within so many feet of a line.
    Line(&'a [Point], f64),
    /// Within so many feet of a point.
    Circle(Point, f64),
}

impl Area<'_> {
    /// Why it's no area, if it isn't.
    pub fn check(&self) -> Result<(), String> {
        let (points, least, what) = match self {
            Area::Ring(p) => (*p, 3, "an outline needs 3 points or more"),
            Area::Line(p, _) => (*p, 2, "a line needs 2 points or more"),
            Area::Circle(p, _) => (std::slice::from_ref(p), 1, ""),
        };
        if points.len() < least {
            return Err(what.into());
        }
        if points.iter().flatten().any(|v| !v.is_finite()) {
            return Err("every point needs an x and a z, in feet".into());
        }
        if let Area::Line(_, r) | Area::Circle(_, r) = self
            && !(*r > 0.0 && r.is_finite())
        {
            return Err("give a radius over 0 ft".into());
        }
        let (lo, hi) = self.bounds();
        if (hi.0 - lo.0 + 1).saturating_mul(hi.1 - lo.1 + 1) > MOST_CELLS {
            return Err("that's too big to do at once: do it in stretches".into());
        }
        Ok(())
    }

    /// The first and last cells of the box round it.
    pub fn bounds(&self) -> (Cell, Cell) {
        let (points, by) = match self {
            Area::Ring(p) => (*p, 0.0),
            Area::Line(p, r) => (*p, *r),
            Area::Circle(p, r) => (std::slice::from_ref(p), *r),
        };
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in points {
            for d in 0..2 {
                lo[d] = lo[d].min(p[d] - by);
                hi[d] = hi[d].max(p[d] + by);
            }
        }
        (cell_at(lo), cell_at(hi))
    }

    /// The cells whose middles are in it.
    pub fn cells(&self) -> Mask {
        let (lo, hi) = self.bounds();
        let mut out = Mask::new(lo, hi);
        match self {
            Area::Ring(points) => {
                // A row at a time, between where its edges cross the row.
                for j in 0..out.h {
                    let z = middle((0, lo.1 + j))[1];
                    let mut crossings: Vec<f64> = (0..points.len())
                        .map(|k| (points[k], points[(k + 1) % points.len()]))
                        .filter(|(a, b)| (a[1] > z) != (b[1] > z))
                        .map(|(a, b)| a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                        .collect();
                    crossings.sort_by(f64::total_cmp);
                    for pair in crossings.as_chunks::<2>().0 {
                        let first = (pair[0] / CELL_FT - 0.5).ceil() as i64;
                        let last = (pair[1] / CELL_FT - 0.5).ceil() as i64 - 1;
                        for gx in first..=last {
                            out.set((gx, lo.1 + j));
                        }
                    }
                }
            }
            Area::Line(points, reach) => {
                for w in points.windows(2) {
                    let (from, to) = Area::Line(w, *reach).bounds();
                    for gz in from.1..=to.1 {
                        for gx in from.0..=to.0 {
                            if distance(w[0], w[1], middle((gx, gz))) <= *reach {
                                out.set((gx, gz));
                            }
                        }
                    }
                }
            }
            Area::Circle(at, radius) => {
                for gz in lo.1..=hi.1 {
                    for gx in lo.0..=hi.0 {
                        let m = middle((gx, gz));
                        if (m[0] - at[0]).hypot(m[1] - at[1]) <= *radius {
                            out.set((gx, gz));
                        }
                    }
                }
            }
        }
        out
    }
}

/// The area inside an outline or within so many feet of a point, whichever's given.
pub fn given<'a>(
    points: Option<&'a [Point]>,
    at: Option<Point>,
    radius: Option<f64>,
) -> Result<Area<'a>, String> {
    let area = match (points, at, radius) {
        (Some(points), None, None) => Area::Ring(points),
        (None, Some(at), Some(radius)) => Area::Circle(at, radius),
        _ => return Err("give points going round the area, or at and a radius".into()),
    };
    area.check()?;
    Ok(area)
}

/// The point of the segment from `a` to `b` nearest `p`.
pub fn nearest_on(a: Point, b: Point, p: Point) -> Point {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dz * dz;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [a[0] + t * dx, a[1] + t * dz]
}

/// How far `p` is from the segment from `a` to `b`.
pub fn distance(a: Point, b: Point, p: Point) -> f64 {
    let n = nearest_on(a, b, p);
    (n[0] - p[0]).hypot(n[1] - p[1])
}

/// Some of the cells of a box.
#[derive(Clone, Debug)]
pub struct Mask {
    pub lo: Cell,
    pub w: i64,
    pub h: i64,
    on: Vec<bool>,
}

impl Mask {
    fn new(lo: Cell, hi: Cell) -> Mask {
        let (w, h) = (hi.0 - lo.0 + 1, hi.1 - lo.1 + 1);
        Mask {
            lo,
            w,
            h,
            on: vec![false; (w * h) as usize],
        }
    }

    fn place(&self, (gx, gz): Cell) -> Option<usize> {
        let (i, j) = (gx - self.lo.0, gz - self.lo.1);
        (i >= 0 && j >= 0 && i < self.w && j < self.h).then(|| (j * self.w + i) as usize)
    }

    pub fn has(&self, cell: Cell) -> bool {
        self.place(cell).is_some_and(|k| self.on[k])
    }

    fn set(&mut self, cell: Cell) {
        if let Some(k) = self.place(cell) {
            self.on[k] = true;
        }
    }

    fn clear(&mut self, cell: Cell) {
        if let Some(k) = self.place(cell) {
            self.on[k] = false;
        }
    }

    /// The cells it has, row by row.
    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        (0..self.on.len())
            .filter(|&k| self.on[k])
            .map(|k| (self.lo.0 + k as i64 % self.w, self.lo.1 + k as i64 / self.w))
    }

    pub fn count(&self) -> usize {
        self.on.iter().filter(|&&on| on).count()
    }
}

/// The cells of a 64 ft square.
fn square_cells((sx, sz): Square) -> impl Iterator<Item = Cell> {
    let n = SQUARE_CELLS;
    (0..n * n).map(move |k| (sx * n + k % n, sz * n + k / n))
}

/// Water to set.
pub struct Wetting<'a> {
    pub area: Area<'a>,
    /// Its surface, quarter feet, or None to dry the water inside.
    pub level: Option<i32>,
    /// Its kind's number.
    pub kind: u8,
    /// Where it floods from; the lowest ground inside without it.
    pub at: Option<Point>,
    /// Lines drawn downstream along it, which it runs along at `speed` ft/s in the middle; none for
    /// still water.
    pub arrows: &'a [Vec<Point>],
    pub speed: f64,
    /// Leaves the water inside it doesn't wet as it is, in place of drying it.
    pub keep: bool,
    /// Stops at the edges of squares with the sea or other water in them, in place of being
    /// refused.
    pub yields: bool,
}

/// How still water measures up, feet.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Measured {
    /// The cells it wets, and their area in square feet.
    pub cells: usize,
    pub area: f64,
    pub deepest: f64,
    pub average: f64,
    /// The lowest and highest of the cells inside, each at its lowest corner.
    pub lowest: Option<f64>,
    pub highest: Option<f64>,
    /// The lowest of those along the area's edge: the most it fills to without the edge standing in
    /// for a shore.
    pub rim: Option<f64>,
}

/// What a wetting would do: the cells it's kept to, and those it wets.
pub struct Planned {
    pub within: Mask,
    pub wet: Mask,
}

impl Wetting<'_> {
    /// The cells it would wet on `draft`, or why it can't.
    pub fn plan(&self, draft: &Draft) -> Result<Planned, String> {
        self.area.check()?;
        let mut within = self.area.cells();
        for cell in within.clone().cells() {
            if draft.corners(cell).is_none() {
                within.clear(cell);
            }
        }
        if self.yields {
            self.give_way(draft, &mut within);
        }
        let mut wet = Mask::new(
            within.lo,
            (within.lo.0 + within.w - 1, within.lo.1 + within.h - 1),
        );
        if let Some(level) = self.level {
            self.flood(draft, &within, level, &mut wet)?;
            self.refuse_mixing(draft, if self.keep { &wet } else { &within }, &wet, level)?;
        }
        Ok(Planned { within, wet })
    }

    /// How it measures up before it's set.
    pub fn measure(&self, draft: &Draft) -> Result<Measured, String> {
        let Planned { within, wet } = self.plan(draft)?;
        let feet = |h: i32| f64::from(h) / 4.0;
        let low =
            |cells: &mut dyn Iterator<Item = Cell>| cells.filter_map(|c| draft.lowest(c)).min().map(feet);
        let deep: Vec<f64> = self
            .level
            .into_iter()
            .flat_map(|level| {
                wet.cells()
                    .filter_map(move |c| Some(feet(level - draft.lowest(c)?)))
            })
            .collect();
        Ok(Measured {
            cells: deep.len(),
            area: deep.len() as f64 * CELL_FT * CELL_FT,
            deepest: deep.iter().copied().fold(0.0, f64::max),
            average: deep.iter().sum::<f64>() / deep.len().max(1) as f64,
            lowest: low(&mut within.cells()),
            highest: within.cells().filter_map(|c| draft.lowest(c)).max().map(feet),
            rim: low(&mut within
                .cells()
                .filter(|&c| beside(c).into_iter().any(|n| !within.has(n)))),
        })
    }

    /// Sets it on `draft`; how many cells it leaves wet.
    pub fn set(&self, draft: &mut Draft) -> Result<usize, String> {
        let Planned { within, wet } = self.plan(draft)?;
        let flow = if self.arrows.is_empty() {
            BTreeMap::new()
        } else {
            let wet_after = |cell: Cell| {
                if within.has(cell) && !self.keep {
                    wet.has(cell)
                } else {
                    wet.has(cell) || draft.wet(cell).is_some()
                }
            };
            water_flow::bake(self.arrows, self.speed, &wet, &wet_after)
        };
        let mut squares: BTreeMap<Square, (u64, u64)> = BTreeMap::new();
        for cell in within.cells() {
            let (square, bit) = square_of(cell);
            let bits = squares.entry(square).or_default();
            if wet.has(cell) {
                bits.0 |= 1 << bit;
            } else if !self.keep {
                bits.1 |= 1 << bit;
            }
        }
        for (square, (wets, dries)) in squares {
            let was = draft.water(square);
            let left = if was.kind == SEA {
                was.wet
            } else {
                was.wet & !dries
            };
            let now = match self.level {
                Some(level) if wets != 0 => Water {
                    kind: self.kind,
                    level,
                    wet: left | wets,
                },
                _ => Water { wet: left, ..was },
            };
            if now != was {
                draft.set_water(square, now);
            }
            if wets != 0 {
                let mut runs = draft.flows(square).unwrap_or([0; 64]);
                for (k, run) in runs.iter_mut().enumerate() {
                    if wets >> k & 1 == 1 {
                        *run = flow.get(&square).map_or(0, |f| f[k]);
                    }
                }
                draft.set_flows(square, Some(runs));
            }
        }
        Ok(wet.count())
    }

    /// Takes out of `within` the cells of squares with the sea in them, or with water of another
    /// kind, or of its kind outside `within` at another level.
    fn give_way(&self, draft: &Draft, within: &mut Mask) {
        let squares: BTreeSet<Square> = within.cells().map(|c| square_of(c).0).collect();
        let mut gone = Vec::new();
        for square in squares {
            let w = draft.water(square);
            if w.wet == 0 {
                continue;
            }
            let outside = || square_cells(square).any(|c| draft.wet(c).is_some() && !within.has(c));
            if w.kind != self.kind || self.level.is_some_and(|l| l != w.level) && outside() {
                gone.push(square);
            }
        }
        for cell in gone.into_iter().flat_map(square_cells) {
            within.clear(cell);
        }
    }

    /// Wets the cells joined to where it starts through cells `within` whose lowest corner is under
    /// `level`.
    fn flood(&self, draft: &Draft, within: &Mask, level: i32, wet: &mut Mask) -> Result<(), String> {
        let feet = |h: i32| f64::from(h) / 4.0;
        let under = |cell: Cell| draft.lowest(cell).is_some_and(|h| h < level);
        let start = match self.at {
            Some(at) => {
                let cell = cell_at(at);
                if !within.has(cell) {
                    return Err(format!("{},{} isn't inside the water's area", at[0], at[1]));
                }
                if !under(cell) {
                    return Err(format!(
                        "the ground at {},{} is {} ft, no lower than the water's level, {} ft",
                        at[0],
                        at[1],
                        feet(draft.lowest(cell).expect("there's ground there")),
                        feet(level)
                    ));
                }
                cell
            }
            None => {
                let lowest = within
                    .cells()
                    .filter_map(|c| Some((draft.lowest(c)?, c)))
                    .min_by_key(|&(h, (gx, gz))| (h, gz, gx));
                let Some((h, cell)) = lowest else {
                    return Err("there's no dry ground there for the water".into());
                };
                if h >= level {
                    let [x, z] = middle(cell);
                    return Err(format!(
                        "no ground there is lower than the water's level, {} ft: the lowest is {} ft, at {x},{z}",
                        feet(level),
                        feet(h)
                    ));
                }
                cell
            }
        };
        wet.set(start);
        let mut next = VecDeque::from([start]);
        while let Some(cell) = next.pop_front() {
            for n in beside(cell) {
                if within.has(n) && !wet.has(n) && under(n) {
                    wet.set(n);
                    next.push_back(n);
                }
            }
        }
        Ok(())
    }

    /// Refuses where a square it would wet has the sea in it, or water outside `kept` at another
    /// level or of another kind.
    fn refuse_mixing(&self, draft: &Draft, kept: &Mask, wet: &Mask, level: i32) -> Result<(), String> {
        let squares: BTreeSet<Square> = wet.cells().map(|c| square_of(c).0).collect();
        for square in squares {
            let w = draft.water(square);
            let mixes = w.wet != 0
                && (w.kind == SEA
                    || (w.level != level || w.kind != self.kind)
                        && square_cells(square).any(|c| draft.wet(c).is_some() && !kept.has(c)));
            if mixes {
                let side = SQUARE_CELLS as f64 * CELL_FT;
                return Err(format!(
                    "the water would reach the 64 ft square at {},{}, which has {} at {} ft in it, and a square holds one water at one level",
                    square.0 as f64 * side,
                    square.1 as f64 * side,
                    KINDS[usize::from(w.kind)],
                    f64::from(w.level) / 4.0
                ));
            }
        }
        Ok(())
    }
}
