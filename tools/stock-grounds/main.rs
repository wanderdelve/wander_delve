//! Builds the stock-grounds asset package from the ground textures' CC0 sources: each texture
//! the built-in ground looks name, 512 px square, its colour in RGB and its height in alpha,
//! `assets/grounds/<name>.png`, with its metadata beside it: how many feet it stretches before it
//! repeats, a tint its colour is multiplied by, where it's from, and its average colour, for
//! drawing it from afar. A source with no height map takes its softened brightness as its height,
//! the usual stand-in.
//!
//!   cargo run -p wanderdelve-render --bin stock-grounds -- <sources> <package folder>
//!
//! The sources folder holds each source's colour map as named below, and its height map, where
//! it has one, as `<stem>_height.<ext>` beside it, both as downloaded from its page. The package
//! folder is made, or its grounds replaced. Only this tool lives in wander_delve.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use image::imageops::{self, FilterType};
use image::{GrayImage, RgbImage, RgbaImage};
use serde_json::{Value, json};

const PX: u32 = 512;

/// Each texture's source file, and how much to soften it (a blur radius at PX, for sources
/// noisier than the painted look).
const SOURCES: [(&str, &str, f32); 29] = [
    ("grass", "opengameart.org/cet1-grass-01.png", 0.0),
    ("grass-tufted", "opengameart.org/cet1-grass-02.png", 0.0),
    ("grass-soft", "opengameart.org/cet1-grass-03.png", 0.0),
    ("grass-flowers", "opengameart.org/cet1-grass-04.png", 0.0),
    ("grass-shade", "opengameart.org/cet2-grass-01.png", 0.0),
    ("undergrowth", "opengameart.org/cet2-grass-04.png", 0.0),
    ("groundcover", "opengameart.org/sky-groundcover.png", 0.0),
    ("lawn", "3dtextures.me/3dt-grass-002.jpg", 0.0),
    ("ivy", "3dtextures.me/3dt-leaves-002.jpg", 0.0),
    ("leaves", "3dtextures.me/3dt-leaves-001.jpg", 0.0),
    ("litter", "opengameart.org/rd-leaves.png", 0.0),
    ("leafy-soil", "opengameart.org/pam-grassleaves3.png", 0.0),
    ("earth", "3dtextures.me/3dt-ground-002.png", 0.0),
    ("soil", "opengameart.org/rd-earth-ground.png", 0.0),
    ("mud", "3dtextures.me/3dt-dry-mud-001.jpg", 0.0),
    ("cracked", "opengameart.org/dfish-dirt-9.png", 0.0),
    ("pebbles", "3dtextures.me/3dt-ground-001.jpg", 0.0),
    ("stony", "3dtextures.me/3dt-rocks-001.jpg", 0.0),
    ("rocks-in-dirt", "opengameart.org/pam-rockondirt.png", 0.0),
    ("cliff-streaks", "3dtextures.me/3dt-cliff-rock-006.png", 0.0),
    ("cliff-plates", "3dtextures.me/3dt-cliff-rock-001.jpg", 0.0),
    ("slab", "3dtextures.me/3dt-rocks-002.jpg", 0.0),
    ("strata", "opengameart.org/rd-rock-2.png", 0.0),
    ("layered", "3dtextures.me/3dt-layered-rock-001.jpg", 0.0),
    ("sand", "3dtextures.me/3dt-sand-002.png", 0.0),
    ("beach", "opengameart.org/dfish-sand-8.png", 0.0),
    ("snow", "opengameart.org/mus-snow1.png", 1.2),
    ("ice", "3dtextures.me/3dt-ice-001.png", 0.0),
    ("cobble", "3dtextures.me/3dt-stone-floor-007.png", 0.0),
];

/// The stock looks and textures, as the game had them built in.
const GROUNDS: &str = include_str!("../../data/stock/grounds.json");

fn main() -> Result<()> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [sources, to] = args.as_slice() else {
        bail!("usage: stock-grounds <sources> <package folder>");
    };
    let grounds: Value = serde_json::from_str(GROUNDS)?;
    let textures = grounds["textures"]
        .as_array()
        .context("grounds.json's textures")?;
    let out = to.join("assets/grounds");
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    std::fs::create_dir_all(&out)?;
    for texture in textures {
        let name = texture["name"].as_str().context("a texture's name")?;
        let (_, file, soften) = SOURCES
            .iter()
            .find(|(n, _, _)| *n == name)
            .with_context(|| format!("{name} has no source"))?;
        let path = sources.join(file);
        let colour = image::open(&path)
            .with_context(|| format!("reading {}", path.display()))?
            .into_rgb8();
        let colour = wrapped_blur_rgb(&square(&colour), *soften);
        let height = height_of(&path, &colour)?;
        let mut rgba = RgbaImage::new(PX, PX);
        for (x, y, px) in rgba.enumerate_pixels_mut() {
            let [r, g, b] = colour.get_pixel(x, y).0;
            *px = image::Rgba([r, g, b, height.get_pixel(x, y).0[0]]);
        }
        rgba.save(out.join(format!("{name}.png")))?;
        let meta = json!({
            "name": name,
            "ft": texture["ft"],
            "source": texture["source"],
            "licence": "CC0",
            "tint": [1.0, 1.0, 1.0],
            "average": average(&colour),
            "file": format!("{name}.png"),
        });
        write_json(&out.join(format!("{name}.json")), &meta)?;
        println!("{name}");
    }

    let manifest = to.join("package.json");
    if !manifest.exists() {
        write_json(
            &manifest,
            &json!({
                "slug": "stock-grounds",
                "kind": "assets",
                "name": "Stock grounds",
                "version": "0.1.0",
                "format": 1,
                "dependencies": [],
            }),
        )?;
    }
    Ok(())
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    std::fs::write(path, wanderdelve_source::pretty(value))?;
    Ok(())
}

/// The middle square of a picture, PX across.
fn square<P: image::Pixel<Subpixel = u8> + 'static>(
    picture: &image::ImageBuffer<P, Vec<u8>>,
) -> image::ImageBuffer<P, Vec<u8>> {
    let (w, h) = picture.dimensions();
    let side = w.min(h);
    let cropped = imageops::crop_imm(picture, (w - side) / 2, (h - side) / 2, side, side).to_image();
    imageops::resize(&cropped, PX, PX, FilterType::Lanczos3)
}

/// A blur that wraps round the edges, so the picture still tiles.
fn wrapped_blur<P: image::Pixel<Subpixel = u8> + 'static>(
    picture: &image::ImageBuffer<P, Vec<u8>>,
    radius: f32,
) -> image::ImageBuffer<P, Vec<u8>> {
    if radius <= 0.0 {
        return picture.clone();
    }
    let (w, h) = picture.dimensions();
    let mut big = image::ImageBuffer::new(w * 3, h * 3);
    for i in 0..3 {
        for j in 0..3 {
            imageops::replace(&mut big, picture, i64::from(i * w), i64::from(j * h));
        }
    }
    let blurred = imageops::blur(&big, radius);
    imageops::crop_imm(&blurred, w, h, w, h).to_image()
}

fn wrapped_blur_rgb(picture: &RgbImage, radius: f32) -> RgbImage {
    wrapped_blur(picture, radius)
}

/// A texture's height, 0 low to 255 high: its height map's, where its source has one, or its
/// brightness, softened; stretched to the whole range but its 1% at each end, and softened again.
fn height_of(path: &Path, colour: &RgbImage) -> Result<GrayImage> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let found = std::fs::read_dir(path.parent().context("a source's folder")?)?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s == format!("{stem}_height"))
        });
    let height = match found {
        Some(found) => square(&image::open(found)?.into_luma8()),
        None => wrapped_blur(&image::DynamicImage::ImageRgb8(colour.clone()).into_luma8(), 2.0),
    };
    Ok(wrapped_blur(&autocontrast(&height, 0.01), 1.5))
}

/// `picture` stretched to the whole range, leaving out `cutoff` of its pixels at each end.
fn autocontrast(picture: &GrayImage, cutoff: f64) -> GrayImage {
    let mut counts = [0u64; 256];
    for px in picture.pixels() {
        counts[usize::from(px.0[0])] += 1;
    }
    let cut = (picture.len() as f64 * cutoff) as u64;
    let edge = |order: Vec<usize>| {
        let mut seen = 0;
        order
            .into_iter()
            .find(|&v| {
                seen += counts[v];
                seen > cut
            })
            .unwrap_or(0)
    };
    let low = edge((0..256).collect());
    let high = edge((0..256).rev().collect());
    if high <= low {
        return picture.clone();
    }
    let scale = 255.0 / (high - low) as f64;
    GrayImage::from_fn(picture.width(), picture.height(), |x, y| {
        let v = f64::from(picture.get_pixel(x, y).0[0]);
        image::Luma([((v - low as f64) * scale).round().clamp(0.0, 255.0) as u8])
    })
}

/// A picture's mean colour, averaged as light is (linear), as sRGB bytes.
fn average(picture: &RgbImage) -> [u8; 3] {
    let to_linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let mut sums = [0.0; 3];
    for px in picture.pixels() {
        for c in 0..3 {
            sums[c] += to_linear(px.0[c]);
        }
    }
    sums.map(|s| {
        let v = s / (picture.len() / 3) as f64;
        let v = if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    })
}
