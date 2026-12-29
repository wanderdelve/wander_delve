//! Decals on cave rock: marks such as lava seams or runes laid over a network's rock so they follow
//! its shape. Each is a box, and the rock's triangles inside it are clipped to it and drawn again
//! with the mark's picture over them (Lengyel, "Applying Decals to Arbitrary Surfaces", Game
//! Programming Gems 2, 2001). Their corners are the rock's, blended, so they're lit as the rock
//! under them is.
//!
//! The pictures are the structure marks' (structures/mark_pixels.rs), painted at `DECAL_PX` across,
//! one layer each.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::ground::caves::CaveVertex;
use crate::structures::mark_pixels::{MarkSpec, mark_pixels_across};
pub use wanderdelve_source::caves::DECAL_MARKS;

/// How many pixels a decal's picture is on a side.
pub const DECAL_PX: u32 = 256;
/// The surfaces a decal lies on, by which way it faces: a floor, a wall or a ceiling.
pub const DECAL_SURFACES: [&str; 3] = ["floors", "walls", "ceilings"];
/// A decal's picture's layer: its surface's place in `DECAL_SURFACES`, then its mark's in
/// `DECAL_MARKS`, so a mark has a look of its own on each.
pub fn decal_layer(surface: usize, mark: usize) -> usize {
    surface * DECAL_MARKS.len() + mark
}

/// How many pictures there are.
pub const DECAL_LOOKS: usize = DECAL_SURFACES.len() * DECAL_MARKS.len();

/// How far a decal's corners stand off the rock, so it never fights it.
const LIFT_FT: f32 = 0.04;
/// How squarely rock has to face back along a decal for it to lie on it: a cosine.
const FACING: f32 = 0.2;

/// A decal: the middle of its box, the way it faces, into the rock, which way its picture's up,
/// its picture's size, how deep its box reaches each way, which picture it is, by its place in
/// `DECAL_LOOKS`, and how it glows, its colour, linear, and share, or none.
#[derive(Debug, Clone, PartialEq)]
pub struct Decal {
    pub at: [f32; 3],
    pub facing: [f32; 3],
    pub up: [f32; 3],
    pub size: [f32; 2],
    pub depth: f32,
    pub look: usize,
    pub glow: Option<[f32; 4]>,
}

/// What a decal's corner has besides the rock's: where it is on its picture, its picture's layer
/// and glow's share, then its glow's colour, linear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct DecalCorner {
    pub picture: [f32; 4],
    pub glow: [f32; 4],
}

/// The pictures, each `DECAL_PX` square RGBA bytes, one after another.
pub fn decal_pictures() -> Vec<u8> {
    let px = DECAL_PX as usize;
    let mut out = Vec::with_capacity(DECAL_LOOKS * px * px * 4);
    for surface in DECAL_SURFACES {
        for (n, kind) in DECAL_MARKS.iter().enumerate() {
            out.extend(picture(surface, kind, n));
        }
    }
    out
}

/// Which surfaces' look of mark `kind` a decal on `surface` takes, first to last that paints it:
/// its own, then the other level one, then walls. Damp is a seep stain everywhere, not a wall's
/// waterline, which only fits a wall's foot.
fn looks_from(surface: &str, kind: &str) -> [&'static str; 3] {
    match (surface, kind) {
        (_, "damp") => ["ceilings", "floors", "walls"],
        ("floors", _) => ["floors", "ceilings", "walls"],
        ("ceilings", _) => ["ceilings", "floors", "walls"],
        _ => ["walls", "ceilings", "floors"],
    }
}

/// Mark `kind`'s picture on `surface`, the n-th mark, as structure marks paint it (`looks_from`).
/// One that fills its square to the edges, as moss does, is given a ragged round edge, so it lies
/// as a patch and not a tile.
fn picture(surface: &str, kind: &str, n: usize) -> Vec<u8> {
    let painted = |on: &str| {
        let pixels = mark_pixels_across(&spec(kind, on, n), on, DECAL_PX as usize);
        (pixels.rgba.chunks(4).any(|p| p[3] > 0)).then_some(pixels)
    };
    let [a, b, c] = looks_from(surface, kind);
    let mut pixels = painted(a)
        .or_else(|| painted(b))
        .or_else(|| painted(c))
        .unwrap_or_else(|| mark_pixels_across(&spec(kind, surface, n), surface, DECAL_PX as usize));
    if fills_edges(&pixels.rgba) {
        ragged(&mut pixels.rgba, n);
    }
    debug_assert_eq!((pixels.w, pixels.h), (DECAL_PX as usize, DECAL_PX as usize));
    pixels.rgba
}

/// How far in from a picture's edge counts as its edge, a share of its side.
const RIM: f32 = 0.08;

/// Whether a picture's rim is mostly painted.
fn fills_edges(rgba: &[u8]) -> bool {
    let px = DECAL_PX as usize;
    let rim = (px as f32 * RIM) as usize;
    let (mut on, mut all) = (0, 0);
    for y in 0..px {
        for x in 0..px {
            if x.min(y).min(px - 1 - x).min(px - 1 - y) < rim {
                all += 1;
                on += usize::from(rgba[(y * px + x) * 4 + 3] > 20);
            }
        }
    }
    on * 3 > all
}

/// Fades a picture out past a ragged circle, its wobble its own for the n-th mark.
fn ragged(rgba: &mut [u8], n: usize) {
    let px = DECAL_PX as usize;
    let phase = n as f32 * 1.7;
    for y in 0..px {
        for x in 0..px {
            let (u, v) = (
                (x as f32 + 0.5) / px as f32 - 0.5,
                (y as f32 + 0.5) / px as f32 - 0.5,
            );
            let (r, a) = (u.hypot(v), v.atan2(u));
            let edge = 0.38
                + 0.05 * (3.0 * a + phase).sin()
                + 0.03 * (5.0 * a + phase * 2.3).sin()
                + 0.015 * (11.0 * a + phase * 0.7).sin();
            let keep = 1.0 - ((r - edge + 0.06) / 0.08).clamp(0.0, 1.0);
            let i = (y * px + x) * 4 + 3;
            rgba[i] = (rgba[i] as f32 * keep * keep * (3.0 - 2.0 * keep)) as u8;
        }
    }
}

/// A mark 6 ft square, the n-th, as structure marks are asked for.
fn spec(kind: &str, on: &str, n: usize) -> MarkSpec {
    MarkSpec {
        kind: kind.into(),
        side: on.into(),
        along: n as f64,
        up: 0.0,
        width: 6.0,
        height: 6.0,
    }
}

/// A stored decal (wanderdelve_source::caves::Decal), where it is on the Land, as it's drawn: its
/// picture its mark's on the surface it faces, its glow its mark's, as structure marks glow, and
/// its box as deep as half its smaller side and a foot more. None for a mark there's no picture of.
pub fn drawn(d: &wanderdelve_source::caves::Decal) -> Option<Decal> {
    let mark = DECAL_MARKS.iter().position(|m| *m == d.mark)?;
    let facing = d.facing.map(|v| v as f32);
    let surface = match Vec3::from(facing).normalize_or_zero().y {
        y if y < -0.6 => 0,
        y if y > 0.6 => 2,
        _ => 1,
    };
    let size = d.size.map(|v| v as f32);
    Some(Decal {
        at: d.at.map(|v| v as f32),
        facing,
        up: d.up.map(|v| v as f32),
        size,
        depth: size[0].min(size[1]) / 2.0 + 1.0,
        look: decal_layer(surface, mark),
        glow: crate::structures::marks::mark_glow(None, &d.mark),
    })
}

/// Each decal's corners, triangles of the rock in `mesh`, a triangle list, clipped to its box, and
/// what else they have, in step.
pub fn clip_decals(mesh: &[CaveVertex], decals: &[Decal]) -> (Vec<CaveVertex>, Vec<DecalCorner>) {
    let mut corners = Vec::new();
    let mut extra = Vec::new();
    for decal in decals {
        let into = Vec3::from(decal.facing).normalize_or(Vec3::NEG_Y);
        let across = Vec3::from(decal.up).cross(into).normalize_or(Vec3::X);
        let up = into.cross(across);
        let middle = Vec3::from(decal.at);
        let [w, h] = decal.size.map(|s| s / 2.0);
        let local = |p: Vec3| {
            let d = p - middle;
            Vec3::new(d.dot(across), d.dot(up), d.dot(into))
        };
        let (glow, share) = match decal.glow {
            Some([r, g, b, s]) => ([r, g, b, 0.0], s),
            None => ([0.0; 4], 0.0),
        };
        for tri in mesh.as_chunks::<3>().0 {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|v| Vec3::from(v.at));
            let face = (b - a).cross(c - a).normalize_or_zero();
            // It lies on rock facing back at it, never through to the rock behind.
            if face.dot(-into) < FACING {
                continue;
            }
            // Each corner as how much of the triangle's three it is, and where it is in the box.
            let mut poly: Vec<([f32; 3], Vec3)> = [a, b, c]
                .iter()
                .enumerate()
                .map(|(k, &p)| {
                    let mut weights = [0.0; 3];
                    weights[k] = 1.0;
                    (weights, local(p))
                })
                .collect();
            for (axis, reach) in [(0, w), (1, h), (2, decal.depth)] {
                for side in [1.0, -1.0] {
                    poly = clip(&poly, axis, side, reach);
                    if poly.len() < 3 {
                        break;
                    }
                }
            }
            if poly.len() < 3 {
                continue;
            }
            let corner = |(weights, at): &([f32; 3], Vec3)| {
                let mut v = blend(tri.as_slice(), weights);
                let normal = Vec3::from(v.normal).normalize_or(-into);
                v.at = (Vec3::from(v.at) + normal * LIFT_FT).to_array();
                let picture = [
                    0.5 + at.x / (2.0 * w),
                    0.5 - at.y / (2.0 * h),
                    decal.look as f32,
                    share,
                ];
                (v, DecalCorner { picture, glow })
            };
            for k in 1..poly.len() - 1 {
                for p in [&poly[0], &poly[k], &poly[k + 1]] {
                    let (v, e) = corner(p);
                    corners.push(v);
                    extra.push(e);
                }
            }
        }
    }
    (corners, extra)
}

/// `poly` with what's past `reach` on `side` of `axis` cut off.
fn clip(poly: &[([f32; 3], Vec3)], axis: usize, side: f32, reach: f32) -> Vec<([f32; 3], Vec3)> {
    let inside = |p: &Vec3| p[axis] * side <= reach;
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (k, now) in poly.iter().enumerate() {
        let next = &poly[(k + 1) % poly.len()];
        if inside(&now.1) {
            out.push(*now);
        }
        if inside(&now.1) != inside(&next.1) {
            let t = (reach - now.1[axis] * side) / ((next.1[axis] - now.1[axis]) * side);
            let weights = std::array::from_fn(|i| now.0[i] + (next.0[i] - now.0[i]) * t);
            out.push((weights, now.1.lerp(next.1, t)));
        }
    }
    out
}

/// The corner `weights` of the way between a triangle's three, every number of theirs blended.
fn blend(tri: &[CaveVertex], weights: &[f32; 3]) -> CaveVertex {
    let mut out = CaveVertex::default();
    let into: &mut [f32] = bytemuck::cast_slice_mut(std::slice::from_mut(&mut out));
    for (k, v) in tri.iter().enumerate() {
        let from: &[f32] = bytemuck::cast_slice(std::slice::from_ref(v));
        for (o, f) in into.iter_mut().zip(from) {
            *o += f * weights[k];
        }
    }
    // What's one of a few, not a blend, is the nearest corner's.
    let nearest = (0..3)
        .max_by(|&a, &b| weights[a].total_cmp(&weights[b]))
        .unwrap_or(0);
    let near = tri[nearest];
    out.theme = near.theme;
    out.looks = near.looks;
    out.vary = near.vary;
    out.other = near.other;
    out.ground = near.ground;
    out
}
