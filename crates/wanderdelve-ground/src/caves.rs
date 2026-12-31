//! Caves (.agents/formats.md): the cave networks the cave layout lists, each with its box, as the
//! game has them: by their bakes and the objects placed in them. A network with no bake isn't in
//! the game. A character stands on a baked network's floors and can't walk into its rock.
//!
//! A World package keeps only a network's voxels: its bake (baking.rs) and the mouths its entrances
//! open in the ground (entrance_mouths.rs) are worked out from them as the ground loads, once.
//!
//! A bake (client/src/v2/caveBakeFile.js) is a network's mesh, the rock as players meet it, baked
//! from its voxels by the editor, a line per 256 ft section. Where things meet it follows
//! client/src/v2/caveBakeIndex.js step for step, so the client and the game server agree: the
//! faces a vertical line crosses, and the air they bound; its floors; and whether a face is between
//! two points. A section's faces are kept in 8 ft bins, on one grid across sections, 4 ft off their
//! edges.
//!
//! Every face is wound to face the air, so the faces a vertical line crosses, lowest first, tell the
//! air apart from the rock: an up-facing face (a floor) starts air over it and a down-facing one (a
//! ceiling) ends it. Over the ground there's no bake: it's sky.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::Deserialize;

use crate::baking::{Network, bake};
use crate::entrance_mouths::{entrance_mouth, mouth_tiles};
use crate::faces::{face_height, splits_down};
use crate::joins::{self, Join, Piece, joined};
use crate::mouths::Mouth;
use crate::mouths::PIECE_FT;
use crate::placements::Placement;
use crate::plate::CELL_FT;
use crate::{BODY_HEIGHTS, Error, Ground, Result, TILE_FT};
use wanderdelve_source::grid::{CELLS as GRID_CELLS, CORNERS as GRID_CORNERS};

/// The editor's voxels, which bakes are made from: their grid sets how far a bake reaches.
pub(crate) const VOXEL_FT: f64 = 4.0;
/// A line of a bake holds a section, the 256 ft squares from its network's origin.
const BAKE_SECTION_FT: i64 = 256;

const BAKE_BIN_FT: f64 = 8.0;
/// How far a section's faces may reach past its edges, smoothed.
const BAKE_SPILL_FT: f64 = 4.0;
const BAKE_BINS: i64 = (BAKE_SECTION_FT + 2 * BAKE_SPILL_FT as i64) / BAKE_BIN_FT as i64;
const BAKE_SECTION_BIN: i64 = BAKE_SECTION_FT / BAKE_BIN_FT as i64;
/// The least a face's normal rises to be a floor.
pub(crate) const BAKE_FLOOR_UP: f64 = 0.05;
/// The least a face's normal rises or falls for a vertical line to cross it.
const BAKE_LEVEL: f64 = 1e-6;
/// How near two crossings are to be one, on an edge two faces share.
const BAKE_SAME_FT: f64 = 1e-3;
/// How near an end of a line of sight a face is to not be between them.
const BAKE_END_FT: f64 = 1e-3;

/// How far over the ground a bake's floor may be, smoothed at a mouth, and still be stood on
/// (client/src/create/caves.js's BAKED_OVER_FT).
pub(crate) const BAKED_OVER_FT: f64 = 2.0;
/// How far past its network's box a bake reaches: a section's spill, and the ground it draws
/// inside a mouth past the air that opens it, as far as 2 columns past it and a column's corner
/// more.
pub(crate) const BAKE_REACH_FT: f64 = BAKE_SPILL_FT + 3.0 * VOXEL_FT;
/// How far under the ground's top a character has to be to be in a cave
/// (client/src/play/music.js's UNDERGROUND_FT).
const UNDERGROUND_FT: f64 = 4.0;
/// How far inside a cave's air, clear of its floor and ceiling, a point is to be out of the rock.
const IN_AIR_FT: f64 = 1.0;
/// How near a slab a point under the ground is to be in what's built there rather than in rock.
const BUILT_FT: f64 = 10.0;
/// How far under the ground feet can be and still be on it.
const GROUND_SLACK_FT: f64 = 2.0;

/// What Ground::enters says a move runs into in a cave's rock.
pub const CAVE_ROCK: &str = "a cave's rock";

/// A cave network's slug, its file's box and its origin, the point its files are kept from, as the
/// cave layout lists them.
#[derive(Debug, Clone, Deserialize)]
pub struct CaveBox {
    pub slug: String,
    #[serde(rename = "box")]
    pub bounds: Option<[i64; 6]>,
    #[serde(default)]
    pub origin: [i64; 3],
    /// Dug by hand rather than natural, which changes how its rock looks.
    #[serde(default)]
    pub hewn: bool,
    /// The cave theme it's drawn in (`cave_themes`), None for plain.
    #[serde(default)]
    pub theme: Option<String>,
}

/// A network's bake: its sections by [sx, sz], from its network's origin, in continent feet.
#[derive(Clone)]
pub struct CaveBake {
    origin: [i64; 3],
    pub(crate) sections: HashMap<(i64, i64), BakeSection>,
}

impl CaveBake {
    /// The bake of a network baked as the ground loads, its origin `origin`.
    pub fn of(origin: [i64; 3], baked: HashMap<(i64, i64), crate::baking::Baked>) -> CaveBake {
        let sections = baked
            .into_iter()
            .map(|((sx, sz), b)| {
                let mut s = BakeSection {
                    positions: b.positions.iter().map(|&v| f64::from(v)).collect(),
                    indices: b.indices,
                    bins: Vec::new(),
                };
                s.bin(
                    (origin[0] + sx * BAKE_SECTION_FT) as f64,
                    (origin[2] + sz * BAKE_SECTION_FT) as f64,
                );
                ((sx, sz), s)
            })
            .collect();
        CaveBake { origin, sections }
    }

    /// This bake with the blocks of `pieces` cut out of it.
    pub fn cut(&self, pieces: &[Arc<Piece>]) -> CaveBake {
        let sections = self.sections.iter().map(|(&(sx, sz), s)| {
            let (mut positions, mut indices) = (s.positions.clone(), s.indices.clone());
            for piece in pieces {
                if let Some(left) = piece.cut(&positions, &indices) {
                    (positions, indices) = left;
                }
            }
            let mut cut = BakeSection {
                positions,
                indices,
                bins: Vec::new(),
            };
            cut.bin(
                (self.origin[0] + sx * BAKE_SECTION_FT) as f64,
                (self.origin[2] + sz * BAKE_SECTION_FT) as f64,
            );
            ((sx, sz), cut)
        });
        CaveBake {
            origin: self.origin,
            sections: sections.collect(),
        }
    }

    /// What hangs in front of the openings of `pieces`, seen from behind (`Piece::backs`).
    pub fn backs(&self, pieces: &[Arc<Piece>]) -> (Vec<f64>, Vec<u32>) {
        let mut out = (Vec::new(), Vec::new());
        for piece in pieces {
            for s in self.sections.values() {
                piece.backs(&s.positions, &s.indices, &mut out);
            }
        }
        out
    }

    /// Section (sx, sz)'s corners and triangles.
    pub fn section(&self, sx: i64, sz: i64) -> Option<(&[f64], &[u32])> {
        self.sections
            .get(&(sx, sz))
            .map(|s| (s.positions.as_slice(), s.indices.as_slice()))
    }

    /// Each section's mesh, in continent feet: three numbers a corner, and three corners a
    /// triangle, wound to face the air.
    pub fn meshes(&self) -> impl Iterator<Item = (&[f64], &[u32])> {
        self.sections
            .values()
            .map(|s| (s.positions.as_slice(), s.indices.as_slice()))
    }
}

/// A section's mesh, in continent feet: three numbers a corner, and three corners a triangle,
/// wound to face the air, and its triangles by bin, by their first index.
#[derive(Clone)]
pub(crate) struct BakeSection {
    pub(crate) positions: Vec<f64>,
    pub(crate) indices: Vec<u32>,
    bins: Vec<Vec<u32>>,
}

/// Where a vertical line crosses a face: its height there, how steep it is, rise over run, and the
/// y of its unit normal.
#[derive(Debug, Clone, Copy)]
pub struct BakeCrossing {
    pub height: f64,
    pub slope: f64,
    pub up: f64,
}

/// A cave network's entrance, as its layout keeps it: its id, its network, the middle of its mouth
/// on the ground, in continent feet, which way it faces in, degrees (0 toward +z), and how wide it
/// is, feet.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CaveEntrance {
    pub id: String,
    pub net: String,
    pub mouth: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
    pub width: f64,
}

/// Air from a floor up to a ceiling, +Inf where it's open to the sky.
#[derive(Debug, Clone, Copy)]
pub struct BakeSpan {
    pub floor: f64,
    pub ceiling: f64,
}

/// What clutter round a tile's cave mouths grows on: the lip round each, where the ground meets
/// the mouth, and the triangles of their networks' rock within MOUTH_ROCK_FT of it whose middles are
/// in the tile, three corners a triangle, wound to face the air; all in continent feet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MouthRock {
    pub lips: Vec<[f64; 3]>,
    pub rock: Vec<[f64; 3]>,
}

/// How far from a mouth's lip its rock is kept for what grows on it.
pub const MOUTH_ROCK_FT: f64 = 20.0;

fn min3(a: f64, b: f64, c: f64) -> f64 {
    a.min(b).min(c)
}

fn max3(a: f64, b: f64, c: f64) -> f64 {
    a.max(b).max(c)
}

impl BakeSection {
    /// A mesh by itself, in no bins.
    pub(crate) fn of(positions: Vec<f64>, indices: Vec<u32>) -> BakeSection {
        BakeSection {
            positions,
            indices,
            bins: Vec::new(),
        }
    }

    /// Puts the section's triangles in its bins, by the first index of each; (x0, z0) is its
    /// northwest corner, in continent feet.
    fn bin(&mut self, x0: f64, z0: f64) {
        self.bins = vec![Vec::new(); (BAKE_BINS * BAKE_BINS) as usize];
        let p = &self.positions;
        let (ox, oz) = (x0 - BAKE_SPILL_FT, z0 - BAKE_SPILL_FT);
        let cell = |v: f64| (v / BAKE_BIN_FT).floor() as i64;
        for t in (0..self.indices.len().saturating_sub(2)).step_by(3) {
            let (a, b, c) = (
                self.indices[t] as usize * 3,
                self.indices[t + 1] as usize * 3,
                self.indices[t + 2] as usize * 3,
            );
            let (i0, i1) = (
                cell(min3(p[a], p[b], p[c]) - ox),
                cell(max3(p[a], p[b], p[c]) - ox),
            );
            let (j0, j1) = (
                cell(min3(p[a + 2], p[b + 2], p[c + 2]) - oz),
                cell(max3(p[a + 2], p[b + 2], p[c + 2]) - oz),
            );
            for j in j0.max(0)..=j1.min(BAKE_BINS - 1) {
                for i in i0.max(0)..=i1.min(BAKE_BINS - 1) {
                    self.bins[(j * BAKE_BINS + i) as usize].push(t as u32);
                }
            }
        }
    }

    fn corners(&self, t: u32) -> (usize, usize, usize) {
        let t = t as usize;
        (
            self.indices[t] as usize * 3,
            self.indices[t + 1] as usize * 3,
            self.indices[t + 2] as usize * 3,
        )
    }
}

/// floor(v / by) as a whole number.
fn feet_div(v: f64, by: i64) -> i64 {
    (v / by as f64).floor() as i64
}

impl CaveBake {
    /// Whether it has rock in section (sx, sz).
    fn has_rock(&self, sx: i64, sz: i64) -> bool {
        self.sections
            .get(&(sx, sz))
            .is_some_and(|s| !s.indices.is_empty())
    }

    /// The faces a vertical line at continent feet (x, z) crosses, lowest first; those crossed on an
    /// edge two faces share, once.
    pub fn crossings(&self, x: f64, z: f64) -> Vec<BakeCrossing> {
        let mut out = Vec::new();
        let (lx, lz) = (x - self.origin[0] as f64, z - self.origin[2] as f64); // from the origin
        let (sx0, sz0) = (
            feet_div(lx - BAKE_SPILL_FT, BAKE_SECTION_FT),
            feet_div(lz - BAKE_SPILL_FT, BAKE_SECTION_FT),
        );
        let (sx1, sz1) = (
            feet_div(lx + BAKE_SPILL_FT, BAKE_SECTION_FT),
            feet_div(lz + BAKE_SPILL_FT, BAKE_SECTION_FT),
        );
        for sz in sz0..=sz1 {
            for sx in sx0..=sx1 {
                let Some(s) = self.sections.get(&(sx, sz)) else {
                    continue;
                };
                let i = ((lx - (sx * BAKE_SECTION_FT) as f64 + BAKE_SPILL_FT) / BAKE_BIN_FT).floor() as i64;
                let j = ((lz - (sz * BAKE_SECTION_FT) as f64 + BAKE_SPILL_FT) / BAKE_BIN_FT).floor() as i64;
                if i < 0 || j < 0 || i >= BAKE_BINS || j >= BAKE_BINS {
                    continue;
                }
                for &t in &s.bins[(j * BAKE_BINS + i) as usize] {
                    let (a, b, c) = s.corners(t);
                    let up = face_normal_y(&s.positions, a, b, c);
                    if up.abs() <= BAKE_LEVEL {
                        continue;
                    }
                    if let Some((height, slope)) = face_over(&s.positions, a, b, c, x, z) {
                        out.push(BakeCrossing { height, slope, up });
                    }
                }
            }
        }
        out.sort_by(|a, b| a.height.total_cmp(&b.height));
        let mut kept: Vec<BakeCrossing> = Vec::new();
        for (n, c) in out.iter().enumerate() {
            let same = out[..n].iter().any(|d| {
                d.up.is_sign_negative() == c.up.is_sign_negative() && c.height - d.height <= BAKE_SAME_FT
            });
            if !same {
                kept.push(*c);
            }
        }
        kept
    }

    /// The bake's air a vertical line at (x, z) meets, lowest first.
    pub fn column(&self, x: f64, z: f64) -> Vec<BakeSpan> {
        let mut spans = Vec::new();
        let mut floor = None;
        for c in self.crossings(x, z) {
            if c.up > 0.0 {
                floor = Some(c.height);
            } else if let Some(f) = floor.take() {
                spans.push(BakeSpan {
                    floor: f,
                    ceiling: c.height,
                });
            }
        }
        if let Some(f) = floor {
            spans.push(BakeSpan {
                floor: f,
                ceiling: f64::INFINITY,
            });
        }
        spans
    }

    /// The bake's floors at (x, z), the faces turned up to the air, lowest first.
    pub fn floors_at(&self, x: f64, z: f64) -> Vec<BakeCrossing> {
        self.crossings(x, z)
            .into_iter()
            .filter(|c| c.up > BAKE_FLOOR_UP)
            .collect()
    }

    /// Whether no face is between a and b, a face at either end not counting. It looks only in the
    /// bins the line crosses, stepping from one to the next (Amanatides and Woo's walk).
    pub fn clear(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if length < 1e-9 {
            return true;
        }
        let dir = [d[0] / length, d[1] / length, d[2] / length];
        let mut seen = HashSet::new();
        // the origin is a whole number of bins across, so the bins are on one grid however it moves
        let (bx, bz) = (
            self.origin[0] / BAKE_BIN_FT as i64,
            self.origin[2] / BAKE_BIN_FT as i64,
        );
        let mut blocked = |gx: i64, gz: i64| {
            let (lx, lz) = (gx - bx, gz - bz); // bins from the origin
            for sz in [
                lz.div_euclid(BAKE_SECTION_BIN),
                (lz - 1).div_euclid(BAKE_SECTION_BIN),
            ] {
                for sx in [
                    lx.div_euclid(BAKE_SECTION_BIN),
                    (lx - 1).div_euclid(BAKE_SECTION_BIN),
                ] {
                    if !seen.insert((sx, sz, gx, gz)) {
                        continue;
                    }
                    let (i, j) = (lx - sx * BAKE_SECTION_BIN, lz - sz * BAKE_SECTION_BIN);
                    let Some(s) = self.sections.get(&(sx, sz)) else {
                        continue;
                    };
                    if i < 0 || j < 0 || i >= BAKE_BINS || j >= BAKE_BINS {
                        continue;
                    }
                    for &t in &s.bins[(j * BAKE_BINS + i) as usize] {
                        let (a, b, c) = s.corners(t);
                        if let Some(at) = face_meet(&s.positions, a, b, c, from, dir)
                            && at > BAKE_END_FT
                            && at < length - BAKE_END_FT
                        {
                            return true;
                        }
                    }
                }
            }
            false
        };
        let cell = |v: f64| ((v + BAKE_SPILL_FT) / BAKE_BIN_FT).floor() as i64;
        let (mut gx, mut gz) = (cell(from[0]), cell(from[2]));
        let (ex, ez) = (cell(to[0]), cell(to[2]));
        let sign = |v: f64| {
            if v > 0.0 {
                1
            } else if v < 0.0 {
                -1
            } else {
                0
            }
        };
        let (step_x, step_z) = (sign(d[0]), sign(d[2]));
        let next = |g: i64, step: i64, from: f64, dv: f64| {
            if step == 0 {
                return f64::INFINITY;
            }
            let edge = if step > 0 { g + 1 } else { g };
            (edge as f64 * BAKE_BIN_FT - BAKE_SPILL_FT - from) / dv
        };
        let (mut tx, mut tz) = (next(gx, step_x, from[0], d[0]), next(gz, step_z, from[2], d[2]));
        let dtx = if step_x != 0 {
            BAKE_BIN_FT / d[0].abs()
        } else {
            f64::INFINITY
        };
        let dtz = if step_z != 0 {
            BAKE_BIN_FT / d[2].abs()
        } else {
            f64::INFINITY
        };
        loop {
            if blocked(gx, gz) {
                return false;
            }
            if gx == ex && gz == ez {
                return true;
            }
            if tx < tz {
                gx += step_x;
                tx += dtx;
            } else {
                gz += step_z;
                tz += dtz;
            }
            if tx.min(tz) > 1.0 + 1e-9 && (gx != ex || gz != ez) {
                return !blocked(gx, gz);
            }
        }
    }
}

/// The y of triangle a, b, c's unit normal (offsets into p), wound to face the air.
pub(crate) fn face_normal_y(p: &[f64], a: usize, b: usize, c: usize) -> f64 {
    let (ux, uy, uz) = (p[b] - p[a], p[b + 1] - p[a + 1], p[b + 2] - p[a + 2]);
    let (wx, wy, wz) = (p[c] - p[a], p[c + 1] - p[a + 1], p[c + 2] - p[a + 2]);
    let (nx, ny, nz) = (uy * wz - uz * wy, uz * wx - ux * wz, ux * wy - uy * wx);
    let l = (nx * nx + ny * ny + nz * nz).sqrt();
    if l == 0.0 { 0.0 } else { ny / l }
}

/// Where triangle a, b, c (offsets into p) is over or under (x, z): its height there and how steep
/// it is, rise over run.
fn face_over(p: &[f64], a: usize, b: usize, c: usize, x: f64, z: f64) -> Option<(f64, f64)> {
    let (ax, az, bx, bz, cx, cz) = (p[a], p[a + 2], p[b], p[b + 2], p[c], p[c + 2]);
    let d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz);
    if d.abs() < 1e-9 {
        return None;
    }
    let u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d;
    let v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d;
    let w = 1.0 - u - v;
    if u < -1e-6 || v < -1e-6 || w < -1e-6 {
        return None;
    }
    let (ux, uy, uz) = (p[b] - p[a], p[b + 1] - p[a + 1], p[b + 2] - p[a + 2]);
    let (wx, wy, wz) = (p[c] - p[a], p[c + 1] - p[a + 1], p[c + 2] - p[a + 2]);
    let (nx, ny, nz) = (uy * wz - uz * wy, uz * wx - ux * wz, ux * wy - uy * wx);
    Some((
        u * p[a + 1] + v * p[b + 1] + w * p[c + 1],
        nx.hypot(nz) / ny.abs(),
    ))
}

/// How far along the ray from o along d it meets triangle a, b, c (offsets into p), either side
/// (Möller and Trumbore's test).
fn face_meet(p: &[f64], a: usize, b: usize, c: usize, o: [f64; 3], d: [f64; 3]) -> Option<f64> {
    let (e1x, e1y, e1z) = (p[b] - p[a], p[b + 1] - p[a + 1], p[b + 2] - p[a + 2]);
    let (e2x, e2y, e2z) = (p[c] - p[a], p[c + 1] - p[a + 1], p[c + 2] - p[a + 2]);
    let (hx, hy, hz) = (
        d[1] * e2z - d[2] * e2y,
        d[2] * e2x - d[0] * e2z,
        d[0] * e2y - d[1] * e2x,
    );
    let det = e1x * hx + e1y * hy + e1z * hz;
    if det.abs() < 1e-12 {
        return None;
    }
    let (sx, sy, sz) = (o[0] - p[a], o[1] - p[a + 1], o[2] - p[a + 2]);
    let u = (sx * hx + sy * hy + sz * hz) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let (qx, qy, qz) = (sy * e1z - sz * e1y, sz * e1x - sx * e1z, sx * e1y - sy * e1x);
    let v = (d[0] * qx + d[1] * qy + d[2] * qz) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = (e2x * qx + e2y * qy + e2z * qz) / det;
    (t > 0.0).then_some(t)
}

/// A baked network's air from a floor up to a ceiling.
#[derive(Debug, Clone)]
pub struct NetSpan {
    pub net: String,
    pub span: BakeSpan,
}

/// A package Land's cave networks, worked out once as the ground loads: each network's air and
/// box, the objects placed in it, the entrances, and the mouths they open in the ground, by tile.
#[derive(Default)]
pub(crate) struct LandCaves {
    networks: Vec<(CaveBox, Arc<Network>)>,
    objects: HashMap<String, Arc<Vec<Placement>>>,
    /// The decals laid on each network's rock, where they are on the Land.
    decals: HashMap<String, Arc<Vec<wanderdelve_source::caves::Decal>>>,
    /// Each network's regions, in the order they were added, where they are on the Land.
    regions: HashMap<String, Arc<Vec<wanderdelve_source::caves::Region>>>,
    entrances: Arc<Vec<CaveEntrance>>,
    pub(crate) mouths: HashMap<(i64, i64), Vec<Mouth>>,
    /// The pieces that join them to each other and to buildings, by id.
    joins: Vec<Arc<Piece>>,
    /// The water and lava in each network, where it has any.
    pub(crate) pools: HashMap<String, Arc<crate::cave_pools::Flooded>>,
}

impl Ground {
    /// A package Land's cave networks, worked out once.
    pub(crate) fn land_caves(&self) -> Result<Arc<LandCaves>> {
        self.land_caves.get(&(), || {
            let caves = match &self.caves {
                Some(caves) => caves.clone(),
                None => wanderdelve_source::land::Land::read_caves(&self.at.folder, &self.at.key)
                    .map_err(|e| Error::from(e).context(format!("{}'s caves", self.continent)))?,
            };
            let looks: HashMap<String, (bool, Option<String>)> = self
                .source()
                .land_records(&self.continent, "cave-networks")
                .into_iter()
                .map(|(id, v)| {
                    let slug = v.get("slug").and_then(|s| s.as_str()).unwrap_or(&id).to_string();
                    let hewn = v.get("hewn").and_then(|h| h.as_bool()).unwrap_or(false);
                    let theme = v.get("theme").and_then(|t| t.as_str()).map(str::to_string);
                    (slug, (hewn, theme))
                })
                .collect();
            let mut out = LandCaves::default();
            for slug in caves.nets() {
                let cave = caves.get(slug).expect("a listed network");
                let network = Network::of(&cave.voxels);
                let origin = network.origin;
                let objects = cave
                    .objects
                    .iter()
                    .map(|p| {
                        let mut p = crate::grid_tiles::placement_of(p);
                        p.x += origin[0] as f64;
                        p.z += origin[2] as f64;
                        if p.absolute {
                            p.y += origin[1] as f64;
                        }
                        p
                    })
                    .collect();
                out.objects.insert(slug.to_string(), Arc::new(objects));
                let decals = cave
                    .decals
                    .iter()
                    .map(|d| {
                        let mut d = d.clone();
                        d.at = std::array::from_fn(|i| d.at[i] + origin[i] as f64);
                        d
                    })
                    .collect();
                out.decals.insert(slug.to_string(), Arc::new(decals));
                let at = origin.map(|v| v as f64);
                let regions = cave
                    .regions
                    .iter()
                    .map(|r| crate::cave_regions::on_land(r, at))
                    .collect();
                out.regions.insert(slug.to_string(), Arc::new(regions));
                let b = CaveBox {
                    slug: slug.to_string(),
                    bounds: Some(network.bounds),
                    origin,
                    hewn: looks.get(slug).is_some_and(|(hewn, _)| *hewn),
                    theme: looks.get(slug).and_then(|(_, theme)| theme.clone()),
                };
                out.networks.push((b, Arc::new(network)));
            }
            let mut entrances = Vec::new();
            let mut carved = Vec::new();
            for (id, v) in self.source().land_records(&self.continent, "cave-entrances") {
                match serde_json::from_value::<CaveEntrance>(v.clone()) {
                    Ok(e) => entrances.push(e),
                    Err(e) => tracing::warn!("worlds: skipping cave entrance {id}: {e}"),
                }
                if let Some(c) = v.get("carved") {
                    match serde_json::from_value::<CaveEntrance>(c.clone()) {
                        Ok(e) => carved.push(e),
                        Err(e) => tracing::warn!("worlds: skipping cave entrance {id}'s mouth: {e}"),
                    }
                }
            }
            out.entrances = Arc::new(entrances);
            let heights = std::cell::RefCell::new(HashMap::new());
            let height_at = |x: f64, z: f64| self.grid_height(&heights, x, z);
            for e in carved {
                let Some((_, network)) = out.networks.iter().find(|(b, _)| b.slug == e.net) else {
                    tracing::warn!(
                        "worlds: cave entrance {} is of network {}, which isn't there",
                        e.id,
                        e.net
                    );
                    continue;
                };
                let Some(mouth) = entrance_mouth(&e.id, &e.net, network, e.mouth, height_at) else {
                    continue;
                };
                for tile in mouth_tiles(&mouth) {
                    out.mouths.entry(tile).or_default().push(mouth.clone());
                }
            }
            let mut pools: HashMap<String, Vec<crate::cave_pools::Pool>> = HashMap::new();
            for (id, v) in self
                .source()
                .land_records(&self.continent, crate::cave_pools::KIND)
            {
                match serde_json::from_value::<crate::cave_pools::Pool>(v.clone()) {
                    Ok(mut p) => {
                        p.id = id;
                        pools.entry(p.net.clone()).or_default().push(p);
                    }
                    Err(e) => tracing::warn!("worlds: skipping cave pool {id}: {e}"),
                }
            }
            for (net, pools) in pools {
                let Some((_, network)) = out.networks.iter().find(|(b, _)| b.slug == net) else {
                    tracing::warn!("worlds: cave pools are in network {net}, which isn't there");
                    continue;
                };
                for p in &pools {
                    if let Some(why) = crate::cave_pools::refusal(network, p) {
                        tracing::warn!("worlds: cave pool {why}");
                    }
                }
                let flooded = crate::cave_pools::flood(network, &pools);
                if !flooded.is_empty() {
                    out.pools.insert(net, Arc::new(flooded));
                }
            }
            for (id, v) in self.source().land_records(&self.continent, joins::KIND) {
                match serde_json::from_value::<Join>(v.clone()) {
                    Ok(join) => out.joins.extend(Piece::of(join).map(Arc::new)),
                    Err(e) => tracing::warn!("worlds: skipping cave join {id}: {e}"),
                }
            }
            Ok(Arc::new(out))
        })
    }

    /// The pieces joining the Land's caves to each other and to buildings.
    pub fn cave_joins(&self) -> Result<Vec<Arc<Piece>>> {
        Ok(self.land_caves()?.joins.clone())
    }

    /// The piece joining caves that's drawn under `name`, and what it's drawn in, or None for none.
    pub fn cave_join_drawn(&self, name: &str) -> Result<Option<(Arc<Piece>, crate::cave_themes::CaveTheme)>> {
        let all = self.cave_joins()?;
        let Some(piece) = all.into_iter().find(|p| p.join.drawn_name() == name) else {
            return Ok(None);
        };
        let theme = piece.join.theme_in(&self.source().set, &self.at.slug);
        Ok(Some((piece, theme)))
    }

    /// The pieces joining network `slug` to others and to buildings.
    pub fn joins_of(&self, slug: &str) -> Result<Vec<Arc<Piece>>> {
        let mut its = self.cave_joins()?;
        its.retain(|p| p.join.nets().any(|n| n == slug));
        Ok(its)
    }

    /// Network `slug`'s bake with the blocks of its joins cut out: what's drawn, and what paths go
    /// over. None where it has no bake.
    pub fn cave_cut_of(&self, slug: &str) -> Result<Option<Arc<CaveBake>>> {
        self.cut_bakes.get(&slug.to_string(), || {
            let Some(bake) = self.cave_bake_of(slug)? else {
                return Ok(None);
            };
            let its = self.joins_of(slug)?;
            Ok(Some(match its.is_empty() {
                true => bake,
                false => Arc::new(bake.cut(&its)),
            }))
        })
    }

    /// The ground's height at (x, z) as a package's heights have it, the ground's chunks read as
    /// they're needed into `chunks`; 0 where it has none.
    fn grid_height(
        &self,
        chunks: &std::cell::RefCell<HashMap<(i64, i64), Option<wanderdelve_source::land::Chunk>>>,
        x: f64,
        z: f64,
    ) -> f64 {
        let (gi, gj) = ((x / CELL_FT).floor() as i64, (z / CELL_FT).floor() as i64);
        let side = GRID_CELLS as i64;
        let (cx, cz) = (gi.div_euclid(side), gj.div_euclid(side));
        let mut chunks = chunks.borrow_mut();
        let chunk = chunks
            .entry((cx, cz))
            .or_insert_with(|| self.package_chunk(cx, cz).ok().flatten());
        let Some(chunk) = chunk else { return 0.0 };
        let (i, j) = ((gi - cx * side) as usize, (gj - cz * side) as usize);
        let at = |i: usize, j: usize| *chunk.heights.get(j * GRID_CORNERS + i) as f64 / 4.0;
        face_height(
            at(i, j),
            at(i + 1, j),
            at(i, j + 1),
            at(i + 1, j + 1),
            x / CELL_FT - gi as f64,
            z / CELL_FT - gj as f64,
            splits_down(gi, gj),
        )
    }

    /// The Land's cave networks, read once.
    pub fn cave_boxes(&self) -> Result<Arc<Vec<CaveBox>>> {
        self.cave_index.get(&(), || {
            let caves = self.land_caves()?;
            Ok(Arc::new(caves.networks.iter().map(|(b, _)| b.clone()).collect()))
        })
    }

    /// What clutter round tile (tx, tz)'s cave mouths grows on, or None for a tile no mouth
    /// reaches.
    pub fn mouth_rock(&self, tx: i64, tz: i64) -> Result<Option<MouthRock>> {
        let Some(mouths) = self.with_tile(tx, tz, |t| t.mouths.clone())? else {
            return Ok(None);
        };
        if mouths.is_empty() {
            return Ok(None);
        }
        let mut out = MouthRock::default();
        for mouth in &mouths {
            let lips: Vec<[f64; 3]> = mouth
                .points
                .iter()
                .zip(&mouth.heights)
                .map(|(&[si, sj], &y)| [si as f64 * PIECE_FT, y, sj as f64 * PIECE_FT])
                .collect();
            let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for l in &lips {
                for m in 0..3 {
                    lo[m] = lo[m].min(l[m] - MOUTH_ROCK_FT);
                    hi[m] = hi[m].max(l[m] + MOUTH_ROCK_FT);
                }
            }
            if let Some(bake) = self.cave_bake_of(&mouth.net)? {
                for (positions, indices) in bake.meshes() {
                    for t in indices.as_chunks::<3>().0 {
                        let corners = t.map(|i| {
                            let k = i as usize * 3;
                            [positions[k], positions[k + 1], positions[k + 2]]
                        });
                        let near = corners
                            .iter()
                            .any(|c| (0..3).all(|m| c[m] >= lo[m] && c[m] <= hi[m]));
                        // Each tile grows on the rock whose middle is in it, so none grows twice.
                        let mx = (corners[0][0] + corners[1][0] + corners[2][0]) / 3.0;
                        let mz = (corners[0][2] + corners[1][2] + corners[2][2]) / 3.0;
                        let (x0, z0) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
                        let ours = (x0..x0 + TILE_FT).contains(&mx) && (z0..z0 + TILE_FT).contains(&mz);
                        if near && ours {
                            out.rock.extend(corners);
                        }
                    }
                }
            }
            out.lips.extend(lips);
        }
        Ok(Some(out))
    }

    /// The Land's cave entrances, read once.
    pub fn cave_entrances(&self) -> Result<Arc<Vec<CaveEntrance>>> {
        self.cave_entrances
            .get(&(), || Ok(self.land_caves()?.entrances.clone()))
    }

    /// Network `slug`'s bake, read once, or None where it has none. Line of sight looks through
    /// it with CaveBake::clear.
    pub fn cave_bake_of(&self, slug: &str) -> Result<Option<Arc<CaveBake>>> {
        self.bakes.get(&slug.to_string(), || {
            let caves = self.land_caves()?;
            Ok(caves
                .networks
                .iter()
                .find(|(b, _)| b.slug == slug)
                .map(|(_, n)| Arc::new(CaveBake::of(n.origin, bake(n)))))
        })
    }

    /// The decals laid on network `slug`'s rock, where they are on the Land.
    pub fn cave_decals(&self, slug: &str) -> Result<Arc<Vec<wanderdelve_source::caves::Decal>>> {
        let caves = self.land_caves()?;
        Ok(caves.decals.get(slug).cloned().unwrap_or_default())
    }

    /// Network `slug`'s regions, in the order they were added, where they are on the Land.
    pub fn cave_regions(&self, slug: &str) -> Result<Arc<Vec<wanderdelve_source::caves::Region>>> {
        let caves = self.land_caves()?;
        Ok(caves.regions.get(slug).cloned().unwrap_or_default())
    }

    /// The objects placed in network `slug`, read once.
    pub(crate) fn cave_objects_of(&self, slug: &str) -> Result<Arc<Vec<Placement>>> {
        self.cave_objects.get(&slug.to_string(), || {
            let caves = self.land_caves();
            Ok(caves.map(|c| c.objects.get(slug).cloned().unwrap_or_default()))
        })?
    }

    /// The baked networks whose boxes, grown by BAKE_REACH_FT, reach (x, z), with their slugs.
    fn bakes_near(&self, x: f64, z: f64) -> Result<Vec<(String, Arc<CaveBake>)>> {
        let mut out = Vec::new();
        for b in self.cave_boxes()?.iter() {
            let Some(bx) = b.bounds else { continue };
            if x < bx[0] as f64 - BAKE_REACH_FT
                || x > bx[3] as f64 + BAKE_REACH_FT
                || z < bx[2] as f64 - BAKE_REACH_FT
                || z > bx[5] as f64 + BAKE_REACH_FT
            {
                continue;
            }
            if let Some(bake) = self.cave_bake_of(&b.slug)? {
                out.push((b.slug.clone(), bake));
            }
        }
        Ok(out)
    }

    /// The baked networks' floors at (x, z), ground `ground` there, those no more than
    /// BAKED_OVER_FT over it, lowest first, how steep each one's face is, and whether the bakes draw
    /// the ground there in place of the ground, inside a mouth, with a floor of theirs to stand on
    /// (client/src/create/caves.js's standingOn).
    pub(crate) fn cave_floors(&self, x: f64, z: f64, ground: f64) -> Result<(Vec<f64>, Vec<f64>, bool)> {
        let mut found: Vec<(f64, f64)> = Vec::new();
        for (_, bake) in self.bakes_near(x, z)? {
            found.extend(bake.floors_at(x, z).iter().map(|f| (f.height, f.slope)));
        }
        let caves = self.land_caves()?;
        if caves.joins.iter().any(|p| p.block_at(x, z).is_some()) {
            found = joins::floors(found, &self.joined_air(x, z)?, &caves.joins, x, z);
        }
        found.retain(|f| f.0 <= ground + BAKED_OVER_FT);
        if found.is_empty() {
            return Ok((Vec::new(), Vec::new(), false));
        }
        // lowest first, as the client's are
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let open = self.in_mouth(x, z)?;
        Ok((
            found.iter().map(|f| f.0).collect(),
            found.iter().map(|f| f.1).collect(),
            open,
        ))
    }

    /// The water and lava of network `slug`, or None where it holds none.
    pub fn cave_pools_of(&self, slug: &str) -> Result<Option<Arc<crate::cave_pools::Flooded>>> {
        Ok(self.land_caves()?.pools.get(slug).cloned())
    }

    /// The flooded spans of every cave's air at (x, z), lowest first.
    pub fn cave_water_at(&self, x: f64, z: f64) -> Result<Vec<crate::cave_pools::Wet>> {
        let caves = self.land_caves()?;
        if caves.pools.is_empty() {
            return Ok(Vec::new());
        }
        let mut out: Vec<_> = caves
            .pools
            .values()
            .flat_map(|f| f.at(x, z).iter().copied())
            .collect();
        out.sort_by(|a, b| a.bottom.total_cmp(&b.bottom));
        Ok(out)
    }

    /// The cave network (x, y, z) is in: one whose baked air it's in, under the ground's top, as
    /// play has it (client/src/play/music.js's caveNetAt); or None.
    pub fn cave_net(&self, x: f64, y: f64, z: f64) -> Result<Option<String>> {
        if !self.near_caves(x, z)? {
            return Ok(None);
        }
        match self.height_at(x, z)? {
            Some(ground) if ground > y + UNDERGROUND_FT => {}
            _ => return Ok(None),
        }
        Ok(self
            .baked_air(x, z)?
            .into_iter()
            .find(|s| s.span.floor - 1.0 <= y && y < s.span.ceiling)
            .map(|s| s.net))
    }

    /// Whether (x, y, z) is in rock: under the ground's top and in no cave's air, or within
    /// IN_AIR_FT of a cave's floor or ceiling. A camera there sees the backs of the rock's faces,
    /// which aren't drawn, so the rock looks holed. Where a structure stands, or a slab comes
    /// within BUILT_FT, it may be a room dug under the ground, such as a basement, so it isn't.
    pub fn in_rock(&self, x: f64, y: f64, z: f64) -> Result<bool> {
        match self.height_at(x, z)? {
            Some(ground) if y < ground => {}
            _ => return Ok(false),
        }
        if self.in_structure(x, z)? || self.slab_near(x, z, BUILT_FT)? {
            return Ok(false);
        }
        let air = self.baked_air(x, z)?;
        Ok(!air
            .iter()
            .any(|s| s.span.floor + IN_AIR_FT <= y && y <= s.span.ceiling - IN_AIR_FT))
    }

    /// The baked networks' air at (x, z) (client/src/model/caveBakes.js's columnAt).
    pub fn baked_air(&self, x: f64, z: f64) -> Result<Vec<NetSpan>> {
        Ok(self.joined_air(x, z)?.0)
    }

    /// The air at (x, z), through joins and round their blocks, and the blocks' tops there with air
    /// over them.
    fn joined_air(&self, x: f64, z: f64) -> Result<(Vec<NetSpan>, Vec<f64>)> {
        let mut out = Vec::new();
        for (net, bake) in self.bakes_near(x, z)? {
            for span in bake.column(x, z) {
                out.push(NetSpan {
                    net: net.clone(),
                    span,
                });
            }
        }
        Ok(joined(out, &self.land_caves()?.joins, x, z))
    }

    /// Whether height y at (x, z) is in a baked network's air.
    pub(crate) fn in_baked_air(&self, x: f64, y: f64, z: f64) -> Result<bool> {
        Ok(self
            .baked_air(x, z)?
            .iter()
            .any(|s| s.span.floor <= y && y <= s.span.ceiling))
    }

    /// Whether (x, y, z) is in a cave's rock: under the ground there, near a cave, and in none of
    /// the bakes' air. Away from caves the ground's rock isn't a cave's.
    pub fn in_cave_rock(&self, x: f64, y: f64, z: f64, ground: f64) -> Result<bool> {
        if y >= ground || !self.near_caves(x, z)? {
            return Ok(false);
        }
        Ok(!self.in_baked_air(x, y, z)? && !self.in_structure_at(x, y, z)? && !self.over_bare(x, y, z)?)
    }

    /// Whether (x, y, z) is over a join's block where it stands bare of the ground, by an open end,
    /// where the ground's given way.
    fn over_bare(&self, x: f64, y: f64, z: f64) -> Result<bool> {
        let over = |p: &&Arc<Piece>| p.block_at(x, z).is_some_and(|[_, top]| y >= top);
        Ok(self
            .bare_joins()?
            .iter()
            .filter(|p| p.bare_at(x, z))
            .any(|p| over(&p)))
    }

    /// The joins with open ends, each with where it stands bare of the ground, worked out once.
    pub fn bare_joins(&self) -> Result<Arc<Vec<Arc<Piece>>>> {
        self.bare_joins.get(&(), || {
            let caves = self.land_caves()?;
            let open = caves.joins.iter().filter(|p| {
                let ends = &p.join.ends;
                ends.iter().any(|e| matches!(e.into, joins::Into::Open(_)))
            });
            let ground = |x: f64, z: f64| self.height_at(x, z).ok().flatten();
            let laid = open.map(|p| Arc::new((**p).clone().laid_bare(ground)));
            Ok(Arc::new(laid.filter(|p| !p.bare.is_empty()).collect()))
        })
    }

    /// Whether (x, y, z) is in a structure standing over it, such as in its cellar: over its lowest
    /// floor and in its footprint, where there's no ground; or, for one buried in a cave, inside
    /// it, as high as its top, so the rock it's sunk into gives way round it.
    pub(crate) fn in_structure_at(&self, x: f64, y: f64, z: f64) -> Result<bool> {
        for st in self.structures_near(x, z, 0.0)? {
            let b = st.prepared().bounds();
            let at = st.at();
            let (lowest, top) = (b[1] + at[1], b[4] + at[1]);
            if y < lowest || !st.in_footprint(x, z) {
                continue;
            }
            if y <= top || !st.buried(self.height_at(at[0], at[2])?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the tile at (x, z), or one beside it, has caves, as /create has it.
    pub fn near_caves(&self, x: f64, z: f64) -> Result<bool> {
        let (tx, tz) = ((x / TILE_FT).floor() as i64, (z / TILE_FT).floor() as i64);
        self.caves_beside.get(&(tx, tz), || self.tile_near_caves(tx, tz))
    }

    /// Whether a baked network has rock in tile (tx, tz) or one beside it: a section of its bake
    /// with rock reaching them (client/src/model/caveBakes.js's tiles). Only the networks whose
    /// boxes reach those tiles are looked at.
    fn tile_near_caves(&self, tx: i64, tz: i64) -> Result<bool> {
        let (x0, z0) = ((tx - 1) as f64 * TILE_FT, (tz - 1) as f64 * TILE_FT);
        let (x1, z1) = (x0 + 3.0 * TILE_FT, z0 + 3.0 * TILE_FT);
        for b in self.cave_boxes()?.iter() {
            let Some(bx) = b.bounds else { continue };
            if bx[3] as f64 <= x0 || bx[0] as f64 >= x1 || bx[5] as f64 <= z0 || bx[2] as f64 >= z1 {
                continue;
            }
            let Some(bake) = self.cave_bake_of(&b.slug)? else {
                continue;
            };
            let (ox, oz) = (b.origin[0] as f64, b.origin[2] as f64);
            let section = |v: f64| feet_div(v, BAKE_SECTION_FT);
            for sz in section(z0 - oz)..=section(z1 - 1.0 - oz) {
                for sx in section(x0 - ox)..=section(x1 - 1.0 - ox) {
                    if bake.has_rock(sx, sz) {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    /// The objects placed in baked cave networks whose middles stand in tile (tx, tz), from the
    /// objects files of the networks whose boxes reach it: one with no bake isn't in the game.
    pub(crate) fn cave_objects_in(&self, tx: i64, tz: i64) -> Result<Vec<Placement>> {
        let (x0, z0) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
        let mut out = Vec::new();
        for b in self.cave_boxes()?.iter() {
            let Some(bx) = b.bounds else { continue };
            if bx[3] as f64 <= x0
                || bx[0] as f64 >= x0 + TILE_FT
                || bx[5] as f64 <= z0
                || bx[2] as f64 >= z0 + TILE_FT
            {
                continue;
            }
            if self.cave_bake_of(&b.slug)?.is_none() {
                continue;
            }
            for p in self.cave_objects_of(&b.slug)?.iter() {
                if p.x >= x0 && p.x < x0 + TILE_FT && p.z >= z0 && p.z < z0 + TILE_FT {
                    out.push(p.clone());
                }
            }
        }
        Ok(out)
    }

    /// Whether feet at p are on the ground there or over it, not under it in a cave.
    fn on_ground(&self, p: [f64; 3]) -> Result<bool> {
        Ok(self
            .height_at(p[0], p[2])?
            .is_some_and(|g| p[1] >= g - GROUND_SLACK_FT))
    }

    /// Whether the move from a to b, `reach` across, goes into a cave's rock at a body height it
    /// didn't start in, checked every half foot along it. A move that starts and ends on the
    /// ground, not under it, goes over the ground between, so where the straight line between them
    /// dips under a crest the feet are on the ground there, out of the rock under it.
    pub(crate) fn enters_cave_rock(&self, a: [f64; 3], b: [f64; 3], reach: f64) -> Result<bool> {
        if !self.near_caves(b[0], b[2])? {
            return Ok(false);
        }
        let over = self.on_ground(a)? && self.on_ground(b)?;
        let inside = |p: [f64; 3], up: f64| -> Result<bool> {
            let Some(ground) = self.height_at(p[0], p[2])? else {
                return Ok(false);
            };
            let feet = if over { p[1].max(ground) } else { p[1] };
            self.in_cave_rock(p[0], feet + up, p[2], ground)
        };
        let steps = ((reach / 0.5).ceil() as usize).max(1);
        for up in BODY_HEIGHTS {
            if inside(a, up)? {
                continue;
            }
            for n in 1..=steps {
                let u = n as f64 / steps as f64;
                let p = [
                    a[0] + (b[0] - a[0]) * u,
                    a[1] + (b[1] - a[1]) * u,
                    a[2] + (b[2] - a[2]) * u,
                ];
                if inside(p, up)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
