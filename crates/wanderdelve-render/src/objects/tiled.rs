//! Tiled pieces: a piece with a `tile` wears a repeating image over it, a see-through overlay just
//! off its faces, such as bricks or planks, as the old client builds it (`render/builtMeshes.js`
//! tiledGeometries and tileUvs). A copy of the image covers `every` feet each way, and each copy is
//! a little lighter or darker by the tile's `jitter`. Holes are cut through it as through the
//! piece.

use glam::DVec3;

use super::build::{overlaps, piece_triangles, turn_of};
use super::csg::{Corner, subtract};
use super::primitives::primitive;
use super::recipe::{Piece, Recipe};
use super::tubes::{Section, tubes_geometry};

/// One image's overlay in an object, three corners a triangle, in place: where each corner is,
/// which way it faces, where it is in copies of the image (v up, as the old client has it), and
/// its piece's jitter.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TiledSet {
    pub image: String,
    /// How high over its foot its pieces fade into the surface beneath, for blended pieces, or 0.
    pub blend: f64,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub jitter: Vec<f32>,
    /// How much each corner's piece shines by itself, 0 to 1.
    pub glow: Vec<f32>,
}

/// Where on a tiled image each corner of a sized piece's triangles falls, in copies of the image:
/// round sides (cylinders and cones) wrap, a whole number of copies round; other faces take the
/// two axes they face least along.
fn tile_uvs(tris: &[[DVec3; 3]], piece: &Piece, every: f64) -> Vec<[[f64; 2]; 3]> {
    let round = matches!(piece.kind.as_str(), "cylinder" | "cone");
    let around = ((std::f64::consts::PI * (piece.size[0] + piece.size[2]) / 2.0 / every) + 0.5)
        .floor()
        .max(1.0);
    tris.iter()
        .map(|t| {
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            if round && n.y.abs() < 0.9 {
                let mut us =
                    t.map(|q| (q.x.atan2(q.z) / std::f64::consts::TAU + 1.0).rem_euclid(1.0) * around);
                // A triangle across the seam takes its far side's copy.
                let (lo, hi) = (
                    us.iter().copied().fold(f64::INFINITY, f64::min),
                    us.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                );
                if hi - lo > around / 2.0 {
                    for u in &mut us {
                        if *u < around / 2.0 {
                            *u += around;
                        }
                    }
                }
                return [0, 1, 2].map(|k| [us[k], t[k].y / every]);
            }
            flat_uvs(t, n, every)
        })
        .collect()
}

/// Where a flat face's corners `t`, facing `n`, fall on a tiled image: on the two axes it faces
/// least along.
fn flat_uvs(t: &[DVec3; 3], n: DVec3, every: f64) -> [[f64; 2]; 3] {
    let (ax, ay, az) = (n.x.abs(), n.y.abs(), n.z.abs());
    t.map(|q| {
        let [a, b] = if ax >= ay && ax >= az {
            [q.z, q.y]
        } else if ay >= az {
            [q.x, q.z]
        } else {
            [q.x, q.y]
        };
        [a / every, b / every]
    })
}

/// Holes' triangles in place, for cutting `piece`, each corner carrying where it falls on the
/// piece's image as the piece's own flat faces lay it, so the faces a hole makes in the piece wear
/// the image too.
fn holes_for(holes: &[Vec<[DVec3; 3]>], piece: &Piece, every: f64) -> Vec<Vec<[Corner; 3]>> {
    let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
    let back = q.inverse();
    holes
        .iter()
        .map(|tris| {
            tris.iter()
                .map(|t| {
                    let local = t.map(|p| back * (p - at));
                    let n = (local[1] - local[0])
                        .cross(local[2] - local[0])
                        .normalize_or_zero();
                    let uv = flat_uvs(&local, n, every);
                    [0, 1, 2].map(|k| corner(t[k], uv[k]))
                })
                .collect()
        })
        .collect()
}

/// A corner carrying where it is on the image in its colour, (u, v, 0), which cutting holes
/// carries through as it does colours.
fn corner(at: DVec3, uv: [f64; 2]) -> Corner {
    Corner {
        at,
        color: DVec3::new(uv[0], uv[1], 0.0),
        edge_dist: [0.0; 4],
        edge_on: 0.0,
        normal: DVec3::ZERO,
    }
}

/// A tiled piece's triangles in place, each corner carrying its uv, or None for one that has
/// none.
fn tiled_triangles(piece: &Piece, every: f64) -> Option<Vec<[Corner; 3]>> {
    let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
    if piece.kind == "tubes" {
        let section = Section {
            sides: piece.sides,
            aspect: piece.aspect.unwrap_or(1.0),
            crude: piece.crude,
            bark: [every, every],
        };
        let corners = tubes_geometry(piece.tubes.as_deref().unwrap_or_default(), section);
        return Some(
            corners
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| [0, 1, 2].map(|k| corner(q * t[k].at + at, t[k].uv)))
                .collect(),
        );
    }
    let size = DVec3::from_array(piece.size);
    let sized: Vec<[DVec3; 3]> = primitive(&piece.kind, piece.taper.unwrap_or(1.0), piece.crude)?
        .into_iter()
        // Adding zero makes a -0 +0, as the old client's matrix scaling does, so a cone's tip
        // takes the copy its uvs start at.
        .map(|t| t.map(|p| p * size + DVec3::ZERO))
        .collect();
    let uvs = tile_uvs(&sized, piece, every);
    Some(
        sized
            .iter()
            .zip(uvs)
            .map(|(t, uv)| [0, 1, 2].map(|k| corner(q * t[k] + at, uv[k])))
            .collect(),
    )
}

/// The object's tiled pieces, a set an image in the order they're first met, holes cut, and the
/// blended pieces' apart, a set an image and height they fade over; `has_image` says which
/// images there are, and a piece whose image is gone shows none.
pub fn tiled_sets(recipe: &Recipe, has_image: &dyn Fn(&str) -> bool) -> Vec<TiledSet> {
    let holes: Vec<Vec<[DVec3; 3]>> = recipe
        .pieces
        .iter()
        .filter(|p| p.cut)
        .filter_map(|p| piece_triangles(p, p.crude))
        .collect();
    let mut sets: Vec<TiledSet> = Vec::new();
    for piece in &recipe.pieces {
        let barked = piece.kind == "tubes" && piece.bark.is_some();
        let Some(tile) = piece.tile.as_ref() else {
            continue;
        };
        if piece.cut
            || piece.ground
            || piece.mark
            || piece.kind == "cards"
            || barked
            || !has_image(&tile.image)
        {
            continue;
        }
        let Some(mut tris) = tiled_triangles(piece, tile.every) else {
            continue;
        };
        for hole in &holes_for(&holes, piece, tile.every) {
            if overlaps(&tris, hole) {
                tris = subtract(&tris, hole);
            }
        }
        let blend = piece.blend.unwrap_or(0.0);
        let set = match sets
            .iter()
            .position(|s| s.image == tile.image && s.blend == blend)
        {
            Some(i) => &mut sets[i],
            None => {
                sets.push(TiledSet {
                    image: tile.image.clone(),
                    blend,
                    ..Default::default()
                });
                sets.last_mut().expect("just pushed")
            }
        };
        for t in &tris {
            let normal = (t[1].at - t[0].at).cross(t[2].at - t[0].at).normalize_or_zero();
            for c in t {
                set.positions.push(c.at.as_vec3().to_array());
                set.normals.push(normal.as_vec3().to_array());
                set.uvs.push([c.color.x as f32, c.color.y as f32]);
                set.jitter.push(tile.jitter as f32);
                set.glow.push(piece.glow() as f32);
            }
        }
    }
    sets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blended_pieces_image_is_a_set_of_its_own_saying_how_high_it_fades() {
        let recipe = Recipe::parse(
            br##"{"palette": [{"color": "#888888"}], "pieces": [
                {"type": "box", "at": [0, 1, 0], "size": [4, 2, 2], "color": 0,
                    "tile": {"image": "biblock0", "every": 2}},
                {"type": "sphere", "at": [5, 0, 0], "size": [4, 2, 2], "color": 0, "blend": 0.3,
                    "tile": {"image": "biblock0", "every": 2}},
                {"type": "sphere", "at": [9, 0, 0], "size": [4, 0.1, 2], "color": 0, "mark": true,
                    "tile": {"image": "biblock0", "every": 2}}]}"##,
        )
        .unwrap();
        let sets = tiled_sets(&recipe, &|_| true);
        let blends: Vec<f64> = sets.iter().map(|s| s.blend).collect();
        assert_eq!(blends, [0.0, 0.3], "the mark wears none");
        assert!(sets[1].positions.iter().all(|p| p[0] > 2.5));
    }

    #[test]
    fn a_holes_faces_wear_the_image_of_the_piece_it_cuts() {
        let recipe = Recipe::parse(
            br##"{"palette": [{"color": "#888888"}], "pieces": [
                {"type": "box", "at": [0, 3, 0], "size": [12, 6, 2], "color": 0,
                    "tile": {"image": "biblock0", "every": 2}},
                {"type": "box", "at": [0, 3, 0], "size": [3, 4, 3], "color": 0, "cut": true}]}"##,
        )
        .unwrap();
        let sets = tiled_sets(&recipe, &|_| true);
        let set = &sets[0];
        // The jambs, the sill and the head face along x or y; the wall's own faces along z.
        let mut cut_uvs = Vec::new();
        for (k, n) in set.normals.iter().enumerate() {
            if n[2].abs() < 0.5 {
                cut_uvs.push(set.uvs[k]);
            }
        }
        assert!(!cut_uvs.is_empty(), "the hole makes faces");
        let first = cut_uvs[0];
        assert!(
            cut_uvs.iter().any(|uv| *uv != first),
            "they spread over the image rather than taking one spot of it: {cut_uvs:?}"
        );
        // A jamb 2 ft deep by 4 ft high, at 2 ft a copy, covers 1 by 2 copies.
        let jamb: Vec<[f32; 2]> = set
            .normals
            .iter()
            .zip(&set.uvs)
            .zip(&set.positions)
            .filter(|((n, _), p)| n[0].abs() > 0.5 && p[0].abs() < 2.0)
            .map(|((_, uv), _)| *uv)
            .collect();
        let span = |i: usize| {
            let (lo, hi) = jamb.iter().fold((f32::MAX, f32::MIN), |(lo, hi), uv| {
                (lo.min(uv[i]), hi.max(uv[i]))
            });
            hi - lo
        };
        assert!(
            (span(0) - 1.0).abs() < 1e-4 && (span(1) - 2.0).abs() < 1e-4,
            "{jamb:?}"
        );
    }
}
