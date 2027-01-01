//! A built object's mesh, as the old client builds it for play (`render/builtMeshes.js`
//! objectGeometry, with the play look's `facet` and `shade`): each piece's primitive sized, turned
//! and moved into place, coloured by its palette colour, each piece's colour straying a little
//! from the next and darker toward its foot, and the whole darker toward the ground. Faces are
//! flat, their normals each triangle's, but for a dome's curve, drawn smooth. Colours are linear, as the old client's are.

use glam::{DQuat, DVec3};

use super::csg::{Corner, subtract};
use super::leafsets::leafset_geometry;
use super::primitives::{TYPES, dome_normal, polygon, primitive, rounded_box, rounded_box_normal};
use super::recipe::{Piece, Recipe};
use super::tubes::{Section, tubes_geometry};

/// How far a piece's brightness strays, all told.
const PIECE_TINT: f64 = 0.14;
/// How high the ground's shade reaches, in feet.
pub(crate) const GROUND_SHADE_FT: f64 = 1.5;

/// A mesh: triangles, three corners each, with a colour and the triangle's normal at each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObjectMesh {
    pub positions: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// The play look's `edges`: how far each corner is from its face's edges, left, right, foot and
    /// head, in feet across the face, and whether its face is edged: 1 a side, 0.5 a top or
    /// bottom, 0 not.
    pub edge_dist: Vec<[f32; 4]>,
    pub edge_on: Vec<f32>,
    /// Each corner's palette colour, where each copy picks it from a range (its colour then only
    /// its shade), or NO_RANGE.
    pub swatches: Vec<u32>,
    /// How high over its foot each corner's piece fades into the surface, for a blended piece's
    /// corners, or empty.
    pub blend: Vec<f32>,
    /// How much each corner's piece shines by itself, 0 to 1, or empty for none.
    pub glow: Vec<f32>,
}

/// A corner whose colour is its own, not picked from a range.
pub const NO_RANGE: u32 = u32::MAX;

impl ObjectMesh {
    pub fn triangles(&self) -> usize {
        self.positions.len() / 3
    }
}

/// The old client's hash of a piece's place in its object, 0 to 1.
fn hash(n: f64) -> f64 {
    let x = (n * 127.1 + 311.7).sin() * 43758.5453;
    x - x.floor()
}

/// A colour `#rrggbb`, linear, or magenta for one it can't read.
pub fn linear(hex: &str) -> DVec3 {
    let n = hex
        .strip_prefix('#')
        .and_then(|h| u32::from_str_radix(h, 16).ok())
        .unwrap_or(0xff00ff);
    let c = |shift: u32| {
        let c = f64::from((n >> shift) & 0xff) / 255.0;
        if c < 0.04045 {
            c * 0.0773993808
        } else {
            (c * 0.9478672986 + 0.0521327014).powf(2.4)
        }
    };
    DVec3::new(c(16), c(8), c(0))
}

/// A colour's hue moved by `dh` of a turn, as three.js's Color.offsetHSL(dh, 0, 0) moves it.
fn offset_hue(c: DVec3, dh: f64) -> DVec3 {
    let (r, g, b) = (c.x, c.y, c.z);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (min + max) / 2.0;
    let (mut h, s) = if min == max {
        (0.0, 0.0)
    } else {
        let d = max - min;
        let s = if l <= 0.5 {
            d / (max + min)
        } else {
            d / (2.0 - max - min)
        };
        let h = if max == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h / 6.0, s)
    };
    h = (h + dh).rem_euclid(1.0);
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    if s == 0.0 {
        return DVec3::splat(l);
    }
    let p = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let q = 2.0 * l - p;
    let hue = |mut t: f64| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            q + (p - q) * 6.0 * t
        } else if t < 0.5 {
            p
        } else if t < 2.0 / 3.0 {
            q + (p - q) * 6.0 * (2.0 / 3.0 - t)
        } else {
            q
        }
    };
    DVec3::new(hue(h + 1.0 / 3.0), hue(h), hue(h - 1.0 / 3.0))
}

/// A piece's turn, yaw, pitch and roll in degrees, as three.js's Euler in "YXZ" order.
pub(crate) fn turn_of(turn: [f64; 3]) -> DQuat {
    let r = |d: f64| d.to_radians();
    DQuat::from_euler(glam::EulerRot::YXZ, r(turn[0]), r(turn[1]), r(turn[2]))
}

/// The way a piece turned `turn` has its own x, y and z.
pub fn axes_of(turn: [f64; 3]) -> [[f64; 3]; 3] {
    let q = turn_of(turn);
    [DVec3::X, DVec3::Y, DVec3::Z].map(|a| (q * a).to_array())
}

/// Turn `turn` once it's turned `deg` degrees more about axis `axis` (0, 1 or 2 for x, y or z):
/// the piece's own, or the object's.
pub fn turned_about(turn: [f64; 3], axis: usize, deg: f64, own: bool) -> [f64; 3] {
    let q = turn_of(turn);
    let more = DQuat::from_axis_angle(DVec3::AXES[axis], deg.to_radians());
    let now = if own { q * more } else { more * q };
    let (yaw, pitch, roll) = now.normalize().to_euler(glam::EulerRot::YXZ);
    [yaw, pitch, roll].map(f64::to_degrees)
}

/// A piece's outside as triangles in place in its object, to find what a line meets: a moving
/// piece's is its box.
pub fn piece_surface(piece: &Piece) -> Vec<[[f64; 3]; 3]> {
    let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
    let points: Vec<DVec3> = match piece.kind.as_str() {
        "cards" => super::cards::cards_geometry(
            piece.kinds.as_deref().unwrap_or_default(),
            piece.crown.unwrap_or_default(),
            piece.cards.as_deref().unwrap_or_default(),
            None,
        )
        .iter()
        .map(|c| q * c.at + at)
        .collect(),
        "flowingSurface" | "cloud" => {
            let size = DVec3::from_array(piece.size);
            let unit = primitive("box", 1.0, false).unwrap_or_default();
            unit.into_iter().flatten().map(|p| q * (p * size) + at).collect()
        }
        _ => piece_corners(piece)
            .map(|(points, ..)| points)
            .unwrap_or_default(),
    };
    let corners = points.as_chunks::<3>().0.iter();
    corners.map(|t| t.map(|p| p.to_array())).collect()
}

/// A piece's triangles in place in its object, or None for one that isn't a primitive.
pub fn piece_triangles(piece: &Piece, crude: bool) -> Option<Vec<[DVec3; 3]>> {
    let unit = match piece.kind.as_str() {
        "polygon" => polygon(piece.outline.as_deref()?)?,
        "roundedBox" => rounded_box(DVec3::from_array(piece.size), piece.radius.unwrap_or(0.0), crude),
        kind => primitive(kind, piece.taper.unwrap_or(1.0), crude)?,
    };
    let (size, at, q) = (
        DVec3::from_array(piece.size),
        DVec3::from_array(piece.at),
        turn_of(piece.turn),
    );
    Some(unit.into_iter().map(|t| t.map(|p| q * (p * size) + at)).collect())
}

/// A piece's corners in place in its object, their own normals (zero for their faces'), and their
/// edge distances and edging; or None for a piece that isn't a primitive, tube set or leafset.
#[allow(clippy::type_complexity)]
fn piece_corners(piece: &Piece) -> Option<(Vec<DVec3>, Vec<DVec3>, (Vec<[f32; 4]>, Vec<f32>))> {
    if piece.kind == "tubes" {
        let section = Section {
            sides: piece.sides,
            aspect: piece.aspect.unwrap_or(1.0),
            crude: piece.crude,
            bark: [1.0, 1.0],
        };
        let corners = tubes_geometry(piece.tubes.as_deref().unwrap_or_default(), section);
        let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
        let points = corners.iter().map(|c| q * c.at + at).collect();
        let normals = corners.iter().map(|c| q * c.out).collect();
        let dist = corners
            .iter()
            .map(|c| c.edge.unwrap_or_default().map(|d| d as f32))
            .collect();
        let on = corners
            .iter()
            .map(|c| if c.edge.is_some() { 0.5 } else { 0.0 })
            .collect();
        return Some((points, normals, (dist, on)));
    }
    if piece.kind == "leafset" {
        let corners = leafset_geometry(&piece.leafset_strips());
        let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
        let points = corners.iter().map(|c| q * c.at + at).collect();
        let normals = corners.iter().map(|c| q * c.out).collect();
        let none = (vec![[0.0; 4]; corners.len()], vec![0.0; corners.len()]);
        return Some((points, normals, none));
    }
    let tris = piece_triangles(piece, piece.crude)?;
    let points: Vec<DVec3> = tris.into_iter().flatten().collect();
    let edged = edges(piece, points.len());
    let normals = if piece.kind == "dome" {
        let (size, q) = (DVec3::from_array(piece.size), turn_of(piece.turn));
        let unit = primitive("dome", 1.0, piece.crude)?;
        unit.iter()
            .flat_map(|t| t.map(|p| dome_normal(p, t, size).map_or(DVec3::ZERO, |n| q * n)))
            .collect()
    } else if piece.kind == "roundedBox" {
        let (size, q) = (DVec3::from_array(piece.size), turn_of(piece.turn));
        let radius = piece.radius.unwrap_or(0.0);
        rounded_box(size, radius, piece.crude)
            .into_iter()
            .flatten()
            .map(|p| rounded_box_normal(p, size, radius).map_or(DVec3::ZERO, |n| q * n))
            .collect()
    } else {
        vec![DVec3::ZERO; points.len()]
    };
    Some((points, normals, edged))
}

/// A face: its key, whether it's flat, and its corners: across it, up it, and which corner.
type Face = (String, bool, Vec<(f64, f64, usize)>);

/// The pieces whose flat faces are edged.
const EDGED: [&str; 6] = ["box", "wedge", "cylinder", "cone", "pyramid", "tetrahedron"];

/// A number with two decimals and no negative zero, for grouping faces.
fn fixed(v: f64) -> String {
    let s = format!("{v:.2}");
    if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') {
        "0.00".into()
    } else {
        s
    }
}

/// A piece's `count` corners' edge distances and edging, as the old client's edgeAttributes
/// works them out from its primitive sized but not turned: each face found by its normal and
/// how far it is from the middle, and each corner's distance from the face's extent.
fn edges(piece: &Piece, count: usize) -> (Vec<[f32; 4]>, Vec<f32>) {
    let mut dist = vec![[0.0; 4]; count];
    let mut on = vec![0.0; count];
    if !EDGED.contains(&piece.kind.as_str()) {
        return (dist, on);
    }
    let Some(unit) = primitive(&piece.kind, piece.taper.unwrap_or(1.0), false) else {
        return (dist, on);
    };
    let size = DVec3::from_array(piece.size);
    // In float32, as the old client's buffers hold them, so faces group as its do.
    let p: Vec<DVec3> = unit
        .into_iter()
        .flatten()
        .map(|q| (q * size).as_vec3().as_dvec3())
        .collect();
    if p.len() != count {
        return (dist, on);
    }
    let mut faces: Vec<Face> = Vec::new();
    for i in (0..count).step_by(3) {
        let (a, b, c) = (p[i], p[i + 1], p[i + 2]);
        let n = (b - a).cross(c - a);
        if n.length_squared() < 1e-12 {
            continue;
        }
        let n = n.normalize();
        let flat = n.y.abs() > 0.99;
        let (u, v) = if flat {
            (DVec3::X, DVec3::NEG_Z)
        } else {
            let u = DVec3::Y.cross(n).normalize();
            (u, n.cross(u))
        };
        let key = format!("{},{},{}|{}", fixed(n.x), fixed(n.y), fixed(n.z), fixed(n.dot(a)));
        let at = match faces.iter().position(|f| f.0 == key) {
            Some(at) => at,
            None => {
                faces.push((key, flat, Vec::new()));
                faces.len() - 1
            }
        };
        for k in 0..3 {
            faces[at].2.push((p[i + k].dot(u), p[i + k].dot(v), i + k));
        }
    }
    for (_, flat, corners) in faces {
        let lo_u = corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
        let hi_u = corners.iter().map(|c| c.0).fold(f64::NEG_INFINITY, f64::max);
        let lo_v = corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
        let hi_v = corners.iter().map(|c| c.1).fold(f64::NEG_INFINITY, f64::max);
        for (x, y, i) in corners {
            dist[i] = [x - lo_u, hi_u - x, y - lo_v, hi_v - y].map(|d| d as f32);
            on[i] = if flat { 0.5 } else { 1.0 };
        }
    }
    (dist, on)
}

/// Scales each corner's colour by `shade` of its height, the lowest and the highest.
fn shade_by(points: &[DVec3], colors: &mut [DVec3], shade: impl Fn(f64, f64, f64) -> f64) {
    let low = points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let high = points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    for (p, c) in points.iter().zip(colors) {
        *c *= shade(p.y, low, high);
    }
}

fn up_share(y: f64, low: f64, high: f64) -> f64 {
    ((y - low) / (high - low).max(0.1)).clamp(0.0, 1.0)
}

/// The object's mesh, its colours with `params` in place of its palette's parameters, or None
/// when it has nothing drawn this way. Holes and pictured pieces aren't drawn yet.
pub fn object_mesh(recipe: &Recipe, params: &[String]) -> Option<ObjectMesh> {
    let palette: Vec<DVec3> = recipe.colors(params).into_iter().map(linear).collect();
    let ranged = recipe.ranges(params);
    let swatch_of = |piece: &Piece| {
        if ranged.get(piece.color).is_some_and(|r| !r.is_empty()) {
            piece.color as u32
        } else {
            NO_RANGE
        }
    };
    // A ranged colour's corners carry only their shade.
    let color_of = |piece: &Piece| {
        if swatch_of(piece) != NO_RANGE {
            return DVec3::ONE;
        }
        palette
            .get(piece.color)
            .copied()
            .unwrap_or(DVec3::new(1.0, 0.0, 1.0))
    };
    // Each piece's corners, coloured and edged; the holes plain, in their palette colour.
    let corners = |piece: &Piece, shade: Option<f64>| -> Option<Vec<[Corner; 3]>> {
        let (points, normals, edged) = piece_corners(piece)?;
        let mut tint = vec![color_of(piece); points.len()];
        if let Some(n) = shade {
            let c = offset_hue(
                tint[0] * (1.0 + PIECE_TINT * (hash(n) - 0.5)),
                (hash(n + 101.0) - 0.5) * 0.02,
            );
            tint = vec![c; points.len()];
            shade_by(&points, &mut tint, |y, low, high| {
                0.84 + 0.2 * up_share(y, low, high)
            });
        }
        let (dist, on) = edged;
        let all: Vec<Corner> = (0..points.len())
            .map(|i| Corner {
                at: points[i],
                color: tint[i],
                edge_dist: dist[i].map(f64::from),
                edge_on: f64::from(on[i]),
                normal: normals[i],
            })
            .collect();
        Some(all.chunks(3).map(|t| [t[0], t[1], t[2]]).collect())
    };
    let drawn = |p: &Piece| {
        (TYPES.contains(&p.kind.as_str()) || matches!(p.kind.as_str(), "tubes" | "polygon" | "leafset"))
            && !p.pictured()
            && !p.ground
            && p.blend.is_none()
            && !p.mark
    };
    let holes: Vec<Vec<[Corner; 3]>> = recipe
        .pieces
        .iter()
        .filter(|p| p.cut && drawn(p))
        .filter_map(|p| corners(p, None))
        .collect();
    let mut all: Vec<Corner> = Vec::new();
    let mut swatches: Vec<u32> = Vec::new();
    let mut glow: Vec<f32> = Vec::new();
    for (n, piece) in recipe.pieces.iter().enumerate() {
        if piece.cut || !drawn(piece) {
            continue;
        }
        let Some(mut tris) = corners(piece, Some(n as f64)) else {
            continue;
        };
        for hole in &holes {
            if overlaps(&tris, hole) {
                tris = subtract(&tris, hole);
            }
        }
        swatches.extend(std::iter::repeat_n(swatch_of(piece), tris.len() * 3));
        glow.extend(std::iter::repeat_n(piece.glow() as f32, tris.len() * 3));
        all.extend(tris.into_iter().flatten());
    }
    if all.is_empty() {
        return None;
    }
    let points: Vec<DVec3> = all.iter().map(|c| c.at).collect();
    let mut colors: Vec<DVec3> = all.iter().map(|c| c.color).collect();
    shade_by(&points, &mut colors, |y, low, high| {
        (0.8 + 0.3 * up_share(y, low, high)) * (0.55 + 0.45 * (y / GROUND_SHADE_FT).clamp(0.0, 1.0))
    });
    let mut mesh = ObjectMesh {
        swatches,
        glow,
        ..ObjectMesh::default()
    };
    for (t, c) in all.chunks(3).zip(colors.chunks(3)) {
        let face = (t[1].at - t[0].at).cross(t[2].at - t[0].at).normalize_or_zero();
        for k in 0..3 {
            mesh.positions.push(t[k].at.as_vec3().to_array());
            mesh.colors.push(c[k].as_vec3().to_array());
            let own = t[k].normal;
            mesh.normals
                .push(if own == DVec3::ZERO { face } else { own }.as_vec3().to_array());
            mesh.edge_dist.push(t[k].edge_dist.map(|d| d as f32));
            mesh.edge_on.push(t[k].edge_on as f32);
        }
    }
    Some(mesh)
}

/// Whether two sets of triangles' bounding boxes meet.
pub(crate) fn overlaps(a: &[[Corner; 3]], b: &[[Corner; 3]]) -> bool {
    let bounds = |t: &[[Corner; 3]]| {
        t.iter()
            .flatten()
            .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), c| {
                (lo.min(c.at), hi.max(c.at))
            })
    };
    let ((alo, ahi), (blo, bhi)) = (bounds(a), bounds(b));
    alo.cmple(bhi).all() && blo.cmple(ahi).all()
}

/// The tint a placed copy of an object that varies by `vary` (its colorVary) is drawn with, which
/// its colours are multiplied by: up to `vary` lighter or darker, leaning up to half as far toward
/// a hue, both picked by where it stands, (x, z). White for one that doesn't vary. As the old
/// client's `render/objectMeshes.js` copyTint, linear.
pub fn copy_tint(x: f64, z: f64, vary: f64) -> DVec3 {
    if vary == 0.0 {
        return DVec3::ONE;
    }
    let roll = |salt: u32| wanderdelve_ground::own::own_roll(x, z, salt);
    // setHSL(roll, 1, 0.5): a pure hue.
    let lean = offset_hue(DVec3::new(1.0, 0.0, 0.0), roll(0x1b873593));
    let color = DVec3::ONE.lerp(lean, vary / 2.0 * roll(0x68e31da4));
    color * (1.0 + vary * (2.0 * roll(0x7feb352d) - 1.0))
}

/// What a mark's corners carry in `edge_on`, past any edged face's; a ground piece's carry 0.
pub const MARK: f32 = 2.0;

/// How far in from a mark's outline, as a share of the way to its middle, it's at its full colour.
const MARK_FULL: f64 = 0.45;

/// Which of an object's pieces lie on the surface beneath, for `ground_mesh`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lying {
    /// Those drawn as the surface, `ground`.
    Ground,
    /// The marks on it, `mark`.
    Marks,
    /// Those fading into it near their foot, `blend`.
    Blended,
}

/// The pieces drawn as the surface beneath, the marks on it, or those fading into it, as `lying`
/// says, as one mesh, or None when it has none. Their colours are the palette's alone, with no shading: the
/// surface's look and light are worked out where they're drawn. A ground piece keeps its own shape;
/// a mark is a flat fan over its footprint, lying at its foot, each corner's `edge_dist.x` how
/// strong its colour is there, full in its middle and none at its outline, and `edge_dist.y` how
/// many marks come before it. A blended piece keeps its shape, its colour shaded and its faces
/// edged as a standing piece's are, each corner's `blend` how high over its foot it fades into
/// the surface.
pub fn ground_mesh(recipe: &Recipe, params: &[String], lying: Lying) -> Option<ObjectMesh> {
    let palette: Vec<DVec3> = recipe.colors(params).into_iter().map(linear).collect();
    let mut mesh = ObjectMesh::default();
    let mut before = 0.0;
    let wanted = |p: &&Piece| {
        !p.cut
            && match lying {
                Lying::Marks => p.mark,
                Lying::Ground => p.ground && !p.mark,
                Lying::Blended => p.blend.is_some() && !p.ground && !p.mark,
            }
    };
    for (n, piece) in recipe.pieces.iter().enumerate() {
        if !wanted(&piece) {
            continue;
        }
        let color = palette
            .get(piece.color)
            .copied()
            .unwrap_or(DVec3::new(1.0, 0.0, 1.0));
        if lying == Lying::Blended {
            blended_corners(&mut mesh, piece, color, n as f64);
            continue;
        }
        let corners: Vec<(DVec3, DVec3, f32)> = if piece.mark {
            mark_corners(piece)
        } else {
            let Some((points, normals, _)) = piece_corners(piece) else {
                continue;
            };
            let mut out = Vec::with_capacity(points.len());
            for t in 0..points.len() / 3 {
                let p = &points[t * 3..t * 3 + 3];
                let face = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                for k in 0..3 {
                    let own = normals[t * 3 + k];
                    out.push((p[k], if own == DVec3::ZERO { face } else { own }, 0.0));
                }
            }
            out
        };
        // Each mark lies a little over those before it, so the later ones show where they overlap.
        let order = before;
        before += 1.0;
        for (at, normal, strength) in corners {
            mesh.positions.push(at.as_vec3().to_array());
            mesh.colors.push(color.as_vec3().to_array());
            mesh.normals.push(normal.as_vec3().to_array());
            mesh.edge_dist.push([strength, order, 0.0, 0.0]);
            mesh.edge_on.push(if piece.mark { MARK } else { 0.0 });
            mesh.swatches.push(NO_RANGE);
            // A ground piece is the surface, which doesn't shine.
            mesh.glow.push(if piece.mark { piece.glow() as f32 } else { 0.0 });
        }
    }
    (!mesh.positions.is_empty()).then_some(mesh)
}

/// Blended piece `piece`, the `n`th of its object, of `color`, added to `mesh`: tinted and shaded
/// up its height and its faces edged, as `object_mesh` has a standing piece.
fn blended_corners(mesh: &mut ObjectMesh, piece: &Piece, color: DVec3, n: f64) {
    let Some((points, normals, (dist, on))) = piece_corners(piece) else {
        return;
    };
    let tint = offset_hue(
        color * (1.0 + PIECE_TINT * (hash(n) - 0.5)),
        (hash(n + 101.0) - 0.5) * 0.02,
    );
    let mut colors = vec![tint; points.len()];
    shade_by(&points, &mut colors, |y, low, high| {
        0.84 + 0.2 * up_share(y, low, high)
    });
    let blend = piece.blend.unwrap_or(0.0) as f32;
    for t in 0..points.len() / 3 {
        let p = &points[t * 3..t * 3 + 3];
        let face = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        for k in t * 3..t * 3 + 3 {
            let own = normals[k];
            mesh.positions.push(points[k].as_vec3().to_array());
            mesh.colors.push(colors[k].as_vec3().to_array());
            mesh.normals
                .push(if own == DVec3::ZERO { face } else { own }.as_vec3().to_array());
            mesh.edge_dist.push(dist[k]);
            mesh.edge_on.push(on[k]);
            mesh.swatches.push(NO_RANGE);
            mesh.blend.push(blend);
            mesh.glow.push(piece.glow() as f32);
        }
    }
}

/// A mark's footprint, seen from above, as points round it in the piece's own feet: a polygon's
/// outline, a box's corners, or an oval round anything else, turned by its yaw.
fn footprint(piece: &Piece) -> Vec<glam::DVec2> {
    let [w, _, d] = piece.size;
    let round: Vec<[f64; 2]> = match (piece.kind.as_str(), &piece.outline) {
        ("polygon", Some(outline)) if outline.len() >= 3 => outline.clone(),
        ("box" | "wedge", _) => vec![[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]],
        _ => (0..20)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / 20.0;
                [0.5 * a.cos(), 0.5 * a.sin()]
            })
            .collect(),
    };
    let yaw = turn_of([piece.turn[0], 0.0, 0.0]);
    round
        .into_iter()
        .map(|[x, z]| {
            let p = yaw * DVec3::new(x * w, 0.0, z * d);
            glam::DVec2::new(p.x + piece.at[0], p.z + piece.at[2])
        })
        .collect()
}

/// A mark's corners: a fan from its middle out to its footprint, through a ring where it starts to
/// fade, all facing up at its foot.
fn mark_corners(piece: &Piece) -> Vec<(DVec3, DVec3, f32)> {
    let outline = footprint(piece);
    let n = outline.len();
    let middle = outline.iter().copied().sum::<glam::DVec2>() / n as f64;
    let y = piece.at[1] - piece.size[1] / 2.0;
    let at = |p: glam::DVec2| DVec3::new(p.x, y, p.y);
    let inner = |p: glam::DVec2| middle + (p - middle) * (1.0 - MARK_FULL);
    let mut out = Vec::with_capacity(n * 9);
    let mut tri = |a: (glam::DVec2, f32), b: (glam::DVec2, f32), c: (glam::DVec2, f32)| {
        // Wound to face up whichever way round the outline goes.
        let (b, c) = if (b.0 - a.0).perp_dot(c.0 - a.0) > 0.0 {
            (c, b)
        } else {
            (b, c)
        };
        for (p, s) in [a, b, c] {
            out.push((at(p), DVec3::Y, s));
        }
    };
    for k in 0..n {
        let (p, q) = (outline[k], outline[(k + 1) % n]);
        tri((middle, 1.0), (inner(p), 1.0), (inner(q), 1.0));
        tri((inner(p), 1.0), (p, 0.0), (q, 0.0));
        tri((inner(p), 1.0), (q, 0.0), (inner(q), 1.0));
    }
    out
}
