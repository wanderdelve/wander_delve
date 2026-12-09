//! What a slab's surface looks like (the old client's `render/slabTextures.js`): a preset's picture,
//! in its own colour or another, or a plain colour. Patterned and tiled surfaces are drawn in their
//! colour alone for now: the ground's other patterns aren't painted here yet, and tiles' images
//! come with packages.

use serde_json::Value;

use crate::slabs::pictures::{Picture, preset_index, preset_picture, rgb_of};

/// Every surface's picture is this many pixels across, so they share a texture array.
pub const SIDE: usize = 256;
/// What a surface that can't be read wears: a mid grey.
const UNREAD: [f64; 3] = [0.5, 0.5, 0.5];

/// A surface as drawing keeps it: the key it's known by and how to paint it.
#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    Preset { index: usize, color: Option<[f64; 3]> },
    Plain([f64; 3]),
}

impl Surface {
    /// Reads a slab's surface JSON.
    pub fn read(surface: &Value) -> Surface {
        match surface {
            Value::String(name) => preset_index(name).map_or(Surface::Plain(UNREAD), |index| {
                Surface::Preset { index, color: None }
            }),
            Value::Object(o) => {
                let color = o.get("color").and_then(Value::as_str).and_then(rgb_of);
                match o.get("preset").and_then(Value::as_str).and_then(preset_index) {
                    Some(index) => Surface::Preset { index, color },
                    None => Surface::Plain(color.unwrap_or(UNREAD)),
                }
            }
            _ => Surface::Plain(UNREAD),
        }
    }

    /// The key it's known by: two surfaces with one key look the same.
    pub fn key(&self) -> String {
        format!("{self:?}")
    }

    /// Its picture, SIDE pixels across, and the feet it spans.
    pub fn picture(&self) -> Picture {
        match *self {
            Surface::Preset { index, color } => widened(preset_picture(index, color)),
            Surface::Plain(rgb) => {
                let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8;
                let pixel = [byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), 255];
                Picture {
                    size: SIDE,
                    rgba: pixel.repeat(SIDE * SIDE),
                    feet: 1.0,
                }
            }
        }
    }
}

/// A picture made SIDE pixels across by repeating it, spanning as many more feet.
fn widened(p: Picture) -> Picture {
    if p.size == SIDE {
        return p;
    }
    let times = SIDE / p.size;
    let mut rgba = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        let row = &p.rgba[(y % p.size) * p.size * 4..][..p.size * 4];
        for _ in 0..times {
            rgba.extend_from_slice(row);
        }
    }
    Picture {
        size: SIDE,
        rgba,
        feet: p.feet * times as f64,
    }
}
