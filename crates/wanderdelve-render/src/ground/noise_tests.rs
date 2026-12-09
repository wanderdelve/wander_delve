use serde_json::Value;

use crate::ground::noise::{DETAIL, SIZE, mips, patch_cuts};

fn expected() -> Value {
    serde_json::from_str(include_str!("../../../../testdata/ground-noise/expected.json")).unwrap()
}

#[test]
fn the_noise_is_the_old_clients() {
    for want in expected()["pixels"].as_array().unwrap() {
        let k = want[0].as_u64().unwrap() as usize;
        let rgba: [u8; 4] = serde_json::from_value(want[1].clone()).unwrap();
        let got = &DETAIL[k * 4..k * 4 + 4];
        for c in 0..4 {
            assert!(got[c].abs_diff(rgba[c]) <= 1, "pixel {k}: {got:?} vs {rgba:?}");
        }
    }
}

#[test]
fn the_patch_cuts_are_the_old_clients() {
    let want: Vec<f32> = serde_json::from_value(expected()["cuts"].clone()).unwrap();
    let got = patch_cuts(&DETAIL);
    assert_eq!(got.len(), want.len());
    for (s, (g, w)) in got.iter().zip(&want).enumerate() {
        assert!((g - w).abs() <= 1.5 / 255.0, "share {s}: {g} vs {w}");
    }
}

#[test]
fn mips_halve_down_to_a_pixel_averaging_fours() {
    let levels = mips(&DETAIL, SIZE);
    assert_eq!(levels.len(), 9);
    assert_eq!(levels[8].len(), 4);
    let flat = mips(&[10, 20, 30, 40].repeat(16), 4);
    assert_eq!(flat[2], [10, 20, 30, 40]);
}
