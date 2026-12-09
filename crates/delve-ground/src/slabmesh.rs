//! Slab meshes (#1044): the faces of slabs you can stand on, as a navmesh's pieces. A slab's top
//! face, or its bottom where it's upside down, is walkable where it tilts no more than mob_climb;
//! where neither is, as for an upright wall or a log on its side, its side faces can be. Faces on
//! one plane are put together, then each is cut where another slab is over it, within a body's
//! height, so the edge of a slab stood on a deck meets the hole it leaves in the deck, and they link
//! where the step's small enough; and where a tree or object stands in a walker's way on it, as
//! Ground::enters has it, so a way over the pieces goes round it. A port of the Go server's
//! slabmesh.go.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use solidmesh_clipper::clipper6::Paths;

use crate::geom::{add3, turn_point};
use crate::navmesh::{
    NAV_SCALE, NavFloor, NavMesh, NavPiece, nav_box, nav_cut, nav_difference, nav_near, nav_path,
    nav_triangulate, nav_union,
};
use crate::slabs::{SLAB_REACH_FT, Slab};
use crate::structures::plane_through;
use crate::things::{LEEWAY, Thing};
use crate::{BODY_HEIGHTS, Ground, Result, mob_climb};

/// How near in height two faces' planes are, across a slab's reach, to count as one.
const SLAB_PLANE_FT: f64 = 0.01;
/// How far over a face another slab has to reach to cut it.
pub(crate) const SLAB_OVER_FT: f64 = 0.05;

/// Which tree or object a thing is: its kind, where it stands.
pub(crate) type ThingKey = (String, u64, u64);

impl Thing {
    pub(crate) fn key(&self) -> ThingKey {
        (self.kind.clone(), self.x.to_bits(), self.z.to_bits())
    }
}

/// A walkable face of a slab, or of an object's solid, in continent feet: its outline and holes over
/// the ground, and its plane. An object's says which object it's on, so the object isn't cut out of
/// its own face.
#[derive(Debug, Clone)]
pub(crate) struct SlabFace<'a> {
    pub(crate) slab: Option<&'a Slab>,
    pub(crate) owner: Option<ThingKey>,
    pub(crate) area: Paths,
    pub(crate) plane: [f64; 3],
    /// Its lowest corner's height,
    pub(crate) low: f64,
    /// and its highest.
    pub(crate) high: f64,
}

/// What's in the way of a walker on floors from low to high over a box, as paths to cut out of
/// them, leaving out the things `skip` says to, if it's given.
pub(crate) type ThingCutter<'a> =
    dyn Fn([i64; 4], f64, f64, Option<&dyn Fn(&Thing) -> bool>) -> Result<Paths> + 'a;

/// Whether (x, y, z) is in the ground, so a piece there is left out.
pub(crate) type Buried<'a> = dyn Fn(f64, f64, f64) -> Result<bool> + 'a;

/// Adds the walkable faces of `slabs` to the mesh, cut by any of `near` over them (slabs among them
/// included) and by what `things` says is in the way of a walker on floors from low to high over
/// the box, if it's given, leaving out triangles `buried` says are in the ground.
pub(crate) fn add_slab_pieces(
    m: &mut NavMesh,
    slabs: &[&Slab],
    near: &[&Slab],
    things: Option<&ThingCutter>,
    buried: &Buried,
) -> Result<()> {
    let mut faces = Vec::new();
    for s in slabs {
        faces.extend(walkable_faces(s));
    }
    add_face_pieces(m, faces, near, things, buried)
}

/// Adds walkable faces to the mesh, as add_slab_pieces does a slab's: those in one plane put
/// together, cut by any of `near` over them, and by what `things` says is in the way but the objects
/// they're on.
pub(crate) fn add_face_pieces(
    m: &mut NavMesh,
    faces: Vec<SlabFace>,
    near: &[&Slab],
    things: Option<&ThingCutter>,
    buried: &Buried,
) -> Result<()> {
    let mut planes: HashMap<[i64; 3], Vec<SlabFace>> = HashMap::new();
    let mut keys = Vec::new();
    for f in faces {
        let k = [
            (f.plane[0] * SLAB_REACH_FT / SLAB_PLANE_FT).round() as i64,
            (f.plane[1] * SLAB_REACH_FT / SLAB_PLANE_FT).round() as i64,
            (f.plane[2] / SLAB_PLANE_FT).round() as i64,
        ];
        let group = planes.entry(k).or_default();
        if group.is_empty() {
            keys.push(k);
        }
        group.push(f);
    }
    for k in keys {
        let group = &planes[&k];
        let mut areas = Paths::new();
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for f in group {
            areas.extend(f.area.iter().cloned());
            low = low.min(f.low);
            high = high.max(f.high);
        }
        let b = nav_box(&areas);
        let mut cuts = Paths::new();
        for &s in near {
            if group.iter().any(|f| f.slab.is_some_and(|fs| std::ptr::eq(fs, s))) {
                continue;
            }
            if s.high[1] <= low + SLAB_OVER_FT || s.low[1] >= high + BODY_HEIGHTS[BODY_HEIGHTS.len() - 1] {
                continue;
            }
            cuts.extend(nav_near(&silhouette(s), b));
        }
        if let Some(things) = things {
            let owners: HashSet<&ThingKey> = group.iter().filter_map(|f| f.owner.as_ref()).collect();
            let skip = |t: &Thing| owners.contains(&t.key());
            cuts.extend(things(b, low, high, Some(&skip))?);
        }
        let plane = group[0].plane;
        for t in nav_triangulate(&nav_cut(&nav_union(&areas), &cuts), false) {
            let (x, z) = (
                (t[0][0] + t[1][0] + t[2][0]) / 3.0,
                (t[0][1] + t[1][1] + t[2][1]) / 3.0,
            );
            if buried(x, plane[0] * x + plane[1] * z + plane[2], z)? {
                continue;
            }
            let ys = t.map(|c| plane[0] * c[0] + plane[1] * c[1] + plane[2]);
            m.pieces.push(NavPiece {
                corners: t,
                floor: NavFloor {
                    top: ys[0].min(ys[1].min(ys[2])),
                    slope: None,
                    plane: Some(plane),
                },
                ..Default::default()
            });
        }
    }
    Ok(())
}

impl Ground {
    /// The footprints of the trees and objects near the box that are in the way of a walker on
    /// floors from low to high, as things_between has them, each as far in from its edge as inside
    /// has it, but those `skip` says to leave out.
    pub(crate) fn thing_cuts(
        &self,
        b: [i64; 4],
        low: f64,
        high: f64,
        skip: Option<&dyn Fn(&Thing) -> bool>,
    ) -> Result<Paths> {
        let (x0, z0, x1, z1) = (
            b[0] as f64 / NAV_SCALE,
            b[1] as f64 / NAV_SCALE,
            b[2] as f64 / NAV_SCALE,
            b[3] as f64 / NAV_SCALE,
        );
        let things = self.things_between(
            (x0 + x1) / 2.0,
            (z0 + z1) / 2.0,
            (x1 - x0).max(z1 - z0) / 2.0,
            low,
            high,
        )?;
        let mut out = Paths::new();
        for t in &things {
            if skip.is_some_and(|skip| skip(t)) {
                continue;
            }
            for ring in t.rings() {
                out.push(nav_path(&ring));
            }
        }
        Ok(nav_near(&out, b))
    }
}

/// How many straight runs a half circle of a footprint is drawn with.
const THING_ARC: usize = 8;

impl Thing {
    /// The thing's footprint over the ground, as inside has it, LEEWAY in from its edge, with its
    /// arcs as straight runs drawn round them; none for one that's open, or too small to be in the
    /// way.
    pub(crate) fn rings(&self) -> Vec<Vec<[f64; 2]>> {
        let f = &self.footprint;
        let (c, s) = (self.yaw.cos(), -self.yaw.sin());
        let world = |u: f64, v: f64| [self.x + u * c - v * s, self.z + u * s + v * c];
        // a circle of radius r round its middle
        let round = |r: f64| {
            let r = r / (PI / 2.0 / THING_ARC as f64).cos();
            (0..2 * THING_ARC)
                .map(|n| {
                    let a = PI * n as f64 / THING_ARC as f64;
                    world(r * a.cos(), r * a.sin())
                })
                .collect::<Vec<_>>()
        };
        if f.open > 0.0 {
            return Vec::new();
        }
        if f.circle > LEEWAY {
            return vec![round(f.circle - LEEWAY)];
        }
        if f.rect.len() == 2 {
            let u = (f.rect[0] / 4.0).max(f.rect[0] / 2.0 - LEEWAY);
            let v = (f.rect[1] / 4.0).max(f.rect[1] / 2.0 - LEEWAY);
            return vec![vec![world(-u, -v), world(u, -v), world(u, v), world(-u, v)]];
        }
        f.outlines
            .iter()
            .map(|ring| ring.iter().map(|p| world(p[0], p[1])).collect())
            .collect()
    }
}

/// The slab's faces a mob can stand on: its top or bottom where they tilt no more than mob_climb,
/// else its sides that do.
pub(crate) fn walkable_faces(s: &Slab) -> Vec<SlabFace<'_>> {
    let least = 1.0 / 1f64.hypot(mob_climb());
    let up = turn_point([0.0, 1.0, 0.0], s.turn);
    let world = |u: f64, h: f64, v: f64| add3(s.at, turn_point([u, h, v], s.turn));
    let ring = |r: &[[f64; 2]], h: f64| r.iter().map(|p| world(p[0], h, p[1])).collect::<Vec<_>>();
    let mut out = Vec::new();
    for h in [0.0, -s.thickness] {
        if (h == 0.0 && up[1] < least - 1e-9) || (h != 0.0 && -up[1] < least - 1e-9) {
            continue;
        }
        let holes: Vec<_> = s.holes.iter().map(|hole| ring(hole, h)).collect();
        if let Some(f) = face(Some(s), &ring(&s.outline, h), &holes) {
            out.push(f);
        }
    }
    if !out.is_empty() {
        return out;
    }
    for r in s.rings() {
        for (n, &a) in r.iter().enumerate() {
            let b = r[(n + 1) % r.len()];
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            if length == 0.0 {
                continue;
            }
            let mut normal = [(b[1] - a[1]) / length, -(b[0] - a[0]) / length];
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            if s.inside([mid[0] + normal[0] * 0.01, mid[1] + normal[1] * 0.01]) {
                normal = [-normal[0], -normal[1]];
            }
            if turn_point([normal[0], 0.0, normal[1]], s.turn)[1] < least - 1e-9 {
                continue;
            }
            let quad = [
                world(a[0], 0.0, a[1]),
                world(b[0], 0.0, b[1]),
                world(b[0], -s.thickness, b[1]),
                world(a[0], -s.thickness, a[1]),
            ];
            if let Some(f) = face(Some(s), &quad, &[]) {
                out.push(f);
            }
        }
    }
    out
}

/// The face of slab `slab` (None for an object's) with this outline and these holes, in continent
/// feet, or None where it's too small to stand on.
pub(crate) fn face<'a>(
    slab: Option<&'a Slab>,
    outline: &[[f64; 3]],
    holes: &[Vec<[f64; 3]>],
) -> Option<SlabFace<'a>> {
    let flat = |r: &[[f64; 3]]| nav_path(&r.iter().map(|p| [p[0], p[2]]).collect::<Vec<_>>());
    // three corners not in a line
    let mut plane = None;
    let mut n = 0;
    while n + 2 < outline.len() && plane.is_none() {
        plane = plane_through(
            [outline[0][0], outline[0][2], outline[0][1]],
            [outline[n + 1][0], outline[n + 1][2], outline[n + 1][1]],
            [outline[n + 2][0], outline[n + 2][2], outline[n + 2][1]],
        );
        n += 1;
    }
    let plane = plane?;
    let mut area = vec![flat(outline)];
    if !holes.is_empty() {
        let cut: Paths = holes.iter().map(|h| flat(h)).collect();
        area = nav_difference(&area, &cut);
    }
    if area.is_empty() {
        return None;
    }
    let mut f = SlabFace {
        slab,
        owner: None,
        area,
        plane,
        low: f64::INFINITY,
        high: f64::NEG_INFINITY,
    };
    for p in outline {
        f.low = f.low.min(p[1]);
        f.high = f.high.max(p[1]);
    }
    Some(f)
}

/// The slab's shape over the ground, from above: its top and bottom faces' outlines and its sides,
/// holes filled.
pub(crate) fn silhouette(s: &Slab) -> Paths {
    let world = |u: f64, h: f64, v: f64| {
        let p = add3(s.at, turn_point([u, h, v], s.turn));
        [p[0], p[2]]
    };
    let mut paths = Paths::new();
    for h in [0.0, -s.thickness] {
        let pts: Vec<_> = s.outline.iter().map(|p| world(p[0], h, p[1])).collect();
        paths.push(nav_path(&pts));
    }
    for (n, &a) in s.outline.iter().enumerate() {
        let b = s.outline[(n + 1) % s.outline.len()];
        paths.push(nav_path(&[
            world(a[0], 0.0, a[1]),
            world(b[0], 0.0, b[1]),
            world(b[0], -s.thickness, b[1]),
            world(a[0], -s.thickness, a[1]),
        ]));
    }
    nav_union(&paths)
}

#[cfg(test)]
pub(crate) mod tests;
