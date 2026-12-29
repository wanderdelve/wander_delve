//! Caves' rock, from their networks' bakes, as players see it (the old client's
//! `create/caveBakeMesh.js`). Inside a mouth, which the ground leaves out, the bake's triangles
//! that lie along the ground, facing up near its height, are drawn as the ground. The rest is rock:
//! its network's cave theme's colours, textures and grain, or its regions', its floors' where a
//! character can walk, and near the ground the day's light and the ground's colour on it, fading `DAY_FT` down.

use bytemuck::{Pod, Zeroable};
use wanderdelve_ground::cave_regions::Themed;
use wanderdelve_ground::cave_themes::{CaveTheme, Face, Faced, Variation};

use crate::looks::LOOKS;

/// How far under the ground the day's light and the ground's colour reach the rock.
const DAY_FT: f64 = 12.0;
/// How near the ground a triangle in a mouth is, and how much it faces up, to be drawn as the
/// ground.
const ALONG_FT: f64 = 2.0;
const ALONG_UP: f64 = 0.5;
/// The steepest a character walks up, degrees.
const WALK_DEG: f64 = 50.0;

/// A corner of a cave's mesh, as the cave shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct CaveVertex {
    pub at: [f32; 3],
    /// Its stone's grain, its number among `cave_themes::GRAINS`: its triangle's facing's.
    pub theme: f32,
    pub normal: [f32; 3],
    /// How much of the day reaches it, 0 to 1: 1 at the ground, 0 `DAY_FT` under.
    pub day: f32,
    /// The rock's own colour, 0 to 1 as the old client takes it, or the ground's, linear, where
    /// it's drawn as the ground.
    pub color: [f32; 3],
    /// 1 where it's drawn as the ground, in a mouth, else 0.
    pub ground: f32,
    /// The ground's colour near it, sRGB.
    pub ground_color: [f32; 3],
    /// Looks with the textures of its theme's walls, floors and ceilings, by id, or -1 for none.
    pub looks: [f32; 3],
    /// Its theme's rock variations on its walls, floors and ceilings, their rows among
    /// `variations()`, or -1 for none.
    pub vary: [f32; 3],
    /// The looks and variations of the region it blends into on its walls, floors and ceilings,
    /// each `other_of` one look and one variation.
    pub other: [f32; 3],
    /// How far it's blended into the other: 0 all its own theme's, 1 all the region's.
    pub mix: f32,
}

/// A look's id and a variation's row, -1 for none, as one number (passes/caves.wgsl's
/// `other_looks` and `other_vary` take it apart).
pub fn other_of(look: f32, vary: f32) -> f32 {
    (look + 1.0) * OTHER_STEP + vary + 1.0
}

/// How the cave shader packs a look and a variation together: past every variation's row.
pub const OTHER_STEP: f32 = 512.0;

/// How many themes' rock variations the cave shader tells apart; a theme past them is drawn plain.
pub const VARIATIONS_MAX: usize = 256;

/// A theme's rock variation as the cave shader reads it (passes/caves.wgsl's `vary_of`): its
/// strata's colour and strength, its streaks', its patches' colour and share, then its strata's
/// spacing, its patches' size, its contrast and its sheen, then its wear; then its veins' colour
/// and strength, their size, width, fine veins' strength and glow's share, and their glow's
/// colour. Colours are sRGB 0 to 1, but the glow's, which is linear.
pub type VariationRow = [[f32; 4]; 8];

/// Every theme's rock variation the meshes made so far have needed, each once, a row each.
static VARIATIONS: std::sync::Mutex<Vec<VariationRow>> = std::sync::Mutex::new(Vec::new());

/// The rock variation `theme` is drawn with where it sets nothing apart.
pub fn variation_row(theme: &CaveTheme) -> VariationRow {
    row_of(&theme.variation, theme.grain_number())
}

/// The rock variation `v` is drawn with on stone of grain `grain`.
fn row_of(v: &Variation, grain: usize) -> VariationRow {
    let unit = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
    let with = |c: [u8; 3], amount: f64| {
        let [r, g, b] = unit(c);
        [r, g, b, amount.clamp(0.0, 1.0) as f32]
    };
    let strata = v.strata.as_ref().map_or([0.0; 4], |s| with(s.color, s.strength));
    let streaks = v.streaks.as_ref().map_or([0.0; 4], |s| with(s.color, s.strength));
    let patches = v.patches.as_ref().map_or([0.0; 4], |p| with(p.color, p.share));
    let every = v.strata.as_ref().map_or(6.0, |s| s.every.max(0.5));
    let size = v.patches.as_ref().map_or(8.0, |p| p.size.max(0.5));
    let smooth = grain == 1;
    let sheen = v.sheen.unwrap_or(if smooth { 1.0 } else { 0.0 });
    let contrast = v.contrast.unwrap_or(0.65);
    let wear = v.wear.unwrap_or(1.2);
    let [vein, vein_sizes, glow_color] = vein_rows(v.veins.as_ref());
    [
        strata,
        streaks,
        patches,
        [every as f32, size as f32, contrast as f32, sheen as f32],
        [wear as f32, 0.0, 0.0, 0.0],
        vein,
        vein_sizes,
        glow_color,
    ]
}

/// The row `theme`'s rock variation has among `variations()` where it sets nothing apart, given
/// one if it hasn't yet, or -1 where there's no room left.
pub fn variation_id(theme: &CaveTheme) -> f32 {
    id_of(variation_row(theme))
}

/// The rows `theme`'s rock variations on its walls, floors and ceilings have among
/// `variations()`, each as `variation_id` gives it.
pub fn variation_ids(theme: &CaveTheme) -> [f32; 3] {
    Face::ALL.map(|face| {
        let faced = theme.faced(face);
        id_of(row_of(&faced.variation, faced.grain))
    })
}

fn id_of(row: VariationRow) -> f32 {
    let mut all = VARIATIONS.lock().unwrap();
    if let Some(at) = all.iter().position(|r| *r == row) {
        return at as f32;
    }
    if all.len() >= VARIATIONS_MAX {
        return -1.0;
    }
    all.push(row);
    (all.len() - 1) as f32
}

/// Every rock variation given a row so far. Rows are only ever added.
pub fn variations() -> Vec<VariationRow> {
    VARIATIONS.lock().unwrap().clone()
}

/// What a cave's mesh needs of the ground round it.
pub trait CaveGround {
    /// The ground's height at (x, z), or None where there's none.
    fn height_at(&self, x: f64, z: f64) -> Option<f64>;
    /// Whether (x, z) is in a cave mouth, where the ground's left out.
    fn in_mouth(&self, x: f64, z: f64) -> bool;
    /// The ground's colour at (x, z), sRGB.
    fn color_at(&self, x: f64, z: f64) -> [f32; 3];
}

/// Looks with the textures of `theme`'s walls, floors and ceilings, by id, or -1 for none.
pub(crate) fn looks_of(theme: &CaveTheme) -> [f32; 3] {
    Face::ALL.map(|face| {
        let textures = theme.faced(face).textures;
        let look = textures.iter().flatten().find_map(|n| LOOKS.with_texture(n));
        look.map_or(-1.0, |id| id as f32)
    })
}

/// Which way a surface faces, by its unit normal's y, where up is `up` or more.
fn face_of(y: f64, up: f64) -> Face {
    if y >= up {
        Face::Floor
    } else if y <= -up {
        Face::Ceiling
    } else {
        Face::Wall
    }
}

/// What a mesh draws in one theme: its facings, its looks and its variations.
struct Drawn {
    faced: Vec<Faced>,
    looks: [f32; 3],
    vary: [f32; 3],
}

impl Drawn {
    fn of(theme: &CaveTheme) -> Drawn {
        Drawn {
            faced: Face::ALL.iter().map(|&f| theme.faced(f)).collect(),
            looks: looks_of(theme),
            vary: variation_ids(theme),
        }
    }

    fn on(&self, face: Face) -> &Faced {
        &self.faced[Face::ALL.iter().position(|&f| f == face).unwrap_or(0)]
    }
}

/// A network's mesh, its sections each given as positions (three numbers a corner, continent
/// feet) and triangles' indices, drawn in `themed`, its theme and its regions': a triangle list.
/// Each triangle's drawn in the last region reaching it, blending into the layer under it.
pub fn cave_mesh<'a>(
    sections: impl Iterator<Item = (&'a [f64], &'a [u32])>,
    themed: &Themed,
    ground: &dyn CaveGround,
) -> Vec<CaveVertex> {
    let walk_up = WALK_DEG.to_radians().cos();
    let layers: Vec<Drawn> = std::iter::once(&themed.theme)
        .chain(themed.regions.iter().map(|r| &r.theme))
        .map(Drawn::of)
        .collect();
    let layer = |n: Option<usize>| &layers[n.map_or(0, |n| n + 1)];
    let unit = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
    let mut out = Vec::new();
    for (p, indices) in sections {
        let count = p.len() / 3;
        let at = |v: usize| [p[v * 3], p[v * 3 + 1], p[v * 3 + 2]];
        let normals = vertex_normals(p, indices, count);
        let under: Vec<f64> = (0..count)
            .map(|v| {
                let [x, y, z] = at(v);
                ground.height_at(x, z).map_or(f64::INFINITY, |g| g - y)
            })
            .collect();
        for t in indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let mid: [f64; 3] = std::array::from_fn(|k| (at(a)[k] + at(b)[k] + at(c)[k]) / 3.0);
            let along = ground.in_mouth(mid[0], mid[2])
                && ground
                    .height_at(mid[0], mid[2])
                    .is_some_and(|g| (g - mid[1]).abs() <= ALONG_FT)
                && face_up(p, a, b, c) >= ALONG_UP;
            let (below, top) = themed.layers(&[at(a), at(b), at(c)]);
            let (own, over) = (layer(below), layer(top));
            let mixed = |v: usize| themed.cover(top, at(v)) as f32;
            let face = face_of(face_up(p, a, b, c), walk_up);
            let middle = (mixed(a) + mixed(b) + mixed(c)) / 3.0;
            let grain = if middle >= 0.5 {
                over.on(face).grain
            } else {
                own.on(face).grain
            };
            let other = std::array::from_fn(|k| other_of(over.looks[k], over.vary[k]));
            for v in [a, b, c] {
                let [x, y, z] = at(v);
                let normal = normals[v];
                let day = (1.0 - under[v] / DAY_FT).clamp(0.0, 1.0) as f32;
                let near = if day > 0.0 || along {
                    ground.color_at(x, z)
                } else {
                    [0.0; 3]
                };
                let mix = mixed(v);
                let color = if along {
                    linear(near)
                } else {
                    let facing = face_of(f64::from(normal[1]), walk_up);
                    let [a, b] = [own, over].map(|d| unit(d.on(facing).color));
                    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * mix)
                };
                out.push(CaveVertex {
                    at: [x as f32, y as f32, z as f32],
                    theme: grain as f32,
                    normal,
                    day,
                    color,
                    ground: if along { 1.0 } else { 0.0 },
                    ground_color: near,
                    looks: own.looks,
                    vary: own.vary,
                    other,
                    mix,
                });
            }
        }
    }
    out
}

/// How a cave's drawn: as it's played, or only its floors, as a plan of where you stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CavesAs {
    #[default]
    Played,
    /// Only what faces up enough for a mob to stand on, lit as the ground is.
    Floors,
    /// The same, green where a character walks and amber where only a mob climbs.
    Walkable,
}

/// The steepest a mob walks up, degrees.
const MOB_DEG: f64 = 70.0;
/// The floors' colours, sRGB: where a character walks, and where only a mob does.
pub const WALKS: [f32; 3] = [0.36, 0.66, 0.34];
pub const MOB_ONLY: [f32; 3] = [0.88, 0.62, 0.2];

/// Of a cave's mesh, a triangle list, only the floors, as `how` draws them: lit by the day as the
/// ground is, in the floor's own colour or by who walks there. Played gives it back as it is.
pub fn floors_only(mesh: Vec<CaveVertex>, how: CavesAs) -> Vec<CaveVertex> {
    if how == CavesAs::Played {
        return mesh;
    }
    let (walk_up, mob_up) = (WALK_DEG.to_radians().cos(), MOB_DEG.to_radians().cos());
    let mut out = Vec::new();
    for t in mesh.as_chunks::<3>().0 {
        let p: Vec<f64> = t.iter().flat_map(|v| v.at.map(f64::from)).collect();
        let n = cross(&p, 0, 1, 2);
        let l = n[0].hypot(n[1]).hypot(n[2]);
        if l <= 0.0 || n[1] / l < mob_up {
            continue;
        }
        let normal = n.map(|v| (v / l) as f32);
        let tint = match (how, n[1] / l >= walk_up) {
            (CavesAs::Walkable, true) => Some(WALKS),
            (CavesAs::Walkable, false) => Some(MOB_ONLY),
            _ => None,
        };
        for v in t {
            let own = if v.ground > 0.5 { v.color } else { linear(v.color) };
            out.push(CaveVertex {
                normal,
                day: 1.0,
                color: tint.map_or(own, linear),
                ground: 1.0,
                looks: [-1.0; 3],
                ..*v
            });
        }
    }
    out
}

/// Veins' three texels, as cave themes' rows and ground looks' have them: their colour, sRGB 0 to
/// 1, and strength; their size, width, fine veins' strength and glow's share; and their glow's
/// colour, linear. All 0 for none.
pub(crate) fn vein_rows(veins: Option<&wanderdelve_ground::cave_themes::Veins>) -> [[f32; 4]; 3] {
    let Some(v) = veins else {
        return [[0.0; 4]; 3];
    };
    let unit = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
    let [r, g, b] = unit(v.color);
    let glow = v.glow.as_ref();
    let glow_color = glow.map_or([0.0; 4], |g| {
        let [r, g, b] = unit(g.color).map(|c| c.powf(2.2));
        [r, g, b, 0.0]
    });
    [
        [r, g, b, v.strength.clamp(0.0, 1.0) as f32],
        [
            v.size.max(1.0) as f32,
            v.width.clamp(0.0, 0.5) as f32,
            v.fine.clamp(0.0, 1.0) as f32,
            glow.map_or(0.0, |g| g.share.clamp(0.0, 1.0) as f32),
        ],
        glow_color,
    ]
}

/// An sRGB colour, 0 to 1, made linear.
fn linear(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// How much triangle a, b, c faces up: its unit normal's y.
fn face_up(p: &[f64], a: usize, b: usize, c: usize) -> f64 {
    let n = cross(p, a, b, c);
    n[1] / n[0].hypot(n[1]).hypot(n[2]).max(1e-12)
}

fn cross(p: &[f64], a: usize, b: usize, c: usize) -> [f64; 3] {
    let u = [
        p[b * 3] - p[a * 3],
        p[b * 3 + 1] - p[a * 3 + 1],
        p[b * 3 + 2] - p[a * 3 + 2],
    ];
    let w = [
        p[c * 3] - p[a * 3],
        p[c * 3 + 1] - p[a * 3 + 1],
        p[c * 3 + 2] - p[a * 3 + 2],
    ];
    [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ]
}

/// Each corner's normal: the sum of its triangles' normals, weighted by their areas, made unit.
fn vertex_normals(p: &[f64], indices: &[u32], count: usize) -> Vec<[f32; 3]> {
    let mut sum = vec![[0.0f64; 3]; count];
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let n = cross(p, a, b, c);
        for v in [a, b, c] {
            for k in 0..3 {
                sum[v][k] += n[k];
            }
        }
    }
    sum.iter()
        .map(|n| {
            let l = n[0].hypot(n[1]).hypot(n[2]);
            let l = if l > 0.0 { l } else { 1.0 };
            [(n[0] / l) as f32, (n[1] / l) as f32, (n[2] / l) as f32]
        })
        .collect()
}
