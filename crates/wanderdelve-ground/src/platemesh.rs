//! Plate meshes (#1044): each plate's cave floors, the faces of the slabs placed in it and the faces
//! of its objects a mob gets onto (objectmesh.rs), as one navmesh, built the first time a search
//! asks for it and kept on the Ground. A slab's pieces can reach past its plate, as far as the slab
//! does, and a plate's mesh meets the next one's at its seam, where a search crosses from one to the
//! other as it crosses a link (Ground::mesh_steps). A port of the Go server's platemesh.go.

use std::collections::HashSet;
use std::sync::Arc;

use crate::navmesh::{NAV_DROP_FT, NavMesh, NavPiece, cells_over, open_stretches};
use crate::slabmesh::{SLAB_OVER_FT, add_slab_pieces};
use crate::slabs::{SLAB_REACH_FT, Slab};
use crate::{Ground, MOB_STEP_FT, PLATE_FT, Result, STEP_FT};

/// How long a stretch of a piece's edge has to be, linked to nothing, to step off it by.
const MESH_OPEN_FT: f64 = 0.25;

/// A piece of a plate's mesh: somewhere a search goes on a cave's floor or a slab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct MeshSpot {
    pub plate: [i64; 2],
    pub piece: i32,
}

/// A way out of a piece, as Ground::mesh_steps finds it: into another piece, by a link or across a
/// plate's seam, or off its edge onto whatever's past it, the ground most often.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MeshStep {
    /// The piece it goes into, unless it's off.
    pub to: MeshSpot,
    /// Whether a character takes it: the mesh is a mob's, and a mob climbs steeper and higher
    /// (mob_climb, MOB_STEP_FT).
    pub character_walkable: bool,
    /// Off the edge: the walker's own checks say whether it gets to `past`, and where it ends up.
    pub off: bool,
    /// Where it crosses: the middle of the stretch of edge, on the floor it goes onto.
    pub at: [f64; 3],
    /// The ends of the stretch it crosses, as someone crossing it has them, on the floor it leaves:
    /// what pull_taut pulls a way through.
    pub right: [f64; 3],
    pub left: [f64; 3],
    /// Where an off step goes: a little past the edge, at the height of the floor it leaves.
    pub past: [f64; 3],
}

impl Ground {
    /// Plate (px, pz)'s mesh, or None for a plate with no caves or walkable slabs.
    pub(crate) fn plate_mesh(&self, px: i64, pz: i64) -> Result<Option<Arc<NavMesh>>> {
        self.meshes.get(&(px, pz), || {
            let Some((cache, key)) = self.derived.get() else {
                return Ok(self.build_plate_mesh(px, pz)?.map(Arc::new));
            };
            let mut name = format!("{}_{px}_{pz}", self.continent.replace(':', "__"));
            // A dungeon has slabs of its own on its Land's ground.
            if let Some(dungeon) = &self.dungeon {
                name = format!("{}__in__{name}", dungeon.id.replace(':', "__"));
            }
            if let Some(mesh) = cache.get::<Option<NavMesh>>(key, crate::derived::PLATE_MESH, &name) {
                return Ok(mesh.map(Arc::new));
            }
            let mesh = self.build_plate_mesh(px, pz)?;
            if let Err(e) = cache.put(key, crate::derived::PLATE_MESH, &name, &mesh) {
                tracing::warn!("couldn't keep plate {name}'s mesh: {e}");
            }
            Ok(mesh.map(Arc::new))
        })
    }

    /// Builds the mesh plate_mesh keeps: its caves, and its slabs, cut by any slab over them, from
    /// whichever plate.
    fn build_plate_mesh(&self, px: i64, pz: i64) -> Result<Option<NavMesh>> {
        let mut m = NavMesh::plate();
        self.add_cave_pieces(&mut m, px, pz)?;
        if let Some(p) = self.plate(px, pz)? {
            let plates = self.plates_near(
                (px as f64 + 0.5) * PLATE_FT,
                (pz as f64 + 0.5) * PLATE_FT,
                PLATE_FT / 2.0 + SLAB_REACH_FT * 2.0,
            )?;
            let near: Vec<&Slab> = plates.iter().flat_map(|q| &q.slabs).collect();
            let slabs: Vec<&Slab> = p.slabs.iter().collect();
            let cuts = |b, low, high, skip: Option<&dyn Fn(&crate::Thing) -> bool>| {
                self.thing_cuts(b, low, high, skip)
            };
            let buried = |x, y, z| self.buried(x, y, z);
            add_slab_pieces(&mut m, &slabs, &near, Some(&cuts), &buried)?;
            self.add_object_pieces(&mut m, px, pz, &near)?;
        }
        if m.pieces.is_empty() {
            return Ok(None);
        }
        m.finish();
        Ok(Some(m))
    }

    /// Whether (x, y, z) is under the ground, in rock rather than a cave's air.
    pub(crate) fn buried(&self, x: f64, y: f64, z: f64) -> Result<bool> {
        let Some(ground) = self.height_at(x, z)? else {
            return Ok(false);
        };
        if y >= ground - SLAB_OVER_FT {
            return Ok(false);
        }
        if !self.near_caves(x, z)? {
            return Ok(true);
        }
        self.in_cave_rock(x, y, z, ground)
    }

    /// The piece someone with their feet at (x, y, z) stands on, of any plate's mesh, as piece_at
    /// says, or None for none.
    pub fn mesh_at(&self, x: f64, y: f64, z: f64) -> Result<Option<MeshSpot>> {
        self.mesh_under(x, z, y + STEP_FT, None)
    }

    /// The highest piece at (x, z) with its floor no higher than top, of any plate's mesh but
    /// `skip`.
    fn mesh_under(&self, x: f64, z: f64, top: f64, skip: Option<&Arc<NavMesh>>) -> Result<Option<MeshSpot>> {
        let (mut best, mut best_y) = (None, f64::NEG_INFINITY);
        for pl in mesh_plates(x, z) {
            let Some(m) = self.plate_mesh(pl[0], pl[1])? else {
                continue;
            };
            if skip.is_some_and(|s| Arc::ptr_eq(s, &m)) {
                continue;
            }
            let i = m.piece_under(x, z, top);
            if i >= 0 {
                let h = m.pieces[i as usize].floor.at(x, z);
                if h > best_y {
                    (best, best_y) = (Some(MeshSpot { plate: pl, piece: i }), h);
                }
            }
        }
        Ok(best)
    }

    /// The height of the spot's floor at (x, z), NaN where its plate has no mesh.
    pub fn mesh_floor(&self, s: MeshSpot, x: f64, z: f64) -> Result<f64> {
        let Some(m) = self.plate_mesh(s.plate[0], s.plate[1])? else {
            return Ok(f64::NAN);
        };
        Ok(m.pieces[s.piece as usize].floor.at(x, z))
    }

    /// Whether the spot's piece is under (x, z), or its edge is.
    pub fn mesh_holds(&self, s: MeshSpot, x: f64, z: f64) -> Result<bool> {
        let Some(m) = self.plate_mesh(s.plate[0], s.plate[1])? else {
            return Ok(false);
        };
        Ok(m.pieces[s.piece as usize].holds(x, z))
    }

    /// The ways out of a piece: by each of its links, and from the middle of each stretch of its
    /// edges they don't cover, into another plate's piece just past it within a climb either way, or
    /// else off.
    pub fn mesh_steps(&self, s: MeshSpot) -> Result<Vec<MeshStep>> {
        let Some(m) = self.plate_mesh(s.plate[0], s.plate[1])? else {
            return Ok(Vec::new());
        };
        let p = &m.pieces[s.piece as usize];
        let mut out = Vec::new();
        let on = |q: [f64; 2]| [q[0], p.floor.at(q[0], q[1]), q[1]];
        for l in &p.links {
            let mid = [(l.right[0] + l.left[0]) / 2.0, (l.right[1] + l.left[1]) / 2.0];
            out.push(MeshStep {
                to: MeshSpot {
                    plate: s.plate,
                    piece: l.to,
                },
                at: [mid[0], m.pieces[l.to as usize].floor.at(mid[0], mid[1]), mid[1]],
                right: on(l.right),
                left: on(l.left),
                character_walkable: !l.mob_only,
                ..Default::default()
            });
        }
        for k in 0..3 {
            let (a, b) = (p.corners[k], p.corners[(k + 1) % 3]);
            for stretch in p.open_along(k) {
                let (right, left) = (on(stretch[0]), on(stretch[1]));
                let mid = [
                    (stretch[0][0] + stretch[1][0]) / 2.0,
                    (stretch[0][1] + stretch[1][1]) / 2.0,
                ];
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                // outward, as the corners go counter-clockwise
                let out0 = [(b[1] - a[1]) / length, -(b[0] - a[0]) / length];
                let past = [mid[0] + out0[0] * NAV_DROP_FT, mid[1] + out0[1] * NAV_DROP_FT];
                let floor = p.floor.at(mid[0], mid[1]);
                if let Some(to) = self.mesh_under(past[0], past[1], floor + MOB_STEP_FT, Some(&m))? {
                    let q = self.mesh_floor(to, mid[0], mid[1])?;
                    if q >= floor - MOB_STEP_FT
                        && let Some(there) = self.plate_mesh(to.plate[0], to.plate[1])?
                    {
                        let character = !p.mob_only
                            && !there.pieces[to.piece as usize].mob_only
                            && (q - floor).abs() <= crate::cavemesh::MESH_CLIMB_FT;
                        out.push(MeshStep {
                            to,
                            at: [mid[0], q, mid[1]],
                            right,
                            left,
                            character_walkable: character,
                            ..Default::default()
                        });
                        continue;
                    }
                }
                out.push(MeshStep {
                    off: true,
                    at: [mid[0], floor, mid[1]],
                    past: on(past),
                    right,
                    left,
                    character_walkable: !p.mob_only,
                    ..Default::default()
                });
            }
        }
        Ok(out)
    }

    /// The ways onto any plate's pieces within `within` of (x, z): places just inside each stretch
    /// of a piece's edge linked to nothing, `every` apart along it and kept `inset` from its ends,
    /// since where along an edge someone gets on depends on the ground beside it.
    pub fn mesh_entries(
        &self,
        x: f64,
        z: f64,
        within: f64,
        every: f64,
        inset: f64,
    ) -> Result<Vec<MeshEntry>> {
        let mut out = Vec::new();
        for pl in mesh_plates_near(x, z, within) {
            let Some(m) = self.plate_mesh(pl[0], pl[1])? else {
                continue;
            };
            let mut seen = HashSet::new();
            for cell in cells_over(x - within, z - within, x + within, z + within) {
                for &i in m.cells.get(&cell).map_or(&[][..], |v| v) {
                    if seen.insert(i) {
                        out.extend(m.pieces[i as usize].entries(
                            MeshSpot { plate: pl, piece: i },
                            x,
                            z,
                            within,
                            every,
                            inset,
                        ));
                    }
                }
            }
        }
        Ok(out)
    }

    /// The pieces of any plate's mesh with their middles in the box from (x0, z0) up to (x1, z1),
    /// but not on its far edges, so each piece is in just one of boxes side by side.
    pub fn mesh_pieces(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Result<Vec<MeshPiece>> {
        self.mesh_pieces_kept(x0, z0, x1, z1, |mid| {
            mid[0] >= x0 && mid[0] < x1 && mid[2] >= z0 && mid[2] < z1
        })
    }

    /// The pieces of any plate's mesh that might reach into the box from (x0, z0) to (x1, z1): each
    /// one that does, and some beside it.
    pub fn mesh_pieces_over(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Result<Vec<MeshPiece>> {
        self.mesh_pieces_kept(x0, z0, x1, z1, |_| true)
    }

    /// The pieces of any plate's mesh in the squares the box reaches, with their middles where
    /// `keep` says.
    fn mesh_pieces_kept(
        &self,
        x0: f64,
        z0: f64,
        x1: f64,
        z1: f64,
        keep: impl Fn([f64; 3]) -> bool,
    ) -> Result<Vec<MeshPiece>> {
        let mut out = Vec::new();
        let half = (x1 - x0).max(z1 - z0) / 2.0;
        for pl in mesh_plates_near((x0 + x1) / 2.0, (z0 + z1) / 2.0, half) {
            let Some(m) = self.plate_mesh(pl[0], pl[1])? else {
                continue;
            };
            let mut seen = HashSet::new();
            for cell in cells_over(x0, z0, x1, z1) {
                for &i in m.cells.get(&cell).map_or(&[][..], |v| v) {
                    if !seen.insert(i) {
                        continue;
                    }
                    let mid = m.pieces[i as usize].middle();
                    if keep(mid) {
                        out.push(MeshPiece {
                            spot: MeshSpot { plate: pl, piece: i },
                            middle: mid,
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    /// The middle of the spot's piece, on its floor; [0, 0, 0] where there's none.
    pub fn mesh_middle(&self, s: MeshSpot) -> Result<[f64; 3]> {
        let Some(m) = self.plate_mesh(s.plate[0], s.plate[1])? else {
            return Ok([0.0; 3]);
        };
        if s.piece < 0 || s.piece as usize >= m.pieces.len() {
            return Ok([0.0; 3]);
        }
        Ok(m.pieces[s.piece as usize].middle())
    }
}

/// The plates whose meshes can reach (x, z): its own, and those beside it that a slab placed in them
/// reaches out of.
fn mesh_plates(x: f64, z: f64) -> Vec<[i64; 2]> {
    mesh_plates_near(x, z, 0.0)
}

/// The plates whose meshes can reach within `within` of (x, z).
pub(crate) fn mesh_plates_near(x: f64, z: f64, within: f64) -> Vec<[i64; 2]> {
    let reach = SLAB_REACH_FT + within;
    let (fx, tx) = (
        ((x - reach) / PLATE_FT).floor() as i64,
        ((x + reach) / PLATE_FT).floor() as i64,
    );
    let (fz, tz) = (
        ((z - reach) / PLATE_FT).floor() as i64,
        ((z + reach) / PLATE_FT).floor() as i64,
    );
    let mut out = Vec::new();
    for pz in fz..=tz {
        for px in fx..=tx {
            out.push([px, pz]);
        }
    }
    out
}

impl NavPiece {
    /// The stretches of the piece's kth edge that none of its links cross, each from its right end
    /// to its left, as someone stepping off it has them.
    pub(crate) fn open_along(&self, k: usize) -> Vec<[[f64; 2]; 2]> {
        let (a, b) = (self.corners[k], self.corners[(k + 1) % 3]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        if length < MESH_OPEN_FT {
            return Vec::new();
        }
        let along = |q: [f64; 2]| ((q[0] - a[0]) * (b[0] - a[0]) + (q[1] - a[1]) * (b[1] - a[1])) / length;
        let mut solid = Vec::new();
        for l in &self.links {
            if self.edge_along(l) != k as i32 {
                continue;
            }
            let (from, to) = (along(l.right), along(l.left));
            solid.push([from.min(to), from.max(to)]);
        }
        solid.sort_by(|x, y| x[0].total_cmp(&y[0]));
        let mut merged: Vec<[f64; 2]> = Vec::new();
        for s in solid {
            if let Some(last) = merged.last_mut()
                && s[0] <= last[1]
            {
                last[1] = last[1].max(s[1]);
                continue;
            }
            merged.push(s);
        }
        let at = |d: f64| {
            [
                a[0] + (b[0] - a[0]) * d / length,
                a[1] + (b[1] - a[1]) * d / length,
            ]
        };
        open_stretches(length, &merged)
            .into_iter()
            .filter(|o| o[1] - o[0] >= MESH_OPEN_FT)
            .map(|o| [at(o[0]), at(o[1])])
            .collect()
    }

    /// The piece's mesh entries from (x, z) (Ground::mesh_entries).
    fn entries(&self, s: MeshSpot, x: f64, z: f64, within: f64, every: f64, inset: f64) -> Vec<MeshEntry> {
        let mut out = Vec::new();
        for k in 0..3 {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % 3]);
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            // inward, as the corners go counter-clockwise
            let inward = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
            for st in self.open_along(k) {
                let (r, l) = (st[0], st[1]);
                let span = (l[0] - r[0]).hypot(l[1] - r[1]);
                let (mut first, mut last) = (inset, span - inset);
                if last < first {
                    (first, last) = (span / 2.0, span / 2.0);
                }
                let mut d = first;
                while d <= last + 1e-9 {
                    let e = [
                        r[0] + (l[0] - r[0]) * d / span + inward[0] * MESH_ENTRY_IN_FT,
                        r[1] + (l[1] - r[1]) * d / span + inward[1] * MESH_ENTRY_IN_FT,
                    ];
                    if (e[0] - x).hypot(e[1] - z) <= within {
                        out.push(MeshEntry {
                            to: s,
                            at: [e[0], self.floor.at(e[0], e[1]), e[1]],
                            inward,
                            character_walkable: !self.mob_only,
                        });
                    }
                    d += every;
                }
            }
        }
        out
    }
}

/// How far inside a piece's open edge an entry is, so it's on the piece.
const MESH_ENTRY_IN_FT: f64 = 0.1;

/// A way onto a piece from off it: a place on its floor just inside one of its open edges, and
/// which way is in across that edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshEntry {
    pub to: MeshSpot,
    /// Whether a character stands on the piece: not one too steep for it.
    pub character_walkable: bool,
    pub at: [f64; 3],
    /// Which way is in across the edge.
    pub inward: [f64; 2],
}

/// A piece of a plate's mesh, and its middle, on its floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshPiece {
    pub spot: MeshSpot,
    pub middle: [f64; 3],
}

#[cfg(test)]
mod tests;
