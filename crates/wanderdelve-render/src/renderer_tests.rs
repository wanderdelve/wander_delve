use glam::Vec3;

use crate::{Camera, Gpu, Offscreen, Renderer};

#[test]
#[ignore = "needs a GPU"]
fn draws_the_sky_pale_at_the_horizon_and_bluer_up_high() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    assert_eq!(renderer.passes(), ["sky"]);
    let picture = Offscreen::new(&gpu, 320, 180);
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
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
