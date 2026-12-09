use serde_json::Value;

use super::pictures::{PRESETS, preset_index, preset_picture, rgb_of};

fn expected() -> Value {
    serde_json::from_str(include_str!("../../../../testdata/slab-pictures/expected.json")).unwrap()
}

#[test]
fn each_presets_picture_is_the_old_clients() {
    let expected = expected();
    for (index, (name, _, _)) in PRESETS.iter().enumerate() {
        let want = &expected[name];
        let got = preset_picture(index, None);
        assert_eq!(got.size as u64, want["size"].as_u64().unwrap(), "{name}");
        assert_eq!(got.feet, want["feet"].as_f64().unwrap(), "{name}");
        for p in want["pixels"].as_array().unwrap() {
            let k = p[0].as_u64().unwrap() as usize;
            let rgb: Vec<u8> = serde_json::from_value(p[1].clone()).unwrap();
            assert_eq!(&got.rgba[k * 4..k * 4 + 3], rgb.as_slice(), "{name} pixel {k}");
        }
        let sum: u64 = got
            .rgba
            .chunks(4)
            .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
            .sum();
        assert_eq!(sum, want["sum"].as_u64().unwrap(), "{name}");
    }
}

#[test]
fn a_preset_paints_in_another_colour() {
    let want = &expected()["brick/#336699"]["pixels"][0];
    let got = preset_picture(preset_index("brick").unwrap(), rgb_of("#336699"));
    let rgb: Vec<u8> = serde_json::from_value(want[1].clone()).unwrap();
    assert_eq!(&got.rgba[4097 * 4..4097 * 4 + 3], rgb.as_slice());
}

#[test]
fn reads_colours() {
    assert_eq!(rgb_of("#ff0000"), Some([1.0, 0.0, 0.0]));
    assert_eq!(rgb_of("ff0000"), None);
    assert_eq!(rgb_of("#ff00"), None);
    assert_eq!(preset_index("nothing"), None);
}
