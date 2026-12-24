//! What a slab's surface looks like (the old client's `render/slabTextures.js`): a preset's picture,
//! in its own colour or another, a colour with a package's tiled image over it, as objects wear
//! one, or a plain colour. Patterned surfaces are drawn in their colour alone for now: the ground's
//! other patterns aren't painted here yet.

use std::sync::Arc;

use serde_json::Value;

use crate::objects::images::Image;
use crate::slabs::pictures::{Picture, preset_index, preset_picture, rgb_of};

/// Every surface's picture is this many pixels across, so they share a texture array.
pub const SIDE: usize = 256;
/// What a surface that can't be read wears: a mid grey.
const UNREAD: [f64; 3] = [0.5, 0.5, 0.5];

/// A surface as drawing keeps it: the key it's known by and how to paint it.
#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    Preset {
        index: usize,
        color: Option<[f64; 3]>,
    },
    /// A colour with image `image` tiled over it, a copy every `every` feet, each copy up to
    /// `jitter` lighter or darker.
    Tiled {
        color: [f64; 3],
        image: String,
        every: f64,
        jitter: f64,
    },
    Plain([f64; 3]),
}

/// How many copies of a tiled image a side of its surface's picture holds, each shaded on its own.
const COPIES: usize = 4;

impl Surface {
    /// Reads a slab's surface JSON.
    pub fn read(surface: &Value) -> Surface {
        match surface {
            Value::String(name) => preset_index(name).map_or(Surface::Plain(UNREAD), |index| {
                Surface::Preset { index, color: None }
            }),
            Value::Object(o) => {
                let color = o.get("color").and_then(Value::as_str).and_then(rgb_of);
                let tile = o.get("tile").and_then(|t| {
                    let image = t.get("image")?.as_str()?.to_string();
                    let every = t.get("every")?.as_f64().filter(|e| *e > 0.0)?;
                    let jitter = t
                        .get("jitter")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0);
                    Some((image, every, jitter))
                });
                if let (Some((image, every, jitter)), None) = (tile, o.get("preset")) {
                    return Surface::Tiled {
                        color: color.unwrap_or(UNREAD),
                        image,
                        every,
                        jitter,
                    };
                }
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

    /// Its picture, SIDE pixels across, and the feet it spans, its tiled image found in `images`
    /// by id; one they haven't got leaves it plain.
    pub fn picture(&self, images: &dyn Fn(&str) -> Option<Arc<Image>>) -> Picture {
        match self {
            Surface::Preset { index, color } => widened(preset_picture(*index, *color)),
            Surface::Tiled {
                color,
                image,
                every,
                jitter,
            } => match images(image) {
                Some(found) if found.size() > 0 => tiled(*color, &found, *every, *jitter),
                _ => plain(*color),
            },
            Surface::Plain(rgb) => plain(*rgb),
        }
    }
}

fn byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8
}

fn plain(rgb: [f64; 3]) -> Picture {
    let pixel = [byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), 255];
    Picture {
        size: SIDE,
        rgba: pixel.repeat(SIDE * SIDE),
        feet: 1.0,
    }
}

/// `color` with `image` tiled over it, COPIES a side, laid as objects lay a tiled image
/// (`drawn_overlay` in `objects.wgsl`): each copy a little lighter or darker by its jitter, and
/// where the image is clear, a faint white or black film by as much.
fn tiled(color: [f64; 3], image: &Image, every: f64, jitter: f64) -> Picture {
    let size = image.size();
    let pixels = image.rgba(&[]);
    let cell = SIDE / COPIES;
    let mut rgba = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (cx, cy) = (x / cell, y / cell);
            let shade = jitter * (copy_hash(cx, cy) - 0.5);
            let (ix, iy) = ((x % cell) * size / cell, (y % cell) * size / cell);
            let p = &pixels[(iy * size + ix) * 4..][..4];
            let a = f64::from(p[3]) / 255.0;
            let film = shade.abs() * (1.0 - a);
            let alpha = a + film;
            let lit = if shade >= 0.0 { 1.0 } else { 0.0 };
            let mut out = [0u8; 4];
            for k in 0..3 {
                let ink = f64::from(p[k]) / 255.0 * (1.0 + shade);
                let over = if alpha > 0.0 {
                    (ink * a + lit * film) / alpha
                } else {
                    1.0
                };
                out[k] = byte(color[k] * (1.0 - alpha) + color[k] * over * alpha);
            }
            out[3] = 255;
            rgba.extend_from_slice(&out);
        }
    }
    Picture {
        size: SIDE,
        rgba,
        feet: every * COPIES as f64,
    }
}

/// A copy's shade seed, 0 to 1, steady for each copy.
fn copy_hash(x: usize, y: usize) -> f64 {
    let v = ((x as f64) * 12.9898 + (y as f64) * 78.233).sin() * 43758.5453;
    v - v.floor()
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
