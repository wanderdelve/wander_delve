//! Card sets: a piece of type "cards", many flat cards each showing a cell of a sheet picture,
//! such as a tree's leaf clusters, as the old client keeps them (`world/cards.js`) and builds them
//! (`render/builtMeshes.js` cardsGeometry). Each card is drawn both ways round, its normals out
//! from the set's crown, leaning a little up, so the cards shade as one soft mass, and its corners
//! darker toward the crown's middle and underside.

use glam::DVec3;
use serde::Deserialize;

use super::build::turn_of;

/// How far toward straight up a card's normal leans, so the crown's tops catch more light.
const CARD_UP_LEAN: f64 = 0.15;
/// A card corner's shade, least and most.
const CARD_SHADE: [f64; 2] = [0.25, 1.15];
const CARD_CHARS: usize = 11;
/// The bits of a card: kind, x, y, z, yaw, pitch, roll and scale.
const FIELDS: [u32; 8] = [3, 11, 11, 11, 8, 8, 8, 6];
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A kind of card in a set: the sheet's cell it shows, counted across then down, its width and
/// height in feet, and where it hangs from, "middle" or "top".
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct CardKind {
    pub cell: usize,
    pub size: [f64; 2],
    pub pivot: String,
}

/// A card: its kind, where its pivot is, its turn in degrees (yaw, pitch, roll) and its scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Card {
    pub kind: usize,
    pub at: [f64; 3],
    pub turn: [f64; 3],
    pub scale: f64,
}

/// A number to `places` decimals, as JavaScript's Math.round leaves it.
fn round(v: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (v * k + 0.5).floor() / k
}

/// One card's characters.
fn unpack_card(text: &[u8]) -> Card {
    let digit = |c: &u8| DIGITS.iter().position(|d| d == c).unwrap_or(0) as u128;
    let mut bits = text.iter().fold(0u128, |b, c| (b << 6) | digit(c));
    let mut values = [0u32; 8];
    for i in (0..FIELDS.len()).rev() {
        values[i] = (bits & ((1 << FIELDS[i]) - 1)) as u32;
        bits >>= FIELDS[i];
    }
    let at = |v: u32| round((f64::from(v) - 1024.0) * 0.1, 1);
    let turn = |v: u32| {
        let code = if v > 128 {
            f64::from(v) - 256.0
        } else {
            f64::from(v)
        };
        round(code * 360.0 / 256.0, 4)
    };
    Card {
        kind: values[0] as usize,
        at: [at(values[1]), at(values[2]), at(values[3])],
        turn: [turn(values[4]), turn(values[5]), turn(values[6])],
        scale: 2f64.powf((f64::from(values[7]) - 32.0) / 32.0),
    }
}

/// Every card in a set's strings, in order.
pub fn unpack_cards(texts: &[String]) -> Vec<Card> {
    texts
        .iter()
        .flat_map(|t| {
            t.as_bytes()
                .as_chunks::<CARD_CHARS>()
                .0
                .iter()
                .map(|c| unpack_card(c))
        })
        .collect()
}

/// Where a cell sits on a sheet of `columns` by `rows`, as [u0, v0, u1, v1], v up from the bottom
/// as the old client's textures take it.
pub fn cell_uvs(columns: usize, rows: usize, cell: usize) -> [f64; 4] {
    let (col, row) = ((cell % columns) as f64, (cell / columns) as f64);
    let (c, r) = (columns as f64, rows as f64);
    [col / c, 1.0 - (row + 1.0) / r, (col + 1.0) / c, 1.0 - row / r]
}

/// One corner of a card set: where it is, which way it faces, where it is on the sheet (v up, as
/// the old client has it), and its shade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardCorner {
    pub at: DVec3,
    pub out: DVec3,
    pub uv: [f64; 2],
    pub shade: DVec3,
}

/// A card set's cards as triangles, three corners each, in the piece's own feet, on a sheet of
/// `grid` cells across and down, or the whole picture to a card without one.
pub fn cards_geometry(
    kinds: &[CardKind],
    crown: [f64; 3],
    texts: &[String],
    grid: Option<[usize; 2]>,
) -> Vec<CardCorner> {
    let placed = unpack_cards(texts);
    let reach = placed
        .iter()
        .map(|c| (c.at[0] - crown[0]).hypot(c.at[2] - crown[2]))
        .fold(1.0, f64::max);
    let low = placed.iter().map(|c| c.at[1]).fold(f64::INFINITY, f64::min);
    let high = placed.iter().map(|c| c.at[1]).fold(f64::NEG_INFINITY, f64::max);
    let center = DVec3::from_array(crown);
    let mut out = Vec::with_capacity(placed.len() * 12);
    for card in &placed {
        let Some(kind) = kinds.get(card.kind) else {
            continue;
        };
        let (w, h) = (kind.size[0] * card.scale, kind.size[1] * card.scale);
        let (bottom, top) = if kind.pivot == "top" {
            (-h, 0.0)
        } else {
            (-h / 2.0, h / 2.0)
        };
        let [u0, v0, u1, v1] = grid.map_or([0.0, 0.0, 1.0, 1.0], |[c, r]| cell_uvs(c, r, kind.cell));
        let q = turn_of(card.turn);
        let corners = [
            (-w / 2.0, bottom, u0, v0),
            (w / 2.0, bottom, u1, v0),
            (w / 2.0, top, u1, v1),
            (-w / 2.0, top, u0, v1),
        ]
        .map(|(x, y, u, v)| {
            let at = q * DVec3::new(x, y, 0.0) + DVec3::from_array(card.at);
            let away = (at - center).normalize_or_zero();
            let facing = (away + (DVec3::Y - away) * CARD_UP_LEAN).normalize_or_zero();
            let depth = at.distance(center) / (reach * 1.1);
            let height = (at.y - low) / (high - low).max(1.0);
            let light = (0.25 + 0.55 * depth + 0.35 * height).clamp(CARD_SHADE[0], CARD_SHADE[1]);
            CardCorner {
                at,
                out: facing,
                uv: [u, v],
                shade: DVec3::new(light, light, light * 0.95),
            }
        });
        out.extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|k| corners[k]));
    }
    out
}

/// A card's scale as its 6 bits.
fn scale_code(scale: f64) -> u128 {
    ((32.0 + 32.0 * scale.log2() + 0.5).floor()).clamp(0.0, 63.0) as u128
}

/// A card as its characters, values past what the format holds kept to its ends.
pub fn pack_card(card: &Card) -> String {
    let coord = |v: f64| (((v / 0.1 + 0.5).floor() as i64).clamp(-1024, 1023) + 1024) as u128;
    let turn = |deg: f64| (((deg / 360.0 * 256.0 + 0.5).floor() as i64).rem_euclid(256)) as u128;
    let values = [
        (card.kind as u128).min(7),
        coord(card.at[0]),
        coord(card.at[1]),
        coord(card.at[2]),
        turn(card.turn[0]),
        turn(card.turn[1]),
        turn(card.turn[2]),
        scale_code(card.scale),
    ];
    let bits = FIELDS.iter().zip(values).fold(0u128, |b, (w, v)| (b << w) | v);
    (0..CARD_CHARS)
        .rev()
        .map(|k| DIGITS[((bits >> (6 * k)) & 63) as usize] as char)
        .collect()
}
