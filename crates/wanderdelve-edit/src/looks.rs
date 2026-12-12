//! Painting a tile's ground by hand, as the old editor did (`client/src/v2/paintBrush.js`): a brush
//! moves the ground it covers toward a look, or toward another paint (its features', to take
//! painting by hand away), by how much it covers it. A place's layers are taken as how much of each
//! look shows there, its shares, so any paint can be moved toward any other: the shares are mixed,
//! then each chunk keeps the `LAYERS` looks with the most share, the commonest its base, and its
//! layers' weights are worked out back from the shares. A patchy layer stays patchy, a look in
//! patches being a different share from the same look all over. The brush works each chunk's
//! points, 8 ft apart, and each cell's spots, 2 ft apart: a cell whose spots come out much as its
//! corners would blend them keeps no blend map, and one that doesn't keeps one.

use std::cmp::Ordering;

use wanderdelve_ground::paint::{Chunk, LAYERS, PATCH_STEPS, POINTS, Paint, SPOTS, WEIGHT_STEPS};
use wanderdelve_ground::{CHUNK_CELLS, TILE_CELLS};

const POINT_COUNT: usize = POINTS * POINTS;
const SPOT_COUNT: usize = SPOTS * SPOTS;
/// Chunks a tile's side.
const TILE_CHUNKS: usize = TILE_CELLS / CHUNK_CELLS;
/// Feet between points: a cell.
const STEP_FT: f64 = 8.0;
/// Feet a chunk's side.
const CHUNK_FT: f64 = STEP_FT * CHUNK_CELLS as f64;
/// A cell keeps a blend map where a spot's weight is this far from its corners' blend.
const MAP_FROM: f64 = 2.0;
/// How much a spot counts toward which looks a chunk keeps, of a point.
const SPOT_SHARE: f64 = 1.0 / SPOT_COUNT as f64;
const STEPS: f64 = WEIGHT_STEPS as f64;

/// A share's key: a look, and its patches in `PATCH_STEPS`, 0 for all over.
pub type Key = (u16, u8);

/// A cell's blend map: 3 weights a spot, in row order.
pub type Map = [u8; SPOT_COUNT * 3];

/// How much of each look shows somewhere, adding up to 1, in the order they were found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shares(Vec<(Key, f64)>);

impl Shares {
    /// All of look `look`.
    pub fn look(look: u16) -> Shares {
        Shares(vec![((look, 0), 1.0)])
    }

    /// These shares, as given.
    pub fn of(shares: &[(Key, f64)]) -> Shares {
        Shares(shares.to_vec())
    }

    /// How much of `key` shows.
    pub fn get(&self, key: Key) -> f64 {
        self.0.iter().find(|e| e.0 == key).map_or(0.0, |e| e.1)
    }

    fn add(&mut self, key: Key, v: f64) {
        match self.0.iter_mut().find(|e| e.0 == key) {
            Some(e) => e.1 += v,
            None => self.0.push((key, v)),
        }
    }

    /// These moved `a` (0 to 1) of the way to `target`.
    fn mixed(&self, target: &Shares, a: f64) -> Shares {
        let t = a.min(1.0);
        let mut out = Shares(self.0.iter().map(|&(k, v)| (k, v * (1.0 - t))).collect());
        for &(k, v) in &target.0 {
            out.add(k, v * t);
        }
        out
    }
}

/// How much of each look of a chunk with `looks` and `patches` shows where its layers' weights
/// (0 to `WEIGHT_STEPS`) are `weight_of(l)`, l 1 to 3.
fn shares_of(looks: &[u16], patches: &[u8; 3], weight_of: impl Fn(usize) -> f64) -> Shares {
    let mut out = Shares::default();
    let mut left = 1.0;
    for l in (1..looks.len()).rev() {
        let w = weight_of(l) / STEPS;
        let patch = patches[l - 1];
        let shows = left * w * patchy(patch);
        if shows > 0.0 {
            out.add((looks[l], patch), shows);
        }
        left -= shows;
    }
    out.add((looks[0], 0), left);
    out
}

/// How much of where a layer's painted it shows, with `patch` patches.
fn patchy(patch: u8) -> f64 {
    if patch > 0 {
        f64::from(patch) / f64::from(PATCH_STEPS)
    } else {
        1.0
    }
}

/// How much of each look shows at point `p` of `chunk`.
pub fn point_shares(chunk: &Chunk, p: usize) -> Shares {
    let w = |l: usize| {
        chunk
            .weights
            .as_ref()
            .map_or(0.0, |w| f64::from(w[p * 3 + l - 1]))
    };
    shares_of(&chunk.looks, &chunk.patches, w)
}

/// How much of each look of `chunk` shows at spot `s` of a cell's blend map `map`.
fn map_shares(chunk: &Chunk, map: &Map, s: usize) -> Shares {
    shares_of(&chunk.looks, &chunk.patches, |l| f64::from(map[s * 3 + l - 1]))
}

/// `chunk`'s weights at (u, v) in its points, 0 to 8 each, blended from the points round it, as
/// drawing blends them.
fn weights_at(chunk: &Chunk, u: f64, v: f64) -> [f64; 3] {
    let Some(weights) = &chunk.weights else {
        return [0.0; 3];
    };
    let (i, j) = (
        (u.floor() as usize).min(POINTS - 2),
        (v.floor() as usize).min(POINTS - 2),
    );
    let (fu, fv) = (u - i as f64, v - j as f64);
    let at = |a: usize, b: usize, l: usize| f64::from(weights[((j + b) * POINTS + i + a) * 3 + l]);
    [0, 1, 2].map(|l| {
        (at(0, 0, l) * (1.0 - fu) + at(1, 0, l) * fu) * (1.0 - fv)
            + (at(0, 1, l) * (1.0 - fu) + at(1, 1, l) * fu) * fv
    })
}

/// How much of each look shows at (u, v) in `chunk`'s points.
pub fn shares_at(chunk: &Chunk, u: f64, v: f64) -> Shares {
    let w = weights_at(chunk, u, v);
    shares_of(&chunk.looks, &chunk.patches, |l| w[l - 1])
}

/// The weights of `chunk`'s layers that show `shares`: from the top down, each layer takes its
/// share of what shows through the layers over it, and shares of looks the chunk doesn't have are
/// left to its base. In whole steps.
fn weights_for(chunk: &Chunk, shares: &Shares) -> [u8; 3] {
    let mut out = [0u8; 3];
    let mut left = 1.0;
    for n in (0..chunk.looks.len().saturating_sub(1)).rev() {
        let room = left * patchy(chunk.patches[n]);
        let w = if room > 1e-6 {
            (shares.get((chunk.looks[n + 1], chunk.patches[n])) / room).min(1.0)
        } else {
            0.0
        };
        out[n] = (w * STEPS).round() as u8;
        left -= f64::from(out[n]) / STEPS * room;
    }
    out
}

/// How a key sorts among keys of equal share: as the old editor wrote them, "look:patches".
fn key_order(a: Key, b: Key) -> Ordering {
    format!("{}:{}", a.0, a.1).cmp(&format!("{}:{}", b.0, b.1))
}

/// A chunk from its points' shares, as it is before it's tidied: the `LAYERS` keys with the most
/// share over its points (and `spots`, more shares, each counting `SPOT_SHARE` of a point), the
/// commonest solid one its base, then the rest from the least to the most, so the commoner show
/// over the rarer, patchy ones over solid ones.
fn build_chunk(points: &[Shares], spots: &[&Shares]) -> Chunk {
    let mut totals = Shares::default();
    for point in points {
        for &(k, v) in &point.0 {
            totals.add(k, v);
        }
    }
    for spot in spots {
        for &(k, v) in &spot.0 {
            totals.add(k, v * SPOT_SHARE);
        }
    }
    let mut ranked: Vec<(Key, f64)> = totals.0.into_iter().filter(|e| e.1 > 1e-6).collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| key_order(a.0, b.0)));
    let base = ranked
        .iter()
        .find(|e| e.0.1 == 0)
        .map_or((ranked[0].0.0, 0), |e| e.0);
    let mut over: Vec<Key> = ranked
        .iter()
        .map(|e| e.0)
        .filter(|&k| k != base)
        .take(LAYERS - 1)
        .collect();
    over.reverse();
    over.sort_by_key(|k| k.1 > 0);
    let mut patches = [0u8; 3];
    for (n, k) in over.iter().enumerate() {
        patches[n] = k.1;
    }
    let mut chunk = Chunk {
        looks: std::iter::once(base.0).chain(over.iter().map(|k| k.0)).collect(),
        weights: None,
        patches,
    };
    let mut weights = vec![0u8; POINT_COUNT * 3];
    for (p, point) in points.iter().enumerate() {
        weights[p * 3..p * 3 + 3].copy_from_slice(&weights_for(&chunk, point));
    }
    chunk.weights = Some(weights);
    chunk
}

/// A chunk from its points' shares, tidied.
pub fn chunk_from_shares(points: &[Shares]) -> Chunk {
    tidy_with_maps(build_chunk(points, &[]), Vec::new()).0
}

/// The layers over its base that show somewhere in `chunk` or the blend maps `maps`.
fn shown_layers(chunk: &Chunk, maps: &[(usize, Map)]) -> Vec<usize> {
    if chunk.looks.len() == 1 {
        return Vec::new();
    }
    let shows = |values: &[u8], l: usize| values.iter().skip(l - 1).step_by(3).any(|&w| w > 0);
    (1..=3)
        .filter(|&l| l < chunk.looks.len())
        .filter(|&l| {
            chunk.weights.as_deref().is_some_and(|w| shows(w, l)) || maps.iter().any(|(_, m)| shows(m, l))
        })
        .collect()
}

/// A chunk with its looks that never show taken out, and its cells' blend maps `maps` made to
/// match: a map's weights following its chunk's looks that stay, and none for a chunk left all one
/// look.
pub fn tidy_with_maps(chunk: Chunk, maps: Vec<(usize, Map)>) -> (Chunk, Vec<(usize, Map)>) {
    let keep = shown_layers(&chunk, &maps);
    if keep.is_empty() {
        let plain = Chunk {
            looks: vec![chunk.looks[0]],
            weights: None,
            patches: [0; 3],
        };
        return (plain, Vec::new());
    }
    let weights = chunk.weights.unwrap_or_else(|| vec![0; POINT_COUNT * 3]);
    let mut out = vec![0u8; POINT_COUNT * 3];
    for k in 0..POINT_COUNT {
        for (n, &l) in keep.iter().enumerate() {
            out[k * 3 + n] = weights[k * 3 + l - 1];
        }
    }
    let mut patches = [0u8; 3];
    for (n, &l) in keep.iter().enumerate() {
        patches[n] = chunk.patches[l - 1];
    }
    let maps = maps
        .into_iter()
        .map(|(cell, map)| {
            let mut kept = [0u8; SPOT_COUNT * 3];
            for s in 0..SPOT_COUNT {
                for (n, &l) in keep.iter().enumerate() {
                    kept[s * 3 + n] = map[s * 3 + l - 1];
                }
            }
            (cell, kept)
        })
        .collect();
    let tidied = Chunk {
        looks: std::iter::once(chunk.looks[0])
            .chain(keep.iter().map(|&l| chunk.looks[l]))
            .collect(),
        weights: Some(out),
        patches,
    };
    (tidied, maps)
}

/// The cells of chunk `c`, by their index in the tile, row by row.
fn cells_of_chunk(c: usize) -> impl Iterator<Item = usize> {
    let (x0, z0) = ((c % TILE_CHUNKS) * CHUNK_CELLS, (c / TILE_CHUNKS) * CHUNK_CELLS);
    (0..CHUNK_CELLS * CHUNK_CELLS).map(move |k| (z0 + k / CHUNK_CELLS) * TILE_CELLS + x0 + k % CHUNK_CELLS)
}

/// `paint` (a tile's) brushed: each point and spot, at tile feet (x, z), moved `amount(x, z)` (0
/// to 1) of the way toward `toward(c, u, v)`'s shares, c its chunk and (u, v) where it is in the
/// chunk's points, 0 to 8. Gives the new paint, its untouched chunks and their cells' blend maps
/// as they were; or None where it touched nothing.
pub fn brush_paint(
    paint: &Paint,
    amount: impl Fn(f64, f64) -> f64,
    toward: impl Fn(usize, f64, f64) -> Shares,
) -> Option<Paint> {
    let mut changed = false;
    let mut maps = paint.maps.clone();
    let mut chunks = Vec::with_capacity(paint.chunks.len());
    for (c, chunk) in paint.chunks.iter().enumerate() {
        let (cx, cz) = ((c % TILE_CHUNKS) as f64, (c / TILE_CHUNKS) as f64);
        let reach = |u: f64, v: f64| amount(cx * CHUNK_FT + u * STEP_FT, cz * CHUNK_FT + v * STEP_FT);
        let mut touched = false;
        let points: Vec<Shares> = (0..POINT_COUNT)
            .map(|p| {
                let (u, v) = ((p % POINTS) as f64, (p / POINTS) as f64);
                let a = reach(u, v);
                let mine = point_shares(chunk, p);
                if a > 0.0 {
                    touched = true;
                    mine.mixed(&toward(c, u, v), a)
                } else {
                    mine
                }
            })
            .collect();
        // Each cell's spots, where it has a map or the brush reaches it.
        let mut spotted: Vec<(usize, usize, Vec<Shares>)> = Vec::new();
        for (k, cell) in cells_of_chunk(c).enumerate() {
            let (ci, cj) = ((k % CHUNK_CELLS) as f64, (k / CHUNK_CELLS) as f64);
            let at = |s: usize| {
                (
                    ci + ((s % SPOTS) as f64 + 0.5) / SPOTS as f64,
                    cj + ((s / SPOTS) as f64 + 0.5) / SPOTS as f64,
                )
            };
            let map = paint.maps.get(&cell);
            let reached: Vec<f64> = (0..SPOT_COUNT)
                .map(|s| {
                    let (u, v) = at(s);
                    reach(u, v)
                })
                .collect();
            let any = reached.iter().any(|&a| a > 0.0);
            if map.is_none() && !any {
                continue;
            }
            touched |= any;
            let spots = reached
                .iter()
                .enumerate()
                .map(|(s, &a)| {
                    let (u, v) = at(s);
                    let mine = match map {
                        Some(map) => map_shares(chunk, map, s),
                        None => shares_at(chunk, u, v),
                    };
                    if a > 0.0 {
                        mine.mixed(&toward(c, u, v), a)
                    } else {
                        mine
                    }
                })
                .collect();
            spotted.push((cell, k, spots));
        }
        if !touched {
            chunks.push(chunk.clone());
            continue;
        }
        changed = true;
        let all: Vec<&Shares> = spotted.iter().flat_map(|(_, _, s)| s).collect();
        let built = build_chunk(&points, &all);
        // A blend map for each cell whose spots its corners don't blend to.
        let mut mine = Vec::new();
        for (cell, k, spots) in &spotted {
            maps.remove(cell);
            let (ci, cj) = ((k % CHUNK_CELLS) as f64, (k / CHUNK_CELLS) as f64);
            let mut map = [0u8; SPOT_COUNT * 3];
            let mut off = false;
            for (s, spot) in spots.iter().enumerate() {
                let w = weights_for(&built, spot);
                let u = ci + ((s % SPOTS) as f64 + 0.5) / SPOTS as f64;
                let v = cj + ((s / SPOTS) as f64 + 0.5) / SPOTS as f64;
                let blend = weights_at(&built, u, v);
                map[s * 3..s * 3 + 3].copy_from_slice(&w);
                off |= w
                    .iter()
                    .zip(blend)
                    .any(|(&x, b)| (f64::from(x) - b).abs() >= MAP_FROM);
            }
            if off {
                mine.push((*cell, map));
            }
        }
        let (tidied, kept) = tidy_with_maps(built, mine);
        maps.extend(kept);
        chunks.push(tidied);
    }
    changed.then_some(Paint { chunks, maps })
}
