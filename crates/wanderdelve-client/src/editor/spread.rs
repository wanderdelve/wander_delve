//! Where a search for a way has reached, laid over the ground as shapes: yellow near the start,
//! redder the further it is on foot, and blue where it's swum. Cells are drawn in blocks, bigger the
//! longer the way looked for, so there's never too much to draw.

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec3;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_edit::walking::Reached;
use wanderdelve_ground::CELL_FT;
use wanderdelve_render::shapes::{Mesh, Shape, area};

use super::flow::quad;

/// About how many blocks the longest way looked for is.
const BLOCKS: f64 = 250.0;
/// How many colours there are from the start to the longest way.
const BANDS: usize = 12;
const NEAR: [f32; 3] = [1.0, 0.88, 0.3];
const FAR: [f32; 3] = [0.85, 0.12, 0.1];
const SWUM: [f32; 3] = [0.2, 0.5, 1.0];
const OPACITY: f32 = 0.5;
/// How far over the ground it lies, feet.
const LIFT_FT: f64 = 1.0;

/// A block's corners, each with its place and height.
type Corners = [([f64; 2], f32); 4];

/// The blocks reached, each with which colour it is and its corners.
pub struct Spread {
    most: f64,
    /// How many cells a block is each way.
    cells: i64,
    blocks: HashMap<[i64; 2], (usize, Corners)>,
}

impl Spread {
    /// Nothing reached yet, for a way of `most` feet at most.
    pub fn new(most: f64) -> Spread {
        Spread {
            most,
            cells: (most / BLOCKS / CELL_FT).ceil().max(1.0) as i64,
            blocks: HashMap::new(),
        }
    }

    /// How many blocks it's reached.
    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Takes in a cell reached. A block's the colour of the first of its cells.
    pub fn reach(&mut self, terrain: &Terrain, r: Reached) {
        let block = r.cell.map(|c| c.div_euclid(self.cells));
        let (most, cells) = (self.most, self.cells);
        self.blocks.entry(block).or_insert_with(|| {
            let band = match r.swum {
                true => BANDS,
                false => ((r.ft / most * BANDS as f64) as usize).min(BANDS - 1),
            };
            let corners = [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[i, j]| {
                let at = [(block[0] + i) * cells, (block[1] + j) * cells].map(|c| c as f64 * CELL_FT);
                (at, over(terrain, at) as f32)
            });
            (band, corners)
        });
    }

    /// Its shapes, one for each colour there is.
    pub fn shapes(&self) -> Vec<Shape> {
        let Some((_, (_, first))) = self.blocks.iter().next() else {
            return Vec::new();
        };
        let origin = Vec3::new(first[0].0[0] as f32, 0.0, first[0].0[1] as f32);
        let mut meshes = vec![Mesh::default(); BANDS + 1];
        for (band, corners) in self.blocks.values() {
            quad(&mut meshes[*band], origin, *corners);
        }
        let colour = |band: usize| {
            if band == BANDS {
                return SWUM;
            }
            let t = band as f32 / (BANDS - 1) as f32;
            [0, 1, 2].map(|k| NEAR[k] + (FAR[k] - NEAR[k]) * t)
        };
        meshes
            .into_iter()
            .enumerate()
            .filter(|(_, m)| !m.triangles.is_empty())
            .map(|(band, m)| area(Arc::new(m), origin, 0.0, colour(band), OPACITY))
            .collect()
    }
}

/// How high a little over the ground at `at` is, or over its water.
fn over(terrain: &Terrain, [x, z]: [f64; 2]) -> f64 {
    let ground = terrain.height_at(x, z).unwrap_or(0.0);
    let water = terrain.water_at(x, z).unwrap_or(ground);
    ground.max(water) + LIFT_FT
}
