//! Where water runs on a Land, for drawing: water routed over all its ground on a grid, as erosion
//! routes it (`hydrology`), each cell's basin, the ground draining through it, and its pits.
//!
//! The grid's cells are `FLOW_FT` across, or as many times twice that as keeps it to `MOST_CELLS`.
//! Water leaves into the sea and at the Land's edge; low ground the sea doesn't cover fills and
//! spills on.

use image::{Rgba, RgbaImage};
use wanderdelve_source::land::Ground;

use super::hydrology::{NONE, POOL_FT, basins, drain, pits};
use super::{Lattice, bounds, height_at, lattice, sea_at};
use crate::map::Area;

/// The cells water's routed on, feet, unless the Land's too big for them.
pub const FLOW_FT: f64 = 32.0;
const MOST_CELLS: usize = 4_000_000;
/// Water's drawn where at least this much ground drains, square feet.
pub const STREAM_SQFT: f64 = 2_000_000.0;
/// Pits shallower than this aren't marked, feet.
const PIT_FT: f64 = 4.0;
/// Basins draining less than this aren't tinted, square feet: the strips along a coast.
pub const BASIN_SQFT: f64 = 1_000_000.0;

/// Water routed over a Land.
pub struct Flow {
    grid: Lattice,
    /// The ground draining through each cell, square feet.
    pub area: Vec<f64>,
    /// The cell each drains to, or `NONE`.
    pub receiver: Vec<u32>,
    /// Each cell's basin, or `NONE` for the sea and basins smaller than `BASIN_SQFT`.
    pub basin: Vec<u32>,
    /// How many basins are as big as `BASIN_SQFT`.
    pub basins: usize,
    /// Each pit's deepest place, x and z in feet, and how deep it is.
    pub pits: Vec<([f64; 2], f64)>,
}

impl Flow {
    /// Water routed over all of `ground`; None when it has none.
    pub fn of(ground: &Ground) -> Option<Flow> {
        let b = bounds(ground, None)?;
        let grid = lattice(b, FLOW_FT, MOST_CELLS, 0.0, 1.0);
        let n = grid.nx * grid.nz;
        let heights: Vec<f64> = (0..n)
            .map(|k| {
                let [x, z] = grid.place(k);
                height_at(ground, x, z)
            })
            .collect();
        let outlets: Vec<u8> = (0..n)
            .map(|k| {
                let [x, z] = grid.place(k);
                u8::from(grid.edge(k) || sea_at(ground, x, z))
            })
            .collect();
        let drained = drain(&heights, grid.nx, grid.nz, grid.cell, &outlets, None);
        let parted = basins(&drained);
        // Number the big basins alone, so their colours spread over them.
        let mut big = vec![NONE; parted.cells.len()];
        let mut basins = 0;
        for (id, cells) in parted.cells.iter().enumerate() {
            if drained.area[cells[0]] >= BASIN_SQFT {
                big[id] = basins;
                basins += 1;
            }
        }
        let basin = parted
            .label
            .iter()
            .map(|&l| if l == NONE { NONE } else { big[l as usize] })
            .collect();
        let pits = pits(&heights, grid.nx, grid.nz, &drained)
            .into_iter()
            .filter(|p| p.depth >= PIT_FT.max(POOL_FT))
            .map(|p| (grid.place(p.lowest), p.depth))
            .collect();
        Some(Flow {
            grid,
            area: drained.area,
            receiver: drained.receiver,
            basins: basins as usize,
            basin,
            pits,
        })
    }

    /// What of it lies within `reach` feet of (x, z), for drawing over the ground: big basins'
    /// cells, every `every`th each way, each by where it is and its basin; streams, each from a
    /// cell to the one it drains to and how wide to draw it, 1 for the least; and pits.
    pub fn near(&self, x: f64, z: f64, reach: f64, every: usize) -> Near {
        let g = &self.grid;
        let span = |at: f64, from: f64, n: usize| {
            let lo = ((at - reach - from) / g.cell).floor().max(0.0) as usize;
            let hi = (((at + reach - from) / g.cell).ceil().max(0.0) as usize).min(n.saturating_sub(1));
            lo..=hi
        };
        let (columns, rows) = (span(x, g.x0, g.nx), span(z, g.z0, g.nz));
        let mut near = Near::default();
        for j in rows.clone() {
            for i in columns.clone() {
                let k = j * g.nx + i;
                let basin = self.basin[k];
                if basin != NONE && i % every == 0 && j % every == 0 {
                    near.basins.push((g.place(k), basin));
                }
                let r = self.receiver[k];
                if r != NONE && self.area[k] >= STREAM_SQFT {
                    let width = (1.0 + 0.8 * (self.area[k] / STREAM_SQFT).log2()).min(10.0);
                    near.streams.push((g.place(k), g.place(r as usize), width));
                }
            }
        }
        near.pits = self
            .pits
            .iter()
            .filter(|(p, _)| (p[0] - x).abs() <= reach && (p[1] - z).abs() <= reach)
            .map(|&(p, _)| p)
            .collect();
        near
    }

    /// How far apart its cells are, feet.
    pub fn cell_ft(&self) -> f64 {
        self.grid.cell
    }

    /// Draws it over `picture`, the map of `area`: each big basin tinted its own colour, water where
    /// at least `STREAM_SQFT` drains as blue lines, wider the more drains, and each pit as a red
    /// dot.
    pub fn draw(&self, picture: &mut RgbaImage, area: Area) {
        let (w, h) = picture.dimensions();
        let g = &self.grid;
        let cell_at = |x: f64, z: f64| {
            let (i, j) = (((x - g.x0) / g.cell).round(), ((z - g.z0) / g.cell).round());
            (i >= 0.0 && j >= 0.0 && (i as usize) < g.nx && (j as usize) < g.nz)
                .then(|| j as usize * g.nx + i as usize)
        };
        for j in 0..h {
            for i in 0..w {
                let x = area.from[0] + (f64::from(i) + 0.5) * area.ft_per_px;
                let z = area.from[1] + (f64::from(j) + 0.5) * area.ft_per_px;
                let Some(k) = cell_at(x, z) else { continue };
                let basin = self.basin[k];
                let px = picture.get_pixel_mut(i, j);
                if basin == NONE || px.0[3] == 0 {
                    continue;
                }
                let tint = hue(basin);
                for c in 0..3 {
                    px.0[c] = (f64::from(px.0[c]) * 0.7 + tint[c] * 0.3) as u8;
                }
            }
        }
        let to_px = |k: usize| {
            let [x, z] = g.place(k);
            (
                (x - area.from[0]) / area.ft_per_px,
                (z - area.from[1]) / area.ft_per_px,
            )
        };
        for k in 0..self.area.len() {
            let r = self.receiver[k];
            if r == NONE || self.area[k] < STREAM_SQFT {
                continue;
            }
            let width = (0.6 + 0.5 * (self.area[k] / STREAM_SQFT).log2()).clamp(0.6, 6.0);
            line(picture, to_px(k), to_px(r as usize), width, [40, 90, 230]);
        }
        for &([x, z], _) in &self.pits {
            let at = (
                (x - area.from[0]) / area.ft_per_px,
                (z - area.from[1]) / area.ft_per_px,
            );
            line(picture, at, at, 3.0, [220, 30, 30]);
        }
    }
}

/// What of a `Flow` lies near a place, x and z in feet (`Flow::near`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Near {
    pub basins: Vec<([f64; 2], u32)>,
    pub streams: Vec<([f64; 2], [f64; 2], f64)>,
    pub pits: Vec<[f64; 2]>,
}

/// A colour of its own for basin `id`, 0 to 255, the hues spread round the wheel by the golden
/// angle.
pub fn hue(id: u32) -> [f64; 3] {
    let h = (f64::from(id) * 137.508) % 360.0 / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let [r, g, b] = match h as u32 {
        0 => [1.0, x, 0.0],
        1 => [x, 1.0, 0.0],
        2 => [0.0, 1.0, x],
        3 => [0.0, x, 1.0],
        4 => [x, 0.0, 1.0],
        _ => [1.0, 0.0, x],
    };
    [r * 255.0, g * 255.0, b * 255.0]
}

/// Draws a line `width` pixels wide from `a` to `b`, in pixels, round at its ends.
fn line(picture: &mut RgbaImage, a: (f64, f64), b: (f64, f64), width: f64, colour: [u8; 3]) {
    let (w, h) = picture.dimensions();
    let radius = width / 2.0;
    let (x0, x1) = (a.0.min(b.0) - radius, a.0.max(b.0) + radius);
    let (z0, z1) = (a.1.min(b.1) - radius, a.1.max(b.1) + radius);
    if x1 < 0.0 || z1 < 0.0 || x0 >= f64::from(w) || z0 >= f64::from(h) {
        return;
    }
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let length2 = dx * dx + dz * dz;
    for j in z0.max(0.0).floor() as u32..=(z1.ceil() as u32).min(h - 1) {
        for i in x0.max(0.0).floor() as u32..=(x1.ceil() as u32).min(w - 1) {
            let (px, pz) = (f64::from(i) + 0.5, f64::from(j) + 0.5);
            let t = if length2 > 0.0 {
                (((px - a.0) * dx + (pz - a.1) * dz) / length2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = (px - a.0 - dx * t).hypot(pz - a.1 - dz * t);
            if d <= radius.max(0.5) {
                let p = picture.get_pixel_mut(i, j);
                *p = Rgba([colour[0], colour[1], colour[2], 255]);
            }
        }
    }
}
