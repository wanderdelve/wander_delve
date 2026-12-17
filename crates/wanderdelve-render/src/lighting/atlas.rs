//! The light on slab faces, as the shaders take it: each lit face's grid of spots packed in rows
//! into an atlas, as the old client's `lighting/lighting.js` does (buildAtlas), two images of four
//! channels' amounts each, and a table from each face's key to where its grid is. A slab's
//! vertices carry their face's key and their spot on it, so meshes are made once, whatever lights
//! come and go. Texel (0, 0) stays black.

use super::channels::CHANNELS;
use super::ground::byte;

/// The atlas's texels a side.
pub const ATLAS_TEXELS: usize = 512;
/// The table's entries; a power of two. A town's 300 lights light some 20,000 faces, and keys
/// stop finding places well before it's full.
pub const TABLE: usize = 65536;
/// How far past its own place a key is looked for, at most.
pub const PROBES: usize = 32;

/// A face's key: from its slab's plate, the slab's place among the plate's, and the face's id.
/// Never 0, which marks a vertex with no face.
pub fn face_key(plate: (i64, i64), index: usize, id: i32) -> u32 {
    let mut h = (plate.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for v in [plate.1 as u64, index as u64, id as i64 as u64] {
        h = (h ^ v).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 31;
    }
    let key = (h ^ (h >> 32)) as u32;
    key.max(1)
}

/// A placed structure's face's key: from its placement's id and the face's number in its
/// structure. Never 0.
pub fn structure_face_key(placement: &str, id: i32) -> u32 {
    // FNV-1a over the id, then mixed with the face's number.
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for b in placement.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3);
    }
    h = (h ^ id as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 31;
    // Kept apart from slabs' keys by their top bit.
    (((h ^ (h >> 32)) as u32) | 0x8000_0000).max(1)
}

/// A lit face's light: its key, its spots nu by nv, and each spot's eight channels' amounts.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceLight {
    pub key: u32,
    pub nu: usize,
    pub nv: usize,
    pub values: Vec<[f32; CHANNELS]>,
}

/// The faces' light: two images ATLAS_TEXELS wide, `rows` tall, and the table, each entry a key
/// and where its grid starts, x in the low half and y in the high.
#[derive(Debug, Clone, PartialEq)]
pub struct Atlas {
    pub rows: usize,
    pub images: [Vec<u8>; 2],
    pub table: Vec<[u32; 2]>,
    /// The faces that didn't fit.
    pub left_out: usize,
}

impl Default for Atlas {
    fn default() -> Atlas {
        Atlas {
            rows: 1,
            images: [vec![0; ATLAS_TEXELS * 4], vec![0; ATLAS_TEXELS * 4]],
            table: vec![[0, 0]; TABLE],
            left_out: 0,
        }
    }
}

impl Atlas {
    /// Packs `faces`, tallest first, in shelves.
    pub fn pack(mut faces: Vec<FaceLight>) -> Atlas {
        faces.sort_by(|a, b| b.nv.cmp(&a.nv).then(a.key.cmp(&b.key)));
        let mut table = vec![[0u32, 0u32]; TABLE];
        let mut places = Vec::new();
        let (mut x, mut y, mut shelf) = (1, 0, 1);
        let mut left_out = 0;
        for face in &faces {
            if face.nu > ATLAS_TEXELS {
                left_out += 1;
                continue;
            }
            if x + face.nu > ATLAS_TEXELS {
                x = 0;
                y += shelf;
                shelf = 0;
            }
            if y + face.nv > ATLAS_TEXELS || !insert(&mut table, face.key, x, y) {
                left_out += 1;
                continue;
            }
            places.push((face, x, y));
            x += face.nu;
            shelf = shelf.max(face.nv);
        }
        let rows = (y + shelf).max(1);
        let mut images = [
            vec![0u8; ATLAS_TEXELS * rows * 4],
            vec![0u8; ATLAS_TEXELS * rows * 4],
        ];
        for (face, x, y) in places {
            for j in 0..face.nv {
                for i in 0..face.nu {
                    let v = &face.values[j * face.nu + i];
                    let to = ((y + j) * ATLAS_TEXELS + x + i) * 4;
                    for c in 0..CHANNELS {
                        images[c >> 2][to + (c & 3)] = byte(v[c]);
                    }
                }
            }
        }
        Atlas {
            rows,
            images,
            table,
            left_out,
        }
    }

    /// Where face `key`'s grid starts, as the shaders find it.
    pub fn find(&self, key: u32) -> Option<(usize, usize)> {
        for k in 0..PROBES {
            let [have, at] = self.table[(key as usize + k) & (TABLE - 1)];
            if have == key {
                return Some(((at & 0xFFFF) as usize, (at >> 16) as usize));
            }
            if have == 0 {
                return None;
            }
        }
        None
    }
}

/// Puts `key` at (x, y) in the table, or says it can't.
fn insert(table: &mut [[u32; 2]], key: u32, x: usize, y: usize) -> bool {
    for k in 0..PROBES {
        let slot = &mut table[(key as usize + k) & (TABLE - 1)];
        if slot[0] == 0 {
            *slot = [key, (x | y << 16) as u32];
            return true;
        }
    }
    false
}
