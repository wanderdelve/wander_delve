use glam::Vec3;

use crate::{Camera, Gpu, Offscreen, Renderer, Settings};

#[test]
#[ignore = "needs a GPU"]
fn draws_the_sky_pale_at_the_horizon_and_bluer_up_high() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    assert_eq!(renderer.passes(), ["sky", "skyline", "ground"]);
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
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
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

/// Flat grass everywhere, at sea level.
struct Lawn;

impl crate::ground::TileSource for Lawn {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        use wanderdelve_ground::{CELL_CORNERS, TILE_CELLS};
        Some(wanderdelve_ground::DrawnTile {
            heights: vec![0.0; CELL_CORNERS * CELL_CORNERS],
            terrain: vec![0; TILE_CELLS * TILE_CELLS],
            level: None,
            paint: None,
        })
    }
}

#[test]
#[ignore = "needs a GPU"]
fn draws_the_ground_once_its_tiles_are_read() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Lawn));
    let picture = Offscreen::new(&gpu, 320, 180);
    let camera = Camera {
        at: Vec3::new(100.0, 6.0, 100.0),
        heading: 0.0,
        tilt: -20.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    assert!(!renderer.busy());
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    let [r, g, b, _] = image.get_pixel(160, 170).0;
    assert!(g > r && g > b, "grass at the bottom, got {r} {g} {b}");
    let sky = image.get_pixel(160, 0).0;
    assert!(sky[2] > sky[1], "sky at the top, got {sky:?}");
}

/// No tiles near, but a platter of land 1,000 ft high all over, seen from afar.
struct Highlands;

impl crate::ground::TileSource for Highlands {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }

    fn platter(&self, px: i64, pz: i64) -> Option<std::sync::Arc<wanderdelve_ground::platter::Platter>> {
        use wanderdelve_ground::platter::{PARTS, Platter, RENDITION_CORNERS, Rendition};
        if (px, pz) != (0, 0) {
            return None;
        }
        let plate = Rendition {
            heights: vec![1000.0; RENDITION_CORNERS * RENDITION_CORNERS],
            peak: Some(vec![1000.0; PARTS]),
        };
        let platter = Platter {
            plates: (0..64).map(|index| (index, plate.clone())).collect(),
            ..Default::default()
        };
        Some(std::sync::Arc::new(platter))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn draws_far_land_on_the_skyline_darker_than_the_sky() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(16000.0, 6.0, 16000.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let draw = |ground: Option<crate::ground::loader::Shared>| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = ground;
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        picture.read(&gpu).get_pixel(160, 88).0
    };
    let sky = draw(None);
    let land = draw(Some(std::sync::Arc::new(Highlands)));
    // Two miles off, it's faint.
    assert!(land[0] + 4 < sky[0], "{land:?} vs {sky:?}");
    // Still mostly the sky's colour, in the haze.
    assert!(land[2] > land[0], "{land:?}");
}
