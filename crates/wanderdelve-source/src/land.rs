//! A Land, held whole as an editor holds it: its settings (`land.json`), its records, its ground's
//! layers chunk by chunk, its placements (`placements`) and its cave networks (`caves`). Saving writes only the chunks and layers that changed.
//!
//! Places are in cells and corners from the Land's origin: corner (gx, gz) is at
//! (gx * 8, gz * 8) ft, and cell (gx, gz) is the 8 ft square from it. A corner on a chunk's edge is
//! kept in each chunk it's on, and setting it sets it in each.

use crate::caves::Caves;
use crate::files::Folder;
use crate::grid::{
    self, Blend, CELLS, CORNERS, Cell, Flows, Layer, MOST_BLEND, MOST_FLOW, Paint, SMALL, Water,
};
use crate::placements::Placements;
use crate::records::{Records, is_word};
use crate::{Error, pretty};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A grid layer's cells: one value throughout, as open sea is, until a cell changes.
#[derive(Debug, Clone, PartialEq)]
pub enum Cells<T> {
    One(T, usize),
    Many(Vec<T>),
}

impl<T: Cell> Cells<T> {
    pub fn get(&self, i: usize) -> &T {
        match self {
            Cells::One(v, _) => v,
            Cells::Many(cells) => &cells[i],
        }
    }

    pub fn set(&mut self, i: usize, value: T) {
        if let Cells::One(v, n) = self {
            if *v == value {
                return;
            }
            *self = Cells::Many(vec![v.clone(); *n]);
        }
        if let Cells::Many(cells) = self {
            cells[i] = value;
        }
    }

    fn from_vec(cells: Vec<T>) -> Self {
        if cells.windows(2).all(|w| w[0] == w[1]) {
            let n = cells.len();
            Cells::One(cells.into_iter().next().expect("a layer has cells"), n)
        } else {
            Cells::Many(cells)
        }
    }

    fn to_vec(&self) -> Vec<T> {
        match self {
            Cells::One(v, n) => vec![v.clone(); *n],
            Cells::Many(cells) => cells.clone(),
        }
    }
}

/// A 4,096 ft chunk of ground, every layer.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    /// 513 x 513 corners' heights, quarter feet.
    pub heights: Cells<i32>,
    /// 512 x 512 cells' terrains: biome id times 16 plus sub-biome.
    pub terrain: Cells<u16>,
    /// 64 x 64 paint chunks.
    pub paint: Cells<Paint>,
    /// Cells' blend maps, by cell index in the chunk.
    pub blends: BTreeMap<u32, Blend>,
    /// 64 x 64 seeds: biome id times 16 plus sub-biome.
    pub seeds: Cells<u16>,
    /// 64 x 64 water chunks.
    pub water: Cells<Water>,
    /// Flowing water chunks' flows, by index.
    pub flows: BTreeMap<u32, Flows>,
}

/// A 64 ft square's paint, and its cells' blend maps by their place in it, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquarePaint {
    pub paint: Paint,
    pub blends: BTreeMap<u8, Blend>,
}

impl SquarePaint {
    /// Not painted: drawn from its features.
    pub fn none() -> SquarePaint {
        SquarePaint {
            paint: Paint::none(),
            blends: BTreeMap::new(),
        }
    }

    pub fn is_none(&self) -> bool {
        self.paint.looks[0] == Paint::NONE
    }
}

/// A seed square nobody painted a biome on, whose biome comes from the Land's climate and the
/// kind of ground it is.
pub const UNPAINTED: u16 = 0xFFFF;

impl Chunk {
    /// Flat ground at `height` quarter feet, terrain 0, no biome painted, no paint, dry.
    pub fn flat(height: i32) -> Self {
        Chunk {
            heights: Cells::One(height, CORNERS * CORNERS),
            terrain: Cells::One(0, CELLS * CELLS),
            paint: Cells::One(Paint::none(), SMALL * SMALL),
            blends: BTreeMap::new(),
            seeds: Cells::One(UNPAINTED, SMALL * SMALL),
            water: Cells::One(Water::default(), SMALL * SMALL),
            flows: BTreeMap::new(),
        }
    }
}

const LAYERS: [Layer; 5] = [
    Layer::Heights,
    Layer::Terrain,
    Layer::Paint,
    Layer::Seeds,
    Layer::Water,
];

/// A Land's ground, by chunk.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ground {
    chunks: BTreeMap<(i32, i32), Chunk>,
    /// The chunks and layers changed since it was read or saved.
    dirty: BTreeSet<(i32, i32, u8)>,
    /// The chunks taken away since then.
    gone: BTreeSet<(i32, i32)>,
}

impl Ground {
    pub fn chunk(&self, cx: i32, cz: i32) -> Option<&Chunk> {
        self.chunks.get(&(cx, cz))
    }

    /// The chunks it has, in order.
    pub fn chunks(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.chunks.keys().copied()
    }

    /// Puts a chunk in, in place of any there, its edges as its neighbours have them.
    pub fn insert(&mut self, cx: i32, cz: i32, mut chunk: Chunk) {
        for (dx, dz) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ] {
            let Some(near) = self.chunks.get(&(cx + dx, cz + dz)) else {
                continue;
            };
            for (i, j) in shared(dx, dz) {
                let (ni, nj) = (i - i64::from(dx) * CELLS as i64, j - i64::from(dz) * CELLS as i64);
                chunk.heights.set(corner(i, j), *near.heights.get(corner(ni, nj)));
            }
        }
        self.chunks.insert((cx, cz), chunk);
        self.gone.remove(&(cx, cz));
        for l in LAYERS {
            self.dirty.insert((cx, cz, l as u8));
        }
    }

    /// Takes a chunk away.
    pub fn remove(&mut self, cx: i32, cz: i32) -> Option<Chunk> {
        let out = self.chunks.remove(&(cx, cz))?;
        self.gone.insert((cx, cz));
        self.dirty.retain(|&(x, z, _)| (x, z) != (cx, cz));
        Some(out)
    }

    /// Corner (gx, gz)'s height, quarter feet, or None off the ground.
    pub fn height(&self, gx: i64, gz: i64) -> Option<i32> {
        let ((cx, cz), (i, j)) = split(gx, gz);
        if let Some(chunk) = self.chunks.get(&(cx, cz)) {
            return Some(*chunk.heights.get(corner(i, j)));
        }
        // On the Land's east or south edge, it's the last of the chunk to the west or north.
        let n = CELLS as i64;
        [(i == 0, -1, 0), (j == 0, 0, -1), (i == 0 && j == 0, -1, -1)]
            .into_iter()
            .filter(|&(on, _, _)| on)
            .find_map(|(_, dx, dz)| {
                let chunk = self.chunks.get(&(cx.checked_add(dx)?, cz.checked_add(dz)?))?;
                Some(
                    *chunk
                        .heights
                        .get(corner(i - i64::from(dx) * n, j - i64::from(dz) * n)),
                )
            })
    }

    /// Sets corner (gx, gz)'s height in every chunk it's in; false off the ground.
    pub fn set_height(&mut self, gx: i64, gz: i64, height: i32) -> bool {
        let mut any = false;
        let ((cx, cz), (i, j)) = split(gx, gz);
        // The corner is in its own chunk, and on an edge also in those to the west and north.
        for (dx, dz) in [(0, 0), (-1, 0), (0, -1), (-1, -1)] {
            let (li, lj) = (i - i64::from(dx) * CELLS as i64, j - i64::from(dz) * CELLS as i64);
            if li > CELLS as i64 || lj > CELLS as i64 {
                continue;
            }
            if let Some(chunk) = self.chunks.get_mut(&(cx + dx, cz + dz)) {
                if *chunk.heights.get(corner(li, lj)) != height {
                    chunk.heights.set(corner(li, lj), height);
                    self.dirty.insert((cx + dx, cz + dz, Layer::Heights as u8));
                }
                any = true;
            }
        }
        any
    }

    /// Cell (gx, gz)'s terrain, or None off the ground.
    pub fn terrain(&self, gx: i64, gz: i64) -> Option<u16> {
        let ((cx, cz), (i, j)) = split(gx, gz);
        Some(*self.chunks.get(&(cx, cz))?.terrain.get(cell(i, j)))
    }

    /// Sets cell (gx, gz)'s terrain; false off the ground.
    pub fn set_terrain(&mut self, gx: i64, gz: i64, terrain: u16) -> bool {
        let ((cx, cz), (i, j)) = split(gx, gz);
        self.change(cx, cz, Layer::Terrain, |c| c.terrain.set(cell(i, j), terrain))
    }

    /// The water of 64 ft square (sx, sz), counted from the Land's origin, or None off the ground.
    pub fn water(&self, sx: i64, sz: i64) -> Option<Water> {
        let ((cx, cz), (i, j)) = split_square(sx, sz);
        Some(*self.chunks.get(&(cx, cz))?.water.get(square(i, j)))
    }

    /// Sets 64 ft square (sx, sz)'s water; false off the ground.
    pub fn set_water(&mut self, sx: i64, sz: i64, water: Water) -> bool {
        let ((cx, cz), (i, j)) = split_square(sx, sz);
        let Some(chunk) = self.chunks.get(&(cx, cz)) else {
            return false;
        };
        if *chunk.water.get(square(i, j)) == water {
            return true;
        }
        self.change(cx, cz, Layer::Water, |c| c.water.set(square(i, j), water))
    }

    /// How 64 ft square (sx, sz)'s water runs, or None where it's still or off the ground.
    pub fn flows(&self, sx: i64, sz: i64) -> Option<Flows> {
        let ((cx, cz), (i, j)) = split_square(sx, sz);
        let flows = &self.chunks.get(&(cx, cz))?.flows;
        flows.get(&(square(i, j) as u32)).copied()
    }

    /// Sets how 64 ft square (sx, sz)'s water runs, None for still; false off the ground.
    pub fn set_flows(&mut self, sx: i64, sz: i64, flows: Option<Flows>) -> bool {
        let flows = flows.filter(|f| f.iter().any(|&c| c & 63 != 0));
        let ((cx, cz), (i, j)) = split_square(sx, sz);
        if !self.chunks.contains_key(&(cx, cz)) {
            return false;
        }
        if self.flows(sx, sz) == flows {
            return true;
        }
        let k = square(i, j) as u32;
        self.change(cx, cz, Layer::Water, |c| {
            match flows {
                Some(f) => c.flows.insert(k, f),
                None => c.flows.remove(&k),
            };
        })
    }

    /// The biome painted on 64 ft square (sx, sz), counted from the Land's origin, or None off the
    /// ground.
    pub fn seed(&self, sx: i64, sz: i64) -> Option<u16> {
        let ((cx, cz), (i, j)) = split_square(sx, sz);
        Some(*self.chunks.get(&(cx, cz))?.seeds.get(square(i, j)))
    }

    /// Paints 64 ft square (sx, sz) with `seed`; false off the ground.
    pub fn set_seed(&mut self, sx: i64, sz: i64, seed: u16) -> bool {
        let ((cx, cz), (i, j)) = split_square(sx, sz);
        let Some(chunk) = self.chunks.get(&(cx, cz)) else {
            return false;
        };
        if *chunk.seeds.get(square(i, j)) == seed {
            return true;
        }
        self.change(cx, cz, Layer::Seeds, |c| c.seeds.set(square(i, j), seed))
    }

    /// 64 ft square (sx, sz)'s paint and its cells' blend maps, or None off the ground.
    pub fn paint(&self, sx: i64, sz: i64) -> Option<SquarePaint> {
        let ((cx, cz), (i, j)) = split_square(sx, sz);
        let chunk = self.chunks.get(&(cx, cz))?;
        let blends = square_cells(i, j)
            .enumerate()
            .filter_map(|(n, c)| chunk.blends.get(&c).map(|b| (n as u8, *b)))
            .collect();
        Some(SquarePaint {
            paint: chunk.paint.get(square(i, j)).clone(),
            blends,
        })
    }

    /// Sets 64 ft square (sx, sz)'s paint and its cells' blend maps; false off the ground.
    pub fn set_paint(&mut self, sx: i64, sz: i64, paint: &SquarePaint) -> bool {
        if self.paint(sx, sz).as_ref() == Some(paint) {
            return true;
        }
        let ((cx, cz), (i, j)) = split_square(sx, sz);
        self.change(cx, cz, Layer::Paint, |c| {
            c.paint.set(square(i, j), paint.paint.clone());
            for (n, cell) in square_cells(i, j).enumerate() {
                match paint.blends.get(&(n as u8)) {
                    Some(b) => c.blends.insert(cell, *b),
                    None => c.blends.remove(&cell),
                };
            }
        })
    }

    /// Changes chunk (cx, cz) by `f`, marking `layer` changed; false when there's no such chunk.
    /// Use it for paint, seeds, water, blend maps and flows, which go by 64 ft chunk.
    pub fn change(&mut self, cx: i32, cz: i32, layer: Layer, f: impl FnOnce(&mut Chunk)) -> bool {
        let Some(chunk) = self.chunks.get_mut(&(cx, cz)) else {
            return false;
        };
        f(chunk);
        self.dirty.insert((cx, cz, layer as u8));
        true
    }

    /// Whether anything's changed since it was read or saved.
    pub fn changed(&self) -> bool {
        !self.dirty.is_empty() || !self.gone.is_empty()
    }

    /// Chunk (cx, cz) of Land `land`'s ground in `folder`, read alone, or None where it has none.
    /// Its edges aren't checked against its neighbours'.
    pub fn read_chunk(folder: &Folder, land: &str, cx: i32, cz: i32) -> Result<Option<Chunk>, Error> {
        let dir = format!("lands/{land}/ground");
        let Some(bytes) = folder.read(&format!("{dir}/{cx}_{cz}.{}", Layer::Heights.ext()))? else {
            return Ok(None);
        };
        let mut chunk = Chunk::flat(0);
        read_layer(
            &mut chunk,
            Layer::Heights,
            &bytes,
            &format!("{dir}/{cx}_{cz}.heights"),
            (cx, cz),
        )?;
        for layer in LAYERS.into_iter().filter(|l| *l != Layer::Heights) {
            let path = format!("{dir}/{cx}_{cz}.{}", layer.ext());
            if let Some(bytes) = folder.read(&path)? {
                read_layer(&mut chunk, layer, &bytes, &path, (cx, cz))?;
            }
        }
        Ok(Some(chunk))
    }

    fn read(folder: &Folder, dir: &str) -> Result<Self, Error> {
        let mut ground = Ground::default();
        let mut found: BTreeMap<(i32, i32), BTreeSet<String>> = BTreeMap::new();
        for file in folder.files(dir)? {
            let path = format!("{dir}/{file}");
            let (at, ext) = chunk_name(&file).ok_or_else(|| Error::Name(path.clone()))?;
            if !LAYERS.iter().any(|l| l.ext() == ext) {
                return Err(Error::Name(path));
            }
            found.entry(at).or_default().insert(ext.to_string());
        }
        for (&(cx, cz), exts) in &found {
            if !exts.contains(Layer::Heights.ext()) {
                return Err(Error::Invalid(
                    format!("{dir}/{cx}_{cz}"),
                    "has layers but no heights".to_string(),
                ));
            }
            let mut chunk = Chunk::flat(0);
            for layer in LAYERS {
                let path = format!("{dir}/{cx}_{cz}.{}", layer.ext());
                let Some(bytes) = folder.read(&path)? else {
                    continue;
                };
                read_layer(&mut chunk, layer, &bytes, &path, (cx, cz))?;
            }
            ground.chunks.insert((cx, cz), chunk);
        }
        ground.check_edges(dir)?;
        Ok(ground)
    }

    /// Refuses ground whose chunks' shared corners differ.
    fn check_edges(&self, dir: &str) -> Result<(), Error> {
        for (&(cx, cz), chunk) in &self.chunks {
            for (dx, dz) in [(1, 0), (0, 1), (1, 1)] {
                let Some(near) = self.chunks.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for (i, j) in shared(dx, dz) {
                    let (ni, nj) = (i - i64::from(dx) * CELLS as i64, j - i64::from(dz) * CELLS as i64);
                    if chunk.heights.get(corner(i, j)) != near.heights.get(corner(ni, nj)) {
                        return Err(Error::Invalid(
                            format!("{dir}/{cx}_{cz}.heights"),
                            format!("its edge differs from chunk {}_{}'s", cx + dx, cz + dz),
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    fn write(&mut self, folder: &Folder, dir: &str) -> Result<(), Error> {
        for &(cx, cz) in &self.gone {
            for layer in LAYERS {
                folder.remove(&format!("{dir}/{cx}_{cz}.{}", layer.ext()))?;
            }
        }
        for &(cx, cz, layer) in &self.dirty {
            let chunk = &self.chunks[&(cx, cz)];
            let layer = LAYERS
                .into_iter()
                .find(|l| *l as u8 == layer)
                .expect("a ground layer");
            let bytes = write_layer(chunk, layer, (cx, cz));
            folder.write(&format!("{dir}/{cx}_{cz}.{}", layer.ext()), &bytes)?;
        }
        self.dirty.clear();
        self.gone.clear();
        Ok(())
    }
}

fn read_layer(
    chunk: &mut Chunk,
    layer: Layer,
    bytes: &[u8],
    path: &str,
    at: (i32, i32),
) -> Result<(), Error> {
    let small = SMALL * SMALL;
    match layer {
        Layer::Heights => {
            chunk.heights = Cells::from_vec(grid::decode_all(bytes, path, layer, at, CORNERS * CORNERS)?);
        }
        Layer::Terrain => {
            chunk.terrain = Cells::from_vec(grid::decode_all(bytes, path, layer, at, CELLS * CELLS)?)
        }
        Layer::Seeds => chunk.seeds = Cells::from_vec(grid::decode_all(bytes, path, layer, at, small)?),
        Layer::Paint => {
            let (cells, extra) = grid::decode(bytes, path, layer, at, small)?;
            chunk.paint = Cells::from_vec(cells);
            chunk.blends = grid::take_extras(extra, path, CELLS * CELLS, MOST_BLEND)?
                .into_iter()
                .collect();
        }
        Layer::Water => {
            let (cells, extra) = grid::decode(bytes, path, layer, at, small)?;
            chunk.water = Cells::from_vec(cells);
            chunk.flows = grid::take_extras(extra, path, small, MOST_FLOW)?
                .into_iter()
                .collect();
        }
        Layer::Voxels => unreachable!("voxels aren't ground"),
    }
    Ok(())
}

fn write_layer(chunk: &Chunk, layer: Layer, (cx, cz): (i32, i32)) -> Vec<u8> {
    match layer {
        Layer::Heights => grid::encode(layer, cx, cz, &chunk.heights.to_vec(), &[]),
        Layer::Terrain => grid::encode(layer, cx, cz, &chunk.terrain.to_vec(), &[]),
        Layer::Seeds => grid::encode(layer, cx, cz, &chunk.seeds.to_vec(), &[]),
        Layer::Paint => {
            let blends: Vec<(u32, Blend)> = entries(&chunk.blends);
            grid::encode(layer, cx, cz, &chunk.paint.to_vec(), &grid::put_extras(&blends))
        }
        Layer::Water => {
            let flows: Vec<(u32, Flows)> = entries(&chunk.flows);
            grid::encode(layer, cx, cz, &chunk.water.to_vec(), &grid::put_extras(&flows))
        }
        Layer::Voxels => unreachable!("voxels aren't ground"),
    }
}

/// A map's entries, in order.
fn entries<const N: usize>(m: &BTreeMap<u32, [u16; N]>) -> Vec<(u32, [u16; N])> {
    m.iter().map(|(&k, &v)| (k, v)).collect()
}

/// The corners chunk (0, 0) shares with its neighbour (dx, dz), in its own indexes.
fn shared(dx: i32, dz: i32) -> Vec<(i64, i64)> {
    let edge = |d: i32| match d {
        -1 => vec![0],
        1 => vec![CELLS as i64],
        _ => (0..=CELLS as i64).collect(),
    };
    let (is, js) = (edge(dx), edge(dz));
    is.iter().flat_map(|&i| js.iter().map(move |&j| (i, j))).collect()
}

/// The chunk a corner or cell is in, and where in it.
fn split(gx: i64, gz: i64) -> ((i32, i32), (i64, i64)) {
    let n = CELLS as i64;
    let chunk = |g: i64| i32::try_from(g.div_euclid(n)).unwrap_or(if g < 0 { i32::MIN } else { i32::MAX });
    ((chunk(gx), chunk(gz)), (gx.rem_euclid(n), gz.rem_euclid(n)))
}

/// A 64 ft square's chunk and where it is in it.
fn split_square(sx: i64, sz: i64) -> ((i32, i32), (i64, i64)) {
    let n = SMALL as i64;
    let chunk = |s: i64| i32::try_from(s.div_euclid(n)).unwrap_or(if s < 0 { i32::MIN } else { i32::MAX });
    ((chunk(sx), chunk(sz)), (sx.rem_euclid(n), sz.rem_euclid(n)))
}

/// The cells of square (i, j) of a chunk, by their index in the chunk, row by row.
fn square_cells(i: i64, j: i64) -> impl Iterator<Item = u32> {
    let side = (CELLS / SMALL) as i64;
    (0..side * side).map(move |n| cell(i * side + n % side, j * side + n / side) as u32)
}

fn square(i: i64, j: i64) -> usize {
    j as usize * SMALL + i as usize
}

fn corner(i: i64, j: i64) -> usize {
    j as usize * CORNERS + i as usize
}

fn cell(i: i64, j: i64) -> usize {
    j as usize * CELLS + i as usize
}

/// A chunk file's coordinates and extension: `-1_2.heights` gives ((-1, 2), "heights").
pub fn chunk_name(file: &str) -> Option<((i32, i32), &str)> {
    let (stem, ext) = file.split_once('.')?;
    Some((chunk_coords(stem)?, ext))
}

/// A chunk's coordinates from its name: `-1_2` gives (-1, 2).
pub fn chunk_coords(stem: &str) -> Option<(i32, i32)> {
    let (x, z) = stem.split_once('_')?;
    let number = |s: &str| {
        let digits = s.strip_prefix('-').unwrap_or(s);
        // One way to write each: no + sign, no leading zeros, no -0.
        let plain = !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && (digits == "0" || !digits.starts_with('0'))
            && s != "-0";
        if plain { s.parse::<i32>().ok() } else { None }
    };
    Some((number(x)?, number(z)?))
}

/// A Land: its key (its folder's name), settings, records, ground, placements and cave networks.
#[derive(Debug, Clone, PartialEq)]
pub struct Land {
    pub key: String,
    pub settings: Map<String, Value>,
    pub records: Records,
    pub ground: Ground,
    pub placements: Placements,
    pub caves: Caves,
}

impl Land {
    pub fn new(key: &str) -> Result<Self, Error> {
        if !is_word(key) {
            return Err(Error::Name(key.to_string()));
        }
        Ok(Land {
            key: key.to_string(),
            settings: Map::new(),
            records: Records::default(),
            ground: Ground::default(),
            placements: Placements::default(),
            caves: Caves::default(),
        })
    }

    /// Land `key` of the package in `folder`.
    pub fn read(folder: &Folder, key: &str) -> Result<Self, Error> {
        let mut land = Land::read_records(folder, key)?;
        let dir = format!("lands/{key}");
        land.ground = Ground::read(folder, &format!("{dir}/ground"))?;
        land.placements = Placements::read(folder, &format!("{dir}/placements"))?;
        land.caves = Caves::read(folder, &format!("{dir}/caves"))?;
        Ok(land)
    }

    /// Land `key`'s cave networks, in the package in `folder`.
    pub fn read_caves(folder: &Folder, key: &str) -> Result<Caves, Error> {
        Caves::read(folder, &format!("lands/{key}/caves"))
    }

    /// Land `key` of the package in `folder`, its settings and records alone, leaving its ground,
    /// placements and caves unread.
    pub fn read_records(folder: &Folder, key: &str) -> Result<Self, Error> {
        let mut land = Land::new(key)?;
        land.settings = Land::settings(folder, key)?;
        land.records = Records::read(folder, &format!("lands/{key}/records"))?;
        Ok(land)
    }

    /// Land `key`'s settings, `land.json`; empty where it hasn't any.
    pub fn settings(folder: &Folder, key: &str) -> Result<Map<String, Value>, Error> {
        let path = format!("lands/{key}/land.json");
        if let Some(contents) = folder.release_contents() {
            return Ok(contents?.land_settings(key).unwrap_or_default());
        }
        let Some(bytes) = folder.read(&path)? else {
            return Ok(Map::new());
        };
        match serde_json::from_slice(&bytes).map_err(|e| Error::Json(path.clone(), e))? {
            Value::Object(mut settings) => {
                sizes_from_players(&mut settings);
                Ok(settings)
            }
            _ => Err(Error::Invalid(path, "isn't a JSON object".to_string())),
        }
    }

    /// Writes the Land: its settings and records where they changed, and the ground's chunks and
    /// layers changed since it was read or saved.
    pub fn write(&mut self, folder: &Folder) -> Result<(), Error> {
        let dir = format!("lands/{}", self.key);
        let settings = pretty(&Value::Object(self.settings.clone()));
        if folder.read(&format!("{dir}/land.json"))?.as_deref() != Some(&settings[..]) {
            folder.write(&format!("{dir}/land.json"), &settings)?;
        }
        self.records.write(folder, &format!("{dir}/records"))?;
        self.ground.write(folder, &format!("{dir}/ground"))?;
        self.placements.write(folder, &format!("{dir}/placements"))?;
        self.caves.write(folder, &format!("{dir}/caves"))
    }
}

/// An instanced Land's `players`, as a source in format 3 gave it, read as the one size it lists:
/// `players: n` is `sizes: [n]`. The Land's settings are written with `sizes` when next saved.
pub fn sizes_from_players(settings: &mut Map<String, Value>) {
    let Some(Value::Object(instanced)) = settings.get_mut("instanced") else {
        return;
    };
    if instanced.contains_key("sizes") {
        return;
    }
    if let Some(players) = instanced.remove("players") {
        instanced.insert("sizes".into(), Value::Array(vec![players]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> (tempfile::TempDir, Folder) {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        (dir, f)
    }

    fn two_chunks() -> Ground {
        let mut g = Ground::default();
        g.insert(-1, 0, Chunk::flat(-400));
        g.insert(0, 0, Chunk::flat(40));
        g
    }

    #[test]
    fn the_lands_east_and_south_edges_have_heights_like_the_rest() {
        let mut g = Ground::default();
        g.insert(0, 0, Chunk::flat(40));
        for at in [(512, 100), (100, 512), (512, 512)] {
            assert_eq!(g.height(at.0, at.1), Some(40), "{at:?}");
            assert!(g.set_height(at.0, at.1, 8));
            assert_eq!(g.height(at.0, at.1), Some(8), "{at:?}");
        }
        for at in [(513, 100), (100, 513), (-1, 0), (512, 513), (512, -1)] {
            assert_eq!(g.height(at.0, at.1), None, "{at:?}");
        }
    }

    #[test]
    fn chunk_names() {
        assert_eq!(chunk_name("-1_2.heights"), Some(((-1, 2), "heights")));
        assert_eq!(chunk_name("0_0.paint"), Some(((0, 0), "paint")));
        for bad in [
            "1_2",
            "a_2.heights",
            "01_2.heights",
            "-0_1.heights",
            "+1_2.heights",
            "1-2.heights",
            "_2.heights",
        ] {
            assert_eq!(chunk_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_new_chunk_takes_its_neighbours_edges() {
        let g = two_chunks();
        // Chunk 0's west edge is chunk -1's east edge, so it took chunk -1's heights there.
        assert_eq!(g.height(0, 7), Some(-400));
        assert_eq!(g.height(1, 7), Some(40));
        assert_eq!(g.chunk(0, 0).unwrap().heights.get(corner(0, 7)), &-400);
        assert_eq!(g.chunk(-1, 0).unwrap().heights.get(corner(512, 7)), &-400);
        assert_eq!(g.height(-600, 0), None);
    }

    #[test]
    fn setting_an_edge_corner_sets_it_in_each_chunk() {
        let mut g = two_chunks();
        g.insert(0, -1, Chunk::flat(0));
        g.insert(-1, -1, Chunk::flat(0));
        assert!(g.set_height(0, 0, 99));
        for (cx, cz, i, j) in [(0, 0, 0, 0), (-1, 0, 512, 0), (0, -1, 0, 512), (-1, -1, 512, 512)] {
            assert_eq!(
                g.chunk(cx, cz).unwrap().heights.get(corner(i, j)),
                &99,
                "{cx},{cz}"
            );
        }
        assert!(!g.set_height(5000, 5000, 1));
        assert!(g.set_terrain(3, 4, 17));
        assert_eq!(g.terrain(3, 4), Some(17));
        assert_eq!(g.terrain(4, 4), Some(0));
        assert!(!g.set_terrain(9999, 0, 1));
    }

    #[test]
    fn reads_its_caves_alone() {
        use crate::caves::{Cave, Voxels};
        let (_dir, f) = folder();
        let mut land = Land::new("isle").unwrap();
        let voxels = Voxels::empty([0, 0, 0], [0, 0, 0], [8, 8, 8]);
        land.caves
            .insert(
                "pit",
                Cave {
                    decals: Vec::new(),
                    regions: Vec::new(),
                    voxels: voxels.clone(),
                    objects: Vec::new(),
                },
            )
            .unwrap();
        land.write(&f).unwrap();
        let caves = Land::read_caves(&f, "isle").unwrap();
        assert_eq!(caves.nets().collect::<Vec<_>>(), ["pit"]);
        assert_eq!(caves.get("pit").unwrap().voxels, voxels);
        assert_eq!(Land::read_caves(&f, "elsewhere").unwrap().nets().count(), 0);
    }

    #[test]
    fn reads_one_chunk_and_its_placements_alone() {
        let (_dir, f) = folder();
        let mut land = Land::new("isle").unwrap();
        land.ground = two_chunks();
        land.ground.change(0, 0, Layer::Water, |c| {
            c.water.set(
                3,
                Water {
                    kind: 2,
                    level: 50,
                    wet: 1,
                },
            );
        });
        land.placements
            .add(crate::Placement::new("oak", 100.0, 200.0))
            .unwrap();
        land.write(&f).unwrap();
        let chunk = Ground::read_chunk(&f, "isle", 0, 0).unwrap().unwrap();
        assert_eq!(&chunk, land.ground.chunk(0, 0).unwrap());
        assert_eq!(Ground::read_chunk(&f, "isle", 5, 5).unwrap(), None);
        let placed = crate::placements::Placements::read_chunk(&f, "isle", 0, 0).unwrap();
        assert_eq!(placed.len(), 1);
        assert!(
            crate::placements::Placements::read_chunk(&f, "isle", -1, 0)
                .unwrap()
                .is_empty()
        );
        f.write(
            "lands/isle/placements/1_0.jsonl",
            br#"{"kind":"oak","at":[1,0,1]}"#,
        )
        .unwrap();
        assert!(crate::placements::Placements::read_chunk(&f, "isle", 1, 0).is_err());
    }

    #[test]
    fn paints_squares_with_their_blend_maps() {
        let mut ground = two_chunks();
        ground.dirty.clear();
        assert_eq!(ground.paint(10, 3), Some(SquarePaint::none()));
        let mut painted = SquarePaint::none();
        painted.paint.looks[0] = 4;
        painted.blends.insert(9, [1; 16]);
        assert!(ground.set_paint(10, 3, &painted));
        assert_eq!(ground.paint(10, 3), Some(painted.clone()));
        let chunk = ground.chunk(0, 0).unwrap();
        assert_eq!(
            chunk.blends.get(&((3 * 8 + 1) * CELLS as u32 + 10 * 8 + 1)),
            Some(&[1; 16])
        );
        assert!(ground.dirty.contains(&(0, 0, Layer::Paint as u8)));
        assert!(ground.set_paint(10, 3, &SquarePaint::none()));
        assert!(
            ground.chunk(0, 0).unwrap().blends.is_empty(),
            "its blend maps went with it"
        );
        assert!(!ground.set_paint(-65, 0, &painted));
    }

    #[test]
    fn paints_seeds_by_square() {
        let mut ground = two_chunks();
        ground.dirty.clear();
        assert_eq!(ground.seed(10, 3), Some(UNPAINTED));
        assert!(ground.set_seed(10, 3, 17 * 16));
        assert_eq!(ground.seed(10, 3), Some(17 * 16));
        assert!(ground.dirty.contains(&(0, 0, Layer::Seeds as u8)));
        ground.dirty.clear();
        assert!(ground.set_seed(10, 3, 17 * 16), "the same seed again");
        assert!(!ground.changed(), "changes nothing");
        assert!(!ground.set_seed(-65, 0, 16));
        assert_eq!(ground.seed(0, 64), None);
    }

    #[test]
    fn saves_only_what_changed() {
        let (_dir, f) = folder();
        let mut land = Land::new("ithelmar").unwrap();
        land.settings
            .insert("name".to_string(), Value::String("Ithelmar".to_string()));
        land.ground = two_chunks();
        land.ground.change(0, 0, Layer::Water, |c| {
            c.water.set(
                3,
                Water {
                    kind: 2,
                    level: 50,
                    wet: 1,
                },
            );
            c.flows.insert(3, [5; 64]);
        });
        land.ground.change(0, 0, Layer::Paint, |c| {
            let mut p = Paint::none();
            p.looks[0] = 4;
            c.paint.set(0, p);
            c.blends.insert(10, [1; 16]);
        });
        land.write(&f).unwrap();
        assert!(!land.ground.changed());
        assert_eq!(f.files("lands/ithelmar/ground").unwrap().len(), 10);
        let back = Land::read(&f, "ithelmar").unwrap();
        assert_eq!(back.ground.chunks, land.ground.chunks);
        assert_eq!(back.settings, land.settings);
        // A sea chunk is a few bytes a layer.
        let sea = f.read("lands/ithelmar/ground/-1_0.heights").unwrap().unwrap();
        assert_eq!(sea.len(), grid::HEADER + 4);

        // Changing one cell rewrites only that chunk's layer.
        let path = f.root().join("lands/ithelmar/ground/-1_0.terrain");
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let mut land = back;
        land.ground.set_terrain(5, 5, 3);
        assert!(land.ground.changed());
        land.write(&f).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), old);
        assert_eq!(Land::read(&f, "ithelmar").unwrap().ground.terrain(5, 5), Some(3));

        // Taking a chunk away takes its files.
        land.ground.remove(-1, 0).unwrap();
        land.write(&f).unwrap();
        assert_eq!(f.files("lands/ithelmar/ground").unwrap().len(), 5);
    }

    #[test]
    fn layers_left_out_are_their_defaults() {
        let (_dir, f) = folder();
        let heights = grid::encode(Layer::Heights, 2, 3, &[8i32], &[]);
        f.write("lands/a/ground/2_3.heights", &heights).unwrap();
        let land = Land::read(&f, "a").unwrap();
        assert_eq!(land.ground.chunk(2, 3), Some(&Chunk::flat(8)));
        assert!(land.settings.is_empty());
    }

    #[test]
    fn bad_ground_is_refused() {
        let (_dir, f) = folder();
        let mut land = Land::new("a").unwrap();
        land.ground = two_chunks();
        land.write(&f).unwrap();
        // Edges that differ.
        let other = grid::encode(Layer::Heights, -1, 0, &[7i32], &[]);
        f.write("lands/a/ground/-1_0.heights", &other).unwrap();
        assert!(matches!(Land::read(&f, "a"), Err(Error::Invalid(..))));
        f.remove("lands/a/ground/-1_0.heights").unwrap();
        // Layers with no heights.
        assert!(matches!(Land::read(&f, "a"), Err(Error::Invalid(..))));
        f.remove("lands/a/ground/-1_0.terrain").unwrap();
        for l in ["paint", "seeds", "water"] {
            f.remove(&format!("lands/a/ground/-1_0.{l}")).unwrap();
        }
        assert!(Land::read(&f, "a").is_ok());
        // A file that's no layer, or a chunk named for another.
        f.write("lands/a/ground/0_0.roads", b"").unwrap();
        assert!(matches!(Land::read(&f, "a"), Err(Error::Name(..))));
        f.remove("lands/a/ground/0_0.roads").unwrap();
        let moved = f.read("lands/a/ground/0_0.terrain").unwrap().unwrap();
        f.write("lands/a/ground/0_1.terrain", &moved).unwrap();
        f.write(
            "lands/a/ground/0_1.heights",
            &grid::encode(Layer::Heights, 0, 1, &[40i32], &[]),
        )
        .unwrap();
        assert!(matches!(Land::read(&f, "a"), Err(Error::Invalid(..))));
        f.write("lands/a/land.json", b"[]").unwrap();
        assert!(Land::new("A").is_err());
    }

    #[test]
    fn an_instanced_land_s_players_reads_as_its_one_size() {
        let (_dir, f) = folder();
        let old = br#"{"name": "Fen", "instanced": {"levels": [1, 2], "players": 3}}"#;
        f.write("lands/fen/land.json", old).unwrap();
        let settings = Land::settings(&f, "fen").unwrap();
        assert_eq!(
            settings["instanced"],
            serde_json::json!({"levels": [1, 2], "sizes": [3]})
        );
        let both = br#"{"instanced": {"sizes": [1, 5], "players": 3}}"#;
        f.write("lands/fen/land.json", both).unwrap();
        let settings = Land::settings(&f, "fen").unwrap();
        assert_eq!(
            settings["instanced"]["sizes"],
            serde_json::json!([1, 5]),
            "sizes say"
        );
    }
}
