//! Grid chunk files: a Land's ground layers, a file a 4,096 ft chunk and layer, in uncompressed
//! little-endian binary after a 16-byte header (`.agents/package-source.md`, "Ground").
//!
//! A chunk is its layer's cells, row by row, and for paint and water what follows them (blend maps,
//! flows). One that's a single value throughout, with nothing following, is written as that value
//! once.

use crate::Error;

const MAGIC: &[u8; 4] = b"WDGR";
/// The grid files' version.
pub const VERSION: u16 = 1;
pub const HEADER: usize = 16;

/// Cells along a chunk's side: 512 cells of 8 ft.
pub const CELLS: usize = 512;
/// Corners along a chunk's side, its far edge included.
pub const CORNERS: usize = CELLS + 1;
/// 64 ft chunks along a grid chunk's side, for paint, seeds and water.
pub const SMALL: usize = CELLS / 8;
/// Paint's points along a 64 ft chunk's side, its edges included.
pub const POINTS: usize = 9;
/// Spots along a cell's blend map's side.
pub const SPOTS: usize = 4;
/// The most blend maps or flows a chunk may have.
const MOST_EXTRAS: usize = CELLS * CELLS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Heights = 1,
    Terrain = 2,
    Paint = 3,
    Seeds = 4,
    Water = 5,
    Voxels = 6,
}

impl Layer {
    /// Its files' extension.
    pub fn ext(self) -> &'static str {
        match self {
            Layer::Heights => "heights",
            Layer::Terrain => "terrain",
            Layer::Paint => "paint",
            Layer::Seeds => "seeds",
            Layer::Water => "water",
            Layer::Voxels => "voxels",
        }
    }

    fn from_byte(b: u8) -> Option<Self> {
        [
            Layer::Heights,
            Layer::Terrain,
            Layer::Paint,
            Layer::Seeds,
            Layer::Water,
            Layer::Voxels,
        ]
        .into_iter()
        .find(|l| *l as u8 == b)
    }
}

/// A grid file's header: `layer`, form (0 every value, 1 one value throughout), and its chunk.
pub fn header(layer: Layer, one: bool, cx: i32, cz: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.push(layer as u8);
    out.push(u8::from(one));
    out.extend_from_slice(&cx.to_le_bytes());
    out.extend_from_slice(&cz.to_le_bytes());
    out
}

/// Checks a grid file's header is `layer`'s for chunk (cx, cz), giving whether it's one value
/// throughout and the body after it. `name` is for errors.
pub fn read_header<'a>(
    bytes: &'a [u8],
    name: &str,
    layer: Layer,
    cx: i32,
    cz: i32,
) -> Result<(bool, &'a [u8]), Error> {
    let bad = |why: &str| Error::Invalid(name.to_string(), why.to_string());
    if bytes.len() < HEADER || &bytes[0..4] != MAGIC {
        return Err(bad("isn't a grid file"));
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version > VERSION {
        return Err(bad(&format!(
            "is grid version {version}, newer than this app's {VERSION}"
        )));
    }
    if version == 0 {
        return Err(bad("is grid version 0"));
    }
    if Layer::from_byte(bytes[6]) != Some(layer) {
        return Err(bad(&format!("isn't a {} file", layer.ext())));
    }
    let one = match bytes[7] {
        0 => false,
        1 => true,
        _ => return Err(bad("has a form that's neither 0 nor 1")),
    };
    let at = (i32_at(bytes, 8), i32_at(bytes, 12));
    if at != (cx, cz) {
        return Err(bad(&format!("is chunk {}_{}'s", at.0, at.1)));
    }
    Ok((one, &bytes[HEADER..]))
}

/// A cell of a grid: a fixed number of bytes.
pub trait Cell: Sized + Clone + PartialEq {
    const SIZE: usize;
    fn put(&self, out: &mut Vec<u8>);
    /// Reads one from exactly SIZE bytes, or says why it can't be.
    fn take(bytes: &[u8]) -> Result<Self, String>;
}

impl Cell for i32 {
    const SIZE: usize = 4;
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }
    fn take(b: &[u8]) -> Result<Self, String> {
        Ok(i32_at(b, 0))
    }
}

impl Cell for u16 {
    const SIZE: usize = 2;
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }
    fn take(b: &[u8]) -> Result<Self, String> {
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
}

/// Writes a chunk: its cells, then `extra` (blend maps, flows), as one value throughout where it
/// can be.
pub fn encode<T: Cell>(layer: Layer, cx: i32, cz: i32, cells: &[T], extra: &[u8]) -> Vec<u8> {
    let one = extra.is_empty() && cells.windows(2).all(|w| w[0] == w[1]);
    let mut out = header(layer, one, cx, cz);
    if one {
        cells[0].put(&mut out);
    } else {
        out.reserve(cells.len() * T::SIZE + extra.len());
        for c in cells {
            c.put(&mut out);
        }
        out.extend_from_slice(extra);
    }
    out
}

/// Reads a chunk of `count` cells, giving them and what follows them.
pub fn decode<'a, T: Cell>(
    bytes: &'a [u8],
    name: &str,
    layer: Layer,
    (cx, cz): (i32, i32),
    count: usize,
) -> Result<(Vec<T>, &'a [u8]), Error> {
    let (one, body) = read_header(bytes, name, layer, cx, cz)?;
    let bad = |why: String| Error::Invalid(name.to_string(), why);
    if one {
        if body.len() != T::SIZE {
            return Err(bad(format!(
                "holds {} bytes for its one value, not {}",
                body.len(),
                T::SIZE
            )));
        }
        let cell = T::take(body).map_err(bad)?;
        return Ok((vec![cell; count], &[]));
    }
    let size = count * T::SIZE;
    if body.len() < size {
        return Err(bad(format!(
            "holds {} bytes, short of its {count} cells",
            body.len()
        )));
    }
    let cells = body[..size]
        .chunks_exact(T::SIZE)
        .map(T::take)
        .collect::<Result<Vec<T>, String>>()
        .map_err(bad)?;
    Ok((cells, &body[size..]))
}

/// Reads a chunk of `count` cells with nothing following them.
pub fn decode_all<T: Cell>(
    bytes: &[u8],
    name: &str,
    layer: Layer,
    at: (i32, i32),
    count: usize,
) -> Result<Vec<T>, Error> {
    let (cells, extra) = decode(bytes, name, layer, at, count)?;
    if !extra.is_empty() {
        return Err(Error::Invalid(
            name.to_string(),
            format!("holds {} bytes past its cells", extra.len()),
        ));
    }
    Ok(cells)
}

/// How a 64 ft chunk is painted: up to 4 looks, the base first, and for each over the base its
/// patches and its points' weights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paint {
    /// Look ids, 0-4095; `NONE` for none, and only after the looks it has.
    pub looks: [u16; 4],
    /// Each look over the base, its patches in 63rds, 0 for none.
    pub patches: [u8; 3],
    /// Each look over the base, its 9 x 9 points' weights, 0-15, row by row.
    pub weights: [[u8; POINTS * POINTS]; 3],
}

impl Paint {
    pub const NONE: u16 = 0xFFFF;

    /// Not painted.
    pub fn none() -> Self {
        Paint {
            looks: [Self::NONE; 4],
            patches: [0; 3],
            weights: [[0; POINTS * POINTS]; 3],
        }
    }
}

impl Cell for Paint {
    const SIZE: usize = 8 + 3 + 3 * POINTS * POINTS;
    fn put(&self, out: &mut Vec<u8>) {
        for l in self.looks {
            out.extend_from_slice(&l.to_le_bytes());
        }
        out.extend_from_slice(&self.patches);
        for w in &self.weights {
            out.extend_from_slice(w);
        }
    }
    fn take(b: &[u8]) -> Result<Self, String> {
        let mut p = Paint::none();
        for (i, l) in p.looks.iter_mut().enumerate() {
            *l = u16::from_le_bytes([b[i * 2], b[i * 2 + 1]]);
        }
        p.patches.copy_from_slice(&b[8..11]);
        for (i, w) in p.weights.iter_mut().enumerate() {
            let at = 11 + i * POINTS * POINTS;
            w.copy_from_slice(&b[at..at + POINTS * POINTS]);
        }
        let has = p.looks.iter().take_while(|&&l| l != Self::NONE).count();
        if p.looks[has..].iter().any(|&l| l != Self::NONE) {
            return Err("a paint chunk has a look after a missing one".to_string());
        }
        if p.looks[..has].iter().any(|&l| l > 4095) {
            return Err("a paint chunk has a look id over 4095".to_string());
        }
        for over in 0..3 {
            let used = over + 1 < has;
            if p.patches[over] > 63 || (!used && p.patches[over] != 0) {
                return Err("a paint chunk's patches are over 63, or on a look it hasn't got".to_string());
            }
            if p.weights[over].iter().any(|&w| w > 15 || (!used && w != 0)) {
                return Err("a paint chunk's weights are over 15, or on a look it hasn't got".to_string());
            }
        }
        Ok(p)
    }
}

/// A cell's blend map: its 4 x 4 spots, each the first look's weight over the base plus 16 times the
/// second's plus 256 times the third's.
pub type Blend = [u16; SPOTS * SPOTS];

/// A 64 ft chunk's water: its type (0 none, 1 sea, 2 lake, 3 pond, 4 swamp, 5 river), level in
/// quarter feet, and which of its 8 x 8 cells are wet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Water {
    pub kind: u8,
    pub level: i32,
    pub wet: u64,
}

impl Water {
    pub const KINDS: u8 = 5;
}

impl Cell for Water {
    const SIZE: usize = 16;
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[self.kind, 0, 0, 0]);
        out.extend_from_slice(&self.level.to_le_bytes());
        out.extend_from_slice(&self.wet.to_le_bytes());
    }
    fn take(b: &[u8]) -> Result<Self, String> {
        let w = Water {
            kind: b[0],
            level: i32_at(b, 4),
            wet: u64::from_le_bytes(b[8..16].try_into().expect("8 bytes")),
        };
        if w.kind > Self::KINDS || b[1..4] != [0, 0, 0] {
            return Err(format!("a water chunk has type {}", w.kind));
        }
        if w.kind == 0 && (w.level != 0 || w.wet != 0) {
            return Err("a water chunk with no water has a level or wet cells".to_string());
        }
        Ok(w)
    }
}

/// A 64 ft chunk's flows: its 64 cells', row by row, each its way (64 steps round from east toward
/// south) times 64 plus its speed in quarter feet a second.
pub type Flows = [u16; 64];

/// Writes what follows the cells: a count, then each entry's index and its values, in order of
/// index.
pub fn put_extras<const N: usize>(entries: &[(u32, [u16; N])]) -> Vec<u8> {
    if entries.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(4 + entries.len() * (4 + N * 2));
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (index, values) in entries {
        out.extend_from_slice(&index.to_le_bytes());
        for v in values {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

/// Reads what follows the cells, each entry's index under `indexes` and its values each at most
/// `most`. Nothing at all is no entries.
pub fn take_extras<const N: usize>(
    bytes: &[u8],
    name: &str,
    indexes: usize,
    most: u16,
) -> Result<Vec<(u32, [u16; N])>, Error> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let bad = |why: &str| Error::Invalid(name.to_string(), why.to_string());
    if bytes.len() < 4 {
        return Err(bad("ends partway through a count"));
    }
    let count = u32::from_le_bytes(bytes[0..4].try_into().expect("4 bytes")) as usize;
    let each = 4 + N * 2;
    if count > MOST_EXTRAS.min(indexes) || bytes.len() != 4 + count * each {
        return Err(bad("holds the wrong number of bytes for what follows its cells"));
    }
    let mut out: Vec<(u32, [u16; N])> = Vec::with_capacity(count);
    for e in bytes[4..].chunks_exact(each) {
        let index = u32::from_le_bytes(e[0..4].try_into().expect("4 bytes"));
        if index as usize >= indexes || out.last().is_some_and(|(last, _)| *last >= index) {
            return Err(bad("has an entry out of order or out of the chunk"));
        }
        let mut values = [0u16; N];
        for (i, v) in values.iter_mut().enumerate() {
            *v = u16::from_le_bytes([e[4 + i * 2], e[5 + i * 2]]);
            if *v > most {
                return Err(bad("has a value too big"));
            }
        }
        out.push((index, values));
    }
    Ok(out)
}

/// The largest blend map spot: 15 for each of three looks.
pub const MOST_BLEND: u16 = 0xFFF;
/// The largest flow: way 63, speed 63.
pub const MOST_FLOW: u16 = 63 * 64 + 63;

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_round_trip() {
        let cells: Vec<i32> = (0..CORNERS * CORNERS).map(|i| i as i32 - 1000).collect();
        let bytes = encode(Layer::Heights, -1, 2, &cells, &[]);
        assert_eq!(bytes.len(), HEADER + cells.len() * 4);
        assert_eq!(&bytes[..4], b"WDGR");
        let (back, extra) = decode::<i32>(&bytes, "x", Layer::Heights, (-1, 2), cells.len()).unwrap();
        assert_eq!(back, cells);
        assert!(extra.is_empty());
    }

    #[test]
    fn one_value_throughout_is_kept_once() {
        let sea = vec![-400i32; CORNERS * CORNERS];
        let bytes = encode(Layer::Heights, 0, 0, &sea, &[]);
        assert_eq!(bytes.len(), HEADER + 4);
        assert_eq!(
            decode::<i32>(&bytes, "x", Layer::Heights, (0, 0), sea.len())
                .unwrap()
                .0,
            sea
        );
        // What follows the cells keeps them all.
        let flows = put_extras(&[(3, [5u16; 64])]);
        let still = vec![Water::default(); SMALL * SMALL];
        let bytes = encode(Layer::Water, 0, 0, &still, &flows);
        assert_eq!(bytes.len(), HEADER + still.len() * 16 + flows.len());
    }

    #[test]
    fn headers_have_to_match() {
        let bytes = encode(Layer::Terrain, 1, 1, &[7u16; 4], &[]);
        let read = |bytes: &[u8], layer, at| decode_all::<u16>(bytes, "x", layer, at, 4);
        assert!(read(&bytes, Layer::Terrain, (1, 1)).is_ok());
        assert!(read(&bytes, Layer::Seeds, (1, 1)).is_err());
        assert!(read(&bytes, Layer::Terrain, (1, 2)).is_err());
        assert!(read(&bytes[..10], Layer::Terrain, (1, 1)).is_err());
        let mut newer = bytes.clone();
        newer[4] = 2;
        assert!(read(&newer, Layer::Terrain, (1, 1)).is_err());
        let mut form = bytes.clone();
        form[7] = 2;
        assert!(read(&form, Layer::Terrain, (1, 1)).is_err());
        let mut magic = bytes.clone();
        magic[0] = b'X';
        assert!(read(&magic, Layer::Terrain, (1, 1)).is_err());
        let mut long = bytes;
        long.push(0);
        assert!(read(&long, Layer::Terrain, (1, 1)).is_err());
        let short = encode(Layer::Terrain, 0, 0, &[1u16, 2], &[]);
        assert!(decode_all::<u16>(&short, "x", Layer::Terrain, (0, 0), 4).is_err());
    }

    #[test]
    fn paint_round_trips_and_is_checked() {
        let mut p = Paint::none();
        p.looks = [3, 9, Paint::NONE, Paint::NONE];
        p.patches[0] = 20;
        p.weights[0][40] = 15;
        let mut cells = vec![Paint::none(); SMALL * SMALL];
        cells[5] = p.clone();
        let maps = put_extras(&[(7, [0x123u16; 16]), (900, [1u16; 16])]);
        let bytes = encode(Layer::Paint, 0, 0, &cells, &maps);
        let (back, extra) = decode::<Paint>(&bytes, "x", Layer::Paint, (0, 0), cells.len()).unwrap();
        assert_eq!(back, cells);
        let maps: Vec<(u32, Blend)> = take_extras(extra, "x", CELLS * CELLS, MOST_BLEND).unwrap();
        assert_eq!(maps, vec![(7, [0x123; 16]), (900, [1; 16])]);
        for broken in [
            Paint {
                looks: [3, Paint::NONE, 4, Paint::NONE],
                ..p.clone()
            },
            Paint {
                looks: [5000, Paint::NONE, Paint::NONE, Paint::NONE],
                ..Paint::none()
            },
            Paint {
                patches: [0, 1, 0],
                ..p.clone()
            },
            Paint {
                patches: [64, 0, 0],
                ..p.clone()
            },
            Paint {
                weights: [[16; 81], [0; 81], [0; 81]],
                ..p.clone()
            },
            Paint {
                weights: [[0; 81], [1; 81], [0; 81]],
                ..p.clone()
            },
        ] {
            let bytes = encode(Layer::Paint, 0, 0, std::slice::from_ref(&broken), &[]);
            assert!(
                decode::<Paint>(&bytes, "x", Layer::Paint, (0, 0), 1).is_err(),
                "{broken:?}"
            );
        }
    }

    #[test]
    fn water_round_trips_and_is_checked() {
        let lake = Water {
            kind: 2,
            level: 60,
            wet: 0xF0F0,
        };
        let cells = vec![lake, Water::default()];
        let flows = put_extras(&[(0, [64 * 3 + 8u16; 64])]);
        let bytes = encode(Layer::Water, 0, 0, &cells, &flows);
        let (back, extra) = decode::<Water>(&bytes, "x", Layer::Water, (0, 0), 2).unwrap();
        assert_eq!(back, cells);
        let flows: Vec<(u32, Flows)> = take_extras(extra, "x", 2, MOST_FLOW).unwrap();
        assert_eq!(flows[0].1[0], 200);
        for broken in [
            Water { kind: 6, ..lake },
            Water {
                kind: 0,
                level: 1,
                wet: 0,
            },
        ] {
            let bytes = encode(Layer::Water, 0, 0, &[broken], &[]);
            assert!(decode::<Water>(&bytes, "x", Layer::Water, (0, 0), 1).is_err());
        }
    }

    #[test]
    fn extras_are_checked() {
        let good = put_extras(&[(1, [1u16; 2]), (2, [2u16; 2])]);
        assert_eq!(take_extras::<2>(&good, "x", 3, 5).unwrap().len(), 2);
        assert!(
            take_extras::<2>(&good, "x", 2, 5).is_err(),
            "an index out of the chunk"
        );
        assert!(take_extras::<2>(&good, "x", 3, 1).is_err(), "a value too big");
        assert!(
            take_extras::<2>(&good[..good.len() - 1], "x", 3, 5).is_err(),
            "cut short"
        );
        assert!(take_extras::<2>(&good[..2], "x", 3, 5).is_err(), "a short count");
        let backwards = put_extras(&[(2, [1u16; 2]), (1, [2u16; 2])]);
        assert!(take_extras::<2>(&backwards, "x", 3, 5).is_err(), "out of order");
        let twice = put_extras(&[(1, [1u16; 2]), (1, [2u16; 2])]);
        assert!(
            take_extras::<2>(&twice, "x", 3, 5).is_err(),
            "the same index twice"
        );
        assert!(take_extras::<2>(&[], "x", 3, 5).unwrap().is_empty());
    }
}
