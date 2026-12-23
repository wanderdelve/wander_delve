//! Review sheets: a collection's objects, a row each, its name over it, and across it its
//! reference picture, how it looked before, and how it looks now at midday and at sunset, so a
//! restyle can be checked against what it replaces and what it's modelled on.

use std::path::{Path, PathBuf};

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use image::imageops::{FilterType, replace, resize};
use image::{Rgba, RgbaImage};

/// The columns, left to right.
pub const COLUMNS: [&str; 4] = ["reference", "before", "now", "now, at sunset"];
const SEAM_PX: u32 = 4;
const LABEL_PX: u32 = 22;
const BACK: Rgba<u8> = Rgba([24, 24, 24, 255]);
const EMPTY: Rgba<u8> = Rgba([48, 48, 48, 255]);
const INK: Rgba<u8> = Rgba([235, 235, 235, 255]);

/// One row: the object's name, and its pictures in the columns' order, None where there's none.
pub struct Row {
    pub name: String,
    pub cells: [Option<RgbaImage>; 4],
}

/// The reference picture for object `id` in `refs`: `<id>.png` or `<id>.jpg`.
pub fn reference(refs: &Path, id: &str) -> Option<PathBuf> {
    ["png", "jpg", "jpeg"]
        .into_iter()
        .map(|ext| refs.join(format!("{id}.{ext}")))
        .find(|p| p.is_file())
}

/// A name sorted with its trailing number counted, so "hay 2" comes before "hay 10".
pub fn natural(name: &str) -> (String, u64) {
    match name.rsplit_once(' ') {
        Some((head, n)) if n.bytes().all(|b| b.is_ascii_digit()) && !n.is_empty() => {
            (head.to_lowercase(), n.parse().unwrap_or(0))
        }
        _ => (name.to_lowercase(), 0),
    }
}

/// `rows` on one page, each cell `cell` pixels, the columns' names along the top.
pub fn page(rows: &[Row], (w, h): (u32, u32)) -> RgbaImage {
    let wide = 4 * w + 3 * SEAM_PX;
    let high = LABEL_PX + rows.len() as u32 * (LABEL_PX + h + SEAM_PX);
    let mut out = RgbaImage::from_pixel(wide, high, BACK);
    for (k, name) in (0..).zip(COLUMNS) {
        write(&mut out, name, k * (w + SEAM_PX) + 6, 0);
    }
    for (r, row) in (0..).zip(rows) {
        let top = LABEL_PX + r * (LABEL_PX + h + SEAM_PX);
        write(&mut out, &row.name, 6, top);
        for (k, cell) in (0..).zip(&row.cells) {
            let x = k * (w + SEAM_PX);
            let fitted = match cell {
                Some(picture) => fit(picture, (w, h)),
                None => RgbaImage::from_pixel(w, h, EMPTY),
            };
            replace(&mut out, &fitted, x.into(), (top + LABEL_PX).into());
        }
    }
    out
}

/// `picture` shrunk or grown to fit `w` by `h`, kept in proportion, in the middle of the cell.
fn fit(picture: &RgbaImage, (w, h): (u32, u32)) -> RgbaImage {
    let (pw, ph) = picture.dimensions();
    let by = (f64::from(w) / f64::from(pw)).min(f64::from(h) / f64::from(ph));
    let (fw, fh) = (
        ((f64::from(pw) * by).round() as u32).clamp(1, w),
        ((f64::from(ph) * by).round() as u32).clamp(1, h),
    );
    let mut out = RgbaImage::from_pixel(w, h, EMPTY);
    let sized = resize(picture, fw, fh, FilterType::Triangle);
    replace(&mut out, &sized, ((w - fw) / 2).into(), ((h - fh) / 2).into());
    out
}

/// `text` written on `out` with its top left at (x, y), in a strip `LABEL_PX` high.
fn write(out: &mut RgbaImage, text: &str, x: u32, y: u32) {
    let font = FontRef::try_from_slice(include_bytes!(
        "../../wanderdelve-client/fonts/Inter-SemiBold.ttf"
    ))
    .expect("the bundled font reads");
    let scaled = font.as_scaled(PxScale::from(15.));
    let mut cursor = x as f32;
    for ch in text.chars() {
        let mut glyph = scaled.scaled_glyph(ch);
        glyph.position = point(cursor, y as f32 + 16.);
        cursor += scaled.h_advance(glyph.id);
        let Some(outline) = font.outline_glyph(glyph) else {
            continue;
        };
        let min = outline.px_bounds().min;
        outline.draw(|i, j, alpha| {
            let (px, py) = (min.x as i64 + i64::from(i), min.y as i64 + i64::from(j));
            if px < 0 || py < 0 || px >= i64::from(out.width()) || py >= i64::from(out.height()) {
                return;
            }
            let at = out.get_pixel_mut(px as u32, py as u32);
            for k in 0..3 {
                at.0[k] = (f32::from(at.0[k]) * (1. - alpha) + f32::from(INK.0[k]) * alpha) as u8;
            }
        });
    }
}

#[cfg(test)]
#[path = "review_sheet_tests.rs"]
mod tests;
