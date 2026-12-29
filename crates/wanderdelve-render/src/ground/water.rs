//! The water's surface on a tile: its wet cells, flat at their chunk's level, whole, so the ground
//! hides it where it rises through it and the shore is where the two meet. Where chunks at
//! different levels meet it steps. The sea is drawn a cell further round its cells too, where the
//! ground rises out of it, for the ground to hide its edge. It runs as each cell's flow says, eased
//! from cell to cell at their corners, and each water type and biome has its own look. A port of
//! the old client's `create/waterSurface.js`.

use bytemuck::{Pod, Zeroable};
use wanderdelve_ground::{CELL_CORNERS, CELL_FT, DrawnTile, TILE_CELLS, TILE_FT, WATER_TYPES};

use crate::sky::rgb;

/// Still water this deep at each corner of a run of cells is drawn as one quad.
const DEEP_FT: f32 = 1.0;
const SEA: u8 = 0;

/// A corner of the water's surface, as the water shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct WaterVertex {
    pub at: [f32; 3],
    /// How deep the water is over the ground there, feet.
    pub depth: f32,
    /// How it runs, ft/s east and south.
    pub flow: [f32; 2],
    /// How it's stilled, 0 to 1, and whether it's lava, 0 or 1.
    pub still: f32,
    pub lava: f32,
    /// Its colour, sRGB, and how opaque it is.
    pub color: [f32; 4],
    /// The colour it gives off, sRGB, w unused.
    pub emissive: [f32; 4],
}

/// How water looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterLook {
    pub color: [f32; 3],
    pub opacity: f32,
    pub still: f32,
    pub emissive: [f32; 3],
    pub lava: bool,
}

/// How each water type looks, by `WATER_TYPES`.
const TYPE_LOOKS: [(u32, f32); 5] = [
    (0x1f5a85, 0.9),
    (0x3a78b8, 0.85),
    (0x3c7a86, 0.85),
    (0x4d5a34, 0.92),
    (0x3a78b8, 0.85),
];

fn hex(color: &str) -> Option<[f32; 3]> {
    let v = u32::from_str_radix(color.strip_prefix('#')?, 16).ok()?;
    Some(rgb(v).to_array())
}

/// How water of type `kind` (into `WATER_TYPES`) looks on terrain `terrain`.
pub fn look_of(kind: u8, terrain: u16, biomes: &wanderdelve_ground::Biomes) -> WaterLook {
    let (color, opacity) = TYPE_LOOKS[(kind as usize).min(WATER_TYPES.len() - 1)];
    let mut look = WaterLook {
        color: rgb(color).to_array(),
        opacity,
        still: 0.0,
        emissive: [0.0; 3],
        lava: false,
    };
    if let Some(water) = biomes.water(terrain) {
        if let Some(c) = water.color.as_deref().and_then(hex) {
            look.color = c;
        }
        look.opacity = water.opacity.unwrap_or(look.opacity);
        look.still = water.still.unwrap_or(0.0);
        if let Some(e) = water.emissive.as_deref().and_then(hex) {
            look.emissive = e;
        }
        look.lava = water.lava;
    }
    look
}

/// Tile `tile`'s water's surface, with `near(di, dj)` the tile that far off, itself at (0, 0).
/// None where it has none.
pub fn water_surface<'a>(
    tile: (i64, i64),
    near: impl Fn(i64, i64) -> Option<&'a DrawnTile>,
) -> Option<Vec<WaterVertex>> {
    let own = near(0, 0)?;
    let around: Vec<Option<&DrawnTile>> = (-1..=1)
        .flat_map(|dj| (-1..=1).map(move |di| (di, dj)))
        .map(|(di, dj)| near(di, dj).filter(|t| t.level.is_some()))
        .collect();
    if around.iter().all(Option::is_none) {
        return None;
    }
    let cells = TILE_CELLS as i64;
    // Cell (i, j)'s water, in this tile or one next to it: the tile and the cell's place in it.
    let cell_at = |i: i64, j: i64| {
        let (di, dj) = (
            if i < 0 { -1 } else { i64::from(i >= cells) },
            if j < 0 { -1 } else { i64::from(j >= cells) },
        );
        let k = ((j - dj * cells) * cells + i - di * cells) as usize;
        around[((dj + 1) * 3 + di + 1) as usize].map(|t| (t, k))
    };
    let level_at = |i: i64, j: i64| match cell_at(i, j) {
        Some((t, k)) => {
            let level = t.level.as_ref().expect("wet tiles only")[k];
            (level, t.kind.get(k).copied().unwrap_or(0))
        }
        None => (f32::NAN, 0),
    };
    let heights = &own.heights;
    let corner = |ci: usize, cj: usize| heights[cj * CELL_CORNERS + ci];
    // The level and type each cell's drawn at: its own, or the sea's where it's next to it.
    let mut level = vec![f32::NAN; TILE_CELLS * TILE_CELLS];
    let mut kind = vec![0u8; TILE_CELLS * TILE_CELLS];
    for j in 0..cells {
        for i in 0..cells {
            let (mut best, mut t) = level_at(i, j);
            if best.is_nan() {
                for dj in -1..=1 {
                    for di in -1..=1 {
                        let (l, lt) = level_at(i + di, j + dj);
                        if lt == SEA && !l.is_nan() {
                            (best, t) = (l, lt);
                        }
                    }
                }
                if best.is_nan() {
                    continue;
                }
                // Only where the ground rises out of it, to hide its edge.
                let (ci, cj) = (i as usize, j as usize);
                let top = corner(ci, cj)
                    .max(corner(ci + 1, cj))
                    .max(corner(ci, cj + 1))
                    .max(corner(ci + 1, cj + 1));
                if top < best {
                    continue;
                }
            }
            let k = j as usize * TILE_CELLS + i as usize;
            (level[k], kind[k]) = (best, t);
        }
    }
    if level.iter().all(|l| l.is_nan()) {
        return None;
    }
    // How the water runs at each corner, for a cell at level `l`: the mean of the flows of the wet
    // cells round it at `l`, still ones counting as 0, so it eases from cell to cell.
    let flow_of = |ci: i64, cj: i64, l: f32| {
        let (mut x, mut z, mut n) = (0.0, 0.0, 0.0);
        for (i, j) in [(ci - 1, cj - 1), (ci, cj - 1), (ci - 1, cj), (ci, cj)] {
            let Some((t, k)) = cell_at(i, j) else { continue };
            if t.level.as_ref().expect("wet tiles only")[k] != l {
                continue;
            }
            if let Some(flow) = &t.flow {
                x += flow[2 * k];
                z += flow[2 * k + 1];
            }
            n += 1.0;
        }
        if n > 0.0 { [x / n, z / n] } else { [0.0, 0.0] }
    };
    let deep = |ci: usize, cj: usize, l: f32| {
        l - corner(ci, cj) >= DEEP_FT && flow_of(ci as i64, cj as i64, l) == [0.0, 0.0]
    };
    let deep_cell = |i: usize, j: usize, l: f32| {
        deep(i, j, l) && deep(i + 1, j, l) && deep(i, j + 1, l) && deep(i + 1, j + 1, l)
    };
    let look_at = |k: usize| look_of(kind[k], own.terrain.get(k).copied().unwrap_or(0), &own.biomes);
    let (x0, z0) = (tile.0 as f32 * TILE_FT as f32, tile.1 as f32 * TILE_FT as f32);
    let cell_ft = CELL_FT as f32;
    let mut out = Vec::new();
    for j in 0..TILE_CELLS {
        let mut i = 0;
        while i < TILE_CELLS {
            let k = j * TILE_CELLS + i;
            let l = level[k];
            if l.is_nan() {
                i += 1;
                continue;
            }
            let look = look_at(k);
            // Quads along each row: deep still runs at one level and look as one.
            let mut end = i + 1;
            if deep_cell(i, j, l) {
                while end < TILE_CELLS
                    && level[j * TILE_CELLS + end] == l
                    && kind[j * TILE_CELLS + end] == kind[k]
                    && look_at(j * TILE_CELLS + end) == look
                    && deep_cell(end, j, l)
                {
                    end += 1;
                }
            }
            for (ci, cj) in [(i, j), (i, j + 1), (end, j), (end, j), (i, j + 1), (end, j + 1)] {
                let [r, g, b] = look.color;
                let [er, eg, eb] = look.emissive;
                out.push(WaterVertex {
                    at: [x0 + ci as f32 * cell_ft, l, z0 + cj as f32 * cell_ft],
                    depth: l - corner(ci, cj),
                    flow: flow_of(ci as i64, cj as i64, l),
                    still: look.still,
                    lava: if look.lava { 1.0 } else { 0.0 },
                    color: [r, g, b, look.opacity],
                    emissive: [er, eg, eb, 0.0],
                });
            }
            i = end;
        }
    }
    Some(out)
}

/// How far across a cave's water is laid in quads: its air's columns.
const CAVE_COLUMN_FT: f32 = 4.0;
/// Cave water's colour and opacity, and lava's colour and the colour it gives off.
const CAVE_WATER: (u32, f32) = (0x2a6f7e, 0.85);
const CAVE_LAVA: (u32, u32) = (0xc8501a, 0xff6a1e);

/// The surface of the water and lava in caves' flooded `columns`, each its northwest corner and a
/// span of it: a quad at its top for each, none where it's filled to the ceiling. Its corners are
/// marked as in a cave, by emissive's w, for the shader to light it as the cave's rock is lit.
/// How fast a fall's water runs down its sheet, ft/s, for its foam; and how thin it's drawn,
/// for the shallows' white.
const FALL_RUSH_FT: f32 = 8.0;
const FALL_DEPTH_FT: f32 = 0.4;

/// A fall's sheet for each of `falls`, standing from the upper pool's top to the lower's, white
/// with foam where it's water and glowing where it's lava.
pub fn cave_falls(falls: &[wanderdelve_ground::cave_pools::Fall]) -> Vec<WaterVertex> {
    use wanderdelve_ground::cave_pools::Liquid;
    let mut out = Vec::with_capacity(falls.len() * 6);
    for f in falls {
        let lava = f.liquid == Liquid::Lava;
        let (color, emissive) = if lava {
            (rgb(CAVE_LAVA.0).to_array(), rgb(CAVE_LAVA.1).to_array())
        } else {
            (rgb(CAVE_WATER.0).to_array(), [0.0; 3])
        };
        let half = (f.width / 2.0) as f32;
        let [ax, az] = f.across.map(|v| v as f32);
        let [cx, cz] = f.at.map(|v| v as f32);
        let ends = [[cx - ax * half, cz - az * half], [cx + ax * half, cz + az * half]];
        let (top, bottom) = (f.top as f32, f.bottom as f32);
        let [vx, vz] = f.flow.velocity().map(|v| v as f32);
        let speed = (vx * vx + vz * vz).sqrt().max(0.01);
        let flow = [vx / speed * FALL_RUSH_FT, vz / speed * FALL_RUSH_FT];
        let corner = |[x, z]: [f32; 2], y: f32| WaterVertex {
            at: [x, y, z],
            depth: FALL_DEPTH_FT,
            flow,
            still: 0.0,
            lava: if lava { 1.0 } else { 0.0 },
            color: [color[0], color[1], color[2], 1.0],
            emissive: [emissive[0], emissive[1], emissive[2], 2.0],
        };
        let [a, b] = ends;
        for (end, y) in [
            (a, top),
            (a, bottom),
            (b, top),
            (b, top),
            (a, bottom),
            (b, bottom),
        ] {
            out.push(corner(end, y));
        }
    }
    out
}

pub fn cave_water_surface(columns: &[([f64; 2], wanderdelve_ground::cave_pools::Wet)]) -> Vec<WaterVertex> {
    use wanderdelve_ground::cave_pools::Liquid;
    let mut out = Vec::with_capacity(columns.len() * 6);
    for &([x, z], w) in columns {
        if w.sump() {
            continue;
        }
        let top = w.top() as f32;
        let (x0, z0) = (x as f32, z as f32);
        let lava = w.liquid == Liquid::Lava;
        let (color, emissive) = if lava {
            (rgb(CAVE_LAVA.0).to_array(), rgb(CAVE_LAVA.1).to_array())
        } else {
            (rgb(CAVE_WATER.0).to_array(), [0.0; 3])
        };
        let opacity = if lava { 1.0 } else { CAVE_WATER.1 };
        let flow = w.flow.map_or([0.0; 2], |f| f.velocity().map(|v| v as f32));
        let s = CAVE_COLUMN_FT;
        for (dx, dz) in [(0.0, 0.0), (0.0, s), (s, 0.0), (s, 0.0), (0.0, s), (s, s)] {
            out.push(WaterVertex {
                at: [x0 + dx, top, z0 + dz],
                depth: (w.top() - w.bottom) as f32,
                flow,
                still: if w.flow.is_some() { 0.0 } else { 0.85 },
                lava: if lava { 1.0 } else { 0.0 },
                color: [color[0], color[1], color[2], opacity],
                emissive: [emissive[0], emissive[1], emissive[2], 1.0],
            });
        }
    }
    out
}
