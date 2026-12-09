use glam::Vec3;

use crate::{Camera, Gpu, Offscreen, Renderer, Settings};

#[test]
#[ignore = "needs a GPU"]
fn draws_the_sky_pale_at_the_horizon_and_bluer_up_high() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    assert_eq!(renderer.passes(), ["sky", "ground"]);
    let picture = Offscreen::new(&gpu, 320, 180);
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.draw(&gpu, &camera, None, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    let horizon = renderer.sky.horizon() * 255.0;
    let middle = image.get_pixel(160, 90);
    for (got, want) in middle.0.iter().zip(horizon.to_array()) {
        assert!((f32::from(*got) - want).abs() <= 2.0, "{middle:?} vs {horizon:?}");
    }
    let top = image.get_pixel(160, 0);
    assert!(
        top.0[2] > middle.0[2] || top.0[0] < middle.0[0],
        "{top:?} vs {middle:?}"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn a_lower_render_scale_still_fills_the_picture() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 20.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let draw = |renderer: &mut Renderer| {
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, None, &picture.view(), (320, 180));
        picture.read(&gpu)
    };
    let full = draw(&mut renderer);
    renderer.settings = Settings {
        render_scale: 0.5,
        ..Settings::HIGH
    };
    let half = draw(&mut renderer);
    // The same sky, softer: every corner and the middle within a few levels.
    for (x, y) in [(0, 0), (319, 0), (0, 179), (319, 179), (160, 90)] {
        let (a, b) = (full.get_pixel(x, y).0, half.get_pixel(x, y).0);
        for c in 0..3 {
            assert!(a[c].abs_diff(b[c]) <= 6, "({x}, {y}): {a:?} vs {b:?}");
        }
    }
}
