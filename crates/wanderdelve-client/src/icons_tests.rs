use std::path::{Path, PathBuf};
use std::sync::Arc;

use wanderdelve_source::assets::Asset;
use wanderdelve_source::{Manifest, Package, PackageSet};

use crate::icons::{draw_inline, paint, rasterize, show_from};

/// A white square over the left half of the view.
const LEFT_HALF: &[u8] =
    br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path fill="#fff" d="M0 0h256v512H0z"/></svg>"##;

/// Writes package `slug` in `root`, with icons `icons`, each a white left half.
fn package(root: &Path, slug: &str, icons: &[&str]) -> PathBuf {
    let mut package = Package::new(Manifest::new(slug, slug));
    for name in icons {
        let serde_json::Value::Object(meta) = serde_json::json!({"author": "Someone"}) else {
            unreachable!()
        };
        let asset = Asset::new(meta, &format!("{name}.svg"), LEFT_HALF.to_vec());
        package.assets.insert("icons", name, asset).unwrap();
    }
    let path = root.join(slug);
    package.write(&path).unwrap();
    path
}

fn set(root: &Path) -> Arc<PackageSet> {
    let paths = [
        package(root, "world", &["own"]),
        package(root, "stock", &["boots"]),
    ];
    Arc::new(PackageSet::open(&paths).unwrap())
}

/// Runs a frame of `ctx`, giving back what `each` gave.
fn frame<T>(ctx: &egui::Context, each: impl Fn(&egui::Context) -> T) -> T {
    let mut out = None;
    let mut full = ctx.run_ui(egui::RawInput::default(), |ui| out = Some(each(ui.ctx())));
    full.textures_delta.clear();
    out.unwrap()
}

fn painted(ctx: &egui::Context, name: &str) -> bool {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(36.0, 36.0));
    paint(&painter, rect, name, egui::Color32::WHITE.into())
}

#[test]
fn an_svg_is_drawn_fitted_to_its_square_in_white_on_clear() {
    let image = rasterize(LEFT_HALF, 32).unwrap();
    assert_eq!(image.resolution(), [32, 32]);
    assert_eq!(image[(4, 16)], egui::Color32::WHITE);
    assert_eq!(image[(28, 16)], egui::Color32::TRANSPARENT);
    assert!(rasterize(b"not an svg", 32).is_none());
}

#[test]
fn an_icon_any_package_has_is_painted_and_one_none_has_isnt() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    draw_inline(&ctx);
    assert!(!frame(&ctx, |ctx| painted(ctx, "boots")), "no packages yet");
    show_from(&ctx, Some(set(dir.path())), Some("world"));
    assert!(frame(&ctx, |ctx| painted(ctx, "boots")));
    assert!(frame(&ctx, |ctx| painted(ctx, "own")));
    assert!(frame(&ctx, |ctx| painted(ctx, "stock:boots")));
    assert!(!frame(&ctx, |ctx| painted(ctx, "stock:own")));
    assert!(!frame(&ctx, |ctx| painted(ctx, "nope")));
    assert!(!frame(&ctx, |ctx| painted(ctx, "")));
    show_from(&ctx, None, None);
    assert!(!frame(&ctx, |ctx| painted(ctx, "boots")), "the packages are gone");
}

#[test]
fn an_icon_is_drawn_off_the_main_thread_and_painted_once_its_ready() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    show_from(&ctx, Some(set(dir.path())), Some("world"));
    assert!(!frame(&ctx, |ctx| painted(ctx, "boots")), "it's only asked for");
    let ready = (0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        frame(&ctx, |ctx| painted(ctx, "boots"))
    });
    assert!(ready, "drawn within two seconds");
}

/// What a frame painting tile `name` with letters drew: whether an image, and whether text.
fn tile_drawn(ctx: &egui::Context, name: &str) -> (bool, bool) {
    let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
        let painter = ui.ctx().layer_painter(egui::LayerId::background());
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(44.0, 44.0));
        let font = egui::FontId::proportional(12.0);
        crate::icons::paint_or_letters(
            &painter,
            rect,
            name,
            egui::Color32::WHITE.into(),
            "OB",
            font,
            egui::Color32::WHITE,
        );
    });
    full.textures_delta.clear();
    let shapes = full.shapes.iter().map(|c| &c.shape);
    let image = shapes
        .clone()
        .any(|s| matches!(s, egui::Shape::Mesh(m) if m.texture_id != egui::TextureId::default()));
    let text = shapes.clone().any(|s| matches!(s, egui::Shape::Text(_)));
    (image, text)
}

#[test]
fn a_tile_shows_its_icon_or_else_its_letters() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    draw_inline(&ctx);
    show_from(&ctx, Some(set(dir.path())), Some("world"));
    assert_eq!(tile_drawn(&ctx, "boots"), (true, false));
    assert_eq!(tile_drawn(&ctx, "nope"), (false, true));
    assert_eq!(tile_drawn(&ctx, ""), (false, true));
}

#[test]
fn an_icon_takes_one_colour_or_a_gradient_of_two() {
    use crate::icons::Tint;
    let (copper, dark) = (
        egui::Color32::from_rgb(0xc8, 0x75, 0x33),
        egui::Color32::from_rgb(0x8a, 0x4f, 0x22),
    );
    let colors = |c: &[&str]| c.iter().map(|c| c.to_string()).collect::<Vec<_>>();
    assert_eq!(Tint::of(&[]), None);
    assert_eq!(Tint::of(&colors(&["#c87533"])), Some(copper.into()));
    assert_eq!(
        Tint::of(&colors(&["#c87533", "#8a4f22"])),
        Some(Tint {
            from: copper,
            to: dark
        })
    );
}

#[test]
fn every_stock_icon_draws_with_its_cuts_taken_out() {
    let icons =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stock/stock-gameplay/assets/icons");
    let mut drawn = 0;
    for svg in std::fs::read_dir(&icons).unwrap().flatten().map(|e| e.path()) {
        if svg.extension().is_none_or(|x| x != "svg") {
            continue;
        }
        let image = crate::icons::rasterize(&std::fs::read(&svg).unwrap(), 64).expect("it parses");
        assert!(
            (0..64).any(|y| (0..64).any(|x| image[(x, y)].a() > 0)),
            "{} draws something",
            svg.display()
        );
        drawn += 1;
    }
    assert!(drawn > 400, "{drawn} icons");
    // The rod's bands are cut clean across it, so its middle, along them, is clear.
    let rod = crate::icons::rasterize(&std::fs::read(icons.join("metal-rod.svg")).unwrap(), 512).unwrap();
    let at = |x: usize, y: usize| rod[(x, y)].a();
    let band = rotated(386.0, 256.0);
    let body = rotated(300.0, 256.0);
    assert_eq!((at(band.0, band.1), at(body.0, body.1) > 200), (0, true));
}

/// Where point (x, y) of a drawing turned 45° to the left round the middle lands, in pixels.
fn rotated(x: f32, y: f32) -> (usize, usize) {
    let (dx, dy) = (x - 256.0, y - 256.0);
    let a = -std::f32::consts::FRAC_PI_4;
    let (rx, ry) = (dx * a.cos() - dy * a.sin(), dx * a.sin() + dy * a.cos());
    ((256.0 + rx) as usize, (256.0 + ry) as usize)
}
