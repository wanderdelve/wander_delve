//! Ground paint's textures, from whichever packages in a set have them: each a `grounds` asset
//! named as a texture the looks name (`looks.rs`), a picture with its colour in RGB and its height
//! in alpha, stretching `ft` feet before it repeats, its colour multiplied by its `tint`. A look
//! whose texture no package has is drawn in its colour. Where two packages have one, the first in
//! the set's order is used.
//!
//! And each look's veins, from `ground-veins` assets named as the look they're drawn on, in
//! lowercase words split by dashes (`glow-moss` for `glowMoss`), each its
//! `<look>.ground-veins.json` (schema/ground-veins.schema.json): lines in
//! the cracks between blocks of its ground, as cave themes' rock has, glowing or not, such as lava
//! seams through basalt. The first package in the set's order to have a look's is used.

use wanderdelve_ground::cave_themes::Veins;
use wanderdelve_source::PackageSet;

use crate::looks::LOOKS;

/// The kind of asset a ground texture is.
pub const KIND: &str = "grounds";
/// The kind of asset a look's veins are.
pub const VEINS_KIND: &str = "ground-veins";
/// How many pixels across each is drawn, and so how many mip levels it has.
pub const PX: u32 = 512;
pub const LEVELS: u32 = PX.ilog2() + 1;

/// A ground texture, ready to draw.
pub struct Texture {
    pub ft: f32,
    pub tint: [f32; 3],
    /// Its mip levels, largest first, each RGBA bytes.
    pub levels: Vec<Vec<u8>>,
}

/// The textures the looks name, by their place in `LOOKS.textures`; and each look's veins, by its
/// id, empty where no package has any.
#[derive(Default)]
pub struct GroundTextures {
    pub textures: Vec<Option<Texture>>,
    pub veins: Vec<Option<Veins>>,
}

impl GroundTextures {
    /// The ground textures in set `set`'s packages. One that doesn't read is left out, with a
    /// warning.
    pub fn read(set: &PackageSet) -> anyhow::Result<GroundTextures> {
        let mut textures: Vec<Option<Texture>> = LOOKS.textures.iter().map(|_| None).collect();
        let mut veins: Vec<Option<Veins>> = LOOKS.names.iter().map(|_| None).collect();
        for member in set.members() {
            let assets = set.assets(member.slug(), &[KIND, VEINS_KIND])?;
            for (id, asset) in assets.of(VEINS_KIND) {
                let Some(look) = LOOKS.id(&look_named(id)).map(usize::from) else {
                    tracing::warn!("{}: ground veins {id}: there's no look {id}", member.slug());
                    continue;
                };
                if veins[look].is_some() {
                    continue;
                }
                match serde_json::from_slice(&asset.bytes) {
                    Ok(v) => veins[look] = Some(v),
                    Err(e) => tracing::warn!("{}: ground veins {id}: {e}", member.slug()),
                }
            }
            for (id, asset) in assets.of(KIND) {
                let Some(at) = LOOKS.textures.iter().position(|t| t == id) else {
                    continue;
                };
                if textures[at].is_some() {
                    continue;
                }
                match texture(&asset.meta, &asset.bytes) {
                    Ok(texture) => textures[at] = Some(texture),
                    Err(e) => tracing::warn!("{}: ground texture {id}: {e}", member.slug()),
                }
            }
        }
        Ok(GroundTextures { textures, veins })
    }

    /// Each look's glow seen from afar, by its id, where its veins are too fine to draw: their
    /// glow's colour, linear, and how much of the look shines, their glow's share of what they
    /// cover, the cracks round blocks taking about 4 times their width, and the fine ones between
    /// and the warmth round them a little more. All 0 for a look whose veins don't glow.
    pub fn far_glows(&self) -> Vec<[f32; 4]> {
        (0..LOOKS.names.len())
            .map(|id| {
                let veins = self.veins.get(id).and_then(Option::as_ref);
                let [_, sizes, glow] = crate::ground::caves::vein_rows(veins);
                let [_, width, fine, share] = sizes;
                let much = share * (4.0 * width + 0.05 * fine + 0.03).min(0.6);
                [glow[0], glow[1], glow[2], much]
            })
            .collect()
    }

    /// Whether it has any texture or veins at all.
    pub fn any(&self) -> bool {
        self.textures.iter().any(Option::is_some) || self.veins.iter().any(Option::is_some)
    }
}

/// A texture from its metadata and its picture's bytes.
fn texture(meta: &serde_json::Map<String, serde_json::Value>, bytes: &[u8]) -> anyhow::Result<Texture> {
    let ft = meta
        .get("ft")
        .and_then(serde_json::Value::as_f64)
        .filter(|ft| *ft > 0.0)
        .ok_or_else(|| anyhow::anyhow!("it says no ft"))? as f32;
    let tint = match meta.get("tint") {
        None => [1.0; 3],
        Some(tint) => {
            let t: Vec<f32> = serde_json::from_value(tint.clone())?;
            <[f32; 3]>::try_from(t).map_err(|_| anyhow::anyhow!("its tint isn't three numbers"))?
        }
    };
    let mut picture = image::load_from_memory(bytes)?.into_rgba8();
    if picture.dimensions() != (PX, PX) {
        picture = image::imageops::resize(&picture, PX, PX, image::imageops::FilterType::Triangle);
    }
    let mut levels = vec![picture.as_raw().clone()];
    let mut size = PX;
    while size > 1 {
        size /= 2;
        picture = image::imageops::resize(&picture, size, size, image::imageops::FilterType::Triangle);
        levels.push(picture.as_raw().clone());
    }
    Ok(Texture { ft, tint, levels })
}

/// The look an asset id names: `glow-moss` for `glowMoss`.
fn look_named(id: &str) -> String {
    let mut words = id.split('-');
    let mut out = words.next().unwrap_or_default().to_string();
    for word in words {
        let mut letters = word.chars();
        if let Some(first) = letters.next() {
            out.extend(first.to_uppercase());
            out.push_str(letters.as_str());
        }
    }
    out
}
