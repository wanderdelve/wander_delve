//! Cave meshes (#1044): the floors of a plate's caves as a navmesh, so a way can be found through
//! them as through a structure. Its pieces are the walkable triangles of the baked networks' bakes
//! (caves.rs), the floors characters stand on, and link where they share an edge, across sections'
//! seams too. A port of the Go server's cavemesh.go.

use std::collections::{HashMap, HashSet};

use crate::caves::{BAKE_FLOOR_UP, BAKE_REACH_FT, BAKED_OVER_FT, BakeSection, face_normal_y};
use crate::navmesh::{NAV_CELL_FT, NavFloor, NavMesh, NavPiece, cells_over};
use crate::solids::{SolidBody, low_ceiling};
use crate::structures::plane_through;
use crate::things::{Blocking, Thing};
use crate::{BODY_HEIGHTS, Ground, MOB_STEP_FT, PLATE_FT, Result, STEP_FT, max_climb, mob_climb};

/// How far up a step a link in a plate's mesh climbs for a character: what the movement code climbs
/// at any pace (the game's wading: a foot, and more on a slope). A mob's climbs MOB_STEP_FT.
pub(crate) const MESH_CLIMB_FT: f64 = 1.0;

impl NavMesh {
    /// An empty mesh for a plate's caves and slabs, in continent feet, in a mob's terms: pieces as
    /// steep as mob_climb, linking both ways within MOB_STEP_FT and down past it where a body fits
    /// under the rock, and marking what a character doesn't stand on or take (character_climb).
    pub(crate) fn plate() -> NavMesh {
        NavMesh {
            character_climb: MESH_CLIMB_FT,
            ..NavMesh::new(MOB_STEP_FT, f64::INFINITY)
        }
    }

    /// Marks, links and indexes the mesh's pieces, once they're all in.
    pub(crate) fn finish(&mut self) {
        if self.character_climb > 0.0 {
            for p in &mut self.pieces {
                if let Some(pl) = p.floor.plane
                    && pl[0].hypot(pl[1]) > max_climb() + 1e-9
                {
                    p.mob_only = true;
                }
            }
        }
        self.link();
        self.index();
        self.room();
    }
}

impl Ground {
    /// Plate (px, pz)'s cave floors as a navmesh, or None for a plate with no caves. Only tests ask
    /// for it alone.
    #[cfg(test)]
    pub(crate) fn cave_mesh(&self, px: i64, pz: i64) -> Result<Option<NavMesh>> {
        let mut m = NavMesh::plate();
        self.add_cave_pieces(&mut m, px, pz)?;
        if m.pieces.is_empty() {
            return Ok(None);
        }
        m.finish();
        Ok(Some(m))
    }

    /// Adds plate (px, pz)'s cave floors to the mesh: the bakes' triangles in it that a character
    /// fits on, no steeper than mob_climb, as cave_floors stands them, no more than BAKED_OVER_FT
    /// over the ground, and not where an object placed in the cave stands in the way. A triangle is
    /// the plate its middle's in.
    pub(crate) fn add_cave_pieces(&self, m: &mut NavMesh, px: i64, pz: i64) -> Result<()> {
        let (x0, z0) = (px as f64 * PLATE_FT, pz as f64 * PLATE_FT);
        for b in self.cave_boxes()?.iter() {
            let Some(bx) = b.bounds else { continue };
            if (bx[3] as f64) < x0 - BAKE_REACH_FT
                || (bx[0] as f64) > x0 + PLATE_FT + BAKE_REACH_FT
                || (bx[5] as f64) < z0 - BAKE_REACH_FT
                || (bx[2] as f64) > z0 + PLATE_FT + BAKE_REACH_FT
            {
                continue;
            }
            let Some(bake) = self.cave_cut_of(&b.slug)? else {
                continue;
            };
            let inside = self.cave_obstacles(&b.slug)?;
            let mut keys: Vec<_> = bake.sections.keys().copied().collect();
            keys.sort_by_key(|k| (k.1, k.0));
            for key in keys {
                let s = &bake.sections[&key];
                let mut t = 0;
                while t + 2 < s.indices.len() {
                    self.cave_triangle_piece(m, s, t, x0, z0, &inside)?;
                    t += 3;
                }
            }
        }
        for piece in self.cave_joins()? {
            let b = piece.bounds();
            if b[3] < x0 || b[0] > x0 + PLATE_FT || b[5] < z0 || b[2] > z0 + PLATE_FT {
                continue;
            }
            let mut inside = Obstacles::default();
            for net in piece.join.nets() {
                inside.add(self.cave_obstacles(net)?);
            }
            let (positions, indices) = piece.mesh();
            let s = BakeSection::of(positions, indices);
            for t in (0..s.indices.len()).step_by(3) {
                self.cave_triangle_piece(m, &s, t, x0, z0, &inside)?;
            }
        }
        Ok(())
    }

    /// Adds a bake's triangle, its first index t in section s, to the mesh, where it's in the plate
    /// at (x0, z0) and a character stands and fits on it.
    fn cave_triangle_piece(
        &self,
        m: &mut NavMesh,
        s: &BakeSection,
        t: usize,
        x0: f64,
        z0: f64,
        inside: &Obstacles,
    ) -> Result<()> {
        let p = &s.positions;
        let mut c = [[0.0; 3]; 3];
        for (k, corner) in c.iter_mut().enumerate() {
            let v = s.indices[t + k] as usize * 3;
            *corner = [p[v], p[v + 1], p[v + 2]];
        }
        let (mx, my, mz) = (
            (c[0][0] + c[1][0] + c[2][0]) / 3.0,
            (c[0][1] + c[1][1] + c[2][1]) / 3.0,
            (c[0][2] + c[1][2] + c[2][2]) / 3.0,
        );
        if mx < x0 || mx >= x0 + PLATE_FT || mz < z0 || mz >= z0 + PLATE_FT {
            return Ok(());
        }
        let corner = |k: usize| s.indices[t + k] as usize * 3;
        if face_normal_y(p, corner(0), corner(1), corner(2)) <= BAKE_FLOOR_UP {
            return Ok(());
        }
        let Some(plane) = plane_through(
            [c[0][0], c[0][2], c[0][1]],
            [c[1][0], c[1][2], c[1][1]],
            [c[2][0], c[2][2], c[2][1]],
        ) else {
            return Ok(());
        };
        if plane[0].hypot(plane[1]) > mob_climb() + 1e-9 {
            return Ok(());
        }
        match self.height_at(mx, mz)? {
            Some(ground) if my <= ground + BAKED_OVER_FT => {}
            _ => return Ok(()),
        }
        let tri = [[c[0][0], c[0][2]], [c[1][0], c[1][2]], [c[2][0], c[2][2]]];
        self.fitted_pieces(m, tri, plane, 0, inside)
    }

    /// Adds the parts of floor triangle `tri`, on `plane`, that a body fits over: all of it where it
    /// fits over the middle and over each corner and edge's middle, a little in from them; where it
    /// fits over some of those and not others, it's halved across its longest edge, each half again,
    /// down to CAVE_FIT_FT; and a part it fits over none of, or too small to halve, is left out. So a
    /// piece stops where the rock comes down, at the foot of a leaning wall, and a big triangle under
    /// a high roof stays whole.
    fn fitted_pieces(
        &self,
        m: &mut NavMesh,
        tri: [[f64; 2]; 3],
        plane: [f64; 3],
        depth: usize,
        inside: &Obstacles,
    ) -> Result<()> {
        let at = |x: f64, z: f64| [x, plane[0] * x + plane[1] * z + plane[2], z];
        let (mx, mz) = (
            (tri[0][0] + tri[1][0] + tri[2][0]) / 3.0,
            (tri[0][1] + tri[1][1] + tri[2][1]) / 3.0,
        );
        let (mut fits, mut misses) = (0, 0);
        let mut samples = vec![[mx, mz]];
        for e in 0..3 {
            let (a, b) = (tri[e], tri[(e + 1) % 3]);
            samples.push(inward(a, mx, mz));
            samples.push(inward([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], mx, mz));
        }
        for q in samples {
            let ok = self.body_fits(at(q[0], q[1]))? && !inside.blocks(at(q[0], q[1]));
            if ok {
                fits += 1;
            } else {
                misses += 1;
            }
        }
        if misses == 0 && inside.within(tri, &at) {
            misses = 1; // an object too small for the samples to find stands on it
        }
        if misses == 0 {
            let mut corners = tri;
            if (corners[1][0] - corners[0][0]) * (corners[2][1] - corners[0][1])
                - (corners[1][1] - corners[0][1]) * (corners[2][0] - corners[0][0])
                < 0.0
            {
                corners.swap(1, 2);
            }
            let top = corners
                .iter()
                .fold(f64::INFINITY, |top, q| top.min(at(q[0], q[1])[1]));
            m.pieces.push(NavPiece {
                corners,
                floor: NavFloor {
                    top,
                    slope: None,
                    plane: Some(plane),
                },
                ..Default::default()
            });
            return Ok(());
        }
        // the longest edge, from k to k+1
        let (mut k, mut longest) = (0, 0.0);
        for e in 0..3 {
            let (a, b) = (tri[e], tri[(e + 1) % 3]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            if l > longest {
                (k, longest) = (e, l);
            }
        }
        if fits == 0 || longest < 2.0 * CAVE_FIT_FT || depth >= 12 {
            return Ok(());
        }
        let (a, b, o) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        self.fitted_pieces(m, [a, mid, o], plane, depth + 1, inside)?;
        self.fitted_pieces(m, [mid, b, o], plane, depth + 1, inside)
    }

    /// Whether the tallest body fits over floor point q, [x, y, z], in the bakes' air, or out under
    /// the sky.
    pub(crate) fn body_fits(&self, q: [f64; 3]) -> Result<bool> {
        for a in self.baked_air(q[0], q[2])? {
            if a.span.floor <= q[1] + 0.5 && q[1] - 0.05 < a.span.ceiling {
                return Ok(q[1] + BODY_HEIGHTS[BODY_HEIGHTS.len() - 1] <= a.span.ceiling);
            }
        }
        Ok(false)
    }

    /// The objects placed in network `slug` that stand in a walker's way, as a tile's are filled
    /// (fill_tile): a low-blocking one only up to its ceiling, over its own bottom.
    fn cave_obstacles(&self, slug: &str) -> Result<Obstacles> {
        let mut inside = Obstacles::default();
        for p in self.cave_objects_of(slug)?.iter() {
            let Some(mut th) = self.placed_thing(p)? else {
                continue;
            };
            let Some(solid) = th.solid.clone() else {
                continue;
            };
            // Creatures don't find what's there only for some characters.
            if th.blocking == Blocking::None || th.only_for.is_some() {
                continue;
            }
            th.in_tile = true;
            th.bottom = self.placed_bottom(&th)?;
            th.seated = true;
            let reach = solid.reach * th.scale_or_one();
            if th.blocking == Blocking::Low {
                th.ceiling = low_ceiling(th.x, th.z, reach, th.bottom, None)?;
            }
            let reach = th.leaning(reach);
            let k = inside.things.len();
            for cell in cells_over(th.x - reach, th.z - reach, th.x + reach, th.z + reach) {
                inside.cells.entry(cell).or_default().push(k);
            }
            inside.things.push(th);
        }
        Ok(inside)
    }
}

/// The shortest edge a floor triangle partly under low rock is split down to (fitted_pieces).
const CAVE_FIT_FT: f64 = 2.0;

/// How far in from a piece's corners and edges fitted_pieces looks over them: near enough to find
/// rock that comes down at a wall's foot, and off the wall itself.
const CAVE_IN_FT: f64 = 0.25;

/// Point c on a piece's edge moved CAVE_IN_FT toward its middle (mx, mz), or a tenth of the way for
/// a small piece.
pub(crate) fn inward(c: [f64; 2], mx: f64, mz: f64) -> [f64; 2] {
    let d = (mx - c[0]).hypot(mz - c[1]);
    if d == 0.0 {
        return c;
    }
    let u = (CAVE_IN_FT / d).min(0.1);
    [c[0] + (mx - c[0]) * u, c[1] + (mz - c[1]) * u]
}

/// The objects placed in a cave network that stand in a walker's way, seated where they stand, by
/// the cells round them, so a floor's pieces stop where one stands (fitted_pieces). Each has a
/// solid.
#[derive(Default)]
struct Obstacles {
    things: Vec<Thing>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Obstacles {
    /// Adds `more`'s objects.
    fn add(&mut self, more: Obstacles) {
        let first = self.things.len();
        self.things.extend(more.things);
        for (cell, ks) in more.cells {
            self.cells
                .entry(cell)
                .or_default()
                .extend(ks.iter().map(|k| k + first));
        }
    }

    /// Whether an object stands in the way over its middle, inside triangle `tri`, whose floor `at`
    /// gives.
    fn within(&self, tri: [[f64; 2]; 3], at: &dyn Fn(f64, f64) -> [f64; 3]) -> bool {
        let (x0, z0) = (
            tri[0][0].min(tri[1][0]).min(tri[2][0]),
            tri[0][1].min(tri[1][1]).min(tri[2][1]),
        );
        let (x1, z1) = (
            tri[0][0].max(tri[1][0]).max(tri[2][0]),
            tri[0][1].max(tri[1][1]).max(tri[2][1]),
        );
        let mut seen = HashSet::new();
        for cell in cells_over(x0, z0, x1, z1) {
            for &k in self.cells.get(&cell).map_or(&[][..], |v| v) {
                if !seen.insert(k) {
                    continue;
                }
                let (x, z) = (self.things[k].x, self.things[k].z);
                if inside_triangle(tri, x, z) && self.blocks(at(x, z)) {
                    return true;
                }
            }
        }
        false
    }

    /// Whether an object stands in the way of a body standing at q, up its middle from a step over
    /// its feet to its head, as the game server's moves take a walker (Ground::enters).
    fn blocks(&self, q: [f64; 3]) -> bool {
        let cell = (
            (q[0] / NAV_CELL_FT).floor() as i64,
            (q[2] / NAV_CELL_FT).floor() as i64,
        );
        let body = SolidBody {
            x: q[0],
            z: q[2],
            radius: 0.0,
            ground: q[1] + STEP_FT,
            top: q[1] + BODY_HEIGHTS[BODY_HEIGHTS.len() - 1],
        };
        self.cells.get(&cell).is_some_and(|ks| {
            ks.iter().any(|&k| {
                let t = &self.things[k];
                t.solid
                    .as_ref()
                    .is_some_and(|solid| !t.standing(solid, t.bottom).hits(body).is_empty())
            })
        })
    }
}

/// Whether (x, z) is inside triangle `tri`, either way round.
fn inside_triangle(tri: [[f64; 2]; 3], x: f64, z: f64) -> bool {
    let side = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]);
    let (d0, d1, d2) = (side(tri[0], tri[1]), side(tri[1], tri[2]), side(tri[2], tri[0]));
    (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0)
}

#[cfg(test)]
mod tests;
