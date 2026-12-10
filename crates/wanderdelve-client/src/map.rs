//! The map's picture and fog, ports of the old client's `map.js` and `mapFog.js`.
//!
//! The picture is each platter's tiles' parts, 64 ft a pixel: blue where wet, else land darkened
//! by how much of it is too steep to climb. Walking into a location discovers it, and the map
//! then shows its region. In a zone everything else is fogged: land in no region takes the fog of
//! the nearest region in its zone, and a zone with no regions is fogged whole. Outside every zone
//! there's no fog. The fog is worked out on a grid, then blurred so its edges are soft, and painted
//! into the picture as parchment that lets only the water show through.

use std::collections::BTreeSet;

use egui::{Color32, ColorImage, Pos2, Rect, Vec2};
use wanderdelve_ground::plate::TILE_FT;
use wanderdelve_ground::platter::{PLATTER_TILES, Platter, STEEP_STEPS};
use wanderdelve_world::zones::{Location, Zone};

/// A tile's parts a side, and the feet a part, a pixel of the picture.
pub const TILE_PARTS: usize = 8;
pub const PART_FT: f64 = TILE_FT / TILE_PARTS as f64;
/// A platter's picture's pixels a side, and its feet.
pub const PLATTER_PX: usize = PLATTER_TILES as usize * TILE_PARTS;
pub const PLATTER_FT: f64 = PLATTER_TILES as f64 * TILE_FT;

/// The fog's cells, at their finest, and how many there can be before they grow.
pub const FOG_FT: f64 = 64.0;
const MOST_CELLS: f64 = 2_000_000.0;
/// How far the fog's edge fades in, and how many box blurs it takes.
const FEATHER_FT: f64 = 160.0;
const BLUR_PASSES: usize = 3;

const LAND: [u8; 3] = [233, 226, 206];
const STEEP: [u8; 3] = [96, 86, 76];
const WATER: [u8; 3] = [140, 178, 206];
const PARCHMENT: [u8; 3] = [228, 214, 181];
/// Water under the fog, faintly inked in.
const WATER_INK: [u8; 3] = [178, 182, 168];

/// The fog on a grid round the zones: each cell's fog, 0 clear to 255 fogged, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Fog {
    pub alpha: Vec<u8>,
    pub w: usize,
    pub h: usize,
    pub x0: f64,
    pub z0: f64,
    pub ft: f64,
}

impl Fog {
    /// How fogged a spot is, 0 to 1.
    pub fn at(&self, x: f64, z: f64) -> f32 {
        let i = ((x - self.x0) / self.ft).floor();
        let j = ((z - self.z0) / self.ft).floor();
        if i < 0.0 || j < 0.0 || i >= self.w as f64 || j >= self.h as f64 {
            return 0.0;
        }
        self.alpha[j as usize * self.w + i as usize] as f32 / 255.0
    }
}

/// The fog over a continent's zones, with the locations whose ids are in `found` discovered, or
/// None with no zones.
pub fn fog(zones: &[Zone], locations: &[Location], found: &BTreeSet<String>, ft: f64) -> Option<Fog> {
    let all: Vec<[f64; 2]> = zones.iter().flat_map(|z| z.points.iter().copied()).collect();
    if all.is_empty() {
        return None;
    }
    let (mut x0, mut z0, mut x1, mut z1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for [x, z] in all {
        (x0, z0, x1, z1) = (x0.min(x), z0.min(z), x1.max(x), z1.max(z));
    }
    let pad = FEATHER_FT * 2.0;
    (x0, z0, x1, z1) = (x0 - pad, z0 - pad, x1 + pad, z1 + pad);
    let ft = ft.max(((x1 - x0) * (z1 - z0) / MOST_CELLS).sqrt().ceil());
    let w = ((x1 - x0) / ft).ceil() as usize;
    let h = ((z1 - z0) / ft).ceil() as usize;
    let grid = Grid { w, h, x0, z0, ft };

    // Which zone each cell's in, 1 up, and each region's state: 1 clear, 2 fogged, 0 none.
    let mut zone = vec![0usize; w * h];
    for (k, z) in zones.iter().enumerate() {
        grid.fill(&z.points, |i| zone[i] = k + 1);
    }
    // A region belongs to the zone most of it's in, and marks no cell of another, so one that
    // strays over a zone's edge can't clear a neighbour.
    let mut state = vec![0u8; w * h];
    for l in locations.iter().filter(|l| !l.region.is_empty()) {
        let mut cells = Vec::new();
        grid.fill(&l.region, |i| {
            if zone[i] > 0 {
                cells.push(i);
            }
        });
        let mut counts = std::collections::BTreeMap::new();
        for &i in &cells {
            *counts.entry(zone[i]).or_insert(0) += 1;
        }
        let Some((&home, _)) = counts.iter().max_by_key(|(z, n)| (**n, std::cmp::Reverse(**z))) else {
            continue;
        };
        let open = if found.contains(&l.id) { 1 } else { 2 };
        for i in cells.into_iter().filter(|&i| zone[i] == home) {
            state[i] = open;
        }
    }
    spread(w, h, &zone, &mut state);

    let mut fog: Vec<f32> = (0..w * h)
        .map(|i| if zone[i] > 0 && state[i] != 1 { 1.0 } else { 0.0 })
        .collect();
    let radius = ((FEATHER_FT / ft / 2.0).round() as usize).max(1);
    for _ in 0..BLUR_PASSES {
        fog = box_blur(&fog, w, h, radius);
    }
    Some(Fog {
        alpha: fog.iter().map(|f| (f * 255.0).round() as u8).collect(),
        w,
        h,
        x0,
        z0,
        ft,
    })
}

struct Grid {
    w: usize,
    h: usize,
    x0: f64,
    z0: f64,
    ft: f64,
}

impl Grid {
    /// Calls `each(i)` for every cell whose middle is inside the loop, even-odd, a row at a time.
    /// A middle on its left edge is in and on its right edge out, so two loops sharing an edge
    /// never share a cell.
    fn fill(&self, points: &[[f64; 2]], mut each: impl FnMut(usize)) {
        if points.len() < 3 {
            return;
        }
        let mut xs = Vec::new();
        for j in 0..self.h {
            let z = self.z0 + (j as f64 + 0.5) * self.ft;
            xs.clear();
            for k in 0..points.len() {
                let [ax, az] = points[k];
                let [bx, bz] = points[(k + 1) % points.len()];
                if (az > z) != (bz > z) {
                    xs.push(ax + (z - az) / (bz - az) * (bx - ax));
                }
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let from = ((pair[0] - self.x0) / self.ft - 0.5).ceil().max(0.0) as usize;
                let to = ((pair[1] - self.x0) / self.ft - 0.5).ceil() - 1.0;
                if to < 0.0 {
                    continue;
                }
                for i in from..=(to as usize).min(self.w - 1) {
                    each(j * self.w + i);
                }
            }
        }
    }
}

/// Gives each cell in a zone but in no region the state of the nearest region cell in its zone,
/// spreading out from every region at once. A zone with no regions keeps none, so it's fogged.
fn spread(w: usize, h: usize, zone: &[usize], state: &mut [u8]) {
    let mut queue: std::collections::VecDeque<usize> = (0..w * h).filter(|&i| state[i] > 0).collect();
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        let near = [
            (x + 1 < w).then(|| i + 1),
            (x > 0).then(|| i - 1),
            (y + 1 < h).then(|| i + w),
            (y > 0).then(|| i - w),
        ];
        for n in near.into_iter().flatten() {
            if state[n] == 0 && zone[n] == zone[i] {
                state[n] = state[i];
                queue.push_back(n);
            }
        }
    }
}

/// A box blur `radius` cells each way, across then down, edges held.
fn box_blur(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let r = radius as isize;
    let span = (radius * 2 + 1) as f32;
    let at = |v: isize, n: usize| v.clamp(0, n as isize - 1) as usize;
    let mut across = vec![0.0; w * h];
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let mut sum: f32 = (-r..=r).map(|x| row[at(x, w)]).sum();
        for x in 0..w as isize {
            across[y * w + x as usize] = sum / span;
            sum += row[at(x + r + 1, w)] - row[at(x - r, w)];
        }
    }
    let mut out = vec![0.0; w * h];
    for x in 0..w {
        let mut sum: f32 = (-r..=r).map(|y| across[at(y, h) * w + x]).sum();
        for y in 0..h as isize {
            out[y as usize * w + x] = sum / span;
            sum += across[at(y + r + 1, h) * w + x] - across[at(y - r, h) * w + x];
        }
    }
    out
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|c| (a[c] as f32 + (b[c] as f32 - a[c] as f32) * t).round() as u8)
}

/// Platter (px, pz)'s picture, a pixel a part, see-through where it has no tile, with `fog`
/// painted over it.
pub fn platter_picture(at: (i64, i64), platter: &Platter, fog: Option<&Fog>) -> ColorImage {
    let mut image = ColorImage::filled([PLATTER_PX, PLATTER_PX], Color32::TRANSPARENT);
    let (ox, oz) = (at.0 as f64 * PLATTER_FT, at.1 as f64 * PLATTER_FT);
    for (&index, tile) in &platter.tiles {
        let (ti, tj) = (index % PLATTER_TILES as usize, index / PLATTER_TILES as usize);
        for part in 0..TILE_PARTS * TILE_PARTS {
            let (pi, pj) = (
                ti * TILE_PARTS + part % TILE_PARTS,
                tj * TILE_PARTS + part / TILE_PARTS,
            );
            let wet = tile.water.as_ref().is_some_and(|w| w[part].is_some());
            let share = tile
                .steep
                .as_ref()
                .map_or(0.0, |s| s[part] as f32 / STEEP_STEPS as f32);
            let mut rgb = if wet { WATER } else { mix(LAND, STEEP, share) };
            if let Some(fog) = fog {
                let x = ox + (pi as f64 + 0.5) * PART_FT;
                let z = oz + (pj as f64 + 0.5) * PART_FT;
                let f = fog.at(x, z);
                if f > 0.0 {
                    rgb = mix(rgb, if wet { WATER_INK } else { PARCHMENT }, f);
                }
            }
            image[(pi, pj)] = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        }
    }
    image
}

/// Where the map looks and how near: the spot at its middle, in feet, and pixels a foot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub center: [f64; 2],
    pub scale: f32,
}

/// The nearest and farthest a map zooms, in pixels a foot.
pub const MIN_SCALE: f32 = 0.005;
pub const MAX_SCALE: f32 = 1.0;

impl View {
    /// The view that fits feet `lo` to `hi` into `size` pixels, with a little room round them.
    pub fn fit(lo: [f64; 2], hi: [f64; 2], size: Vec2) -> View {
        let (w, h) = ((hi[0] - lo[0]).max(1.0), (hi[1] - lo[1]).max(1.0));
        let scale = (size.x as f64 / w).min(size.y as f64 / h) as f32 * 0.9;
        View {
            center: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0],
            scale: scale.clamp(MIN_SCALE, MAX_SCALE),
        }
    }

    /// Where spot (x, z) shows in `rect`.
    pub fn to_screen(&self, rect: Rect, x: f64, z: f64) -> Pos2 {
        let c = rect.center();
        Pos2::new(
            c.x + ((x - self.center[0]) as f32) * self.scale,
            c.y + ((z - self.center[1]) as f32) * self.scale,
        )
    }

    /// The spot under point `p` in `rect`.
    pub fn to_feet(&self, rect: Rect, p: Pos2) -> [f64; 2] {
        let c = rect.center();
        [
            self.center[0] + ((p.x - c.x) / self.scale) as f64,
            self.center[1] + ((p.y - c.y) / self.scale) as f64,
        ]
    }

    /// Zooms by `factor`, keeping the spot under `p` there.
    pub fn zoom_at(&mut self, rect: Rect, p: Pos2, factor: f32) {
        let held = self.to_feet(rect, p);
        self.scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        let c = rect.center();
        self.center = [
            held[0] - ((p.x - c.x) / self.scale) as f64,
            held[1] - ((p.y - c.y) / self.scale) as f64,
        ];
    }

    /// Moves the view by a drag of `delta` pixels.
    pub fn pan(&mut self, delta: Vec2) {
        self.center[0] -= (delta.x / self.scale) as f64;
        self.center[1] -= (delta.y / self.scale) as f64;
    }
}

/// The corners round points, [lo, hi], or None with none.
pub fn bounds(points: &[[f64; 2]]) -> Option<([f64; 2], [f64; 2])> {
    let first = points.first()?;
    let mut lo = *first;
    let mut hi = *first;
    for p in points {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    Some((lo, hi))
}

/// A footpath, trail or road, as the map draws it: its kind, and its corners [x, z, width] in
/// continent feet.
#[derive(Debug, Clone, PartialEq)]
pub struct Road {
    pub kind: String,
    pub points: Vec<[f64; 3]>,
}

/// The roads of `continent`, from its `roads.json`: none if it has none or doesn't read.
pub fn roads_of(files: &wanderdelve_world::files::Files, continent: &str) -> Vec<Road> {
    let name = format!("places/continents/{continent}/roads.json");
    let read: Option<serde_json::Value> = match files.json(&name) {
        Ok(read) => read,
        Err(e) => {
            tracing::warn!("map: {name} doesn't read: {e}");
            None
        }
    };
    let Some(roads) = read.as_ref().and_then(|r| r["roads"].as_array()) else {
        return Vec::new();
    };
    roads
        .iter()
        .map(|r| Road {
            kind: r["kind"].as_str().unwrap_or("road").to_string(),
            points: r["points"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| {
                    let n = |k: usize| p.get(k).and_then(serde_json::Value::as_f64);
                    Some([n(0)?, n(1)?, n(2).unwrap_or(4.0)])
                })
                .collect(),
        })
        .filter(|r| r.points.len() >= 2)
        .collect()
}

/// Where new characters start on `continent`, from the world's origins, [x, z] in feet.
pub fn spawns_of(files: &wanderdelve_world::files::Files, continent: &str) -> Vec<[f64; 2]> {
    let info: Option<serde_json::Value> = files.json("world.json").ok().flatten();
    let Some(origins) = info.as_ref().and_then(|i| i["origins"].as_array()) else {
        return Vec::new();
    };
    origins
        .iter()
        .filter_map(|o| o["spawns"].as_array())
        .flatten()
        .filter(|s| s["continent"].as_str() == Some(continent))
        .filter_map(|s| Some([s["at"][0].as_f64()?, s["at"][1].as_f64()?]))
        .collect()
}
