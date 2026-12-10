//! Plate files (.agents/formats.md, client/src/v2/plate.js): each tile's corner heights, cells'
//! biomes, water, roads, placements (placements.rs) and cave mouths. Cuts and how water runs (`v` lines) aren't
//! read: nothing here needs them.

use std::collections::{HashMap, HashSet};
use std::io::Read;

use crate::biomes::BIOME_TERRAINS;
use crate::digits::{DIGIT_CHARS, digits_to_bytes, read_digits};
use crate::mouths::{Mouth, cut, holes, read_mouth_line};
pub use crate::placements::Placement;
use crate::placements::{read_kinds, read_placements};
use crate::{Error, Result, bail};

pub const CELL_FT: f64 = 8.0;
pub const TILE_CELLS: usize = 64;
pub const CELL_CORNERS: usize = TILE_CELLS + 1;
pub const CHUNK_CELLS: usize = 8;
const TILE_CHUNKS: usize = TILE_CELLS / CHUNK_CELLS;
pub const TILE_FT: f64 = TILE_CELLS as f64 * CELL_FT; // 512
pub const PLATE_TILES: i64 = 8;
pub const PLATE_FT: f64 = TILE_FT * PLATE_TILES as f64; // 4,096

pub const PLATE_VERSION: i64 = 14;
pub const LEVEL_OFFSET: i64 = 32768;
const NEAR_DELTA: i64 = 31;
const WET_DIGITS: usize = 11; // a water line's wet cells, 6 a digit

/// One tile of a plate.
#[derive(Debug, Default)]
pub struct Tile {
    /// CELL_CORNERS × CELL_CORNERS corners, row by row, feet.
    pub heights: Vec<f32>,
    /// TILE_CELLS × TILE_CELLS cells' terrains, as their codes: the biome's number times
    /// BIOME_TERRAINS plus its sub-biome.
    pub biome: Vec<u16>,
    /// The water's surface over each cell, NaN where it's dry; None for no water.
    pub level: Option<Vec<f32>>,
    /// Each cell's water type, an index into WATER_TYPES.
    pub kind: Vec<u8>,
    /// How each cell's water runs, (x, z) ft/s, two to a cell; None where all of it's still.
    pub flow: Option<Vec<f32>>,
    /// Each cell's road kind, 0 for none; None for no roads.
    pub road: Option<Vec<u8>>,
    /// The cave mouths reaching it.
    pub mouths: Vec<Mouth>,
    /// Its pieces inside them, (4 ft square's index)*2 + half.
    pub holes: HashSet<i64>,
    /// Its cells they reach, drawn in pieces, j*TILE_CELLS + i.
    pub cut: HashSet<i64>,
    /// The heights their points put pieces' corners at, by 4 ft point, (TILE_PIECES+1) a side.
    pub rim: HashMap<i64, f64>,
    /// The trees and objects placed in it.
    pub placed: Vec<Placement>,
    /// Its paint, None for none.
    pub paint: Option<TilePaint>,
}

/// A tile's paint: a plate's lines, kept as they are since only drawing reads them
/// (Paint::read), or a package's, read.
#[derive(Clone, Debug)]
pub enum TilePaint {
    Lines(PaintLines),
    Read(crate::paint::Paint),
}

/// A tile's paint as its plate keeps it: its `g` line, then its `p` and `m` lines.
#[derive(Clone, Debug, Default)]
pub struct PaintLines {
    pub palette: String,
    pub chunks: Vec<String>,
    pub maps: Vec<String>,
}

impl Tile {
    /// The height at cell corner (i, j).
    pub fn corner(&self, i: usize, j: usize) -> f64 {
        self.heights[j * CELL_CORNERS + i] as f64
    }
}

/// Reads a plate file's tiles, by their index in the plate.
pub fn read_plate(data: &[u8], px: i64, pz: i64) -> Result<HashMap<usize, Tile>> {
    let Ok(text) = std::str::from_utf8(data) else {
        bail!("not a plate file");
    };
    let mut lines = text.split('\n');
    let head: Vec<&str> = lines.next().unwrap_or("").split_whitespace().collect();
    if head.len() != 4 || head[0] != "plate" {
        bail!("not a plate file");
    }
    if head[1].parse::<i64>().ok() != Some(PLATE_VERSION) {
        bail!("plate version {}, not {PLATE_VERSION}", head[1]);
    }
    let rest: Vec<&str> = lines.collect();
    let kinds = rest
        .iter()
        .find(|l| l.starts_with("k "))
        .map(|l| read_kinds(l))
        .unwrap_or_default();
    let mut tiles = HashMap::new();
    let mut index: Option<usize> = None;
    let mut own: Vec<&str> = Vec::new();
    let finish = |index: Option<usize>, own: &[&str], tiles: &mut HashMap<usize, Tile>| -> Result<()> {
        let Some(index) = index else { return Ok(()) };
        let tx = px * PLATE_TILES + (index as i64) % PLATE_TILES;
        let tz = pz * PLATE_TILES + (index as i64) / PLATE_TILES;
        let t = read_tile(own, tx, tz, &kinds).map_err(|e| e.context(format!("tile {index}")))?;
        tiles.insert(index, t);
        Ok(())
    };
    for line in rest {
        if let Some(n) = line.strip_prefix("tile ") {
            finish(index, &own, &mut tiles)?;
            match n.parse::<usize>() {
                Ok(n) if n < (PLATE_TILES * PLATE_TILES) as usize => index = Some(n),
                _ => bail!("bad tile line {line:?}"),
            }
            own.clear();
        } else if !line.is_empty() && index.is_some() {
            own.push(line);
        }
    }
    finish(index, &own, &mut tiles)?;
    Ok(tiles)
}

/// Reads a tile's lines, (tx, tz) being where it is, its placements naming the plate's `kinds`.
fn read_tile(lines: &[&str], tx: i64, tz: i64, kinds: &[String]) -> Result<Tile> {
    let of = |tag: &str| -> Vec<&str> {
        let prefix = format!("{tag} ");
        lines.iter().copied().filter(|l| l.starts_with(&prefix)).collect()
    };
    let mut t = Tile {
        heights: read_heights(&of("h"))?,
        biome: read_biome(&of("b"))?,
        ..Default::default()
    };
    (t.level, t.kind) = read_water(&of("w"))?;
    t.flow = read_flow(&of("v"))?;
    // Roads are kept as runs as biomes are.
    if let Some(roads) = of("r").first() {
        t.road = Some(read_runs(roads.as_bytes(), 2).map_err(|e| e.context("roads"))?);
    }
    for line in of("cave") {
        t.mouths.push(read_mouth_line(line)?);
    }
    if !t.mouths.is_empty() {
        t.holes = holes(&t.mouths, tx, tz);
        (t.cut, t.rim) = cut(&t.mouths, tx, tz, &t.holes);
    }
    if let Some(palette) = of("g").first() {
        let owned = |lines: Vec<&str>| lines.into_iter().map(str::to_owned).collect();
        t.paint = Some(TilePaint::Lines(PaintLines {
            palette: (*palette).to_owned(),
            chunks: owned(of("p")),
            maps: owned(of("m")),
        }));
    }
    if let Some(placed) = of("o").first() {
        t.placed = read_placements(placed, tx as f64 * TILE_FT, tz as f64 * TILE_FT, kinds, &of("d"))?;
    }
    Ok(t)
}

/// Reads a tile's corner heights (client/src/v2/heights.js decodeTile).
fn read_heights(lines: &[&str]) -> Result<Vec<f32>> {
    let mut heights = vec![0f32; CELL_CORNERS * CELL_CORNERS];
    let Some(first) = lines.first() else {
        bail!("no heights");
    };
    if let Some(data) = first.strip_prefix("h z ") {
        let zipped = digits_to_bytes(data.as_bytes())?;
        let raw = unzstd(&zipped).map_err(|e| e.context("unzipping heights"))?;
        let Ok(raw) = String::from_utf8(raw) else {
            bail!("zipped heights aren't text");
        };
        let rows: Vec<&str> = raw.split('\n').collect();
        if rows.len() < CELL_CORNERS + 1 {
            bail!("zipped heights have {} lines", rows.len());
        }
        let lo = read_digits(rows[0].as_bytes(), 0, 3)?;
        for r in 0..CELL_CORNERS {
            let (q, _) = deltas(rows[r + 1].as_bytes(), 0, lo - LEVEL_OFFSET, CELL_CORNERS)
                .map_err(|e| e.context(format!("heights row {r}")))?;
            for (c, v) in q.into_iter().enumerate() {
                heights[r * CELL_CORNERS + c] = v as f32 / 4.0;
            }
        }
        return Ok(heights);
    }
    if *first != "h c" {
        bail!("unknown tile heights {:?}", &first[..first.len().min(8)]);
    }
    let parts = tile_parts();
    if lines.len() != parts.len() + 1 {
        bail!("{} heights lines, not {}", lines.len() - 1, parts.len());
    }
    for (n, part) in parts.iter().enumerate() {
        let q = heights_line(lines[n + 1].as_bytes(), 2, part.len())
            .map_err(|e| e.context(format!("heights line {n}")))?;
        for (i, &k) in part.iter().enumerate() {
            heights[k] = q[i] as f32 / 4.0;
        }
    }
    Ok(heights)
}

fn unzstd(zipped: &[u8]) -> Result<Vec<u8>> {
    let mut decoder =
        ruzstd::decoding::StreamingDecoder::new(zipped).map_err(|e| Error::new(e.to_string()))?;
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| Error::new(e.to_string()))?;
    Ok(out)
}

/// Reads `count` heights in quarter feet from a line at `at` (its format letter).
pub(crate) fn heights_line(text: &[u8], at: usize, count: usize) -> Result<Vec<i64>> {
    if at >= text.len() {
        bail!("empty heights line");
    }
    let lo = read_digits(text, at + 1, 3)? - LEVEL_OFFSET;
    let mut p = at + 4;
    let mut q = vec![0i64; count];
    match text[at] {
        b'f' => q.fill(lo),
        c @ (b'1' | b'2') => {
            let width = (c - b'0') as usize;
            for v in &mut q {
                *v = lo + read_digits(text, p, width)?;
                p += width;
            }
        }
        b'3' => {
            for v in &mut q {
                *v = read_digits(text, p, 3)? - LEVEL_OFFSET;
                p += 3;
            }
        }
        b'd' => return deltas(text, p, lo, count).map(|(q, _)| q),
        c => bail!("unknown heights format {:?}", c as char),
    }
    Ok(q)
}

/// Reads `count` heights in d's form from `p`: each a space and 2 digits over lo, or a digit, its
/// change from the one before plus NEAR_DELTA. Gives them and where they end.
fn deltas(text: &[u8], mut p: usize, lo: i64, count: usize) -> Result<(Vec<i64>, usize)> {
    let mut q = vec![0i64; count];
    for k in 0..count {
        if p < text.len() && text[p] == b' ' {
            q[k] = lo + read_digits(text, p + 1, 2)?;
            p += 3;
            continue;
        }
        if k == 0 {
            bail!("a row starting with a change");
        }
        q[k] = q[k - 1] + read_digits(text, p, 1)? - NEAR_DELTA;
        p += 1;
    }
    Ok((q, p))
}

/// The corner indexes of each chunk's own 8×8 corners, in chunk order, then the far edge's: row 64,
/// then column 64 down to row 63.
fn tile_parts() -> Vec<Vec<usize>> {
    let mut parts = Vec::new();
    for cj in 0..TILE_CHUNKS {
        for ci in 0..TILE_CHUNKS {
            let mut part = Vec::new();
            for j in 0..CHUNK_CELLS {
                for i in 0..CHUNK_CELLS {
                    part.push((cj * CHUNK_CELLS + j) * CELL_CORNERS + ci * CHUNK_CELLS + i);
                }
            }
            parts.push(part);
        }
    }
    let mut edge: Vec<usize> = (0..CELL_CORNERS)
        .map(|c| (CELL_CORNERS - 1) * CELL_CORNERS + c)
        .collect();
    edge.extend((0..CELL_CORNERS - 1).map(|r| r * CELL_CORNERS + CELL_CORNERS - 1));
    parts.push(edge);
    parts
}

/// Reads a tile's `b` line into its cells' terrains (client/src/v2/plate.js): a digit of how many
/// biomes the tile has, 2 digits each of their places in the biomes, then runs of each cell's
/// biome's place among the tile's times BIOME_TERRAINS plus its terrain's place in its biome's;
/// each as its terrain's code.
fn read_biome(lines: &[&str]) -> Result<Vec<u16>> {
    let Some(line) = lines.first() else {
        return Ok(vec![0; TILE_CELLS * TILE_CELLS]);
    };
    let line = line.as_bytes();
    let n = read_digits(line, 2, 1)? as usize;
    let own = (0..n)
        .map(|k| read_digits(line, 3 + 2 * k, 2).map(|v| v as usize))
        .collect::<Result<Vec<_>>>()?;
    let cells = read_runs(line, 3 + 2 * n)?;
    // A slot the tile hasn't is plains.
    Ok(cells
        .into_iter()
        .map(|c| {
            let (slot, t) = (c as usize / BIOME_TERRAINS, c as usize % BIOME_TERRAINS);
            own.get(slot).map_or(0, |b| (b * BIOME_TERRAINS + t) as u16)
        })
        .collect())
}

/// Reads a tile's cells' values from `p` in `line`: runs of 2 digits of their length less one and a
/// digit of the value.
fn read_runs(line: &[u8], mut p: usize) -> Result<Vec<u8>> {
    let mut out = vec![0u8; TILE_CELLS * TILE_CELLS];
    let mut k = 0;
    while p < line.len() {
        let run = read_digits(line, p, 2)?;
        let v = read_digits(line, p + 2, 1)? as u8;
        for _ in 0..=run {
            if k >= out.len() {
                break;
            }
            out[k] = v;
            k += 1;
        }
        p += 3;
    }
    Ok(out)
}

/// Reads a tile's `w` lines: each cell's level (NaN where it's dry) and type, or None for a tile
/// with none. Each line is a chunk's type and level, and which of its cells are wet, 6 a digit,
/// left out where all are.
#[allow(clippy::type_complexity)]
fn read_water(lines: &[&str]) -> Result<(Option<Vec<f32>>, Vec<u8>)> {
    if lines.is_empty() {
        return Ok((None, Vec::new()));
    }
    let all: Vec<String>;
    let lines: Vec<&str> = if let Some(rest) = lines[0].strip_prefix("w all ") {
        all = (0..TILE_CHUNKS * TILE_CHUNKS)
            .map(|c| {
                format!(
                    "w {}{} {rest}",
                    DIGIT_CHARS[c / 64] as char,
                    DIGIT_CHARS[c % 64] as char
                )
            })
            .collect();
        all.iter().map(String::as_str).collect()
    } else {
        lines.to_vec()
    };
    let mut level = vec![f32::NAN; TILE_CELLS * TILE_CELLS];
    let mut kind = vec![0u8; TILE_CELLS * TILE_CELLS];
    for line in lines {
        let b = line.as_bytes();
        let chunk = read_digits(b, 2, 2);
        let chunk = match chunk {
            Ok(c)
                if (c as usize) < TILE_CHUNKS * TILE_CHUNKS
                    && (b.len() == 9 || b.len() == 9 + WET_DIGITS) =>
            {
                c as usize
            }
            _ => bail!("bad water line {line:?}"),
        };
        let t = read_digits(b, 5, 1)? as u8;
        let v = read_digits(b, 6, 3)?;
        let (ci, cj) = (
            chunk % TILE_CHUNKS * CHUNK_CELLS,
            chunk / TILE_CHUNKS * CHUNK_CELLS,
        );
        for n in 0..CHUNK_CELLS * CHUNK_CELLS {
            if b.len() > 9 {
                let flags = read_digits(b, 9 + n / 6, 1)?;
                if flags & (1 << (n % 6)) == 0 {
                    continue;
                }
            }
            let k = (cj + n / CHUNK_CELLS) * TILE_CELLS + ci + n % CHUNK_CELLS;
            level[k] = (v - LEVEL_OFFSET) as f32 / 4.0;
            kind[k] = t;
        }
    }
    Ok((Some(level), kind))
}

/// How many ways round a flow's kept, and its speed's steps, ft/s (`v2/water.js`).
const FLOW_WAYS: i64 = 64;
const FLOW_STEP: f32 = 0.25;

/// The flow a code stands for, (x, z) ft/s: its way round from east toward south, and its speed
/// (`v2/water.js`'s `codeFlow`).
pub fn code_flow(code: i64) -> (f32, f32) {
    let (way, speed) = (code >> 6, (code & 63) as f32 * FLOW_STEP);
    if speed == 0.0 {
        return (0.0, 0.0);
    }
    let angle = way as f32 / FLOW_WAYS as f32 * std::f32::consts::TAU;
    (speed * angle.cos(), speed * angle.sin())
}

/// A tile's flow from its v lines: each a chunk's index in 2 digits, then 2 digits a cell in row
/// order, its flow code. None where there are none.
fn read_flow(lines: &[&str]) -> Result<Option<Vec<f32>>> {
    if lines.is_empty() {
        return Ok(None);
    }
    let mut flow = vec![0f32; TILE_CELLS * TILE_CELLS * 2];
    for line in lines {
        let b = line.as_bytes();
        let chunk = match read_digits(b, 2, 2) {
            Ok(c)
                if (c as usize) < TILE_CHUNKS * TILE_CHUNKS
                    && b.len() == 5 + 2 * CHUNK_CELLS * CHUNK_CELLS =>
            {
                c as usize
            }
            _ => bail!("bad flow line {line:?}"),
        };
        let (ci, cj) = (
            chunk % TILE_CHUNKS * CHUNK_CELLS,
            chunk / TILE_CHUNKS * CHUNK_CELLS,
        );
        for n in 0..CHUNK_CELLS * CHUNK_CELLS {
            let (x, z) = code_flow(read_digits(b, 5 + 2 * n, 2)?);
            let k = (cj + n / CHUNK_CELLS) * TILE_CELLS + ci + n % CHUNK_CELLS;
            (flow[2 * k], flow[2 * k + 1]) = (x, z);
        }
    }
    Ok(Some(flow))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(v: usize) -> char {
        DIGIT_CHARS[v] as char
    }

    #[test]
    fn reads_biomes() {
        // Each cell as its terrain's code: its biome's number times 16 plus its sub-biome.
        let (dunes, rock, glacier) = (30 * 16, 30 * 16 + 1, 21 * 16);
        let stock = crate::Biomes::stock();
        assert_eq!(stock.name(stock.place(rock)), "dunes/rock");
        assert_eq!(stock.name(stock.place(glacier)), "glacier");
        // Glacier and dunes: 1000 cells of glacier, 96 of dunes' rock, the rest dunes.
        let mut line: String = [
            'b',
            ' ',
            d(2),
            d(0),
            d(21),
            d(0),
            d(30),
            d(15),
            d(39),
            d(0),
            d(1),
            d(31),
            d(17),
        ]
        .iter()
        .collect();
        let mut left = 4096 - 1000 - 96;
        while left > 0 {
            line.extend([d(0), d(63), d(16)]);
            left -= 64;
        }
        let cells = read_biome(&[&line]).unwrap();
        assert_eq!([cells[0], cells[999]], [glacier; 2]);
        assert_eq!([cells[1000], cells[1095]], [rock; 2]);
        assert_eq!([cells[1096], cells[4095]], [dunes; 2]);
    }

    #[test]
    fn water_is_a_chunks_level_in_its_wet_cells() {
        // Chunk 1 is a lake (type 1) at 6.5 ft, wet in its first cell and its last four; chunk 2 is
        // all wet.
        let wet = format!("B{}P", "A".repeat(9));
        let q = (26 + LEVEL_OFFSET) as usize;
        let at: String = [d(q / 4096), d(q / 64 % 64), d(q % 64)].iter().collect();
        let (level, kind) = read_water(&[&format!("w AB B{at}{wet}"), &format!("w AC B{at}")]).unwrap();
        let level = level.unwrap();
        for n in 0..CHUNK_CELLS * CHUNK_CELLS {
            let k = (n / CHUNK_CELLS) * TILE_CELLS + CHUNK_CELLS + n % CHUNK_CELLS;
            let want = n == 0 || n >= 60;
            assert_eq!(!level[k].is_nan(), want, "chunk 1's cell {n}");
            if want {
                assert_eq!((level[k], kind[k]), (6.5, 1));
            }
            assert!(!level[k + CHUNK_CELLS].is_nan(), "chunk 2's cell {n} dry");
        }
        assert!(read_water(&[&format!("w AB B{at}AA")]).is_err());
    }

    #[test]
    fn flow_lines_are_read_and_paint_lines_skipped() {
        let plate = format!(
            "plate 14 0 0\ntile 0\nh c\n{}g AAAB\np AB1B\nm AA{}\nw AA EIAA\nv AA {}\n",
            "h fIAA\n".repeat(65),
            "AA".repeat(16),
            "QM".repeat(64)
        );
        let tiles = read_plate(plate.as_bytes(), 0, 0).unwrap();
        assert_eq!(tiles[&0].level.as_ref().unwrap()[0], 0.0);
        assert_eq!(tiles[&0].kind[0], 4);
        // QM: way 16 of 64, a quarter turn from east, so south, at 12 steps of a quarter foot.
        let flow = tiles[&0].flow.as_ref().unwrap();
        assert!(
            flow[0].abs() < 1e-5 && (flow[1] - 3.0).abs() < 1e-5,
            "{:?}",
            &flow[..2]
        );
        assert_eq!(flow[2 * 8], 0.0, "chunk 1's cells are still");
    }

    #[test]
    fn refuses_bad_plates() {
        for text in [
            "\x1f\u{8b} binary",
            "plate 7 0 0\n",
            "plat 8 0 0\n",
            "plate 14 0 0\ntile 0\nh q\n",
            "plate 14 0 0\ntile 0\nh c\nh fAAA\n",
            "plate 14 0 0\ntile 99\n",
        ] {
            assert!(read_plate(text.as_bytes(), 0, 0).is_err(), "read {text:?}");
        }
    }
}
