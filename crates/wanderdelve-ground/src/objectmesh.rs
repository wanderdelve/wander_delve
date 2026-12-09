//! Objects' faces in a plate's mesh: the faces of fully blocking objects' solids a mob stands on (up
//! to mob_climb) that are higher than a mob steps over the ground under them, since a walk stands
//! on the lower ones as it does on the ground, and that a mob can get to: from the ground, a step
//! up, or from another face it gets to, a step up and a gap across. Low-blocking objects, every tree
//! among them, stand in the way only near the ground, and those walked through not at all, so
//! neither has any. Objects placed in caves are looked at the same way, over the cave's floor
//! (floor_under). A port of the Go server's objectmesh.go.

use crate::navmesh::NavMesh;
use crate::plate::PLATE_TILES;
use crate::slabmesh::{SlabFace, ThingKey, add_face_pieces, face};
use crate::slabs::Slab;
use crate::solids::{ObjectSolid, PlacedSolid, SolidPlacement};
use crate::things::{Blocking, Thing};
use crate::{Ground, MOB_GAP_FT, MOB_STEP_FT, Result, mob_climb};

/// A face of an object's solid, in continent feet: its corners round it, and which object it's on.
struct ObjectFace {
    corners: Vec<[f64; 3]>,
    owner: ThingKey,
    low: f64,
    high: f64,
    /// x0, z0, x1, z1.
    box_: [f64; 4],
    /// Whether some of it is no more than a mob's step over the ground,
    stepped: bool,
    /// and whether some of it is higher than that.
    high0: bool,
}

impl Ground {
    /// Adds the faces of the objects placed in plate (px, pz)'s tiles to its mesh, cut by any of
    /// `near` over them and the other objects in the way.
    pub(crate) fn add_object_pieces(&self, m: &mut NavMesh, px: i64, pz: i64, near: &[&Slab]) -> Result<()> {
        let mut faces = Vec::new();
        for tz in pz * PLATE_TILES..(pz + 1) * PLATE_TILES {
            for tx in px * PLATE_TILES..(px + 1) * PLATE_TILES {
                let Some(placed) = self.with_tile(tx, tz, |t| t.placed.clone())? else {
                    continue;
                };
                let caved = self.cave_objects_in(tx, tz)?;
                for p in placed.iter().chain(&caved) {
                    let Some(mut th) = self.placed_thing(p)? else {
                        continue;
                    };
                    let Some(solid) = th.solid.clone() else {
                        continue;
                    };
                    if th.blocking != Blocking::Full || !faces_up(&solid) {
                        continue;
                    }
                    th.in_tile = true;
                    faces.extend(self.object_faces(&th, &solid)?);
                }
            }
        }
        let mut kept: Vec<SlabFace> = Vec::new();
        for f in reached_faces(faces) {
            if !f.high0 {
                continue;
            }
            let Some(mut face) = face(None, &f.corners, &[]) else {
                continue;
            };
            face.owner = Some(f.owner);
            kept.push(face);
        }
        let cuts = |b, low, high, skip: Option<&dyn Fn(&Thing) -> bool>| self.thing_cuts(b, low, high, skip);
        let buried = |x, y, z| self.buried(x, y, z);
        add_face_pieces(m, kept, near, Some(&cuts), &buried)
    }

    /// The faces of a placed object's solid a mob stands on: each part's planes facing up no more
    /// steeply than mob_climb, through the corners of the part on them, where they're the top of the
    /// solid, as its footholds say, and not under a part or out of a cut.
    fn object_faces(&self, th: &Thing, solid: &ObjectSolid) -> Result<Vec<ObjectFace>> {
        let bottom = self.placed_bottom(th)?;
        let ps = PlacedSolid::new(
            solid,
            SolidPlacement {
                x: th.x,
                y: bottom,
                z: th.z,
                yaw: th.yaw,
                scale: th.scale_or_one(),
                ..Default::default()
            },
        );
        let least = 1.0 / 1f64.hypot(mob_climb());
        let world = |p: [f64; 3]| {
            let o = ps.outward(p);
            let s = ps.at.scale;
            [ps.at.x + o[0] * s, ps.at.y + o[1] * s, ps.at.z + o[2] * s]
        };
        let mut out = Vec::new();
        for part in &solid.parts {
            if !part.walk {
                continue;
            }
            for pl in &part.planes {
                if ps.outward([pl[0], pl[1], pl[2]])[1] < least - 1e-9 {
                    continue;
                }
                let corners: Vec<[f64; 3]> = part
                    .vertices
                    .iter()
                    .filter(|v| (v[0] * pl[0] + v[1] * pl[1] + v[2] * pl[2] - pl[3]).abs() < 1e-6)
                    .map(|&v| world(v))
                    .collect();
                if corners.len() < 3 {
                    continue;
                }
                let mut f = ObjectFace {
                    corners: round_corners(&corners),
                    owner: th.key(),
                    low: f64::INFINITY,
                    high: f64::NEG_INFINITY,
                    box_: [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY],
                    stepped: false,
                    high0: false,
                };
                let mut mid = [0.0; 3];
                let n = f.corners.len() as f64;
                for &c in &f.corners {
                    f.low = f.low.min(c[1]);
                    f.high = f.high.max(c[1]);
                    f.box_ = [
                        f.box_[0].min(c[0]),
                        f.box_[1].min(c[2]),
                        f.box_[2].max(c[0]),
                        f.box_[3].max(c[2]),
                    ];
                    mid = [mid[0] + c[0] / n, mid[1] + c[1] / n, mid[2] + c[2] / n];
                    let ground = self.floor_under(c[0], c[1], c[2], bottom)?;
                    f.stepped = f.stepped || c[1] <= ground + MOB_STEP_FT;
                    f.high0 = f.high0 || c[1] > ground + MOB_STEP_FT;
                }
                // Its middle's a top of the solid, not inside another part or over a cut.
                let (tops, _) = ps.foothold_slopes(mid[0], mid[2], mob_climb());
                if !tops.iter().any(|y| (y - mid[1]).abs() < 0.01) {
                    continue;
                }
                out.push(f);
            }
        }
        Ok(out)
    }

    /// The height of what's to stand on under (x, y, z): the highest of the ground and the caves'
    /// floors there no higher than y, or else `bottom`, what the object it's on stands at.
    fn floor_under(&self, x: f64, y: f64, z: f64, bottom: f64) -> Result<f64> {
        let Some(ground) = self.height_at(x, z)? else {
            return Ok(bottom);
        };
        let (mut floors, _, _) = self.cave_floors(x, z, ground)?;
        floors.push(ground);
        let best = floors
            .into_iter()
            .filter(|&f| f <= y + 0.01)
            .fold(None, |best: Option<f64>, f| Some(best.map_or(f, |b| b.max(f))));
        Ok(best.unwrap_or(bottom))
    }
}

/// Whether any of the solid's parts a walker stands on has a face a mob might, standing upright:
/// one that faces up at all.
fn faces_up(s: &ObjectSolid) -> bool {
    s.parts
        .iter()
        .any(|part| part.walk && part.planes.iter().any(|pl| pl[1] > 0.0))
}

/// A convex face's corners in order round it, counter-clockwise from above, as a slab's outline
/// goes.
fn round_corners(corners: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let n = corners.len() as f64;
    let (mut cx, mut cz) = (0.0, 0.0);
    for c in corners {
        cx += c[0] / n;
        cz += c[2] / n;
    }
    let mut out = corners.to_vec();
    out.sort_by(|a, b| {
        (a[2] - cz)
            .atan2(a[0] - cx)
            .partial_cmp(&(b[2] - cz).atan2(b[0] - cx))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// The faces a mob gets to: those some of which is a step over the ground, and then those whose
/// lowest is a step over the highest of one it gets to, and within a gap of it.
fn reached_faces(faces: Vec<ObjectFace>) -> Vec<ObjectFace> {
    let mut reached = vec![false; faces.len()];
    let mut todo = Vec::new();
    for (k, f) in faces.iter().enumerate() {
        if f.stepped {
            reached[k] = true;
            todo.push(k);
        }
    }
    while let Some(i) = todo.pop() {
        let a = &faces[i];
        for (k, b) in faces.iter().enumerate() {
            if reached[k] || b.low > a.high + MOB_STEP_FT {
                continue;
            }
            if b.box_[0] > a.box_[2] + MOB_GAP_FT
                || a.box_[0] > b.box_[2] + MOB_GAP_FT
                || b.box_[1] > a.box_[3] + MOB_GAP_FT
                || a.box_[1] > b.box_[3] + MOB_GAP_FT
            {
                continue;
            }
            reached[k] = true;
            todo.push(k);
        }
    }
    faces
        .into_iter()
        .zip(reached)
        .filter_map(|(f, r)| r.then_some(f))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::kinds::KINDS_PATH;
    use crate::testworld::{Object, ground_of, height_at_fixture, place_into, world_files};

    /// A crate stood beside a tall one is stepped onto from the ground, and the tall one from it: the
    /// tall one's top is a piece of the plate's mesh, and the low one's, which a walk stands on as
    /// it does the ground, isn't.
    #[test]
    fn stands_on_objects_a_mob_climbs_onto() {
        let mut files = world_files("world");
        let mut kinds: Value = serde_json::from_slice(&files[KINDS_PATH]).unwrap();
        for (kind, high) in [("built:low00001", 3.0), ("built:tall0001", 6.0)] {
            kinds["kinds"][kind] = json!({"footprint": {"rect": [4, 4]}, "height": high, "sink": 0,
                "solid": {"pieces": [{"type": "box", "size": [4, high, 4], "at": [0, high / 2.0, 0], "turn": [0, 0, 0]}]}});
        }
        files.insert(KINDS_PATH.into(), kinds.to_string().into_bytes());
        let y = height_at_fixture(447.0, 445.0);
        let object = |kind: &str, x: f64| Object {
            kind: kind.into(),
            x,
            z: 445.0,
            y: Some(y),
            scale: 1.0,
            ..Default::default()
        };
        let plate = "places/continents/main/plates/0_0.plate";
        let text = place_into(
            std::str::from_utf8(&files[plate]).unwrap(),
            &[object("built:low00001", 445.0), object("built:tall0001", 449.0)],
        );
        files.insert(plate.into(), text.into_bytes());
        let (_dir, g) = ground_of(&files);
        let tall = g
            .mesh_at(449.0, y + 6.0, 445.0)
            .unwrap()
            .expect("no piece on the tall crate");
        let h = g.mesh_floor(tall, 449.0, 445.0).unwrap();
        assert!(
            (h - (y + 6.0)).abs() < 1e-6,
            "the tall crate's top at {h}, want {}",
            y + 6.0
        );
        let low = g.mesh_at(445.0, y + 3.0, 445.0).unwrap();
        let low = low.map(|s| g.mesh_floor(s, 445.0, 445.0).unwrap());
        assert!(
            low.is_none_or(|h| (h - (y + 3.0)).abs() > 0.1),
            "the low crate's top is a piece, at {low:?}"
        );
    }
}
