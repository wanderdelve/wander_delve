//! Which parts of the ground are drawn how finely: CDLOD (Strugar, "Continuous Distance-Dependent
//! Level of Detail for Rendering Heightmaps", 2010). Each tile is a quadtree of square nodes, 64 ft
//! chunks at level 0 up to the whole 512 ft tile at the top, and every node is drawn from one grid of
//! `GRID` × `GRID` quads, so a level-0 node draws every cell and each level up draws every other
//! corner of the one below. Each level has a range: a node is split while any of it is within the
//! range of the level below, so finer nodes are near and coarser ones far. Over the last part of its
//! range, a level's vertices slide onto the next level's grid (the morph), so where a node meets a
//! coarser one their edges agree and nothing pops as you move.

use glam::{Mat4, Vec3, Vec4};

use wanderdelve_ground::{CELL_CORNERS, CELL_FT, CHUNK_CELLS, TILE_CELLS};

/// Quads a side in the grid every node is drawn from.
pub const GRID: u32 = CHUNK_CELLS as u32;
/// The levels, from chunks (0) to whole tiles.
pub const LEVELS: usize = 4;
/// Where a level's morph starts, as a share of the way from the level below's range to its own.
const MORPH_FROM: f32 = 0.66;
/// The least range of level 0, in feet. Where a node meets a coarser one, the coarser one mustn't
/// have started sliding onto the next level yet, and a level-1 node's far edge can be its diagonal
/// past level 0's range: so level 0's range times `MORPH_FROM` must outreach that diagonal, 181 ft,
/// with room for steep ground.
const LEAST_RANGE_FT: f32 = 300.0;
/// Level 0's range at a detail of 1: every cell drawn to 512 ft, every other to 1024, and so on,
/// near the old client's full detail to 1024 ft and chunk renditions past 2048.
const RANGE_FT: f32 = 512.0;

/// A node's size in feet at `level`.
pub fn node_ft(level: usize) -> f32 {
    (CHUNK_CELLS as f64 * CELL_FT) as f32 * (1 << level) as f32
}

/// Each level's range, and where its morph starts and ends, in feet from the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ranges {
    pub range: [f32; LEVELS],
    pub morph: [(f32, f32); LEVELS],
}

impl Ranges {
    /// The ranges at `detail`, the setting: more is finer further off.
    pub fn new(detail: f32) -> Ranges {
        let first = (RANGE_FT * detail).max(LEAST_RANGE_FT);
        let range: [f32; LEVELS] = std::array::from_fn(|l| first * (1 << l) as f32);
        let morph = std::array::from_fn(|l| {
            if l + 1 == LEVELS {
                // Nothing coarser to slide onto: never starts, and never divides by nothing.
                (f32::MAX / 2.0, f32::MAX)
            } else {
                let below = if l == 0 { 0.0 } else { range[l - 1] };
                (below + (range[l] - below) * MORPH_FROM, range[l])
            }
        });
        Ranges { range, morph }
    }
}

/// The highest and lowest ground under each node of a tile, by level and then node in row order.
#[derive(Clone, Debug)]
pub struct Bounds {
    levels: Vec<Vec<(f32, f32)>>,
}

impl Bounds {
    /// A tile's bounds from its corner heights.
    pub fn of(heights: &[f32]) -> Bounds {
        let mut levels = Vec::with_capacity(LEVELS);
        for level in 0..LEVELS {
            let side = (TILE_CELLS / CHUNK_CELLS) >> level;
            let cells = CHUNK_CELLS << level;
            let mut nodes = Vec::with_capacity(side * side);
            for nj in 0..side {
                for ni in 0..side {
                    let (mut low, mut high) = (f32::MAX, f32::MIN);
                    for j in nj * cells..=(nj + 1) * cells {
                        for i in ni * cells..=(ni + 1) * cells {
                            let h = heights[j * CELL_CORNERS + i];
                            low = low.min(h);
                            high = high.max(h);
                        }
                    }
                    nodes.push((low, high));
                }
            }
            levels.push(nodes);
        }
        Bounds { levels }
    }

    /// The lowest and highest ground under node (ni, nj) at `level`.
    pub fn node(&self, level: usize, ni: usize, nj: usize) -> (f32, f32) {
        let side = (TILE_CELLS / CHUNK_CELLS) >> level;
        self.levels[level][nj * side + ni]
    }
}

/// A node chosen to draw: its corner in the world and in its tile, its level, and its tile's
/// layer in the ground's arrays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub origin: [f32; 2],
    pub local: [f32; 2],
    pub level: u32,
    pub layer: u32,
}

/// The planes a box must be inside some of to be seen: left, right, bottom, top and near. With
/// reversed-Z and no far plane, there's nothing past which it's too far.
pub struct Frustum([Vec4; 5]);

impl Frustum {
    pub fn of(view_projection: Mat4) -> Frustum {
        let m = view_projection.transpose();
        let (x, y, z, w) = (m.x_axis, m.y_axis, m.z_axis, m.w_axis);
        Frustum([w + x, w - x, w + y, w - y, w - z])
    }

    /// Whether any of the box from `low` to `high` may be seen.
    pub fn sees(&self, low: Vec3, high: Vec3) -> bool {
        self.0.iter().all(|plane| {
            let far_corner = Vec3::new(
                if plane.x >= 0.0 { high.x } else { low.x },
                if plane.y >= 0.0 { high.y } else { low.y },
                if plane.z >= 0.0 { high.z } else { low.z },
            );
            plane.truncate().dot(far_corner) + plane.w >= 0.0
        })
    }
}

/// The nearest a box comes to `at`.
fn nearest(at: Vec3, low: Vec3, high: Vec3) -> f32 {
    (at.clamp(low, high) - at).length()
}

/// Chooses the nodes of tile (tx, tz), in `layer`, to draw from `at`, adding them to `out`.
pub fn select(
    tile: (i64, i64),
    layer: u32,
    bounds: &Bounds,
    at: Vec3,
    frustum: Option<&Frustum>,
    ranges: &Ranges,
    out: &mut Vec<Node>,
) {
    let tile_ft = (TILE_CELLS as f64 * CELL_FT) as f32;
    let corner = [tile.0 as f32 * tile_ft, tile.1 as f32 * tile_ft];
    let mut stack = vec![(LEVELS - 1, 0usize, 0usize)];
    while let Some((level, ni, nj)) = stack.pop() {
        let size = node_ft(level);
        let (low_y, high_y) = bounds.node(level, ni, nj);
        let local = [ni as f32 * size, nj as f32 * size];
        let low = Vec3::new(corner[0] + local[0], low_y, corner[1] + local[1]);
        let high = Vec3::new(low.x + size, high_y, low.z + size);
        if frustum.is_some_and(|f| !f.sees(low, high)) {
            continue;
        }
        if level > 0 && nearest(at, low, high) <= ranges.range[level - 1] {
            for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                stack.push((level - 1, ni * 2 + di, nj * 2 + dj));
            }
        } else {
            out.push(Node {
                origin: [low.x, low.z],
                local,
                level: level as u32,
                layer,
            });
        }
    }
}

/// The grid's triangles over its `GRID + 1` corners a side, split as the game splits cells:
/// northwest to southeast where a quad's column and row add up even, northeast to southwest where
/// they're odd. A level-0 node starts on an even column and row, so its quads split as its cells do.
pub fn grid_indices() -> Vec<u16> {
    let side = (GRID + 1) as u16;
    let mut out = Vec::with_capacity((GRID * GRID * 6) as usize);
    for j in 0..GRID as u16 {
        for i in 0..GRID as u16 {
            let nw = j * side + i;
            let (ne, sw, se) = (nw + 1, nw + side, nw + side + 1);
            if (i + j) % 2 == 0 {
                out.extend([nw, ne, se, nw, se, sw]);
            } else {
                out.extend([nw, ne, sw, ne, se, sw]);
            }
        }
    }
    out
}
