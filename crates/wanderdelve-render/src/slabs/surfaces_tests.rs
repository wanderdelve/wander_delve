use serde_json::json;

use super::pictures::{preset_index, preset_picture};
use super::surfaces::{SIDE, Surface};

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
    let wide = Surface::read(&json!("brick")).picture();
    assert_eq!((wide.size, wide.rgba.len()), (SIDE, SIDE * SIDE * 4));
    assert_eq!(wide.feet, small.feet * 2.0);
    let at = |p: &[u8], x: usize, y: usize, side: usize| p[(y * side + x) * 4..][..4].to_vec();
    assert_eq!(at(&wide.rgba, 130, 200, SIDE), at(&small.rgba, 2, 72, 128));
    let plain = Surface::Plain([1.0, 0.0, 0.0]).picture();
    assert_eq!(at(&plain.rgba, 77, 9, SIDE), vec![255, 0, 0, 255]);
    assert_eq!(Surface::read(&json!("roughRock")).picture().feet, 12.0);
}
