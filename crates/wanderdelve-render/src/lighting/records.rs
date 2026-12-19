//! What each placed light sees, as the old client's `lighting/records.js` has it: the corners of
//! an 8 ft grid on the ground (CELL_FT, the ground's cells) and on each face of each slab near it,
//! within its reach, that a line from it reaches, past slabs and placed structures, and the ground
//! itself. Brightness isn't kept: it's worked out from where the light is and how far it reaches.

use wanderdelve_ground::{CELL_FT, Slab};

use super::faces::{Face, dot, slab_faces, sub};

/// The line to a spot stops this far short, so a meeting slab doesn't catch it.
const SHORT_FT: f64 = 0.35;
/// How often a line looks at the ground.
const STEP_FT: f64 = 4.0;
/// Ground this near either end of a line doesn't block it, nor ground only this far over it.
const ENDS_FT: f64 = 2.0;
const ROCK_LEEWAY_FT: f64 = 0.5;
/// A ground spot is this far over the ground.
const GROUND_LIFT_FT: f64 = 0.15;

/// What a spot is to a light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Spot {
    Hidden = 0,
    Seen = 1,
    /// Inside something, which can't be judged: it takes after a neighbour.
    Inside = 2,
}

/// Something that can stand between a light and a spot: a slab, or a placed structure.
pub trait Blocker {
    /// A sphere it's all inside, its centre and radius.
    fn sphere(&self) -> ([f64; 3], f64);
    /// Whether the line from a to b goes into it.
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> bool;
    /// Whether p is inside it.
    fn holds(&self, p: [f64; 3]) -> bool;
    /// Its faces that take light that may be within `r` of `at`.
    fn faces_near(&self, at: [f64; 3], r: f64) -> Vec<Face>;
}

impl Blocker for Slab {
    fn sphere(&self) -> ([f64; 3], f64) {
        let top = self.face(&self.outline);
        let up = self.up();
        let bottom = top
            .iter()
            .map(|p| std::array::from_fn(|k| p[k] - up[k] * self.thickness));
        let corners: Vec<[f64; 3]> = top.iter().copied().chain(bottom).collect();
        let n = corners.len() as f64;
        let c: [f64; 3] = std::array::from_fn(|k| corners.iter().map(|p| p[k]).sum::<f64>() / n);
        let r = corners
            .iter()
            .map(|p| distance(*p, c))
            .fold(f64::NEG_INFINITY, f64::max);
        (c, r + 0.5)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        Slab::enters(self, a, b)
    }
    fn holds(&self, p: [f64; 3]) -> bool {
        // A line goes into it toward p both from far over and from far under.
        Slab::enters(self, [p[0], p[1] + 300.0, p[2]], p) && Slab::enters(self, [p[0], p[1] - 300.0, p[2]], p)
    }
    fn faces_near(&self, _at: [f64; 3], _r: f64) -> Vec<Face> {
        slab_faces(self)
    }
}

pub(crate) fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A light, as records see it: where it is and how far it reaches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub at: [f64; 3],
    pub radius: f64,
}

/// A blocker near enough to matter to a light, with its place in the list given and its sphere.
struct Near<'a> {
    index: usize,
    blocker: &'a dyn Blocker,
    c: [f64; 3],
    r: f64,
}

/// The blockers that can matter to `light`.
/// Where a line may pass under the ground, through cave air, as a cave light's way out of its
/// mouth does: clear(x, y, z).
pub type Clear<'a> = &'a dyn Fn(f64, f64, f64) -> bool;

/// Nowhere under the ground is clear.
pub fn never(_: f64, _: f64, _: f64) -> bool {
    false
}

fn blockers_for<'a>(light: Reach, blockers: &[&'a dyn Blocker]) -> Vec<Near<'a>> {
    blockers
        .iter()
        .enumerate()
        .map(|(index, &blocker)| {
            let (c, r) = blocker.sphere();
            Near { index, blocker, c, r }
        })
        .filter(|n| distance(n.c, light.at) < light.radius + n.r)
        .collect()
}

/// Whether the segment from a to b comes within a sphere.
fn hits_segment(n: &Near<'_>, a: [f64; 3], b: [f64; 3]) -> bool {
    let ab: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    let ac: [f64; 3] = std::array::from_fn(|k| n.c[k] - a[k]);
    let along = ab.iter().map(|v| v * v).sum::<f64>();
    let along = if along == 0.0 { 1.0 } else { along };
    let t = ((0..3).map(|k| ac[k] * ab[k]).sum::<f64>() / along).clamp(0.0, 1.0);
    distance(std::array::from_fn(|k| a[k] + ab[k] * t), n.c) <= n.r
}

/// Whether `light` sees spot p, past `near` and the ground.
fn seen(
    light: Reach,
    p: [f64; 3],
    near: &[Near<'_>],
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
    clear: Clear<'_>,
) -> bool {
    let a = light.at;
    let d: [f64; 3] = std::array::from_fn(|k| p[k] - a[k]);
    let length = distance(p, a);
    let short = (1.0 - SHORT_FT / length).max(0.0);
    let b: [f64; 3] = std::array::from_fn(|k| a[k] + d[k] * short);
    if near
        .iter()
        .any(|n| hits_segment(n, a, b) && n.blocker.enters(a, b))
    {
        return false;
    }
    let steps = (length / STEP_FT).ceil() as i64;
    for n in 1..steps {
        let t = n as f64 / steps as f64;
        let along = t * length;
        if !(ENDS_FT..=length - ENDS_FT).contains(&along) {
            continue;
        }
        let [x, y, z] = std::array::from_fn(|k| a[k] + d[k] * t);
        if height_at(x, z).is_some_and(|h| y < h - ROCK_LEEWAY_FT) && !clear(x, y, z) {
            return false;
        }
    }
    true
}

fn inside(p: [f64; 3], near: &[Near<'_>]) -> bool {
    near.iter().any(|n| distance(n.c, p) <= n.r && n.blocker.holds(p))
}

/// Spots inside something take after a neighbour: seen if any next to them is, so joins don't go
/// dark.
fn settle(spots: &[Spot], w: usize, h: usize) -> Vec<Spot> {
    let mut out = spots.to_vec();
    for j in 0..h {
        for i in 0..w {
            if spots[j * w + i] != Spot::Inside {
                continue;
            }
            let lit = (j.saturating_sub(1)..=(j + 1).min(h - 1))
                .any(|b| (i.saturating_sub(1)..=(i + 1).min(w - 1)).any(|a| spots[b * w + a] == Spot::Seen));
            out[j * w + i] = if lit { Spot::Seen } else { Spot::Hidden };
        }
    }
    out
}

/// The ground spots a light sees: the grid from corner (i0, j0), w by h, CELL_FT apart, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundRecord {
    pub i0: i64,
    pub j0: i64,
    pub w: usize,
    pub h: usize,
    pub spots: Vec<Spot>,
}

impl GroundRecord {
    /// A record of nothing seen.
    pub fn none() -> GroundRecord {
        GroundRecord {
            i0: 0,
            j0: 0,
            w: 0,
            h: 0,
            spots: Vec::new(),
        }
    }
}

/// A placed structure, by its solids, glass among them, and its flat faces as it's drawn
/// (structures/faces.rs), in its own feet.
pub struct LitStructure {
    pub placed: wanderdelve_ground::PlacedStructure,
    /// Where its placement stands it, and its turn in degrees.
    pub at: [f64; 3],
    pub turn: f64,
    pub faces: std::sync::Arc<Vec<crate::structures::faces::LightFace>>,
}

impl Blocker for LitStructure {
    fn sphere(&self) -> ([f64; 3], f64) {
        Blocker::sphere(&self.placed)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        Blocker::enters(&self.placed, a, b)
    }
    fn holds(&self, p: [f64; 3]) -> bool {
        Blocker::holds(&self.placed, p)
    }
    fn faces_near(&self, at: [f64; 3], r: f64) -> Vec<Face> {
        let (s, c) = self.turn.to_radians().sin_cos();
        let way = |d: [f64; 3]| [d[0] * c - d[2] * s, d[1], d[0] * s + d[2] * c];
        let point = |p: [f64; 3]| {
            let w = way(p);
            std::array::from_fn(|k| w[k] + self.at[k])
        };
        self.faces
            .iter()
            .enumerate()
            .map(|(id, f)| f.face(id as i32, &point, &way))
            .filter(|f| {
                let (m, fr) = f.sphere();
                distance(m, at) < r + fr
            })
            .collect()
    }
}

/// How far apart a line's looked at against a tree's or object's footprint.
const SOLID_STEP_FT: f64 = 1.0;
/// Trees and objects slimmer than this would only speckle the spots, so cast no shade.
pub const MIN_SHADE_FT: f64 = 1.2;

/// Whether the line from `a` to `b` is clear of `blockers` and the ground, as a light's line to a
/// spot is.
pub fn line_clear(
    a: [f64; 3],
    b: [f64; 3],
    blockers: &[&dyn Blocker],
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
) -> bool {
    let reach = Reach {
        at: a,
        radius: distance(a, b) + 1.0,
    };
    seen(reach, b, &blockers_for(reach, blockers), height_at, &never)
}

/// A tree or object that casts shade: by its kind's solid, or else its upright footprint.
pub struct Shade(pub wanderdelve_ground::SightSolid);

impl Shade {
    /// `thing` standing at its bottom, if it's solid and big enough to cast shade: not open, with
    /// a height, and a circle or a rectangle at least MIN_SHADE_FT across, as the old client has
    /// it (castsShade).
    pub fn of(thing: wanderdelve_ground::Thing) -> Option<Shade> {
        let f = &thing.footprint;
        let size = if f.circle > 0.0 {
            f.circle
        } else if f.rect.len() == 2 {
            f.rect[0].min(f.rect[1]) / 2.0
        } else {
            0.0
        };
        (f.open == 0.0 && thing.height > 0.0 && size >= MIN_SHADE_FT).then(|| {
            let bottom = thing.bottom;
            Shade(wanderdelve_ground::SightSolid { thing, bottom })
        })
    }

    /// How far its footprint reaches from its middle.
    pub fn reach(&self) -> f64 {
        let f = &self.0.thing.footprint;
        if f.circle > 0.0 {
            f.circle
        } else if f.rect.len() == 2 {
            f.rect[0].hypot(f.rect[1]) / 2.0
        } else {
            0.0
        }
    }
}

impl Blocker for Shade {
    fn sphere(&self) -> ([f64; 3], f64) {
        let t = &self.0.thing;
        let half = t.height / 2.0;
        ([t.x, self.0.bottom + half, t.z], self.reach().hypot(half) + 0.5)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.0.blocks_line(a, b, SOLID_STEP_FT)
    }
    fn holds(&self, p: [f64; 3]) -> bool {
        self.0.holds(p[0], p[1], p[2])
    }
    fn faces_near(&self, _at: [f64; 3], _r: f64) -> Vec<Face> {
        Vec::new()
    }
}

/// A placed structure, by its solids, glass among them, with no faces.
impl Blocker for wanderdelve_ground::PlacedStructure {
    fn sphere(&self) -> ([f64; 3], f64) {
        wanderdelve_ground::PlacedStructure::sphere(self).map_or(([0.0; 3], 0.0), |(c, r)| (c, r + 2.0))
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        wanderdelve_ground::PlacedStructure::enters(self, a, b, wanderdelve_ground::Through::Walking)
    }
    fn holds(&self, p: [f64; 3]) -> bool {
        self.solid_at(p, wanderdelve_ground::Through::Walking)
    }
    fn faces_near(&self, _at: [f64; 3], _r: f64) -> Vec<Face> {
        Vec::new()
    }
}

/// The spots on one face a light sees: which blocker it's of, by its place in the list given,
/// and the face, nu by nv spots, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceRecord {
    pub blocker: usize,
    pub face: Face,
    pub spots: Vec<Spot>,
}

/// What a light sees: on the ground, and on the faces of what's near it that it sees any of.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub ground: GroundRecord,
    pub faces: Vec<FaceRecord>,
}

/// What `light` sees on the ground and on the faces of `blockers`, past them and the ground,
/// whose height at (x, z) `height_at` gives, None where there's none.
pub fn record(
    light: Reach,
    blockers: &[&dyn Blocker],
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
    clear: Clear<'_>,
) -> Record {
    let near = blockers_for(light, blockers);
    let ground = ground_of(light, &near, height_at, clear);
    let mut faces = Vec::new();
    for n in &near {
        for face in n.blocker.faces_near(light.at, light.radius) {
            let mut spots = vec![Spot::Hidden; face.nu * face.nv];
            let mut any = false;
            for j in 0..face.nv {
                for i in 0..face.nu {
                    let p = face.at(i, j);
                    if distance(light.at, p) >= light.radius || dot(sub(light.at, p), face.normal(i)) <= 0.0 {
                        continue;
                    }
                    let spot = if inside(p, &near) {
                        Spot::Inside
                    } else if seen(light, p, &near, height_at, clear) {
                        Spot::Seen
                    } else {
                        Spot::Hidden
                    };
                    spots[j * face.nu + i] = spot;
                    any |= spot == Spot::Seen;
                }
            }
            if any {
                let spots = settle(&spots, face.nu, face.nv);
                faces.push(FaceRecord {
                    blocker: n.index,
                    face,
                    spots,
                });
            }
        }
    }
    Record { ground, faces }
}

/// What `light` sees on the ground, past `blockers` and the ground.
pub fn ground_record(
    light: Reach,
    blockers: &[&dyn Blocker],
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
    clear: Clear<'_>,
) -> GroundRecord {
    ground_of(light, &blockers_for(light, blockers), height_at, clear)
}

fn ground_of(
    light: Reach,
    near: &[Near<'_>],
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
    clear: Clear<'_>,
) -> GroundRecord {
    let [lx, _, lz] = light.at;
    let r = light.radius;
    let i0 = ((lx - r) / CELL_FT).floor() as i64;
    let j0 = ((lz - r) / CELL_FT).floor() as i64;
    let w = (((lx + r) / CELL_FT).ceil() as i64 - i0 + 1) as usize;
    let h = (((lz + r) / CELL_FT).ceil() as i64 - j0 + 1) as usize;
    let mut spots = vec![Spot::Hidden; w * h];
    for j in 0..h {
        for i in 0..w {
            let (x, z) = ((i0 + i as i64) as f64 * CELL_FT, (j0 + j as i64) as f64 * CELL_FT);
            if (x - lx).hypot(z - lz) >= r {
                continue;
            }
            let Some(g) = height_at(x, z) else { continue };
            let p = [x, g + GROUND_LIFT_FT, z];
            if distance(p, light.at) >= r {
                continue;
            }
            spots[j * w + i] = if inside(p, near) {
                Spot::Inside
            } else if seen(light, p, near, height_at, clear) {
                Spot::Seen
            } else {
                Spot::Hidden
            };
        }
    }
    GroundRecord {
        i0,
        j0,
        w,
        h,
        spots: settle(&spots, w, h),
    }
}

/// How bright a spot `d` feet from a light of radius r is, before the surface's angle.
pub fn falloff(d: f64, r: f64) -> f64 {
    let x = 1.0 - (d * d) / (r * r);
    if x > 0.0 { x * x } else { 0.0 }
}

/// Which of the points over the ground's corners within a light's reach it sees, at each of
/// `heights` feet over the ground: (i0, j0) the first corner, w by h of them, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct AirRecord {
    pub i0: i64,
    pub j0: i64,
    pub w: usize,
    pub h: usize,
    pub seen: Vec<Vec<bool>>,
}

impl AirRecord {
    /// A record of nothing seen.
    pub fn none() -> AirRecord {
        AirRecord {
            i0: 0,
            j0: 0,
            w: 0,
            h: 0,
            seen: Vec::new(),
        }
    }
}

/// What `light` sees of the air over the ground, at each of `heights`, past `blockers` and the
/// ground.
pub fn air_record(
    light: Reach,
    blockers: &[&dyn Blocker],
    height_at: &dyn Fn(f64, f64) -> Option<f64>,
    clear: Clear<'_>,
    heights: &[f64],
) -> AirRecord {
    let near = blockers_for(light, blockers);
    let [lx, _, lz] = light.at;
    let r = light.radius;
    let i0 = ((lx - r) / CELL_FT).floor() as i64;
    let j0 = ((lz - r) / CELL_FT).floor() as i64;
    let w = (((lx + r) / CELL_FT).ceil() as i64 - i0 + 1) as usize;
    let h = (((lz + r) / CELL_FT).ceil() as i64 - j0 + 1) as usize;
    let mut seen_at = vec![vec![false; heights.len()]; w * h];
    for j in 0..h {
        for i in 0..w {
            let (x, z) = ((i0 + i as i64) as f64 * CELL_FT, (j0 + j as i64) as f64 * CELL_FT);
            if (x - lx).hypot(z - lz) >= r {
                continue;
            }
            let Some(g) = height_at(x, z) else { continue };
            for (k, up) in heights.iter().enumerate() {
                let p = [x, g + up, z];
                seen_at[j * w + i][k] =
                    distance(p, light.at) < r && !inside(p, &near) && seen(light, p, &near, height_at, clear);
            }
        }
    }
    AirRecord {
        i0,
        j0,
        w,
        h,
        seen: seen_at,
    }
}
