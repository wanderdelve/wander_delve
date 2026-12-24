use std::sync::Arc;

use serde_json::json;

use crate::objects::images::Image;

use super::pictures::{preset_index, preset_picture};
use super::surfaces::{SIDE, Surface};

fn none(_: &str) -> Option<Arc<Image>> {
    None
}

/// A 2-pixel tiled image: a black mark at its top left, clear elsewhere.
fn mark(_: &str) -> Option<Arc<Image>> {
    Some(Arc::new(Image {
        kind: "tiled".into(),
        rows: vec!["74....".into(), "......".into()],
    }))
}

#[test]
fn reads_presets_colours_and_the_rest() {
    let brick = preset_index("brick").unwrap();
    assert_eq!(
        Surface::read(&json!("brick")),
        Surface::Preset {
            index: brick,
            color: None
        }
    );
    assert_eq!(
        Surface::read(&json!({"preset": "brick", "color": "#ff0000"})),
        Surface::Preset {
            index: brick,
            color: Some([1.0, 0.0, 0.0])
        }
    );
    assert_eq!(
        Surface::read(&json!({"color": "#00ff00", "pattern": "grass"})),
        Surface::Plain([0.0, 1.0, 0.0])
    );
    assert_eq!(Surface::read(&json!("nothing")), Surface::Plain([0.5; 3]));
    assert_eq!(Surface::read(&json!(null)), Surface::Plain([0.5; 3]));
    assert_ne!(
        Surface::read(&json!("brick")).key(),
        Surface::read(&json!("stone")).key()
    );
}

#[test]
fn every_picture_is_as_wide_and_small_ones_repeat() {
    let brick = preset_index("brick").unwrap();
    let small = preset_picture(brick, None);
    assert_eq!(small.size, 128);
    let wide = Surface::read(&json!("brick")).picture(&none);
    assert_eq!((wide.size, wide.rgba.len()), (SIDE, SIDE * SIDE * 4));
    assert_eq!(wide.feet, small.feet * 2.0);
    let at = |p: &[u8], x: usize, y: usize, side: usize| p[(y * side + x) * 4..][..4].to_vec();
    assert_eq!(at(&wide.rgba, 130, 200, SIDE), at(&small.rgba, 2, 72, 128));
    let plain = Surface::Plain([1.0, 0.0, 0.0]).picture(&none);
    assert_eq!(at(&plain.rgba, 77, 9, SIDE), vec![255, 0, 0, 255]);
    assert_eq!(Surface::read(&json!("roughRock")).picture(&none).feet, 12.0);
}

#[test]
fn a_tiled_surface_is_its_colour_with_the_image_over_it_each_copy_shaded_its_own_way() {
    let surface =
        Surface::read(&json!({"color": "#808080", "tile": {"image": "grain", "every": 2.5, "jitter": 0.3}}));
    assert_eq!(
        surface,
        Surface::Tiled {
            color: [128.0 / 255.0; 3],
            image: "grain".into(),
            every: 2.5,
            jitter: 0.3
        }
    );
    let picture = surface.picture(&mark);
    assert_eq!((picture.size, picture.feet), (SIDE, 10.0));
    let at = |x: usize, y: usize| picture.rgba[(y * SIDE + x) * 4..][..4].to_vec();
    // The image's mark is black wherever a copy of it falls.
    assert_eq!(at(0, 0), vec![0, 0, 0, 255]);
    assert_eq!(at(64, 64), vec![0, 0, 0, 255]);
    // Its clear part is the colour, darkened in copies shaded dark, and never lighter.
    let clear: Vec<u8> = (0..4)
        .flat_map(|c| (0..4).map(move |r| (c, r)))
        .map(|(c, r)| at(c * 64 + 40, r * 64 + 40)[0])
        .collect();
    assert!(clear.iter().all(|&v| v <= 128), "{clear:?}");
    assert!(
        clear.iter().any(|&v| v < 120) && clear.contains(&128),
        "{clear:?}"
    );
    // Without its image it's plain.
    assert_eq!(surface.picture(&none).rgba[..4], [128, 128, 128, 255]);
    assert_ne!(surface.key(), Surface::Plain([128.0 / 255.0; 3]).key());
}
