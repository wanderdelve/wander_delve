//! The pixel pictures built objects wear, tiled over a piece or laid on a face as a decal, as
//! packages keep them (`assets/images/<id>.json`, naming `<id>.image.json`, as
//! `schema/image.schema.json` has it) and the old client colours them (`world/builtObjects.js`
//! imageRgba). Each pixel is two characters: its ink, a-z for the wearer's palette colours or
//! 0-7 for greys from white to black, then its opacity in quarters, 1-4; or ".." for none.

use std::collections::HashMap;

use serde::Deserialize;
use wanderdelve_source::package::Package;

/// The grey an ink naming a palette place the object hasn't got is drawn in.
const MISSING_INK: [u8; 3] = [0x80; 3];
const PALETTE_INKS: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const GRAY_INKS: &[u8] = b"01234567";

/// A picture: whether it's tiled or a decal, and its rows, top first.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Image {
    pub kind: String,
    pub rows: Vec<String>,
}

/// The images a package has, by id.
pub fn images(package: &Package) -> anyhow::Result<HashMap<String, Image>> {
    package
        .assets
        .of("images")
        .map(|(id, asset)| {
            let image: Image = serde_json::from_slice(&asset.bytes)
                .map_err(|e| anyhow::anyhow!("{}: image {id}: {e}", package.manifest.slug))?;
            Ok((id.to_string(), image))
        })
        .collect()
}

/// A "#rrggbb" colour's bytes, or None for one that isn't.
fn hex(color: &str) -> Option<[u8; 3]> {
    let n = u32::from_str_radix(color.strip_prefix('#')?, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// An ink's colour, given the wearer's `colors`: a-z its palette colours, 0-7 greys from white to
/// black, and grey for a palette place it hasn't got.
pub fn ink_color(ink: u8, colors: &[&str]) -> [u8; 3] {
    if let Some(g) = GRAY_INKS.iter().position(|&c| c == ink) {
        let v = (255.0 * (1.0 - g as f64 / 7.0) + 0.5).floor() as u8;
        return [v; 3];
    }
    PALETTE_INKS
        .iter()
        .position(|&c| c == ink)
        .and_then(|i| colors.get(i))
        .and_then(|c| hex(c))
        .unwrap_or(MISSING_INK)
}

impl Image {
    /// How many pixels it is on a side.
    pub fn size(&self) -> usize {
        self.rows.len()
    }

    /// Its pixels as RGBA bytes, top row first, its palette inks in the wearer's `colors`.
    pub fn rgba(&self, colors: &[&str]) -> Vec<u8> {
        let size = self.size();
        let mut out = vec![0u8; size * size * 4];
        for (y, row) in self.rows.iter().enumerate() {
            for (x, &[ink, opacity]) in row.as_bytes().as_chunks::<2>().0.iter().enumerate().take(size) {
                if ink == b'.' {
                    continue;
                }
                let rgb = ink_color(ink, colors);
                let quarters = f64::from(opacity.saturating_sub(b'0'));
                let alpha = (255.0 * quarters / 4.0 + 0.5).floor() as u8;
                out[(y * size + x) * 4..][..4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
            }
        }
        out
    }
}
