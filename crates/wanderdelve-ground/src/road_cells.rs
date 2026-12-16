//! Which of a tile's cells are on a road or in a worn area, worked out from a Land's road and worn
//! records as the old builder marked them in plates (client/src/v2/roads.js roadKindAt and
//! roadTrack, v2/worn.js wornKindAt, create/renditions.js markTileCells). A cell's kind is 1 + the
//! road kind's place in ROAD_KINDS, or a worn area's, 4 earth, 5 trodden, 6 cobbles, over a road's;
//! 0 for neither. And the lines they're drawn along (`RoadCells::ways`), finer than the cells.

use serde::Deserialize;
use serde_json::Value;

use crate::geom::in_polygon;
use crate::plate::{CELL_FT, TILE_CELLS, TILE_FT};

pub const ROAD_KINDS: [&str; 3] = ["footpath", "trail", "road"];
pub const WORN_SURFACES: [&str; 3] = ["earth", "trodden", "cobbles"];

const TRACK_STEP_FT: f64 = 4.0;
/// How far its track wobbles either side of its line, in widths, and at most.
const WOBBLE: f64 = 0.25;
const WOBBLE_MAX_FT: f64 = 3.0;
const WOBBLE_WAVE_FT: f64 = 120.0;
/// How near a cell's middle a narrow road's track passes for the cell to be on it.
const ROAD_CELL_FT: f64 = 0.625 * CELL_FT;

/// How far a worn area's edge wanders where its record doesn't say, and at most.
pub const FRAY_FT: f64 = 2.0;
pub const FRAY_MAX_FT: f64 = 8.0;
/// How near its track the line a road's drawn along keeps.
const DRAWN_FT: f64 = 0.25;
/// How far past a road's edge, or a worn area's frayed one, it can still show.
pub const WAY_EDGE_FT: f64 = 3.0;

/// A road as its record has it.
#[derive(Deserialize)]
struct RoadRecord {
    kind: String,
    points: Vec<[f64; 3]>,
    #[serde(default)]
    seed: f64,
}

/// A worn area as its record has it.
#[derive(Deserialize)]
struct WornRecord {
    outline: Vec<[f64; 2]>,
    surface: String,
    #[serde(default = "fray")]
    fray: f64,
}

fn fray() -> f64 {
    FRAY_FT
}

/// A road's track: its points every TRACK_STEP_FT or so, and its width at each.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    kind: u8,
    x: Vec<f64>,
    z: Vec<f64>,
    width: Vec<f64>,
    /// Which of its points the line it's drawn along keeps.
    drawn: Vec<usize>,
    /// x0, z0, x1, z1 round it and how far it reaches.
    bounds: [f64; 4],
}

/// A worn area: its kind of cell and outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Worn {
    kind: u8,
    outline: Vec<[f64; 2]>,
    fray: f64,
    /// Round its outline and frayed edge.
    bounds: [f64; 4],
}

/// A piece of a road, as it's drawn: where it runs from and to, [x, z] in feet from the tile's
/// northwest corner, and half its width at each end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadLine {
    /// Its place in ROAD_KINDS.
    pub kind: u8,
    pub ends: [[f32; 2]; 2],
    pub half: [f32; 2],
}

/// A worn area, as it's drawn: its corners from the tile's northwest corner, in feet, and how far
/// its edge wanders in and out.
#[derive(Clone, Debug, PartialEq)]
pub struct WornShape {
    /// Its place in WORN_SURFACES.
    pub surface: u8,
    pub outline: Vec<[f32; 2]>,
    pub fray: f32,
}

/// The roads and worn areas that show on a tile. Worn areas go over roads, and later ones over
/// those before.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ways {
    pub roads: Vec<RoadLine>,
    pub worn: Vec<WornShape>,
}

/// A Land's roads and worn areas, from their records in order of id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoadCells {
    pub tracks: Vec<Track>,
    pub worn: Vec<Worn>,
}

impl RoadCells {
    /// From the Land's road and worn records, each road painting its cells as soon as it's drawn. A
    /// record that doesn't read is left out, with a warning.
    pub fn read(roads: Vec<(String, Value)>, worn: Vec<(String, Value)>) -> RoadCells {
        let mut out = RoadCells::default();
        for (id, v) in roads {
            match serde_json::from_value::<RoadRecord>(v) {
                Ok(r) if r.points.is_empty() => {}
                Ok(r) => match ROAD_KINDS.iter().position(|k| *k == r.kind) {
                    Some(k) => out.tracks.push(track(&r, k as u8 + 1)),
                    None => tracing::warn!("worlds: skipping road {id}: there's no kind {}", r.kind),
                },
                Err(e) => tracing::warn!("worlds: skipping road {id}: {e}"),
            }
        }
        for (id, v) in worn {
            match serde_json::from_value::<WornRecord>(v) {
                Ok(w) => match WORN_SURFACES.iter().position(|s| *s == w.surface) {
                    Some(s) if w.outline.len() >= 3 => {
                        let fray = w.fray.clamp(0.0, FRAY_MAX_FT);
                        out.worn.push(Worn {
                            kind: (ROAD_KINDS.len() + 1 + s) as u8,
                            bounds: bounds(w.outline.iter().map(|p| (p[0], p[1])), fray + WAY_EDGE_FT),
                            outline: w.outline,
                            fray,
                        });
                    }
                    _ => {
                        tracing::warn!("worlds: skipping worn area {id}: its outline or surface isn't whole")
                    }
                },
                Err(e) => tracing::warn!("worlds: skipping worn area {id}: {e}"),
            }
        }
        out
    }

    /// The boxes, west, north, east and south, round the roads and worn areas that are in one of
    /// `self` and `other` but not the other: where their cells may differ.
    pub fn changed(&self, other: &RoadCells) -> Vec<[f64; 4]> {
        let tracks = self.tracks.iter().filter(|t| !other.tracks.contains(t));
        let tracks = tracks.chain(other.tracks.iter().filter(|t| !self.tracks.contains(t)));
        let worn = self.worn.iter().filter(|w| !other.worn.contains(w));
        let worn = worn.chain(other.worn.iter().filter(|w| !self.worn.contains(w)));
        tracks.map(|t| t.bounds).chain(worn.map(|w| w.bounds)).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty() && self.worn.is_empty()
    }

    /// Tile (tx, tz)'s cells' kinds, row by row, or None where none is on a road or worn.
    pub fn tile(&self, tx: i64, tz: i64) -> Option<Vec<u8>> {
        let (x0, z0) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
        let over = |b: &[f64; 4]| b[0] <= x0 + TILE_FT && b[2] >= x0 && b[1] <= z0 + TILE_FT && b[3] >= z0;
        let tracks: Vec<Near> = self
            .tracks
            .iter()
            .filter(|t| over(&t.bounds))
            .filter_map(|t| t.near([x0, z0, x0 + TILE_FT, z0 + TILE_FT]))
            .collect();
        let worn: Vec<&Worn> = self.worn.iter().filter(|w| over(&w.bounds)).collect();
        if tracks.is_empty() && worn.is_empty() {
            return None;
        }
        let mut out = vec![0u8; TILE_CELLS * TILE_CELLS];
        for j in 0..TILE_CELLS {
            let z = z0 + (j as f64 + 0.5) * CELL_FT;
            for i in 0..TILE_CELLS {
                let x = x0 + (i as f64 + 0.5) * CELL_FT;
                let worn = worn
                    .iter()
                    .rev()
                    .find(|w| {
                        let b = &w.bounds;
                        x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3] && in_polygon(&w.outline, [x, z])
                    })
                    .map(|w| w.kind);
                out[j * TILE_CELLS + i] = worn.unwrap_or_else(|| {
                    tracks
                        .iter()
                        .filter(|t| t.on(x, z))
                        .map(|t| t.kind)
                        .max()
                        .unwrap_or(0)
                });
            }
        }
        out.iter().any(|&k| k > 0).then_some(out)
    }

    /// The roads and worn areas to draw on tile (tx, tz), or None for none.
    pub fn ways(&self, tx: i64, tz: i64) -> Option<Ways> {
        let (x0, z0) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
        let over = |b: [f64; 4]| b[0] <= x0 + TILE_FT && b[2] >= x0 && b[1] <= z0 + TILE_FT && b[3] >= z0;
        let local = |x: f64, z: f64| [(x - x0) as f32, (z - z0) as f32];
        let mut ways = Ways::default();
        for t in self.tracks.iter().filter(|t| over(t.bounds)) {
            for pair in t.drawn.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let ends = [(t.x[a], t.z[a]), (t.x[b], t.z[b])];
                let reach = t.width[a].max(t.width[b]) / 2.0 + WAY_EDGE_FT;
                if over(bounds(ends.into_iter(), reach)) {
                    ways.roads.push(RoadLine {
                        kind: t.kind - 1,
                        ends: ends.map(|(x, z)| local(x, z)),
                        half: [a, b].map(|k| (t.width[k] / 2.0) as f32),
                    });
                }
            }
        }
        for w in self.worn.iter().filter(|w| over(w.bounds)) {
            ways.worn.push(WornShape {
                surface: w.kind - ROAD_KINDS.len() as u8 - 1,
                outline: w.outline.iter().map(|p| local(p[0], p[1])).collect(),
                fray: w.fray as f32,
            });
        }
        (ways != Ways::default()).then_some(ways)
    }
}

/// A track's segments near a tile: those that come close enough to mark a cell of it.
struct Near<'a> {
    track: &'a Track,
    /// Each segment's index and its box, padded by how far it marks cells.
    segments: Vec<(usize, [f64; 4])>,
    kind: u8,
}

/// The track a road of `kind` with these points ([x, z, width] each) and seed runs down, or None
/// for a kind there isn't or no points.
pub fn road_track(points: &[[f64; 3]], kind: &str, seed: f64) -> Option<Track> {
    let k = ROAD_KINDS.iter().position(|k| *k == kind)?;
    (!points.is_empty()).then(|| {
        track(
            &RoadRecord {
                kind: kind.to_string(),
                points: points.to_vec(),
                seed,
            },
            k as u8 + 1,
        )
    })
}

impl Track {
    /// Its points, [x, z, width] each, every 4 ft or so.
    pub fn points(&self) -> Vec<[f64; 3]> {
        (0..self.x.len())
            .map(|k| [self.x[k], self.z[k], self.width[k]])
            .collect()
    }

    /// West, north, east and south round the cells it marks.
    pub fn bounds(&self) -> [f64; 4] {
        self.bounds
    }

    /// How far from its line it marks cells, at most.
    fn pad(&self) -> f64 {
        (self.width.iter().copied().fold(0.0, f64::max) / 2.0).max(ROAD_CELL_FT)
    }

    /// Its segments that could mark a cell in `bounds`, or None for none.
    fn near(&self, b: [f64; 4]) -> Option<Near<'_>> {
        let pad = self.pad();
        let segments: Vec<(usize, [f64; 4])> = (1..self.x.len())
            .map(|k| {
                let (x0, x1) = (
                    self.x[k - 1].min(self.x[k]) - pad,
                    self.x[k - 1].max(self.x[k]) + pad,
                );
                let (z0, z1) = (
                    self.z[k - 1].min(self.z[k]) - pad,
                    self.z[k - 1].max(self.z[k]) + pad,
                );
                (k, [x0, z0, x1, z1])
            })
            .filter(|(_, s)| s[0] <= b[2] && s[2] >= b[0] && s[1] <= b[3] && s[3] >= b[1])
            .collect();
        (!segments.is_empty()).then_some(Near {
            track: self,
            segments,
            kind: self.kind,
        })
    }
}

impl Near<'_> {
    /// Whether a cell's middle (x, z) is on the track: its nearest point within half its width
    /// there, or ROAD_CELL_FT for a narrower one. Only segments that come that near count, which
    /// finds the same nearest one when it's near enough to count.
    fn on(&self, x: f64, z: f64) -> bool {
        let t = self.track;
        let mut best: Option<(f64, f64)> = None;
        for &(k, s) in &self.segments {
            if x < s[0] || x > s[2] || z < s[1] || z > s[3] {
                continue;
            }

            let (ax, az, bx, bz) = (t.x[k - 1], t.z[k - 1], t.x[k], t.z[k]);
            let (dx, dz) = (bx - ax, bz - az);
            let length = dx.hypot(dz);
            let u = if length > 0.0 {
                (((x - ax) * dx + (z - az) * dz) / (length * length)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = (ax + dx * u - x).hypot(az + dz * u - z);
            if best.is_some_and(|(nearest, _)| d >= nearest) {
                continue;
            }
            best = Some((d, t.width[k - 1] + (t.width[k] - t.width[k - 1]) * u));
        }
        best.is_some_and(|(d, width)| d <= (width / 2.0).max(ROAD_CELL_FT))
    }
}

fn bounds(points: impl Iterator<Item = (f64, f64)>, pad: f64) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for (x, z) in points {
        b = [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)];
    }
    [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad]
}

/// The kind's corners' rounding, as times its width.
fn corner_of(kind: u8) -> f64 {
    if kind == 1 { 6.0 } else { 8.0 }
}

/// A road's track (roadTrack): its line rounded at each corner, wobbling either side of it as its
/// seed has it.
fn track(r: &RoadRecord, kind: u8) -> Track {
    let line = rounded(&r.points, corner_of(kind));
    let t = lengths(line.iter().map(|p| (p[0], p[1])));
    let total = *t.last().expect("a line has points");
    let (mut x, mut z, mut width) = (Vec::new(), Vec::new(), Vec::new());
    for k in 0..line.len() {
        let [px, pz, w] = line[k];
        let (a, b) = (line[k.saturating_sub(1)], line[(k + 1).min(line.len() - 1)]);
        let d = match (b[0] - a[0]).hypot(b[1] - a[1]) {
            0.0 => 1.0,
            d => d,
        };
        // Less near its ends, which stay where they're drawn.
        let ends = (t[k].min(total - t[k]) / (3.0 * w)).min(1.0);
        let off = (WOBBLE * w).min(WOBBLE_MAX_FT)
            * wave(t[k] / WOBBLE_WAVE_FT, r.seed)
            * ends
            * ends
            * (3.0 - 2.0 * ends);
        x.push(px - ((b[1] - a[1]) / d) * off);
        z.push(pz + ((b[0] - a[0]) / d) * off);
        width.push(w);
    }
    let reach =
        r.points.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max) / 2.0 + WOBBLE_MAX_FT + CELL_FT;
    Track {
        kind,
        bounds: bounds(x.iter().copied().zip(z.iter().copied()), reach),
        drawn: simplified(&x, &z, &width),
        x,
        z,
        width,
    }
}

/// Which of a line's points keep it, and its half widths, within DRAWN_FT of all of them
/// (Douglas-Peucker), in order.
fn simplified(x: &[f64], z: &[f64], width: &[f64]) -> Vec<usize> {
    let last = x.len() - 1;
    let mut keep = vec![0, last];
    let mut runs = vec![(0, last)];
    while let Some((a, b)) = runs.pop() {
        let (dx, dz) = (x[b] - x[a], z[b] - z[a]);
        let square = dx * dx + dz * dz;
        let off = |k: usize| {
            let u = if square > 0.0 {
                (((x[k] - x[a]) * dx + (z[k] - z[a]) * dz) / square).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let aside = (x[a] + dx * u - x[k]).hypot(z[a] + dz * u - z[k]);
            aside.max((width[a] + (width[b] - width[a]) * u - width[k]).abs() / 2.0)
        };
        let far = (a + 1..b).map(|k| (off(k), k)).max_by(|p, q| p.0.total_cmp(&q.0));
        if let Some((d, k)) = far
            && d > DRAWN_FT
        {
            keep.push(k);
            runs.extend([(a, k), (k, b)]);
        }
    }
    keep.sort_unstable();
    keep
}

/// A wave from -1 to 1 at `phase` (in waves), not quite regular, by `seed`.
fn wave(phase: f64, seed: f64) -> f64 {
    let a = (seed * 12.9898).sin() * 43758.5453;
    let b = (seed * 78.233).sin() * 12345.6789;
    0.65 * (std::f64::consts::TAU * phase + a).sin() + 0.35 * (std::f64::consts::TAU * 1.73 * phase + b).sin()
}

fn lengths(line: impl Iterator<Item = (f64, f64)>) -> Vec<f64> {
    let mut t = Vec::new();
    let mut last: Option<(f64, f64)> = None;
    for (x, z) in line {
        t.push(match (last, t.last()) {
            (Some((lx, lz)), Some(&tl)) => tl + (x - lx).hypot(z - lz),
            _ => 0.0,
        });
        last = Some((x, z));
    }
    t
}

fn unit(x: f64, z: f64) -> (f64, f64) {
    let d = match x.hypot(z) {
        0.0 => 1.0,
        d => d,
    };
    (x / d, z / d)
}

/// `points` as a line every TRACK_STEP_FT or so, each corner rounded into an arc at least
/// `corner` widths across, smaller where its sides are too short for that.
fn rounded(points: &[[f64; 3]], corner: f64) -> Vec<[f64; 3]> {
    let two;
    let points = if points.len() < 2 {
        two = [points[0], points[0]];
        &two[..]
    } else {
        points
    };
    struct Turn {
        from: [f64; 2],
        to: [f64; 2],
        at: [f64; 3],
    }
    let turns: Vec<Option<Turn>> = (0..points.len())
        .map(|k| {
            if k == 0 || k == points.len() - 1 {
                return None;
            }
            let (p, a, b) = (points[k], points[k - 1], points[k + 1]);
            let (ux, uz) = unit(p[0] - a[0], p[1] - a[1]);
            let (vx, vz) = unit(b[0] - p[0], b[1] - p[1]);
            let angle = (ux * vx + uz * vz).clamp(-1.0, 1.0).acos();
            if angle < 1e-3 {
                return None;
            }
            let room = (p[0] - a[0])
                .hypot(p[1] - a[1])
                .min((b[0] - p[0]).hypot(b[1] - p[1]))
                / 2.0;
            let back = room.min((corner * p[2]) / 2.0 * (angle / 2.0).tan());
            Some(Turn {
                from: [p[0] - ux * back, p[1] - uz * back],
                to: [p[0] + vx * back, p[1] + vz * back],
                at: p,
            })
        })
        .collect();
    let mut line = Vec::new();
    let run = |a: [f64; 2], b: [f64; 2], wa: f64, wb: f64, first: bool, line: &mut Vec<[f64; 3]>| {
        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / TRACK_STEP_FT).ceil().max(1.0) as usize;
        for m in if first { 0 } else { 1 }..=n {
            let f = m as f64 / n as f64;
            line.push([
                a[0] + (b[0] - a[0]) * f,
                a[1] + (b[1] - a[1]) * f,
                wa + (wb - wa) * f,
            ]);
        }
    };
    let mut from = points[0];
    for k in 1..points.len() {
        let p = points[k];
        match &turns[k] {
            Some(turn) => {
                run([from[0], from[1]], turn.from, from[2], p[2], k == 1, &mut line);
                let n = ((turn.to[0] - turn.from[0]).hypot(turn.to[1] - turn.from[1]) / TRACK_STEP_FT)
                    .ceil()
                    .max(2.0) as usize;
                for m in 1..=n {
                    let u = m as f64 / n as f64;
                    let at = |c: usize| {
                        (1.0 - u) * (1.0 - u) * turn.from[c]
                            + 2.0 * (1.0 - u) * u * turn.at[c]
                            + u * u * turn.to[c]
                    };
                    line.push([at(0), at(1), p[2]]);
                }
                from = [turn.to[0], turn.to[1], p[2]];
            }
            None => {
                run([from[0], from[1]], [p[0], p[1]], from[2], p[2], k == 1, &mut line);
                from = p;
            }
        }
    }
    line
}
