//! The images objects and slabs wear, painted pixel by pixel. Each pixel is an ink, a palette place
//! of whatever wears it or a grey, at one of four opacities, or it's clear.
use serde_json::{Value, json};
use wanderdelve_render::objects::images::ink_color;

use crate::catalog_definitions::Fields;
pub use crate::catalog_definitions::PALETTE_INKS;

/// The grey inks, white to black.
pub const GREY_INKS: &str = "01234567";
/// How many pixels a decal is on a side, and the sizes a tiled image comes in.
pub const DECAL_PX: usize = 32;
pub const TILED_PX: [usize; 2] = [32, 64];
/// The kinds of image: laid on one face, or repeated over a piece.
pub const KINDS: [&str; 2] = ["decal", "tiled"];

/// A pixel's ink, `a` to `z` or `0` to `7`, and its opacity in quarters, 1 to 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pixel {
    pub ink: u8,
    pub opacity: u8,
}

/// An image's pixels, as many across as down, top row first. None is clear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    size: usize,
    all: Vec<Option<Pixel>>,
}

/// One pixel from its two characters, or None where they aren't one's.
fn read(two: &[u8]) -> Option<Option<Pixel>> {
    match two {
        b".." => Some(None),
        &[ink, quarters @ b'1'..=b'4']
            if PALETTE_INKS.as_bytes().contains(&ink) || GREY_INKS.as_bytes().contains(&ink) =>
        {
            Some(Some(Pixel {
                ink,
                opacity: quarters - b'0',
            }))
        }
        _ => None,
    }
}

impl Pixels {
    /// A clear one, `size` pixels on a side.
    pub fn clear(size: usize) -> Self {
        Self {
            size,
            all: vec![None; size * size],
        }
    }

    /// An image's, from its `rows`; None where they aren't a square of pixels.
    pub fn of(image: &Value) -> Option<Self> {
        let rows = image["rows"].as_array()?;
        let mut all = Vec::with_capacity(rows.len() * rows.len());
        for row in rows {
            let row = row.as_str()?.as_bytes();
            if row.len() != rows.len() * 2 {
                return None;
            }
            for two in row.chunks(2) {
                all.push(read(two)?);
            }
        }
        Some(Self {
            size: rows.len(),
            all,
        })
    }

    /// As an image's `rows`.
    pub fn rows(&self) -> Value {
        let two = |p: &Option<Pixel>| match p {
            Some(p) => format!("{}{}", char::from(p.ink), p.opacity),
            None => "..".to_owned(),
        };
        let rows = self.all.chunks(self.size.max(1));
        rows.map(|row| json!(row.iter().map(two).collect::<String>()))
            .collect()
    }

    /// How many pixels it is on a side.
    pub fn size(&self) -> usize {
        self.size
    }

    pub fn get(&self, [x, y]: [usize; 2]) -> Option<Pixel> {
        self.all[y * self.size + x]
    }

    /// Paints a straight line of pixels `from` one `to` another, what's off the image left out.
    pub fn line(&mut self, from: [i32; 2], to: [i32; 2], pixel: Option<Pixel>) {
        let by = [to[0] - from[0], to[1] - from[1]];
        let steps = by[0].abs().max(by[1].abs());
        for step in 0..=steps {
            let along = |k: usize| {
                let part = f64::from(by[k]) * f64::from(step) / f64::from(steps.max(1));
                usize::try_from(from[k] + part.round() as i32).ok()
            };
            if let (Some(x), Some(y)) = (along(0), along(1))
                && x < self.size
                && y < self.size
            {
                self.all[y * self.size + x] = pixel;
            }
        }
    }

    /// Paints the run of pixels the same as the one at `at`, side to side, that it's in.
    pub fn fill(&mut self, at: [usize; 2], pixel: Option<Pixel>) {
        let was = self.get(at);
        if was == pixel {
            return;
        }
        let mut next = vec![at];
        while let Some([x, y]) = next.pop() {
            if x >= self.size || y >= self.size || self.get([x, y]) != was {
                continue;
            }
            self.all[y * self.size + x] = pixel;
            next.extend([[x + 1, y], [x, y + 1]]);
            next.extend(x.checked_sub(1).map(|x| [x, y]));
            next.extend(y.checked_sub(1).map(|y| [x, y]));
        }
    }

    /// It at another size, each pixel doubled or every other one kept.
    pub fn resized(&self, size: usize) -> Self {
        let from = |k: usize| k * self.size / size;
        let spots = (0..size).flat_map(|y| (0..size).map(move |x| [x, y]));
        Self {
            size,
            all: spots.map(|[x, y]| self.get([from(x), from(y)])).collect(),
        }
    }

    /// A picture's pixels, `size` on a side as RGBA, each in the nearest ink at the nearest opacity:
    /// one of the palette `colors` or a grey, or clear where it's mostly see-through.
    pub fn from_rgba(size: usize, rgba: &[u8], colors: &[&str]) -> Self {
        let palette = PALETTE_INKS.bytes().take(colors.len());
        let inks: Vec<(u8, [u8; 3])> = palette
            .chain(GREY_INKS.bytes())
            .map(|ink| (ink, ink_color(ink, colors)))
            .collect();
        let nearest = |p: &[u8; 4]| {
            let opacity = (f64::from(p[3]) / 255. * 4.).round() as u8;
            let far = |rgb: &[u8; 3]| -> i32 {
                let apart = rgb.iter().zip(p).map(|(a, b)| i32::from(*a) - i32::from(*b));
                apart.map(|d| d * d).sum()
            };
            let (ink, _) = inks.iter().min_by_key(|(_, rgb)| far(rgb))?;
            (opacity > 0).then_some(Pixel { ink: *ink, opacity })
        };
        let mut all: Vec<_> = rgba.as_chunks::<4>().0.iter().map(nearest).collect();
        all.resize(size * size, None);
        Self { size, all }
    }
}

/// The image in `v`, as it's drawn.
pub fn drawn(v: &Value) -> Option<wanderdelve_render::objects::images::Image> {
    serde_json::from_value(serde_json::json!({"kind": v["kind"], "rows": v["rows"]})).ok()
}

/// The images object `o` wears, laid on its pieces' faces or tiled over them.
pub fn worn(o: &Value) -> std::collections::BTreeSet<String> {
    let pieces = o["pieces"].as_array().into_iter().flatten();
    let images = pieces.flat_map(|p| {
        let laid = p["decals"].as_array().into_iter().flatten();
        laid.map(|d| &d["image"]).chain([&p["tile"]["image"]])
    });
    images.filter_map(|i| i.as_str().map(str::to_owned)).collect()
}

/// How many of its wearer's palette places an image of `rows` needs to stay where they are: up to
/// the last it's painted in, as its inks name them by place.
pub fn palette_held<'a>(rows: impl IntoIterator<Item = &'a str>) -> usize {
    let inks = rows.into_iter().flat_map(|row| row.bytes().step_by(2));
    inks.filter_map(|ink| PALETTE_INKS.bytes().position(|p| p == ink))
        .max()
        .map_or(0, |last| last + 1)
}

/// Checks an image's one the game can draw.
pub(crate) fn check(r: &Fields) -> Result<(), String> {
    let image = json!(r);
    let kind = image["kind"].as_str().unwrap_or_default();
    if !KINDS.contains(&kind) {
        return Err("an image is a decal or tiled".into());
    }
    let sizes: &[usize] = if kind == "tiled" { &TILED_PX } else { &[DECAL_PX] };
    match Pixels::of(&image) {
        Some(p) if sizes.contains(&p.size) => Ok(()),
        _ => {
            let sizes: Vec<_> = sizes.iter().map(usize::to_string).collect();
            let sizes = sizes.join(" or ");
            Err(format!(
                "a {kind} image is {sizes} rows of as many pixels, each an ink and its opacity"
            ))
        }
    }
}
