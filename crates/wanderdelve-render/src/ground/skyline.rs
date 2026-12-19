//! The skyline: far land as outlines in the haze past the ground. A port of the old client's
//! `render/skyline.js`.
//!
//! Far land is a grid of its highest points, from the platters (`wanderdelve_ground::platter`):
//! near the camera a point every 128 ft, from its tiles' parts merged 2 × 2, further out a point a
//! tile, 512 ft apart, from its plates'. A part keeps how high its peak is, not where, so outlines
//! run a little full, which haze hides. Sea, and land under the sea's level, are at the sea's level.
//!
//! What of it shows from the eye is split into bands by how far off it is, the nearest starting
//! where the ground stops being drawn. Each band keeps, for each of `BINS` directions round, only the
//! highest its land rises as seen from the eye, and how far off that is: its outline. The land runs
//! straight from each point to the next, so an outline follows its slopes. What's under
//! an outline is hidden by it, so each band is drawn as a ribbon from its outline down to the sea's
//! level, the furthest first, so nearer ones cover what they're in front of.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use wanderdelve_ground::platter::{
    PARTS, PLATTER_PLATES, Platter, Platters, RENDITION_CORNERS, Rendition, platter_of,
};
use wanderdelve_ground::{PLATE_TILES, TILE_FT};

/// How far apart the near and far grids' points are.
pub const NEAR_STEP_FT: f64 = TILE_FT / 4.0;
pub const FAR_STEP_FT: f64 = TILE_FT;
const NEAR_PER_TILE: i64 = 4;
const TILE_CHUNKS: i64 = 8;
const MERGE: i64 = TILE_CHUNKS / NEAR_PER_TILE;
const SEA_LEVEL_FT: f64 = 0.0;
const SEA_FLOOR_FT: f64 = -100.0;

/// How many bands, each twice as far off as the one before.
pub const BANDS: usize = 5;
/// Directions round in each band's outline.
pub const BINS: usize = 2048;
const PER_RAD: f64 = BINS as f64 / std::f64::consts::TAU;
/// How far each way the near grid reaches, in tiles, about 2 miles.
pub const NEAR_TILES: i64 = 20;
/// How far the eye goes, in tiles, before the near grid's made again round it.
const RECENTRE_TILES: i64 = 4;
/// How far the eye goes before a band's outline is worked out again, as a share of how far off the
/// band starts: about the same turn of the view for each, so further bands are redone less often.
const REDO_SHARE: f64 = 1.0 / 30.0;

/// Where each band starts, the nearest at `start_ft`, where the ground stops.
pub fn bands_ft(start_ft: f64) -> [f64; BANDS] {
    std::array::from_fn(|k| start_ft * (1 << k) as f64)
}

/// A grid's points, each at the middle of its square, and which are side by side, each pair once.
#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub positions: Vec<[f32; 3]>,
    pub edges: Vec<[u32; 2]>,
}

/// A rendition's part's highest point: its peak's, or for one read before parts kept them, its
/// part's highest corner.
fn peak_of(rendition: &Rendition, k: usize) -> f64 {
    if let Some(peak) = &rendition.peak {
        return peak[k] as f64;
    }
    let (a, b) = (k % 8, k / 8);
    let h = &rendition.heights;
    let c = RENDITION_CORNERS;
    [
        h[b * c + a],
        h[b * c + a + 1],
        h[(b + 1) * c + a],
        h[(b + 1) * c + a + 1],
    ]
    .into_iter()
    .fold(f32::MIN, f32::max) as f64
}

/// Points' heights in the order they were found, so a grid comes out the same each time.
#[derive(Default)]
struct Heights {
    order: Vec<(i64, i64)>,
    at: HashMap<(i64, i64), f64>,
}

impl Heights {
    fn set(&mut self, key: (i64, i64), h: f64) {
        if self.at.insert(key, h).is_none() {
            self.order.push(key);
        }
    }
}

/// A grid's points: each square of 4 points with land at any, `keep(i, j)` saying whether the
/// square from point (i, j) is wanted.
fn grid_of(land: &Heights, step: f64, keep: impl Fn(i64, i64) -> bool) -> Grid {
    let mut squares = Vec::new();
    let mut seen = HashSet::new();
    for &(i, j) in &land.order {
        for dj in -1..=0 {
            for di in -1..=0 {
                let square = (i + di, j + dj);
                if keep(square.0, square.1) && seen.insert(square) {
                    squares.push(square);
                }
            }
        }
    }
    let mut placed = HashMap::new();
    let mut joined = HashSet::new();
    let mut grid = Grid::default();
    for (i, j) in squares {
        let corners = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
        let at = corners.map(|point| {
            *placed.entry(point).or_insert_with(|| {
                let h = land.at.get(&point).copied().unwrap_or(SEA_LEVEL_FT);
                grid.positions.push([
                    ((point.0 as f64 + 0.5) * step) as f32,
                    h.max(SEA_LEVEL_FT) as f32,
                    ((point.1 as f64 + 0.5) * step) as f32,
                ]);
                grid.positions.len() as u32 - 1
            })
        });
        for edge in [[at[0], at[1]], [at[2], at[3]], [at[0], at[2]], [at[1], at[3]]] {
            if joined.insert(edge) {
                grid.edges.push(edge);
            }
        }
    }
    grid
}

/// The far grid from `platters`, a point a tile, leaving out the squares `near(tx, tz)` says the
/// near grid has.
pub fn far_grid(platters: &[((i64, i64), &Platter)], near: impl Fn(i64, i64) -> bool) -> Grid {
    let mut heights = Heights::default();
    for &((qx, qz), platter) in platters {
        let mut plates: Vec<_> = platter.plates.iter().collect();
        plates.sort_by_key(|(index, _)| **index);
        for (&index, plate) in plates {
            let px = qx * PLATTER_PLATES + index as i64 % PLATTER_PLATES;
            let pz = qz * PLATTER_PLATES + index as i64 / PLATTER_PLATES;
            for k in 0..PARTS {
                let peak = peak_of(plate, k);
                if peak > SEA_FLOOR_FT {
                    let tile = (
                        px * PLATE_TILES + k as i64 % PLATE_TILES,
                        pz * PLATE_TILES + k as i64 / PLATE_TILES,
                    );
                    heights.set(tile, peak);
                }
            }
        }
    }
    grid_of(&heights, FAR_STEP_FT, |i, j| !near(i, j))
}

/// The near grid round tile `centre`, `reach` tiles each way, a point every 128 ft, from each
/// tile's rendition or None.
pub fn near_grid<'a>(
    tile: impl Fn(i64, i64) -> Option<&'a Rendition>,
    centre: (i64, i64),
    reach: i64,
) -> Grid {
    let (cx, cz) = centre;
    let mut heights = Heights::default();
    for tz in cz - reach..=cz + reach {
        for tx in cx - reach..=cx + reach {
            let Some(rendition) = tile(tx, tz) else {
                continue;
            };
            for b in 0..NEAR_PER_TILE {
                for a in 0..NEAR_PER_TILE {
                    let mut peak = f64::NEG_INFINITY;
                    for q in 0..MERGE {
                        for p in 0..MERGE {
                            let k = (b * MERGE + q) * TILE_CHUNKS + a * MERGE + p;
                            peak = peak.max(peak_of(rendition, k as usize));
                        }
                    }
                    heights.set((tx * NEAR_PER_TILE + a, tz * NEAR_PER_TILE + b), peak);
                }
            }
        }
    }
    let (lo, hi) = ((cx - reach) * NEAR_PER_TILE, (cx + reach + 1) * NEAR_PER_TILE - 1);
    let (loz, hiz) = ((cz - reach) * NEAR_PER_TILE, (cz + reach + 1) * NEAR_PER_TILE - 1);
    grid_of(&heights, NEAR_STEP_FT, |i, j| {
        i >= lo && i < hi && j >= loz && j < hiz
    })
}

/// Whether the far grid's square from tile (tx, tz) is inside the near one round `centre`, `reach`
/// tiles each way, so the far one leaves it out. The near one's edge squares overlap the far one's.
pub fn inside_near(centre: (i64, i64), reach: i64) -> impl Fn(i64, i64) -> bool {
    move |tx, tz| {
        tx >= centre.0 - reach && tx < centre.0 + reach && tz >= centre.1 - reach && tz < centre.1 + reach
    }
}

/// Each band's outline from the eye: for each band, nearest first, `BINS` directions in a row,
/// clockwise from looking along +z, the highest its land rises as a slope (rise over distance), and
/// how far off that is. The slope's -inf where a band has no land that way.
pub struct Profiles {
    pub slope: Vec<f32>,
    pub far: Vec<f32>,
}

/// Each direction's sine and cosine, at its middle.
fn ways() -> Vec<(f64, f64)> {
    (0..BINS)
        .map(|b| ((b as f64 + 0.5) / PER_RAD).sin_cos())
        .collect()
}

/// The outlines of `grids` from `eye`, for the bands `wanted`, `bands` where each starts.
pub fn horizon_profiles(
    grids: &[&Grid],
    eye: [f64; 3],
    bands: &[f64; BANDS],
    wanted: &[bool; BANDS],
) -> Profiles {
    let mut slope = vec![f32::NEG_INFINITY; BANDS * BINS];
    let mut far = vec![0f32; BANDS * BINS];
    let ways = ways();
    for grid in grids {
        // Each point from the eye: how far east, up and south, how far off, and which way, in
        // directions round.
        let seen: Vec<[f64; 5]> = grid
            .positions
            .iter()
            .map(|p| {
                let [x, y, z] = std::array::from_fn(|k| p[k] as f64 - eye[k]);
                [x, y, z, x.hypot(z), x.atan2(z) * PER_RAD]
            })
            .collect();
        for &[a, b] in &grid.edges {
            let (a, b) = (seen[a as usize], seen[b as usize]);
            if a[3].max(b[3]) < bands[0] {
                continue;
            }
            // The directions it crosses, the short way round.
            let turn = (b[4] - a[4] + BINS as f64 / 2.0).rem_euclid(BINS as f64) - BINS as f64 / 2.0;
            let (from, to) = (a[4].min(a[4] + turn), a[4].max(a[4] + turn));
            let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
            for bin in (from - 0.5).ceil() as i64..=(to - 0.5).floor() as i64 {
                let bin = bin.rem_euclid(BINS as i64) as usize;
                let (sin, cos) = ways[bin];
                // How far along it that direction crosses it.
                let across = dx * cos - dz * sin;
                if across == 0.0 {
                    continue;
                }
                let t = ((a[2] * sin - a[0] * cos) / across).clamp(0.0, 1.0);
                let d = (a[0] + dx * t) * sin + (a[2] + dz * t) * cos;
                let Some(band) = bands.iter().rposition(|&start| start <= d) else {
                    continue;
                };
                let at = band * BINS + bin;
                let rise = ((a[1] + (b[1] - a[1]) * t) / d) as f32;
                if wanted[band] && rise > slope[at] {
                    slope[at] = rise;
                    far[at] = d as f32;
                }
            }
        }
    }
    Profiles { slope, far }
}

/// The ribbons of `profiles` seen from `eye` for the bands `wanted`, as triangles' corners in
/// continent feet: each from its outline down to the sea's level, at the distance of the land it's
/// drawn from, the furthest band first.
pub fn profile_faces(profiles: &Profiles, eye: [f64; 3], wanted: &[bool; BANDS]) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    let corner = |out: &mut Vec<[f32; 3]>, band: usize, b: usize, top: bool| {
        let at = band * BINS + b;
        let angle = (b as f64 + 0.5) / PER_RAD;
        let far = profiles.far[at] as f64;
        let y = eye[1] + profiles.slope[at] as f64 * far;
        out.push([
            (eye[0] + angle.sin() * far) as f32,
            (if top { y } else { y.min(SEA_LEVEL_FT) }) as f32,
            (eye[2] + angle.cos() * far) as f32,
        ]);
    };
    for band in (0..BANDS).rev() {
        if !wanted[band] {
            continue;
        }
        for b in 0..BINS {
            let next = (b + 1) % BINS;
            if profiles.slope[band * BINS + b] == f32::NEG_INFINITY
                || profiles.slope[band * BINS + next] == f32::NEG_INFINITY
            {
                continue;
            }
            corner(&mut out, band, b, true);
            corner(&mut out, band, b, false);
            corner(&mut out, band, next, true);
            corner(&mut out, band, next, true);
            corner(&mut out, band, b, false);
            corner(&mut out, band, next, false);
        }
    }
    out
}

/// A band's outline: the eye it was worked out from, and its faces' corners.
type Band = ([f64; 3], Vec<[f32; 3]>);

/// The skyline as the eye moves: its grids, made again when the eye's gone far enough, and each
/// band's outline, worked out again when the eye's moved far enough for that band.
#[derive(Default)]
pub struct Skyline {
    start_ft: f64,
    /// The continent's platters, all of them.
    platters: HashMap<(i64, i64), Arc<Platter>>,
    near: Option<((i64, i64), Grid)>,
    far: Option<Grid>,
    /// Each band's eye and faces, nearest first.
    bands: [Option<Band>; BANDS],
}

impl Skyline {
    /// The skyline of the land in `platters`, a continent's.
    pub fn new(platters: Platters) -> Skyline {
        Skyline {
            platters: platters.into_iter().collect(),
            ..Default::default()
        }
    }

    /// The skyline's faces from `eye`, its nearest band starting `start_ft` off, or None where
    /// they're as they were.
    pub fn update(&mut self, eye: [f64; 3], start_ft: f64) -> Option<Vec<[f32; 3]>> {
        let tile = (
            (eye[0] / TILE_FT).floor() as i64,
            (eye[2] / TILE_FT).floor() as i64,
        );
        let mut changed = false;
        if self.start_ft != start_ft {
            self.start_ft = start_ft;
            changed = true;
        }
        if self
            .near
            .as_ref()
            .is_none_or(|(c, _)| (tile.0 - c.0).abs().max((tile.1 - c.1).abs()) > RECENTRE_TILES)
        {
            let read = |tx: i64, tz: i64| {
                let (at, index) = platter_of(tx, tz);
                self.platters.get(&at)?.tiles.get(&index)
            };
            self.near = Some((tile, near_grid(read, tile, NEAR_TILES)));
            let mut read: Vec<_> = self.platters.iter().map(|(at, p)| (*at, &**p)).collect();
            read.sort_by_key(|(at, _)| (at.1, at.0));
            self.far = Some(far_grid(&read, inside_near(tile, NEAR_TILES)));
            changed = true;
        }
        let bands = bands_ft(start_ft);
        let moved = |from: [f64; 3]| (eye[0] - from[0]).hypot(eye[1] - from[1]).hypot(eye[2] - from[2]);
        let redo: [bool; BANDS] = std::array::from_fn(|k| {
            changed
                || self.bands[k]
                    .as_ref()
                    .is_none_or(|(at, _)| moved(*at) >= bands[k] * REDO_SHARE)
        });
        if !redo.contains(&true) {
            return None;
        }
        let grids = [
            &self.near.as_ref().expect("just made").1,
            self.far.as_ref().expect("just made"),
        ];
        let profiles = horizon_profiles(&grids, eye, &bands, &redo);
        for k in (0..BANDS).filter(|&k| redo[k]) {
            let only: [bool; BANDS] = std::array::from_fn(|j| j == k);
            self.bands[k] = Some((eye, profile_faces(&profiles, eye, &only)));
        }
        // Furthest first, so nearer bands drawn after cover them.
        Some(
            self.bands
                .iter()
                .rev()
                .flat_map(|band| band.as_ref().map(|(_, faces)| faces.as_slice()).unwrap_or(&[]))
                .copied()
                .collect(),
        )
    }
}
