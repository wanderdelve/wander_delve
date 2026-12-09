//! What the ground shader needs to draw a tile's paint near, as the old client gives it
//! (`render/groundPaint.js`): each chunk's looks and patches, and its weights every 2 ft, a cell's
//! blend map's where it has one, else blended from its chunk's points. A chunk's edge points are
//! first made to show what the chunks they're shared with show there (`seal`), so where one keeps
//! a look the next doesn't, the look fades out by the edge rather than stopping at a line.

use wanderdelve_ground::paint::{Chunk, PATCH_STEPS, POINTS, Paint, SPOTS, WEIGHT_STEPS};
use wanderdelve_ground::{CHUNK_CELLS, TILE_CELLS};

use crate::looks::LOOKS;

/// Chunks a tile's side.
pub const CHUNKS: usize = TILE_CELLS / CHUNK_CELLS;
/// Spots a tile's side, 2 ft apart.
pub const SPOTS_SIDE: usize = TILE_CELLS * SPOTS;
/// The chunks map's width: each chunk's looks, then its patches `CHUNKS` texels east.
pub const CHUNKS_WIDE: usize = CHUNKS * 2;
/// No look, in the chunks map.
pub const NONE: u8 = 255;

/// A tile's paint as the shader reads it, RGBA bytes in row order: `chunks`, `CHUNKS_WIDE` ×
/// `CHUNKS`, and `weights`, `SPOTS_SIDE` square.
pub struct PaintMaps {
    pub chunks: Vec<u8>,
    pub weights: Vec<u8>,
}

/// A layer's look and how patchy it is, a share's key.
type Key = (u16, u8);

fn keys_of(looks: &[u16], patches: &[u8; 3]) -> Vec<Key> {
    looks
        .iter()
        .enumerate()
        .map(|(l, &look)| (look, if l == 0 { 0 } else { patches[l - 1] }))
        .collect()
}

fn add(shares: &mut Vec<(Key, f64)>, key: Key, v: f64) {
    match shares.iter_mut().find(|(k, _)| *k == key) {
        Some((_, total)) => *total += v,
        None => shares.push((key, v)),
    }
}

/// How much of each look shows where the layers over the base weigh `weight_of(l)`, 0 to
/// `WEIGHT_STEPS`, l 1 to 3: from the top down, each takes its weight of what shows through.
fn shares_of(looks: &[u16], patches: &[u8; 3], weight_of: impl Fn(usize) -> f64) -> Vec<(Key, f64)> {
    let mut out = Vec::new();
    let mut left = 1.0;
    for l in (1..looks.len()).rev() {
        let w = weight_of(l) / f64::from(WEIGHT_STEPS);
        let patch = patches[l - 1];
        let part = if patch > 0 {
            f64::from(patch) / f64::from(PATCH_STEPS)
        } else {
            1.0
        };
        let shows = left * w * part;
        if shows > 0.0 {
            add(&mut out, (looks[l], patch), shows);
        }
        left -= shows;
    }
    add(&mut out, (looks[0], 0), left);
    out
}

/// The weights over the base that show `shares`, as fractions of steps: the reverse of
/// `shares_of`, shares of looks the chunk lacks left to its base.
fn weights_for(looks: &[u16], patches: &[u8; 3], shares: &[(Key, f64)]) -> [f64; 3] {
    let mut out = [0.0; 3];
    let mut left = 1.0;
    for n in (0..looks.len().saturating_sub(1)).rev() {
        let part = if patches[n] > 0 {
            f64::from(patches[n]) / f64::from(PATCH_STEPS)
        } else {
            1.0
        };
        let room = left * part;
        let share = shares
            .iter()
            .find(|(k, _)| *k == (looks[n + 1], patches[n]))
            .map_or(0.0, |(_, v)| *v);
        let w = if room > 1e-6 { (share / room).min(1.0) } else { 0.0 };
        out[n] = w * f64::from(WEIGHT_STEPS);
        left -= w * room;
    }
    out
}

/// A chunk to draw: its points' weights as fractions of steps, or None where all are 0.
struct Sealed<'a> {
    chunk: &'a Chunk,
    weights: Option<Vec<f64>>,
}

impl Sealed<'_> {
    /// The weights at (u, v) in its points, blended from the points round it.
    fn at(&self, u: f64, v: f64) -> [f64; 3] {
        let Some(weights) = &self.weights else {
            return [0.0; 3];
        };
        let i = (u.floor() as usize).min(POINTS - 2);
        let j = (v.floor() as usize).min(POINTS - 2);
        let (fu, fv) = (u - i as f64, v - j as f64);
        let w = |a: usize, b: usize, l: usize| weights[((j + b) * POINTS + i + a) * 3 + l];
        std::array::from_fn(|l| {
            (w(0, 0, l) * (1.0 - fu) + w(1, 0, l) * fu) * (1.0 - fv)
                + (w(0, 1, l) * (1.0 - fu) + w(1, 1, l) * fu) * fv
        })
    }
}

/// The point's shares in `chunk`.
fn point_shares(chunk: &Chunk, i: usize, j: usize) -> Vec<(Key, f64)> {
    shares_of(&chunk.looks, &chunk.patches, |l| f64::from(chunk.weight(i, j, l)))
}

/// Chunk (ci, cj) with its edge points showing what every chunk sharing them shows there, of the
/// looks all of them keep. `chunk_at` gives the chunks, the neighbours' out of the tile, None where
/// there are none.
fn seal<'a>(chunk_at: &impl Fn(i64, i64) -> Option<&'a Chunk>, ci: i64, cj: i64) -> Sealed<'a> {
    let chunk = chunk_at(ci, cj).expect("the chunk's in the tile");
    let mine = keys_of(&chunk.looks, &chunk.patches);
    let last = POINTS - 1;
    let sides = |n: usize| -> &'static [i64] {
        if n == 0 {
            &[-1, 0]
        } else if n == last {
            &[0, 1]
        } else {
            &[0]
        }
    };
    let mut weights: Option<Vec<f64>> = None;
    for j in 0..POINTS {
        for i in 0..POINTS {
            if i > 0 && i < last && j > 0 && j < last {
                continue;
            }
            let mut sharing = Vec::new();
            for &dj in sides(j) {
                for &di in sides(i) {
                    let other = if di != 0 || dj != 0 {
                        chunk_at(ci + di, cj + dj)
                    } else {
                        Some(chunk)
                    };
                    if let Some(other) = other {
                        let u = (i as i64 - di * last as i64) as usize;
                        let v = (j as i64 - dj * last as i64) as usize;
                        sharing.push((other, u, v));
                    }
                }
            }
            if sharing.len() < 2 {
                continue;
            }
            let common: Vec<Key> = mine
                .iter()
                .copied()
                .filter(|key| {
                    sharing
                        .iter()
                        .all(|(other, _, _)| keys_of(&other.looks, &other.patches).contains(key))
                })
                .collect();
            if common.is_empty() {
                continue;
            }
            let mut shares = Vec::new();
            let mut total = 0.0;
            for (other, u, v) in &sharing {
                for (key, share) in point_shares(other, *u, *v) {
                    if common.contains(&key) {
                        add(&mut shares, key, share);
                        total += share;
                    }
                }
            }
            if total <= 0.0 {
                continue;
            }
            for (_, share) in &mut shares {
                *share /= total;
            }
            let w = weights_for(&chunk.looks, &chunk.patches, &shares);
            let p = j * POINTS + i;
            let had = |l: usize| f64::from(chunk.weight(i, j, l + 1));
            if (0..3).all(|l| (w[l] - had(l)).abs() < 1e-3) {
                continue;
            }
            let weights = weights.get_or_insert_with(|| {
                (0..POINTS * POINTS * 3)
                    .map(|k| chunk.weights.as_ref().map_or(0.0, |w| f64::from(w[k])))
                    .collect()
            });
            weights[p * 3..p * 3 + 3].copy_from_slice(&w);
        }
    }
    let weights = weights.or_else(|| {
        chunk
            .weights
            .as_ref()
            .map(|w| w.iter().map(|&v| f64::from(v)).collect())
    });
    Sealed { chunk, weights }
}

/// A spot's place across its chunk's points: those on a chunk's edge right on it, so chunks either
/// side draw the same up to it.
fn across(n: usize, s: usize) -> f64 {
    if n.is_multiple_of(CHUNK_CELLS) && s == 0 {
        0.0
    } else if n % CHUNK_CELLS == CHUNK_CELLS - 1 && s == SPOTS - 1 {
        CHUNK_CELLS as f64
    } else {
        (n % CHUNK_CELLS) as f64 + (s as f64 + 0.5) / SPOTS as f64
    }
}

fn byte(v: f64) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// A look id drawing knows: one it doesn't is drawn as the first.
fn known(id: u16) -> u8 {
    if usize::from(id) < LOOKS.names.len() {
        id as u8
    } else {
        0
    }
}

/// A painted tile's maps, `around(di, dj)` giving the paint of the tile that far over (-1 to 1
/// each), or None where it has none.
pub fn painted<'a>(paint: &'a Paint, around: impl Fn(i64, i64) -> Option<&'a Paint>) -> PaintMaps {
    let mut chunks = vec![0u8; CHUNKS_WIDE * CHUNKS * 4];
    let mut weights = vec![0u8; SPOTS_SIDE * SPOTS_SIDE * 4];
    let chunk_at = |ci: i64, cj: i64| -> Option<&'a Chunk> {
        let side = CHUNKS as i64;
        let (di, dj) = (ci.div_euclid(side), cj.div_euclid(side));
        let from = if di != 0 || dj != 0 {
            around(di, dj)?
        } else {
            paint
        };
        from.chunks
            .get(((cj - dj * side) * side + ci - di * side) as usize)
    };
    for c in 0..paint.chunks.len() {
        let (cx, cz) = (c % CHUNKS, c / CHUNKS);
        let sealed = seal(&chunk_at, cx as i64, cz as i64);
        let chunk = sealed.chunk;
        let at = (cz * CHUNKS_WIDE + cx) * 4;
        for l in 0..4 {
            chunks[at + l] = chunk.looks.get(l).map_or(NONE, |&id| known(id));
        }
        for l in 0..3 {
            chunks[at + CHUNKS * 4 + l] = byte(f64::from(chunk.patches[l]) * 255.0 / f64::from(PATCH_STEPS));
        }
        let cells = || {
            (0..CHUNK_CELLS).flat_map(move |j| {
                (0..CHUNK_CELLS).map(move |i| (cz * CHUNK_CELLS + j) * TILE_CELLS + cx * CHUNK_CELLS + i)
            })
        };
        if sealed.weights.is_none() && !cells().any(|cell| paint.maps.contains_key(&cell)) {
            continue;
        }
        for cell in cells() {
            let (i, j) = (cell % TILE_CELLS, cell / TILE_CELLS);
            let map = paint.maps.get(&cell);
            for s in 0..SPOTS * SPOTS {
                let (a, b) = (s % SPOTS, s / SPOTS);
                let w = match map {
                    Some(map) => std::array::from_fn(|l| f64::from(map[s * 3 + l])),
                    None => sealed.at(across(i, a), across(j, b)),
                };
                let out = ((j * SPOTS + b) * SPOTS_SIDE + i * SPOTS + a) * 4;
                for l in 0..3 {
                    weights[out + l] = byte(w[l] * 255.0 / f64::from(WEIGHT_STEPS));
                }
            }
        }
    }
    PaintMaps { chunks, weights }
}

/// An unpainted tile's maps: no looks, so the shader draws each cell's own colour.
pub fn unpainted() -> PaintMaps {
    let mut chunks = vec![0u8; CHUNKS_WIDE * CHUNKS * 4];
    for cz in 0..CHUNKS {
        for cx in 0..CHUNKS {
            chunks[(cz * CHUNKS_WIDE + cx) * 4..][..4].fill(NONE);
        }
    }
    PaintMaps {
        chunks,
        weights: vec![0; SPOTS_SIDE * SPOTS_SIDE * 4],
    }
}
