use glam::Vec3;

use crate::ground::textures::GroundTextures;
use crate::{Camera, Gpu, Offscreen, Renderer, Settings};
use wanderdelve_ground::cave_themes::CaveTheme;

#[test]
#[ignore = "needs a GPU"]
fn draws_the_sky_pale_at_the_horizon_and_bluer_up_high() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    assert_eq!(
        renderer.passes(),
        [
            "sky",
            "skyline",
            "overhead",
            "caves",
            "slabs",
            "objects",
            "characters",
            "clutter",
            "sea",
            "scenery",
            "ground",
            "object marks",
            "moving",
            "shapes",
            "particles",
            "marks"
        ]
    );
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
    // Just over the horizon, since the sea's under it.
    let middle = image.get_pixel(160, 88);
    for (got, want) in middle.0.iter().zip(horizon.to_array()) {
        assert!((f32::from(*got) - want).abs() <= 3.0, "{middle:?} vs {horizon:?}");
    }
    let sea = image.get_pixel(160, 179).0;
    assert!(sea[2] > sea[0] + 40, "the sea below, {sea:?}");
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
            biomes: wanderdelve_ground::Biomes::stock(),
            heights: vec![0.0; CELL_CORNERS * CELL_CORNERS],
            terrain: vec![0; TILE_CELLS * TILE_CELLS],
            level: None,
            kind: Vec::new(),
            flow: None,
            paint: None,
            mouth: None,
            road: None,
            ways: None,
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

/// The lawn with a road running north through the middle of its first tile, and a square of
/// cobbles west of it.
struct Roads;

impl crate::ground::TileSource for Roads {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        use wanderdelve_ground::road_cells::{RoadLine, Ways, WornShape};
        let mut tile = crate::ground::TileSource::tile(&Lawn, tx, tz)?;
        tile.ways = ((tx, tz) == (0, 0)).then(|| Ways {
            roads: vec![RoadLine {
                kind: 2,
                ends: [[256.0, 0.0], [256.0, 512.0]],
                half: [12.0, 12.0],
            }],
            worn: vec![WornShape {
                surface: 2,
                outline: vec![[100.0, 200.0], [200.0, 200.0], [200.0, 300.0], [100.0, 300.0]],
                fray: 2.0,
            }],
        });
        Some(tile)
    }
}

#[test]
#[ignore = "needs a GPU"]
fn roads_and_worn_ground_are_drawn_near_and_far() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Roads));
    // Its detail reaches 600 ft.
    renderer.settings = Settings {
        detail: 0.5,
        ..Settings::HIGH
    };
    // Straight down, north up, from near and from far, where only the cells' colours show; a fov that
    // spans the same 280 ft from each.
    for height in [140.0f32, 700.0] {
        let picture = Offscreen::new(&gpu, 280, 280);
        let camera = Camera {
            at: Vec3::new(200.0, height, 250.0),
            heading: 180.0,
            tilt: -89.9,
            fov: 2.0 * (140.0 / height).atan().to_degrees(),
            aspect: 1.0,
        };
        renderer.settle(&gpu, &camera);
        renderer.draw(&gpu, &camera, &picture.view(), (280, 280));
        let image = picture.read(&gpu);
        // The average round a spot on the ground, x east and z south of the world's middle.
        let around = |x: u32, z: u32| -> [f32; 3] {
            let (x, z) = (x - 60, z - 110);
            let spots = (0..64).map(|n| image.get_pixel(x - 4 + n % 8, z - 4 + n / 8).0);
            let sum = spots.fold([0f32; 3], |s, p| std::array::from_fn(|c| s[c] + f32::from(p[c])));
            sum.map(|v| v / 64.0)
        };
        // How much redder than green it is, which haze lessens but doesn't turn round.
        let red = |x, z| around(x, z)[0] - around(x, z)[1];
        let grass = [(225, 250), (300, 250), (150, 340)].map(|(x, z)| red(x, z));
        let most = grass.into_iter().fold(f32::MIN, f32::max);
        for (what, x) in [("the road", 256), ("the cobbles", 150)] {
            let here = red(x, 250);
            assert!(
                here > most + 5.0,
                "{what} from {height} ft: {here}, grass {grass:?}"
            );
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn baked_ground_looks_as_it_does_in_full_and_catches_up_as_you_move() {
    let gpu = Gpu::headless().unwrap();
    let usual = Settings {
        detail: 0.5,
        smooth_edges: false,
        ..Settings::HIGH
    };
    let mut renderer = Renderer::drawing(&gpu, usual);
    renderer.ground = Some(std::sync::Arc::new(Roads));
    let mut draw = |settings: Settings, z: f32, frames: Option<usize>| {
        renderer.settings = settings;
        let camera = Camera {
            at: Vec3::new(220.0, 30.0, z),
            heading: 180.0,
            tilt: -35.0,
            fov: 60.0,
            aspect: 1.0,
        };
        let picture = Offscreen::new(&gpu, 256, 256);
        renderer.behind = frames.is_some();
        match frames {
            None => renderer.settle(&gpu, &camera),
            // As play does, which draws a few blocks a frame. A frame waiting on the ground's
            // threads, which are slow while other tests draw, doesn't count.
            Some(most) => {
                let mut frames = 0;
                while renderer.busy() && frames < most {
                    renderer.draw(&gpu, &camera, &picture.view(), (256, 256));
                    if renderer.reading() {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    } else {
                        frames += 1;
                    }
                }
                assert!(!renderer.busy(), "it's not caught up in {most} frames");
            }
        }
        renderer.draw(&gpu, &camera, &picture.view(), (256, 256));
        picture.read(&gpu)
    };
    // How far apart two pictures are, a pixel's colour on average.
    let apart = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let sum: u32 = a
            .iter()
            .zip(b.iter())
            .map(|(a, b)| u32::from(a.abs_diff(*b)))
            .sum();
        f64::from(sum) / a.len() as f64
    };
    let baked = Settings {
        baked_ground: true,
        baked_light: true,
        ..usual
    };
    let flat = Settings {
        flat_ground: true,
        ..usual
    };
    let (there, on) = (draw(usual, 300.0, None), draw(usual, 260.0, None));
    let least = apart(&there, &draw(flat, 300.0, None));
    let settled = apart(&there, &draw(baked, 300.0, None));
    assert!(settled < least / 4.0, "baked {settled}, flat {least}");
    // 40 ft on is three rows of the finest blocks, two of the next and at most one of the rest.
    let moved = apart(&on, &draw(baked, 260.0, Some(40)));
    assert!(moved < least / 4.0, "moved on {moved}, flat {least}");
}

/// Green hills 400 ft high all over 16 plates each way, for drawing from afar.
struct Downs;

impl crate::ground::TileSource for Downs {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        use wanderdelve_ground::{CELL_CORNERS, CELL_FT, TILE_FT};
        let at = |t: i64, i: usize| t as f64 * TILE_FT + i as f64 * CELL_FT;
        Some(wanderdelve_ground::DrawnTile {
            heights: (0..CELL_CORNERS * CELL_CORNERS)
                .map(|k| {
                    let (x, z) = (at(tx, k % CELL_CORNERS), at(tz, k / CELL_CORNERS));
                    (220.0 + 100.0 * ((x / 310.0).sin() + (z / 270.0).cos())) as f32
                })
                .collect(),
            paint: Some(wanderdelve_ground::paint::Paint::plain(0)),
            ..crate::ground::TileSource::tile(&Lawn, tx, tz)?
        })
    }

    fn far_tiles(&self) -> Vec<(i64, i64)> {
        (0..128).flat_map(|z| (0..128).map(move |x| (x, z))).collect()
    }
}

#[test]
#[ignore = "needs a GPU"]
fn without_fog_the_ground_goes_on_past_sight_with_no_cracks() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Downs));
    let green = |renderer: &mut Renderer, up: f32, tilt: f32| {
        // North over 12 plates of it, the nearest drawn in full.
        let camera = Camera {
            at: Vec3::new(32768.0, up, 60000.0),
            heading: 180.0,
            tilt,
            fov: 50.0,
            aspect: 1.5,
        };
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 720, 480);
        renderer.draw(&gpu, &camera, &picture.view(), (720, 480));
        let image = picture.read(&gpu);
        let green = |p: &&image::Rgba<u8>| p.0[1] > p.0[2] + 10;
        image.pixels().filter(green).count() as f32 / (720.0 * 480.0)
    };
    // So high that all in sight is past the full tiles, and low enough to see where each meets.
    for (up, tilt) in [(9000.0, -60.0), (3000.0, -32.0), (1200.0, -27.0)] {
        renderer.fogged = false;
        assert_eq!(green(&mut renderer, up, tilt), 1.0, "from {up} ft");
        renderer.fogged = true;
        let fogged = green(&mut renderer, up, tilt);
        assert!(fogged < 0.9, "play's fog still hides it, from {up} ft: {fogged}");
    }
}

/// Grass rising east at about 62 degrees from 800 ft, steep enough to be drawn broken near, and
/// painted so it's green all over.
struct Hillside;

impl crate::ground::TileSource for Hillside {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        use wanderdelve_ground::{CELL_CORNERS, CELL_FT, TILE_FT};
        let east = |i: usize| tx as f64 * TILE_FT + i as f64 * CELL_FT;
        Some(wanderdelve_ground::DrawnTile {
            heights: (0..CELL_CORNERS * CELL_CORNERS)
                .map(|k| ((east(k % CELL_CORNERS) - 800.0) * 1.875).max(0.0) as f32)
                .collect(),
            paint: Some(wanderdelve_ground::paint::Paint::plain(0)),
            ..crate::ground::TileSource::tile(&Lawn, tx, tz)?
        })
    }
}

#[test]
#[ignore = "needs a GPU"]
fn nothing_shows_through_where_broken_cliffs_meet_the_ground_past_them() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Hillside));
    let picture = Offscreen::new(&gpu, 720, 480);
    let mut through = Vec::new();
    for step in 0..600 {
        // Looking along the hillside, with where its broken cliffs end in sight.
        let camera = Camera {
            at: Vec3::new(740.0 + step as f32 * 0.11, 160.0, 900.0 + step as f32 * 1.37),
            heading: 130.0 + step as f32 * 0.083,
            tilt: -24.0,
            fov: 40.0,
            aspect: 1.5,
        };
        renderer.settle(&gpu, &camera);
        renderer.draw(&gpu, &camera, &picture.view(), (720, 480));
        let image = picture.read(&gpu);
        // Sky or sea behind a gap has more blue in it than the grass two pixels either side of it.
        // Each pixel's is worked out once, a row at a time, since there are 200 million of them.
        for (y, row) in image.as_raw().as_chunks::<{ 720 * 4 }>().0.iter().enumerate() {
            let blue: Vec<f32> = row
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| f32::from(p[2]) / (f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])))
                .collect();
            for (x, near) in blue.windows(5).enumerate() {
                if near[2] > near[0].max(near[4]) + 0.04 {
                    let pixel = [0, 1, 2, 3].map(|k| row[(x + 2) * 4 + k]);
                    through.push((step, x + 2, y, pixel));
                }
            }
        }
    }
    let few = &through[..through.len().min(10)];
    assert!(through.is_empty(), "{} pixels, as {few:?}", through.len());
}

/// No tiles near, but a platter of land 1,000 ft high all over, seen from afar.
struct Highlands;

impl crate::ground::TileSource for Highlands {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }

    fn platters(&self) -> wanderdelve_ground::platter::Platters {
        use wanderdelve_ground::platter::{PARTS, Platter, RENDITION_CORNERS, Rendition};
        let plate = Rendition {
            heights: vec![1000.0; RENDITION_CORNERS * RENDITION_CORNERS],
            peak: Some(vec![1000.0; PARTS]),
            water: None,
            steep: None,
        };
        let platter = Platter {
            plates: (0..64).map(|index| (index, plate.clone())).collect(),
            ..Default::default()
        };
        vec![((0, 0), std::sync::Arc::new(platter))]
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

#[test]
#[ignore = "needs a GPU"]
fn by_night_the_ground_darkens_and_greys_under_the_full_moon() {
    use crate::day_night::{MIDDAY, MIDNIGHT, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Lawn));
    let draw = |renderer: &mut Renderer, cycles: f64, name: &str| {
        renderer.sky = Sky::at(&sky_at(cycles));
        // Looking toward the moon, tilted to see both it and the ground.
        let moon = renderer.sky.moon_dir;
        let camera = Camera {
            at: Vec3::new(100.0, 6.0, 100.0),
            heading: moon.x.atan2(moon.z).to_degrees(),
            tilt: moon.y.asin().to_degrees() - 25.0,
            fov: 60.0,
            aspect: 320.0 / 180.0,
        };
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let full_moon = 3.0 + MIDNIGHT;
    let night = draw(&mut renderer, full_moon, "night");
    let day = draw(&mut renderer, 3.0 + MIDDAY, "day");
    draw(&mut renderer, 3.0 + 0.04, "dawn");
    draw(&mut renderer, 3.0 + 80.0 / 110.0, "dusk");
    let brightness = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    let (lawn_day, lawn_night) = (day.get_pixel(160, 175).0, night.get_pixel(160, 175).0);
    // Darker, though nights are lit well enough to play in.
    assert!(
        brightness(lawn_night) < brightness(lawn_day),
        "{lawn_night:?} vs {lawn_day:?}"
    );
    // Greyer: less green over the rest than by day.
    let green = |p: [u8; 4]| f32::from(p[1]) / (f32::from(p[0]) + f32::from(p[2]) + 1.0);
    assert!(
        green(lawn_night) < green(lawn_day),
        "{lawn_night:?} vs {lawn_day:?}"
    );
    // The moon, bright, up in the sky.
    let brightest = night.pixels().map(|p| brightness(p.0)).max().unwrap();
    assert!(brightest > 600, "{brightest}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_ghost_sees_the_ground_and_sky_grey_and_pale() {
    use crate::day_night::{MIDDAY, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Lawn));
    let camera = Camera {
        at: Vec3::new(100.0, 6.0, 100.0),
        heading: 30.0,
        tilt: 10.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let mut draw = |ghost: f32, name: &str| {
        renderer.sky = Sky {
            ghost,
            ..Sky::at(&sky_at(3.0 + MIDDAY))
        };
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let alive = draw(0.0, "alive");
    let ghost = draw(0.85, "ghost");
    // How far a pixel's colour is from grey.
    let colour = |p: [u8; 4]| {
        let [r, g, b] = [p[0], p[1], p[2]].map(i32::from);
        r.max(g).max(b) - r.min(g).min(b)
    };
    for (what, at) in [("the lawn", (160, 175)), ("the sky", (160, 10))] {
        let (was, is) = (alive.get_pixel(at.0, at.1).0, ghost.get_pixel(at.0, at.1).0);
        assert!(colour(is) * 2 < colour(was), "{what}: {is:?} vs {was:?}");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn clouds_drift_across_the_sky_overhead() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 60.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/clouds.png")).unwrap();
    }
    // Wisps of white cloud over the blue.
    let whitish = |p: &image::Rgba<u8>| p.0[0] > 150 && i16::from(p.0[2]) - i16::from(p.0[0]) < 70;
    let white = image.pixels().filter(|p| whitish(p)).count();
    let all = image.pixels().count();
    assert!(white > all / 50 && white < all / 2, "{white} white of {all}");
}

/// Lake everywhere: ground 6 ft under still water, on terrain `.0`.
struct Lake(u16);

impl crate::ground::TileSource for Lake {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        use wanderdelve_ground::{CELL_CORNERS, TILE_CELLS};
        Some(wanderdelve_ground::DrawnTile {
            biomes: wanderdelve_ground::Biomes::stock(),
            heights: vec![-6.0; CELL_CORNERS * CELL_CORNERS],
            terrain: vec![self.0; TILE_CELLS * TILE_CELLS],
            level: Some(vec![0.0; TILE_CELLS * TILE_CELLS]),
            kind: vec![1; TILE_CELLS * TILE_CELLS],
            flow: None,
            paint: None,
            mouth: None,
            road: None,
            ways: None,
        })
    }
}

#[test]
#[ignore = "needs a GPU"]
fn draws_water_over_the_ground_under_it() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Lake(0)));
    let camera = Camera {
        at: Vec3::new(100.0, 12.0, 100.0),
        heading: 0.0,
        tilt: -30.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/lake.png")).unwrap();
    }
    let [r, g, b, _] = image.get_pixel(160, 170).0;
    assert!(b > r && b > g, "water at the bottom, got {r} {g} {b}");
    // Rippled: not one flat colour.
    let row: Vec<u8> = (0..320).map(|x| image.get_pixel(x, 150).0[2]).collect();
    let (lo, hi) = (row.iter().min().unwrap(), row.iter().max().unwrap());
    assert!(hi - lo > 4, "flat water, {lo} to {hi}");
}

#[test]
#[ignore = "needs a GPU"]
fn where_a_biome_has_lava_it_glows_through_a_crust() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    let volcanic = wanderdelve_ground::Biomes::stock().first[26] as u16;
    renderer.ground = Some(std::sync::Arc::new(Lake(volcanic)));
    let camera = Camera {
        at: Vec3::new(100.0, 12.0, 100.0),
        heading: 0.0,
        tilt: -30.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/lava.png")).unwrap();
    }
    let near: Vec<[u8; 4]> = (100..180)
        .flat_map(|y| (0..320).map(move |x| (x, y)))
        .map(|(x, y)| image.get_pixel(x, y).0)
        .collect();
    // Glowing orange in its cracks, and dark crust between.
    let glowing = near.iter().filter(|p| p[0] > 180 && p[0] > p[2] + 100).count();
    let crust = near
        .iter()
        .filter(|p| p[0] < 60 && p[1] < 60 && p[2] < 60)
        .count();
    assert!(glowing > near.len() / 50, "{glowing} glowing of {}", near.len());
    assert!(crust > near.len() / 10, "{crust} crust of {}", near.len());
}

/// `Lawn` with its grass seamed with glowing lava veins.
struct SeamedLawn;

impl crate::ground::TileSource for SeamedLawn {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }
    fn ground_textures(&self) -> Option<std::sync::Arc<GroundTextures>> {
        let looks = &crate::looks::LOOKS;
        let mut veins: Vec<_> = looks.names.iter().map(|_| None).collect();
        let lava = serde_json::json!({
            "color": [120, 30, 10], "size": 12, "width": 0.06,
            "glow": {"color": [255, 110, 30], "share": 0.9}
        });
        // Every look, so the lawn's patches of others are seamed too.
        for v in &mut veins {
            *v = Some(serde_json::from_value(lava.clone()).unwrap());
        }
        Some(std::sync::Arc::new(GroundTextures {
            textures: looks.textures.iter().map(|_| None).collect(),
            veins,
        }))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_looks_glowing_veins_shine_through_the_ground_near_and_baked() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(100.0, 8.0, 100.0),
        heading: 0.0,
        tilt: -35.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let glowing = |image: &image::RgbaImage| {
        (90..180)
            .flat_map(|y| (0..320).map(move |x| (x, y)))
            .map(|(x, y)| image.get_pixel(x, y).0)
            .filter(|p| p[0] > 200 && p[0] > p[2] + 120)
            .count()
    };
    let mut plain = Renderer::new(&gpu);
    plain.ground = Some(std::sync::Arc::new(Lawn));
    let lawn = shot(&gpu, &mut plain, &camera, "lawn");
    assert_eq!(glowing(&lawn), 0, "plain grass doesn't glow");
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(SeamedLawn));
    let seamed = shot(&gpu, &mut renderer, &camera, "seamed-lawn");
    let shining = glowing(&seamed);
    assert!(shining > 320 * 90 / 100, "{shining} glowing");
    assert!(shining < 320 * 90 / 2, "veins, not all of it: {shining}");
    let above = Camera {
        at: Vec3::new(100.0, 40.0, 100.0),
        tilt: -89.0,
        ..camera
    };
    let from_above = shot(&gpu, &mut renderer, &above, "seamed-lawn-above");
    // Looking far off, they show all the way out.
    let low = Camera { tilt: -8.0, ..camera };
    let far = shot(&gpu, &mut renderer, &low, "seamed-lawn-far");
    for rows in [70..90, 90..120, 120..180] {
        let lit = rows
            .flat_map(|y| (0..320).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let p = far.get_pixel(x, y).0;
                p[0] > 200 && p[0] > p[2] + 120
            })
            .count();
        assert!(lit > 0, "veins glow at every distance");
    }
    // Past where detail's drawn, the ground keeps their glow, warmer than plain grass there.
    let horizon = |ground: std::sync::Arc<dyn crate::ground::TileSource + Send + Sync>, name: &str| {
        let mut low_detail = Renderer::drawing(&gpu, crate::settings::Settings::LOW);
        low_detail.ground = Some(ground);
        // From 250 ft up, rows 100 to 110 are 650 to 900 ft off, past Low's detail.
        let view = Camera {
            at: Vec3::new(100.0, 250.0, 100.0),
            tilt: -15.0,
            ..camera
        };
        let image = shot(&gpu, &mut low_detail, &view, name);
        let sum = (100..110)
            .flat_map(|y| (0..320).map(move |x| (x, y)))
            .fold([0u32; 3], |s, (x, y)| {
                let p = image.get_pixel(x, y).0;
                [
                    s[0] + u32::from(p[0]),
                    s[1] + u32::from(p[1]),
                    s[2] + u32::from(p[2]),
                ]
            });
        sum.map(|c| c / (320 * 10))
    };
    let plain = horizon(std::sync::Arc::new(Lawn), "lawn-horizon");
    let warm = horizon(std::sync::Arc::new(SeamedLawn), "seamed-lawn-horizon");
    assert!(
        warm[0] > plain[0] + 8,
        "warm far off, through the fog: {warm:?} for plain {plain:?}"
    );
    assert!(glowing(&from_above) > 0);
}

#[test]
#[ignore = "needs a GPU"]
fn inside_a_cave_its_rock_is_drawn_all_round() {
    let ground = crate::testworld::fixture_ground();
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(ground));
    // In the fixture's domed cave, under the ground.
    let camera = Camera {
        at: Vec3::new(550.0, -16.0, 438.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    assert!(!renderer.busy());
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/cave.png")).unwrap();
    }
    // Dim rock everywhere, in the caves' cool light: no sky, no grass.
    for (x, y) in [(0, 0), (319, 0), (160, 90), (0, 179), (319, 179), (160, 10)] {
        let [r, g, b, _] = image.get_pixel(x, y).0;
        assert!(r < 160 && g < 160 && b < 160, "({x}, {y}) is bright: {r} {g} {b}");
        assert!(b <= r + 24 && g <= r + 8, "({x}, {y}) isn't rock: {r} {g} {b}");
    }
    // And it's shaded, not one flat colour.
    let row: Vec<u8> = (0..320).map(|x| image.get_pixel(x, 40).0[0]).collect();
    let (lo, hi) = (row.iter().min().unwrap(), row.iter().max().unwrap());
    assert!(hi - lo > 4, "flat rock, {lo} to {hi}");
    // In a warm, bright atmosphere it's lit warmer and brighter.
    let mean = |image: &image::RgbaImage| {
        let sum = image
            .pixels()
            .fold([0u64; 3], |s, p| [0, 1, 2].map(|i| s[i] + u64::from(p.0[i])));
        sum.map(|c| c / u64::from(image.width() * image.height()))
    };
    let plain = mean(&image);
    let warm: wanderdelve_world::atmospheres::Atmosphere =
        serde_json::from_value(serde_json::json!({"light": "#ff6020", "strength": 2.0, "fog": "#300800"}))
            .unwrap();
    renderer.air.cave = warm.whole();
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let lit = mean(&picture.read(&gpu));
    assert!(
        lit[0] > lit[2] * 2 && lit[0] > plain[0],
        "warm and brighter: {lit:?} after {plain:?}"
    );
}

/// Where `FarCave`'s floor is: well out on a continent.
const FAR: [f32; 3] = [15276.0, -50.0, 19116.0];

/// The lawn over a cave with a flat floor of jagged rock at `FAR`.
struct FarCave;

/// `FarCave` with a wall in place of its floor, facing south, its normals rounded upward as they
/// are at a wall's foot.
struct FarWall;

impl crate::ground::TileSource for FarWall {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        FarCave.tile(tx, tz)
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        FarCave.caves()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        let mut mesh = FarCave.cave_mesh(slug)?;
        for v in &mut mesh {
            v.at = [v.at[0], FAR[1] + (v.at[2] - FAR[2] + 40.0) / 2.0, FAR[2]];
            v.normal = [0.0, 0.8, -0.6];
            v.looks = crate::ground::caves::looks_of(&CaveTheme::plain(false));
        }
        Some(mesh)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        FarCave.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        FarCave.near_caves(x, z)
    }
    fn ground_textures(&self) -> Option<std::sync::Arc<GroundTextures>> {
        Some(chequered())
    }
}

#[test]
#[ignore = "needs a GPU"]
fn at_a_walls_foot_its_texture_isnt_stretched() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(FarWall));
    let camera = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 15.0, -15.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 50.0,
        aspect: 320.0 / 180.0,
    };
    let image = shot(&gpu, &mut renderer, &camera, "cave-wall-foot");
    let grey = |x: u32, y: u32| i32::from(image.get_pixel(x, y).0[1]);
    let edges = |dx: u32, dy: u32| {
        (0..176)
            .flat_map(|y| (0..316).map(move |x| (x, y)))
            .filter(|&(x, y)| (grey(x, y) - grey(x + dx, y + dy)).abs() > 8)
            .count()
    };
    let (across, down) = (edges(2, 0), edges(0, 2));
    assert!(across > 1000, "its texture shows: {across} edges");
    assert!(down * 2 > across, "streaks: {across} edges across, {down} down");
}

impl crate::ground::TileSource for FarCave {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        let [x, y, z] = FAR;
        vec![crate::ground::tiles::CaveNetwork {
            slug: "far".into(),
            bounds: [x - 40.0, y, z - 40.0, x + 40.0, y + 30.0, z + 40.0],
            version: 1,
        }]
    }
    fn cave_mesh(&self, _slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        let corners = [(-40, -40), (-40, 40), (40, 40), (-40, -40), (40, 40), (40, -40)];
        let vertex = |(dx, dz): (i32, i32)| crate::ground::caves::CaveVertex {
            at: [FAR[0] + dx as f32, FAR[1], FAR[2] + dz as f32],
            theme: 0.0,
            normal: [0.0, 1.0, 0.0],
            day: 0.0,
            color: [0.6; 3],
            ground: 0.0,
            ground_color: [0.3; 3],
            looks: [-1.0; 3],
            vary: [-1.0; 3],
            other: [0.0; 3],
            mix: 0.0,
        };
        Some(corners.into_iter().map(vertex).collect())
    }
    fn cave_air(&self, _x: f64, _z: f64) -> Vec<[f64; 2]> {
        vec![[f64::from(FAR[1]), f64::from(FAR[1]) + 30.0]]
    }
    fn near_caves(&self, _x: f64, _z: f64) -> bool {
        true
    }
}

/// `FarCave` with a rolling floor, swells 2 ft high, and decals laid over it.
struct DecalCave;

/// `DecalCave`'s floor's height at (x, z) from `FAR`.
fn rolling(x: f32, z: f32) -> f32 {
    1.0 * (x / 4.0).sin() * (z / 5.0).cos() + 0.6 * (x / 2.3 + z / 3.1).sin()
}

impl crate::ground::TileSource for DecalCave {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        FarCave.tile(tx, tz)
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        FarCave.caves()
    }
    fn cave_mesh(&self, _slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        let step = 1.0f32;
        let vertex = |x: f32, z: f32| {
            let h = rolling(x, z);
            let e = 0.05;
            let n = glam::Vec3::new(
                rolling(x - e, z) - rolling(x + e, z),
                2.0 * e,
                rolling(x, z - e) - rolling(x, z + e),
            )
            .normalize();
            crate::ground::caves::CaveVertex {
                at: [FAR[0] + x, FAR[1] + h, FAR[2] + z],
                theme: 0.0,
                normal: n.to_array(),
                color: [0.55; 3],
                ground_color: [0.3; 3],
                looks: [-1.0; 3],
                vary: [-1.0; 3],
                ..Default::default()
            }
        };
        // Each 1 ft cell's two triangles, wound to face up.
        let mut cells = Vec::new();
        let mut x = -30.0;
        while x < 30.0 {
            let mut z = -30.0;
            while z < 30.0 {
                let (x1, z1) = (x + step, z + step);
                cells.extend([vertex(x, z), vertex(x, z1), vertex(x1, z1)]);
                cells.extend([vertex(x, z), vertex(x1, z1), vertex(x1, z)]);
                z = z1;
            }
            x += step;
        }
        Some(cells)
    }
    fn cave_decals(&self, _slug: &str) -> Vec<crate::ground::cave_decals::Decal> {
        let lava = Some([1.0, 0.25, 0.04, 0.9]);
        let runes = Some([0.35, 0.15, 1.0, 0.8]);
        let decal = |x: f32, z: f32, size: f32, mark: usize, glow| crate::ground::cave_decals::Decal {
            at: [FAR[0] + x, FAR[1] + rolling(x, z), FAR[2] + z],
            facing: [0.0, -1.0, 0.0],
            up: [0.3, 0.0, -1.0],
            size: [size, size],
            depth: 3.0,
            look: crate::ground::cave_decals::decal_layer(0, mark),
            glow,
        };
        vec![
            decal(-4.0, 6.0, 8.0, 0, lava),
            decal(4.0, 10.0, 6.0, 1, runes),
            decal(-1.0, 16.0, 7.0, 3, lava),
            decal(7.0, 3.0, 5.0, 4, None),
        ]
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        FarCave.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        FarCave.near_caves(x, z)
    }
}

#[test]
#[ignore = "needs a GPU"]
fn decals_lie_over_a_caves_rolling_floor_and_their_seams_glow() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 7.0, -6.0),
        heading: 0.0,
        tilt: -30.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(DecalCave));
    let image = shot(&gpu, &mut renderer, &camera, "cave-decals");
    let glowing = image
        .pixels()
        .filter(|p| p.0[0] > 170 && u16::from(p.0[0]) > u16::from(p.0[2]) + 90)
        .count();
    assert!(glowing > 100, "{glowing} glowing");
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        for (name, at, heading, tilt) in [
            ("cave-decals-big", Vec3::new(0.0, 7.0, -6.0), 0.0, -30.0),
            ("cave-decals-low", Vec3::new(-12.0, 2.5, 2.0), 70.0, -10.0),
        ] {
            let view = Camera {
                at: Vec3::from(FAR) + at,
                heading,
                tilt,
                aspect: 16.0 / 9.0,
                ..camera
            };
            renderer.settle(&gpu, &view);
            let picture = Offscreen::new(&gpu, 960, 540);
            renderer.draw(&gpu, &view, &picture.view(), (960, 540));
            picture.read(&gpu).save(format!("{dir}/{name}.png")).unwrap();
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_flat_cave_floor_far_out_has_no_speckles_up_close() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(FarCave));
    let camera = Camera {
        at: Vec3::from(FAR) + Vec3::Y,
        heading: 200.0,
        tilt: -75.0,
        fov: 30.0,
        aspect: 320.0 / 180.0,
    };
    let image = shot(&gpu, &mut renderer, &camera, "cave-far-floor");
    let grey = |x: u32, y: u32| i32::from(image.get_pixel(x, y).0[1]);
    assert!(grey(160, 90) > 30, "the floor's drawn: {}", grey(160, 90));
    let speckles = (0..180)
        .flat_map(|y| (1..320).map(move |x| (x, y)))
        .filter(|&(x, y)| (grey(x, y) - grey(x - 1, y)).abs() > 6)
        .count();
    assert_eq!(speckles, 0, "speckles on a smooth floor");
}

/// What's drawn from `camera`, in a picture 320 by 180, saved as `name` where asked.
fn shot(gpu: &Gpu, renderer: &mut Renderer, camera: &Camera, name: &str) -> image::RgbaImage {
    renderer.settle(gpu, camera);
    let picture = Offscreen::new(gpu, 320, 180);
    renderer.draw(gpu, camera, &picture.view(), (320, 180));
    let image = picture.read(gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/{name}.png")).unwrap();
    }
    image
}

#[test]
#[ignore = "needs a GPU"]
fn in_the_rock_a_caves_shape_shows_in_the_dark_and_the_ground_overhead() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(crate::testworld::fixture_ground()));
    renderer.within = crate::Within::Rock;
    // Beside the fixture's domed cave.
    let mut camera = Camera {
        at: Vec3::new(550.0, -16.0, 640.0),
        heading: 180.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let image = shot(&gpu, &mut renderer, &camera, "in-rock");
    let grey = |p: &[u8; 4]| p[0] > 12 && p[0].abs_diff(p[1]) < 3 && p[1].abs_diff(p[2]) < 3;
    let cave = image.pixels().filter(|p| grey(&p.0)).count();
    assert!(cave > 400, "the cave's outline, {cave} pixels");
    // Nothing under it but the dark.
    for x in [0, 160, 319] {
        assert_eq!(image.get_pixel(x, 179).0, [0, 0, 0, 255]);
    }
    camera.tilt = 60.0;
    let [r, g, b, _] = shot(&gpu, &mut renderer, &camera, "in-rock-up")
        .get_pixel(160, 90)
        .0;
    assert!(r > g && g > b && r > 40, "earth overhead, {r} {g} {b}");
}

#[test]
#[ignore = "needs a GPU"]
fn under_water_whats_far_off_is_lost_in_the_murk() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Lake(0)));
    renderer.within = crate::Within::Water;
    for fogged in [true, false] {
        renderer.fogged = fogged;
        let camera = Camera {
            at: Vec3::new(100.0, -3.0, 100.0),
            heading: 0.0,
            tilt: -10.0,
            fov: 60.0,
            aspect: 320.0 / 180.0,
        };
        let image = shot(&gpu, &mut renderer, &camera, "under-water");
        // Level with the camera it's all the murk's own colour.
        let far = image.get_pixel(160, 65).0;
        for (got, want) in far.iter().zip([0x1d, 0x4f, 0x5c]) {
            assert!(got.abs_diff(want) < 4, "{far:?}");
        }
        let near = image.get_pixel(160, 179).0;
        assert_ne!(near, far, "the bed near you shows");
    }
}

/// Nowhere at all: no ground, sky or sea.
struct Nowhere;

impl crate::ground::TileSource for Nowhere {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn has_outside(&self) -> bool {
        false
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_place_with_no_outside_has_the_dark_round_it_and_no_sky_or_sea() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Nowhere));
    let camera = Camera {
        at: Vec3::new(100.0, 12.0, 100.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let image = shot(&gpu, &mut renderer, &camera, "nowhere");
    for (x, y) in [(160, 5), (20, 90), (160, 175)] {
        let seen = image.get_pixel(x, y).0;
        assert!(seen[..3].iter().all(|&c| c < 12), "{seen:?} at {x}, {y}");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn down_a_tunnel_under_sea_level_its_floor_shows_and_the_day_through_its_mouth() {
    let (_dir, ground) = crate::testworld::ground_with(&mut crate::testworld::fixture_with_mouth());
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(ground));
    // Down the fixture's tunnel, its floor a few feet under sea level, looking back up to its mouth.
    let camera = Camera {
        at: Vec3::new(538.0, 0.5, 345.0),
        heading: 180.0,
        tilt: 5.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/tunnel.png")).unwrap();
    }
    // The floor at the bottom, not the open sea.
    let [r, g, b, _] = image.get_pixel(160, 170).0;
    assert!(b <= r + 24 && g <= r + 8, "the sea's over the floor: {r} {g} {b}");
    // The sky through the mouth, up ahead.
    let sky = (0..320)
        .flat_map(|x| (0..60).map(move |y| (x, y)))
        .map(|(x, y)| image.get_pixel(x, y).0)
        .filter(|p| p[2] > 180 && p[2] > p[0] + 60)
        .count();
    assert!(sky > 500, "{sky} pixels of sky");
}

#[test]
#[ignore = "needs a GPU"]
fn draws_slabs_in_their_surfaces_pictures() {
    let ground = crate::testworld::fixture_ground();
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(ground));
    // Over the fixture's floorboards, looking along them to its brick wall.
    let camera = Camera {
        at: Vec3::new(115.0, 34.0, 545.0),
        heading: 180.0,
        tilt: -30.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    assert!(!renderer.busy());
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/slabs.png")).unwrap();
    }
    let count = |rows: std::ops::Range<u32>, f: &dyn Fn([u8; 4]) -> bool| {
        rows.flat_map(|y| (0..320).map(move |x| (x, y)))
            .filter(|&(x, y)| f(image.get_pixel(x, y).0))
            .count()
    };
    // The brick wall, red, up ahead, and the floorboards, brown, under it.
    let brick = count(10..50, &|p| p[0] > p[1] + 30 && p[0] > p[2] + 30);
    assert!(brick > 1000, "{brick} brick pixels");
    let boards = count(70..120, &|p| {
        p[0] > p[1] && p[1] > p[2] && p[0] < 160 && p[0] > p[2] + 25
    });
    assert!(boards > 8000, "{boards} board pixels");
}

/// The lawn, with a flight of stone stairs on it, its risers brick.
struct Stairs;

impl crate::ground::TileSource for Stairs {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }

    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<wanderdelve_ground::Slab> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        vec![
            wanderdelve_ground::Slab::read(serde_json::json!({
                "at": [100, 0, 100], "turn": [0, -35, 0], "kind": "stairs", "steps": 8,
                "outline": [[0, 0], [6, 0], [6, 12], [0, 12]], "thickness": 1,
                "surface": "stone", "risers": "brick",
            }))
            .unwrap(),
        ]
    }
}

#[test]
#[ignore = "needs a GPU"]
fn draws_a_flight_of_stairs_as_its_steps() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Stairs));
    // In front of the flight, a little above, looking up it.
    let camera = Camera {
        at: Vec3::new(103.0, 5.0, 95.0),
        heading: 0.0,
        tilt: -15.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/stairs.png")).unwrap();
    }
    let pixels: Vec<[u8; 4]> = image.pixels().map(|p| p.0).collect();
    // Brick risers facing us, and stone treads between them.
    let brick = pixels
        .iter()
        .filter(|p| p[0] > p[1] + 30 && p[0] > p[2] + 30)
        .count();
    let stone = pixels
        .iter()
        .filter(|p| p[0].abs_diff(p[1]) < 10 && p[1].abs_diff(p[2]) < 12 && p[0] > 90)
        .count();
    assert!(brick > 1500, "{brick} brick pixels");
    assert!(stone > 1500, "{stone} stone pixels");
}

/// The lawn with a brick cottage standing on it, its anchor this high.
struct Cottage(f64);

/// The lawn with the brick cottage less its loft, stairs and lamps, under its roof or open to the
/// sky.
struct OneRoom {
    roofed: bool,
}

impl crate::ground::TileSource for OneRoom {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }

    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        Cottage(0.0)
            .plate_structures(px, pz)
            .into_iter()
            .map(|(p, s)| {
                let mut room = (*s).clone();
                if !self.roofed {
                    room.roofs.clear();
                }
                room.floors.truncate(1);
                room.floors[0].lights.clear();
                room.connections.clear();
                (p, std::sync::Arc::new(room))
            })
            .collect()
    }
}

impl crate::ground::TileSource for Cottage {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }

    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
        let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let mut plan = file["structures"]["cottage"].clone();
        plan["theme"] = "brick".into();
        let placement = wanderdelve_ground::Placement {
            id: "strc0001".into(),
            structure: "stru0001".into(),
            at: [100.0, self.0, 100.0],
            ..Default::default()
        };
        vec![(
            placement,
            std::sync::Arc::new(crate::structures::themes::stock_worn(
                serde_json::from_value(plan).unwrap(),
            )),
        )]
    }
}

/// The lawn with the cottage, its windows translucent, shining this color by themselves.
struct Milky(Option<&'static str>);

impl crate::ground::TileSource for Milky {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }

    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        let mut placed = Cottage(0.0).plate_structures(px, pz);
        for (_, plan) in &mut placed {
            let plan = std::sync::Arc::make_mut(plan);
            for o in plan.floors[0].walls.iter_mut().flat_map(|w| &mut w.openings) {
                o.translucent = o.glass;
                o.shines = self.0.map(String::from);
            }
        }
        placed
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_translucent_window_is_bright_by_day_and_dark_by_night_unless_it_shines() {
    use crate::day_night::{MIDDAY, MIDNIGHT, sky_at};
    let gpu = Gpu::headless().unwrap();
    // Indoors, looking out at the north wall's window.
    let camera = Camera {
        at: Vec3::new(114.0, 7.0, 108.0),
        heading: 180.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let seen = |shines: Option<&'static str>, cycles: f64, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(Milky(shines)));
        renderer.sky = crate::sky::Sky::at(&sky_at(cycles));
        let image = shot(&gpu, &mut renderer, &camera, name);
        image.get_pixel(160, 90).0.map(i32::from)
    };
    let day = seen(None, MIDDAY, "pane-day");
    let night = seen(None, MIDNIGHT, "pane-night");
    let red = seen(Some("#ff2000"), MIDNIGHT, "pane-shining");
    assert!(day[1] > night[1] + 40, "{day:?} by day, {night:?} by night");
    assert!((day[0] - day[1]).abs() < 40, "milky, not the lawn: {day:?}");
    assert!(red[0] > night[0] + 60 && red[0] > red[1] + 40, "{red:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn draws_a_structures_walls_in_its_themes_surfaces() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Cottage(0.0)));
    // Outside its north wall, looking at its window.
    let camera = Camera {
        at: Vec3::new(114.0, 7.0, 88.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/structure.png")).unwrap();
    }
    let pixels: Vec<[u8; 4]> = image.pixels().map(|p| p.0).collect();
    // Brick outside, and through the window and the doorway beyond it, the lawn.
    let brick = pixels
        .iter()
        // By hue, as the wall's a little shaded under the eaves.
        .filter(|p| {
            p[0] > 30 && f32::from(p[0]) > f32::from(p[1]) * 1.4 && f32::from(p[0]) > f32::from(p[2]) * 1.4
        })
        .count();
    let lawn = pixels
        .iter()
        .filter(|p| p[1] as i32 > p[0] as i32 + 10 && p[1] as i32 > p[2] as i32 + 40)
        .count();
    assert!(brick > 8000, "{brick} brick pixels");
    // The lawn wears its features' paint, grass with paler patches, so not every pixel is as green.
    assert!(lawn > 100, "{lawn} lawn pixels");
}

#[test]
#[ignore = "needs a GPU"]
fn a_structures_walls_are_darker_inside_where_the_day_doesnt_reach() {
    let gpu = Gpu::headless().unwrap();
    // Its wall along z = 100 from inside, roofed and open to the sky, with no lamps, nor a
    // stairwell for the sky's light to spill down.
    let look = |source: crate::ground::loader::Shared, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(source);
        let (at, heading) = (Vec3::new(108.0, 5.0, 112.0), 180.0);
        let camera = Camera {
            at,
            heading,
            tilt: 0.0,
            fov: 60.0,
            aspect: 1.0,
        };
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 128, 128);
        renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let open = look(std::sync::Arc::new(OneRoom { roofed: false }), "day-open");
    let roofed = look(std::sync::Arc::new(OneRoom { roofed: true }), "day-roofed");
    // A patch of wall low down, clear of its window.
    let bright = |image: &image::RgbaImage| {
        let mut sum = 0.0;
        for y in 80..100 {
            for x in 54..74 {
                let p = image.get_pixel(x, y).0;
                sum += f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2]);
            }
        }
        sum / 400.0
    };
    let (open, roofed) = (bright(&open), bright(&roofed));
    // Near its window and door, some of the day still comes in.
    assert!(roofed < open * 0.85, "roofed {roofed} vs open {open}");
}

#[test]
#[ignore = "needs a GPU"]
fn leaves_the_ground_out_where_a_structure_stands() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    // Sunk 1.5 ft into the lawn, so but for the hole, the grass would cover its floor.
    renderer.ground = Some(std::sync::Arc::new(Cottage(-1.5)));
    // Inside it, looking down at its floor.
    let camera = Camera {
        at: Vec3::new(124.0, 5.0, 112.0),
        heading: 90.0,
        tilt: -60.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/ground-hole.png")).unwrap();
    }
    let pixels: Vec<[u8; 4]> = image.pixels().map(|p| p.0).collect();
    let lawn = pixels
        .iter()
        .filter(|p| p[1] as i32 > p[0] as i32 + 10 && p[1] as i32 > p[2] as i32 + 40)
        .count();
    let boards = pixels
        .iter()
        // By hue, as the room's out of the day.
        .filter(|p| {
            p[0] > 20 && f32::from(p[0]) > f32::from(p[1]) * 1.15 && f32::from(p[1]) > f32::from(p[2]) * 1.05
        })
        .count();
    assert!(lawn < 500, "{lawn} lawn pixels");
    assert!(boards > 20000, "{boards} floorboard pixels");
}

/// The lake, with a ship afloat on it, its hull open to the sky and dry inside.
struct Boat;

impl crate::ground::TileSource for Boat {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lake(0).tile(tx, tz)
    }
    fn water_level(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        let plan = serde_json::json!({
            "id": "ship", "kind": "ship", "hull": {"shape": "carrack", "scale": 1}, "floors": []
        });
        let placement = wanderdelve_ground::Placement {
            id: "ship".into(),
            structure: "ship".into(),
            at: [100.0, 0.0, 100.0],
            ..Default::default()
        };
        vec![(
            placement,
            std::sync::Arc::new(crate::structures::themes::stock_worn(
                serde_json::from_value(plan).unwrap(),
            )),
        )]
    }
}

#[test]
#[ignore = "needs a GPU"]
fn no_water_shows_inside_a_ships_hull() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Boat));
    let camera = Camera {
        at: Vec3::new(100.0, 70.0, 100.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/boat.png")).unwrap();
    }
    // The wood in the middle, warm, and the water round it, blue.
    let [r, g, b, _] = image.get_pixel(160, 90).0;
    assert!(r > b, "wood in the middle, got {r} {g} {b}");
    let [r, g, b, _] = image.get_pixel(5, 5).0;
    assert!(b > r, "water at the edge, got {r} {g} {b}");
}

/// A dungeon-themed room on the lawn, a doorway in its north wall and a floor over it, and a lamp
/// or not in its middle, shining at night.
struct Dungeon(bool);

impl crate::ground::TileSource for Dungeon {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        let mut objects = LampLawn(self.0).placed_objects(tx, tz);
        for o in &mut objects {
            o.at = [115.0, 0.0, 112.0];
        }
        objects
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        LampLawn(self.0).object_recipe(kind)
    }
    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        let plan = serde_json::json!({
            "id": "box", "theme": "dungeon", "floors": [
                {"id": "ground", "y": 0, "height": 10, "areas": [[[0, 0], [30, 0], [30, 24], [0, 24]]],
                 "walls": [
                    {"from": [0, 0], "to": [30, 0], "openings": [{"type": "doorway", "along": 13, "width": 4, "height": 8}]},
                    {"from": [30, 0], "to": [30, 24]}, {"from": [30, 24], "to": [0, 24]}, {"from": [0, 24], "to": [0, 0]}
                 ]},
                {"id": "upper", "y": 10, "height": 10, "areas": [[[0, 0], [30, 0], [30, 24], [0, 24]]], "walls": []}
            ]
        });
        let placement = wanderdelve_ground::Placement {
            id: "box".into(),
            structure: "box".into(),
            at: [100.0, 0.0, 100.0],
            ..Default::default()
        };
        vec![(
            placement,
            std::sync::Arc::new(crate::structures::themes::stock_worn(
                serde_json::from_value(plan).unwrap(),
            )),
        )]
    }
}

/// The dungeon room alone, as a dungeon's ground is: no ground, and no outside.
struct Walled;

impl crate::ground::TileSource for Walled {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn has_outside(&self) -> bool {
        false
    }
    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        Dungeon(false).plate_structures(px, pz)
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_dungeon_is_dark_round_its_structures_or_has_a_sky_over_scenery() {
    use crate::scenery::{Backdrop, Scenery};
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Walled));
    // Out past the room, looking at it over what's round it.
    let camera = Camera {
        at: Vec3::new(115.0, 20.0, 40.0),
        heading: 0.0,
        tilt: -8.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let mut draw = |backdrop: Option<Backdrop>, name: &str| {
        renderer.backdrop = backdrop;
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let dark = draw(None, "dungeon-dark");
    let plain = draw(
        Some(Backdrop {
            scenery: Scenery::Plain,
            extent: [100.0, 100.0, 130.0, 124.0],
            foot_ft: 0.0,
        }),
        "dungeon-plain",
    );
    let bright = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    let (sky, ground) = ((160, 5), (20, 170));
    for at in [sky, ground] {
        assert!(bright(dark.get_pixel(at.0, at.1).0) < 60, "dark round it");
    }
    let [r, _, b, _] = plain.get_pixel(sky.0, sky.1).0;
    assert!(b > r && bright([r, 0, b, 0]) > 150, "a sky over it: {r} {b}");
    let [r, g, b, _] = plain.get_pixel(ground.0, ground.1).0;
    assert!(g > b && g > 40, "a plain under it: {r} {g} {b}");
    // At its own times of day, darker by night.
    let backdrop = renderer.backdrop;
    let mut at = |time, name: &str| {
        renderer.sky = crate::sky::Sky::at(&crate::day_night::sky_at(
            crate::day_night::at_time(time).unwrap(),
        ));
        renderer.backdrop = backdrop;
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    use wanderdelve_world::dungeons::SkyTime;
    let noon = at(SkyTime::Noon, "dungeon-noon");
    at(SkyTime::Dawn, "dungeon-dawn");
    at(SkyTime::Dusk, "dungeon-dusk");
    let midnight = at(SkyTime::Midnight, "dungeon-midnight");
    let ground_of = |image: &image::RgbaImage| bright(image.get_pixel(ground.0, ground.1).0);
    assert!(ground_of(&midnight) < ground_of(&noon), "darker by night");
}

#[test]
#[ignore = "needs a GPU"]
fn a_dungeons_mountains_and_forests_rise_round_it_past_where_its_plain_is_flat() {
    use crate::scenery::{Backdrop, Scenery};
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Walled));
    renderer.sky = crate::sky::Sky::at(&crate::day_night::sky_at(
        crate::day_night::at_time(wanderdelve_world::dungeons::SkyTime::Afternoon).unwrap(),
    ));
    // On its roof, looking out over what's round it.
    let camera = Camera {
        at: Vec3::new(115.0, 40.0, 112.0),
        heading: 200.0,
        tilt: 2.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let mut draw = |scenery: Scenery| {
        renderer.backdrop = Some(Backdrop {
            scenery,
            extent: [100.0, 100.0, 130.0, 124.0],
            foot_ft: 0.0,
        });
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image
                .save(format!("{dir}/scenery-{}.png", scenery.name()))
                .unwrap();
        }
        image
    };
    let plain = draw(Scenery::Plain);
    // How many of the pixels over the plain's horizon aren't the plain's sky.
    let over = |image: &image::RgbaImage| {
        let mut n = 0;
        for y in 50..95 {
            for x in 0..320 {
                let (a, b) = (image.get_pixel(x, y).0, plain.get_pixel(x, y).0);
                let gap: i32 = (0..3).map(|k| (i32::from(a[k]) - i32::from(b[k])).abs()).sum();
                n += i32::from(gap > 30);
            }
        }
        n
    };
    for scenery in [Scenery::Mountains, Scenery::PineMountains, Scenery::DeepForest] {
        let image = draw(scenery);
        assert!(over(&image) > 1000, "{scenery:?} stands up over the horizon");
    }
    // The island in its sea: blue round it, under the horizon.
    let island = draw(Scenery::TinyIsland);
    let [r, _, b, _] = island.get_pixel(160, 110).0;
    assert!(b > r + 20, "the sea round it: {r} {b}");
    // The space rock: under its edge, only the sky.
    let rock = draw(Scenery::SpaceRock);
    let [r, g, b, _] = rock.get_pixel(160, 150).0;
    assert!(b > g && b > r, "the sky under its edge: {r} {g} {b}");
    // Seen from off it, a rock under the room.
    let off = Camera {
        at: Vec3::new(260.0, -10.0, 112.0),
        heading: 270.0,
        tilt: -6.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &off);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &off, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image
            .save(format!("{dir}/scenery-space-rock-from-off.png"))
            .unwrap();
    }
    let [r, g, b, _] = image.get_pixel(160, 110).0;
    assert!(r >= b, "rock, not sky, under the room: {r} {g} {b}");
}

#[test]
#[ignore = "needs a GPU"]
fn draws_the_marks_a_structures_theme_scatters() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Dungeon(false)));
    // Inside the dungeon, looking down at its floor.
    let camera = Camera {
        at: Vec3::new(115.0, 8.0, 104.0),
        heading: 0.0,
        tilt: -45.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 320, 180);
    renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/marks.png")).unwrap();
    }
    // Blood and straw on its grey stone.
    // By hue, as the room's out of the day.
    let red = image
        .pixels()
        .filter(|p| p[0] > 40 && u16::from(p[0]) > u16::from(p[1]) * 2)
        .count();
    let straw = image
        .pixels()
        .filter(|p| {
            p[0] > 60 && f32::from(p[1]) > f32::from(p[0]) * 0.7 && f32::from(p[2]) < f32::from(p[1]) * 0.6
        })
        .count();
    assert!(red > 50, "{red} red pixels");
    assert!(straw > 50, "{straw} straw pixels");
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamp_lights_the_marks_round_it_at_night() {
    use crate::day_night::{MIDDAY, MIDNIGHT, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(115.0, 8.0, 104.0),
        heading: 0.0,
        tilt: -45.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let draw = |lamp: bool, hour: f64, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(Dungeon(lamp)));
        renderer.sky = Sky::at(&sky_at(hour));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let day = draw(false, MIDDAY, "marks-day");
    let dark = draw(false, MIDNIGHT, "marks-dark");
    let lit = draw(true, MIDNIGHT, "marks-lamp");
    // Blood, told from the stone by its red by day, takes the lamp's light.
    let blood: Vec<(i32, i32)> = day
        .pixels()
        .zip(dark.pixels().zip(lit.pixels()))
        .filter(|(p, _)| p[0] > 40 && u16::from(p[0]) > u16::from(p[1]) * 2)
        .map(|(_, (d, l))| (i32::from(d[0]), i32::from(l[0])))
        .collect();
    assert!(blood.len() > 50, "{} pixels of blood", blood.len());
    let brighter = blood.iter().filter(|(d, l)| *l > d + 20).count();
    assert!(brighter * 2 > blood.len(), "{brighter} of {}", blood.len());
}

#[test]
#[ignore = "needs a GPU"]
fn ability_particles_glow_over_the_sky_while_they_last() {
    use crate::particles::{ParticleSpec, Particles};
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 10.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let draw = |renderer: &mut Renderer| {
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        picture.read(&gpu)
    };
    let plain = draw(&mut renderer);
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Particles::default()));
    {
        let mut field = shared.lock().unwrap();
        let ahead = Vec3::new(0.0, 9.0, 30.0);
        let fire = [[1.0, 0.42, 0.13], [1.0, 0.82, 0.25]];
        let flare = ParticleSpec::stock("flare").unwrap();
        field.emit(&flare, 2, ahead, fire, Vec3::Y, None);
        let sparks = ParticleSpec::stock("sparks").unwrap();
        field.emit(&sparks, 45, ahead, fire, Vec3::Y, Some(0.0));
        field.time = 0.12;
    }
    renderer.particles = Some(shared.clone());
    let lit = draw(&mut renderer);
    std::fs::create_dir_all("../../target/screens").unwrap();
    lit.save("../../target/screens/particles.png").unwrap();
    let (x, y) = (camera.to_screen(Vec3::new(0.0, 9.0, 30.0)).unwrap()
        * Vec3::new(160.0, -90.0, 0.0).truncate()
        + glam::Vec2::new(160.0, 90.0))
    .into();
    let (was, now) = (
        plain.get_pixel(x as u32, y as u32).0,
        lit.get_pixel(x as u32, y as u32).0,
    );
    let sum = |p: [u8; 4]| p[..3].iter().map(|&c| u32::from(c)).sum::<u32>();
    assert!(sum(now) > sum(was) + 60, "{was:?} to {now:?}");
    shared.lock().unwrap().time = 5.0;
    let gone = draw(&mut renderer);
    assert_eq!(gone.get_pixel(x as u32, y as u32).0, was);
}

#[test]
#[ignore = "needs a GPU"]
fn ability_shapes_show_over_the_sea() {
    use crate::shapes::{SHAPE_EFFECTS, ShapeSpec};
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    let camera = Camera {
        at: Vec3::new(0.0, 8.0, -30.0),
        heading: 0.0,
        tilt: -8.0,
        fov: 60.0,
        aspect: 2.0,
    };
    let draw = |renderer: &mut Renderer| {
        let picture = Offscreen::new(&gpu, 720, 360);
        renderer.draw(&gpu, &camera, &picture.view(), (720, 360));
        picture.read(&gpu)
    };
    let plain = draw(&mut renderer);
    let colors = [[0.44, 0.78, 1.0], [1.0, 1.0, 1.0]];
    let mut shapes = Vec::new();
    for (n, name) in SHAPE_EFFECTS.iter().enumerate() {
        let spec = ShapeSpec::stock(name).unwrap();
        let at = Vec3::new(-24.0 + 6.0 * n as f32, 0.0, 0.0);
        let to = (*name == "beam").then_some(at + Vec3::new(0.0, 8.0, 0.0));
        shapes.extend(spec.draws(0.45, 0.3, 1.0, at, to, glam::Quat::IDENTITY, 6.0, 0.5, colors));
    }
    // Laid over the sea's flat, nearer.
    let flat = |_: f32, _: f32| Some(-2.0);
    for (n, name) in crate::shapes::DECALS.iter().enumerate() {
        let spec = ShapeSpec::stock(name).unwrap();
        let at = Vec3::new(8.0 - 16.0 * n as f32, -2.0, -12.0);
        let meshes = spec.decal_meshes(0.8, at, &flat);
        shapes.extend(spec.decal_draws(0.3, 1.0, at, &meshes, colors));
    }
    // A slice of an area ahead of where it's centred, turned away from the camera.
    let (center, turn) = (Vec3::new(0.0, -2.0, -14.0), -std::f32::consts::FRAC_PI_2);
    let slice = std::sync::Arc::new(crate::shapes::disc(6.0, 0.0, -0.5, 1.0, center, turn, &flat));
    shapes.push(crate::shapes::area(slice, center, turn, [1.0, 0.4, 0.1], 0.35));
    renderer.shapes = Some(std::sync::Arc::new(std::sync::Mutex::new(shapes)));
    let lit = draw(&mut renderer);
    std::fs::create_dir_all("../../target/screens").unwrap();
    lit.save("../../target/screens/shapes.png").unwrap();
    // The area's orange, where it lies.
    let spot = camera.to_screen(Vec3::new(0.0, -1.8, -10.0)).unwrap();
    let (x, y) = ((spot.x + 1.0) * 360.0, (1.0 - spot.y) * 180.0);
    let area = lit.get_pixel(x as u32, y as u32).0;
    assert!(area[0] > area[2], "the area at {x}, {y} is {area:?}");
    let changed = plain.pixels().zip(lit.pixels()).filter(|(a, b)| a != b).count();
    assert!(changed > 2000, "{changed} pixels changed");
}

/// A flat lawn at height 0, with a lamp or not standing at (100, 100), shining 15 ft at night.
struct LampLawn(bool);

impl crate::ground::TileSource for LampLawn {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        if !self.0 || (tx, tz) != (0, 0) {
            return Vec::new();
        }
        vec![crate::ground::tiles::PlacedObject {
            kind: "lamp".into(),
            at: [100.0, 0.0, 100.0],
            yaw: 0.0,
            tilt: 0.0,
            spin: 0.0,
            scale: 1.0,
            height: 1.0,
            looks: None,
            night: None,
            only_for: None,
        }]
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        let lamp = br##"{"palette": [{"color": "#555555"}], "pieces": [{"type": "box", "size": [0.3, 0.3, 0.3], "at": [0, 0.15, 0]}],
            "light": {"color": "#ffb060", "night": true, "radius": 15, "strength": 1.5, "at": [0, 6, 0]}}"##;
        (kind == "lamp").then(|| std::sync::Arc::new(crate::objects::recipe::Recipe::parse(lamp).unwrap()))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamp_lights_the_ground_round_it_warm_at_night_and_hardly_by_day() {
    use crate::day_night::{MIDDAY, MIDNIGHT, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(100.0, 40.0, 100.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let draw = |lamp: bool, cycles: f64, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(LampLawn(lamp)));
        renderer.sky = Sky::at(&sky_at(cycles));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 128, 128);
        renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        let at = |x: u32, y: u32| image.get_pixel(x, y).0.map(i32::from);
        (at(64, 54), at(2, 2), renderer.lights.lights)
    };
    let (dark_middle, dark_corner, none) = draw(false, MIDNIGHT, "lamp-none");
    let (lit_middle, lit_corner, one) = draw(true, MIDNIGHT, "lamp-night");
    assert_eq!((none, one), (0, 1));
    // Brighter under the lamp, and warm: more red than blue, though the night's grading greys
    // dim light.
    assert!(
        lit_middle[0] > dark_middle[0] + 20,
        "{lit_middle:?} vs {dark_middle:?}"
    );
    assert!(lit_middle[0] > lit_middle[2] + 5, "{lit_middle:?}");
    // Past its reach, as dark as without it.
    assert!(
        (lit_corner[0] - dark_corner[0]).abs() <= 2,
        "{lit_corner:?} vs {dark_corner:?}"
    );
    // A night light doesn't shine by day.
    let (day_lamp, _, _) = draw(true, MIDDAY, "lamp-day");
    let (day_none, _, _) = draw(false, MIDDAY, "lamp-day-none");
    assert!(
        (day_lamp[0] - day_none[0]).abs() <= 2,
        "{day_lamp:?} vs {day_none:?}"
    );
}

/// A lamp on a deck: a 30 ft square slab 2 ft up, the lamp in its middle.
struct LampDeck(bool);

impl crate::ground::TileSource for LampDeck {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        let mut objects = LampLawn(self.0).placed_objects(tx, tz);
        for o in &mut objects {
            o.at[1] = 2.0;
        }
        objects
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        LampLawn(self.0).object_recipe(kind)
    }
    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<wanderdelve_ground::Slab> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        vec![
            wanderdelve_ground::Slab::read(serde_json::json!({
                "at": [85, 2, 85], "turn": [0, 0, 0], "thickness": 1,
                "outline": [[0, 0], [30, 0], [30, 30], [0, 30]]
            }))
            .unwrap(),
        ]
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamp_on_a_deck_lights_the_deck_round_it_at_night() {
    use crate::day_night::{MIDNIGHT, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(100.0, 40.0, 100.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let draw = |lamp: bool, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(LampDeck(lamp)));
        renderer.sky = Sky::at(&sky_at(MIDNIGHT));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 128, 128);
        renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        let at = |x: u32, y: u32| image.get_pixel(x, y).0.map(i32::from);
        // Near the lamp on the deck, and at the deck's edge, past the light's reach.
        (at(64, 54), at(64, 18))
    };
    let (dark_near, dark_edge) = draw(false, "deck-none");
    let (lit_near, lit_edge) = draw(true, "deck-night");
    assert!(lit_near[0] > dark_near[0] + 20, "{lit_near:?} vs {dark_near:?}");
    // Warm: it adds more red than blue.
    assert!(
        lit_near[0] - dark_near[0] > lit_near[2] - dark_near[2] + 5,
        "{lit_near:?} vs {dark_near:?}"
    );
    assert!(
        (lit_edge[0] - dark_edge[0]).abs() <= 2,
        "{lit_edge:?} vs {dark_edge:?}"
    );
}

/// A lamp on a lawn, its light 6 ft over (100, 100), and a 3 ft crate standing at (104, 106).
struct LampCrate(bool);

impl crate::ground::TileSource for LampCrate {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        let mut objects = LampLawn(self.0).placed_objects(tx, tz);
        if (tx, tz) == (0, 0) {
            objects.push(crate::ground::tiles::PlacedObject {
                kind: "crate".into(),
                at: [104.0, 0.0, 106.0],
                yaw: 0.0,
                tilt: 0.0,
                spin: 0.0,
                scale: 1.0,
                height: 3.0,
                looks: None,
                night: None,
                only_for: None,
            });
        }
        objects
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        let crate_box =
            br##"{"palette": [{"color": "#aaaaaa"}], "pieces": [{"type": "box", "size": [3, 3, 3], "at": [0, 1.5, 0]}]}"##;
        if kind == "crate" {
            return Some(std::sync::Arc::new(
                crate::objects::recipe::Recipe::parse(crate_box).unwrap(),
            ));
        }
        LampLawn(self.0).object_recipe(kind)
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamp_lights_a_crate_beside_it_warm_at_night() {
    use crate::day_night::{MIDNIGHT, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    // Looking north at the crate's south face, which the lamp's in front of.
    let camera = Camera {
        at: Vec3::new(104.0, 3.0, 92.0),
        heading: 0.0,
        tilt: -5.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let draw = |lamp: bool, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(LampCrate(lamp)));
        renderer.sky = Sky::at(&sky_at(MIDNIGHT));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 128, 128);
        renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image.get_pixel(64, 64).0.map(i32::from)
    };
    let dark = draw(false, "crate-none");
    let lit = draw(true, "crate-night");
    assert!(lit[0] > dark[0] + 20, "{lit:?} vs {dark:?}");
    assert!(
        lit[0] - dark[0] > lit[2] - dark[2] + 5,
        "warm: {lit:?} vs {dark:?}"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamps_glow_shows_at_night_round_its_light() {
    use crate::day_night::{MIDNIGHT, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    // Looking north at the lamp's light, 6 ft over (100, 100), from 60 ft off.
    let camera = Camera {
        at: Vec3::new(100.0, 6.0, 40.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let draw = |lamp: bool, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(LampLawn(lamp)));
        renderer.sky = Sky::at(&sky_at(MIDNIGHT));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 128, 128);
        renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        let at = |x: u32, y: u32| image.get_pixel(x, y).0.map(i32::from);
        (at(64, 64), at(64, 40))
    };
    let (dark, dark_above) = draw(false, "glow-none");
    let (lit, lit_above) = draw(true, "glow-night");
    assert!(lit[0] > dark[0] + 30, "{lit:?} vs {dark:?}");
    assert!(lit[0] - dark[0] > lit[2] - dark[2], "warm: {lit:?} vs {dark:?}");
    // Its glow is a few feet across, not the whole sky.
    assert!(
        (lit_above[0] - dark_above[0]).abs() <= 3,
        "{lit_above:?} vs {dark_above:?}"
    );
}

/// The test world, with a crate on the floor of its domed cave, and a lamp lit only at night
/// before it, or not; its rock in a theme with textures, or as it is.
struct CaveLamp(
    crate::ground::loader::Shared,
    bool,
    Option<(CaveTheme, std::sync::Arc<GroundTextures>)>,
    /// Lava over the floor between the camera and the crate.
    bool,
);

impl crate::ground::tiles::TileSource for CaveLamp {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        self.0.tile(tx, tz)
    }
    fn platters(&self) -> wanderdelve_ground::platter::Platters {
        self.0.platters()
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        self.0.caves()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        let mut mesh = self.0.cave_mesh(slug)?;
        if let Some((theme, _)) = &self.2 {
            let plain = wanderdelve_ground::cave_themes::CaveTheme::plain(false);
            let floor = f32::from(plain.floor[0]) / 255.0;
            let unit = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
            let looks = crate::ground::caves::looks_of(theme);
            for v in mesh.iter_mut().filter(|v| v.ground == 0.0) {
                v.color = unit(if v.color[0] >= floor {
                    theme.floor
                } else {
                    theme.rock
                });
                (v.theme, v.looks) = (theme.grain_number() as f32, looks);
            }
        }
        Some(mesh)
    }
    fn ground_textures(&self) -> Option<std::sync::Arc<GroundTextures>> {
        self.2.as_ref().map(|(_, textures)| textures.clone())
    }
    fn mouth_rock(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::MouthRock> {
        self.0.mouth_rock(tx, tz)
    }
    fn cave_entrances(&self) -> std::sync::Arc<Vec<wanderdelve_ground::CaveEntrance>> {
        self.0.cave_entrances()
    }
    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<wanderdelve_ground::Slab> {
        self.0.plate_slabs(px, pz)
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.0.ground_height(x, z)
    }
    fn water_level(&self, x: f64, z: f64) -> Option<f64> {
        self.0.water_level(x, z)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        self.0.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        self.0.near_caves(x, z)
    }
    fn cave_water(&self, tile: (i64, i64)) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
        use wanderdelve_ground::cave_pools::{Liquid, Wet};
        if !self.3 {
            return Vec::new();
        }
        let floor = |x: f64, z: f64| {
            let air = self.0.cave_air(x + 2.0, z + 2.0);
            air.first().map(|s| s[0])
        };
        let mut out = Vec::new();
        for k in 0..4 {
            for i in -3..3 {
                let at = [550.0 + 4.0 * f64::from(i), 436.0 + 4.0 * f64::from(k)];
                if ((at[0] / 512.0).floor() as i64, (at[1] / 512.0).floor() as i64) != tile {
                    continue;
                }
                let Some(bottom) = floor(at[0], at[1]) else {
                    continue;
                };
                let wet = Wet {
                    bottom,
                    ceiling: bottom + 20.0,
                    level: bottom + 1.0,
                    liquid: Liquid::Lava,
                    flow: None,
                    pool: 0,
                    light: Default::default(),
                };
                out.push((at, wet));
            }
        }
        out
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        let at: [f64; 3] = [550.0, -20.0, 450.0];
        let here = (at[0] / 512.0).floor() as i64 == tx && (at[2] / 512.0).floor() as i64 == tz;
        let mut objects = self.0.placed_objects(tx, tz);
        if here {
            objects.push(crate::ground::tiles::PlacedObject {
                kind: "crate".into(),
                at: [550.0, -20.0, 455.0],
                yaw: 0.0,
                tilt: 0.0,
                spin: 0.0,
                scale: 1.0,
                height: 3.0,
                looks: None,
                night: None,
                only_for: None,
            });
        }
        if self.1 && here {
            objects.push(crate::ground::tiles::PlacedObject {
                kind: "lamp".into(),
                at,
                yaw: 0.0,
                tilt: 0.0,
                spin: 0.0,
                scale: 1.0,
                height: 8.0,
                looks: None,
                night: None,
                only_for: None,
            });
        }
        objects
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        let recipe: &[u8] = match kind {
            "lamp" => {
                br##"{"palette": [], "pieces": [], "light": {"color": "#ffb86b", "motion": "steady", "night": true, "radius": 40, "strength": 1, "at": [0, 8, 0]}}"##
            }
            "crate" => {
                br##"{"palette": [{"color": "#aaaaaa"}], "pieces": [{"type": "box", "size": [3, 3, 3], "at": [0, 1.5, 0]}]}"##
            }
            _ => return None,
        };
        Some(std::sync::Arc::new(
            crate::objects::recipe::Recipe::parse(recipe).unwrap(),
        ))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamp_in_a_cave_lights_the_rock_round_it_even_by_day() {
    use crate::day_night::{MIDDAY, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    // In the fixture's domed cave, under the ground, looking at the lamp.
    let camera = Camera {
        at: Vec3::new(550.0, -16.0, 430.0),
        heading: 0.0,
        tilt: -15.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let draw = |lamp: bool, name: &str| {
        let ground = crate::testworld::fixture_ground();
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(CaveLamp(
            std::sync::Arc::new(ground),
            lamp,
            None,
            false,
        )));
        renderer.sky = Sky::at(&sky_at(MIDDAY));
        renderer.settle(&gpu, &camera);
        assert!(!renderer.busy());
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let dark = draw(false, "cave-dark");
    let lit = draw(true, "cave-lamp");
    // The rock all over the lower half is lit warm, more than the dark rock is.
    let sum = |image: &image::RgbaImage, c: usize| -> u64 {
        (100..180)
            .flat_map(|y| (0..320).map(move |x| (x, y)))
            .map(|(x, y)| u64::from(image.get_pixel(x, y).0[c]))
            .sum()
    };
    let (red, blue) = (
        sum(&lit, 0) - sum(&dark, 0),
        sum(&lit, 2).saturating_sub(sum(&dark, 2)),
    );
    assert!(red > 80 * 320 * 10, "red up {red}");
    assert!(red > blue * 2, "warm: red up {red}, blue {blue}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamp_in_a_cave_lights_a_crate_by_it_even_by_day() {
    use crate::day_night::{MIDDAY, MIDNIGHT, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    // Looking north at the crate past the lamp, in the fixture's domed cave.
    let camera = Camera {
        at: Vec3::new(550.0, -16.0, 430.0),
        heading: 0.0,
        tilt: -5.0,
        fov: 30.0,
        aspect: 1.0,
    };
    let draw = |lamp: bool, time: f64, name: &str| {
        let ground = crate::testworld::fixture_ground();
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(CaveLamp(
            std::sync::Arc::new(ground),
            lamp,
            None,
            false,
        )));
        renderer.sky = Sky::at(&sky_at(time));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 128, 128);
        renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image.get_pixel(64, 64).0.map(i32::from)
    };
    let dark = draw(false, MIDDAY, "cave-crate-dark");
    let lit = draw(true, MIDDAY, "cave-crate-lamp");
    assert!(lit[0] > dark[0] + 20, "{lit:?} vs {dark:?}");
    assert!(
        lit[0] - dark[0] > lit[2] - dark[2] + 5,
        "warm: {lit:?} vs {dark:?}"
    );
    // As much of the lamp's light by day as at night.
    let night = draw(true, MIDNIGHT, "cave-crate-night");
    let night_dark = draw(false, MIDNIGHT, "cave-crate-night-dark");
    let (by_day, by_night) = (lit[0] - dark[0], night[0] - night_dark[0]);
    assert!(by_day * 10 > by_night * 8, "{by_day} by day, {by_night} by night");
}

/// Figures of `looks` on the lawn at midday, each posed by `clip` at `t`, side by side along x
/// from (100, 0, 100), facing the camera 14 ft south, drawn 320 by 320.
fn figures_picture(
    gpu: &Gpu,
    looks: &[serde_json::Value],
    clip: &str,
    t: f64,
    name: &str,
) -> image::RgbaImage {
    use crate::characters::clips::{Baked, Rig};
    use crate::characters::figures::{Figure, FigureMesh};
    use crate::characters::{Bodies, Look};
    use crate::day_night::{MIDDAY, sky_at};
    use crate::sky::Sky;
    let clips = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters/clips.json");
    let baked = Baked::parse(&std::fs::read_to_string(clips).unwrap()).unwrap();
    let figures = looks
        .iter()
        .enumerate()
        .map(|(i, look)| {
            let mut seed = 7.0_f64;
            let mut random = || {
                seed = (seed * 16807.0) % 2147483647.0;
                seed / 2147483647.0
            };
            let look: Look =
                wanderdelve_models::recipe::resolve_recipe(look, &Bodies::new(), &|_, _| None, &mut random);
            let swords = std::collections::HashMap::from([(
                "sword-fine".to_string(),
                crate::testing::model("sword-fine"),
            )]);
            let items = crate::characters::weapons::items_from(&look, &swords);
            let body = crate::testing::person(&look);
            let mesh = std::sync::Arc::new(FigureMesh::holding(&body, &items, !look.sheathed));
            let rig = Rig::new(&body.bones, &look);
            let clip = rig.clip(&baked, clip);
            let at = [
                100.0 + 3.0 * (i as f32 - (looks.len() - 1) as f32 / 2.0),
                0.0,
                100.0,
            ];
            // Facing -z, toward the camera.
            Figure::placed(mesh, &rig.pose(clip.as_ref(), t), at, std::f32::consts::PI)
        })
        .collect();
    let camera = Camera {
        at: Vec3::new(100.0, 3.5, 86.0),
        heading: 0.0,
        tilt: -5.0,
        fov: 40.0,
        aspect: 1.0,
    };
    let mut renderer = Renderer::new(gpu);
    renderer.ground = Some(std::sync::Arc::new(Lawn));
    renderer.sky = Sky::at(&sky_at(MIDDAY));
    renderer.figures = Some(std::sync::Arc::new(std::sync::Mutex::new(figures)));
    renderer.settle(gpu, &camera);
    let picture = Offscreen::new(gpu, 320, 320);
    renderer.draw(gpu, &camera, &picture.view(), (320, 320));
    let image = picture.read(gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/{name}.png")).unwrap();
    }
    image
}

/// A plain figure standing at `at` on `ground` at `time`, facing a camera 10 ft south of it,
/// drawn 128 by 128: the colour at its chest.
fn figure_lit(
    gpu: &Gpu,
    ground: crate::ground::loader::Shared,
    at: [f32; 3],
    time: f64,
    name: &str,
) -> [i32; 4] {
    figure_drawn(gpu, ground, at, time, Shown::Plain, name)
}

/// How figure_drawn's figure shows.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Plain,
    Stealthed,
    Glowing,
}

/// figure_lit, its figure showing as `shown` says.
fn figure_drawn(
    gpu: &Gpu,
    ground: crate::ground::loader::Shared,
    at: [f32; 3],
    time: f64,
    shown: Shown,
    name: &str,
) -> [i32; 4] {
    figure_picture(gpu, ground, at, time, shown, |_| {}, name)
        .get_pixel(64, 45)
        .0
        .map(i32::from)
}

/// figure_drawn's picture, drawn by a renderer `set` up.
fn figure_picture(
    gpu: &Gpu,
    ground: crate::ground::loader::Shared,
    at: [f32; 3],
    time: f64,
    shown: Shown,
    set: impl FnOnce(&mut Renderer),
    name: &str,
) -> image::RgbaImage {
    use crate::characters::Look;
    use crate::characters::figures::{Figure, FigureMesh};
    use crate::day_night::sky_at;
    use crate::sky::Sky;
    let look = Look::from_value(&serde_json::json!({"height": 6.0}));
    let mut body = crate::testing::person(&look);
    body.glow = shown == Shown::Glowing;
    let mesh = std::sync::Arc::new(FigureMesh::of(&body));
    let rig = crate::characters::clips::Rig::new(&body.bones, &look);
    let figure = Figure {
        stealthed: shown == Shown::Stealthed,
        ..Figure::placed(mesh, &rig.pose(None, 0.0), at, std::f32::consts::PI)
    };
    let camera = Camera {
        at: Vec3::new(at[0], at[1] + 4.0, at[2] - 10.0),
        heading: 0.0,
        tilt: -5.0,
        fov: 40.0,
        aspect: 1.0,
    };
    let mut renderer = Renderer::new(gpu);
    renderer.ground = Some(ground);
    renderer.sky = Sky::at(&sky_at(time));
    renderer.figures = Some(std::sync::Arc::new(std::sync::Mutex::new(vec![figure])));
    set(&mut renderer);
    renderer.settle(gpu, &camera);
    let picture = Offscreen::new(gpu, 128, 128);
    renderer.draw(gpu, &camera, &picture.view(), (128, 128));
    let image = picture.read(gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/{name}.png")).unwrap();
    }
    image
}

#[test]
#[ignore = "needs a GPU"]
fn a_glowing_body_is_as_bright_by_night_as_by_day() {
    use crate::day_night::{MIDDAY, MIDNIGHT};
    let gpu = Gpu::headless().unwrap();
    let chest = |time: f64, shown: Shown, name: &str| {
        let lawn = std::sync::Arc::new(Lawn);
        let [r, g, b, _] = figure_drawn(&gpu, lawn, [100.0, 0.0, 100.0], time, shown, name);
        r + g + b
    };
    let day = chest(MIDDAY, Shown::Glowing, "glow-day");
    let night = chest(MIDNIGHT, Shown::Glowing, "glow-night");
    let plain = chest(MIDNIGHT, Shown::Plain, "plain-night");
    assert!((day - night).abs() < 60, "{day} by day, {night} by night");
    assert!(night > plain * 2, "{night} glowing, {plain} not");
}

#[test]
#[ignore = "needs a GPU"]
fn someone_stealthed_lets_whats_behind_them_show_through() {
    use crate::day_night::MIDDAY;
    let gpu = Gpu::headless().unwrap();
    let chest = |at: [f32; 3], shown: Shown, name: &str| {
        figure_drawn(&gpu, std::sync::Arc::new(Lawn), at, MIDDAY, shown, name)
    };
    let at = [100.0, 0.0, 100.0];
    let solid = chest(at, Shown::Plain, "figure-solid");
    let through = chest(at, Shown::Stealthed, "figure-stealthed");
    let far = |a: [i32; 4], b: [i32; 4]| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<i32>();
    assert!(far(solid, through) > 15, "{through:?} vs {solid:?}");
    assert_eq!(through[3], solid[3], "the picture itself stays as solid");
}

#[test]
#[ignore = "needs a GPU"]
fn someone_stealthed_still_shows_without_smooth_edges() {
    use crate::day_night::MIDDAY;
    let gpu = Gpu::headless().unwrap();
    let rough = Settings {
        smooth_edges: false,
        ..Settings::default()
    };
    let at = [100.0, 0.0, 100.0];
    let picture = |shown, name| {
        figure_picture(
            &gpu,
            std::sync::Arc::new(Lawn),
            at,
            MIDDAY,
            shown,
            |r| r.settings = rough,
            name,
        )
    };
    let solid = picture(Shown::Plain, "rough-solid");
    let through = picture(Shown::Stealthed, "rough-stealthed");
    // Across the chest, half its pixels are the figure's and half what's behind.
    let row: Vec<_> = (56..72)
        .map(|x| (solid.get_pixel(x, 45).0, through.get_pixel(x, 45).0))
        .collect();
    let same = row.iter().filter(|(a, b)| a == b).count();
    assert!(
        (4..=12).contains(&same),
        "{same} of {} pixels drawn: {row:?}",
        row.len()
    );
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamp_lights_a_character_by_it_at_night() {
    use crate::day_night::MIDNIGHT;
    let gpu = Gpu::headless().unwrap();
    // Three feet east of the lamp.
    let at = [103.0, 0.0, 100.0];
    let dark = figure_lit(
        &gpu,
        std::sync::Arc::new(LampLawn(false)),
        at,
        MIDNIGHT,
        "figure-dark",
    );
    let lit = figure_lit(
        &gpu,
        std::sync::Arc::new(LampLawn(true)),
        at,
        MIDNIGHT,
        "figure-lamp",
    );
    assert!(lit[0] > dark[0] + 15, "{lit:?} vs {dark:?}");
    assert!(lit[0] - dark[0] > lit[2] - dark[2], "warm: {lit:?} vs {dark:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_lamp_in_a_cave_lights_a_character_by_it_even_by_day() {
    use crate::day_night::MIDDAY;
    let gpu = Gpu::headless().unwrap();
    let cave = |lamp: bool| -> crate::ground::loader::Shared {
        let ground = crate::testworld::fixture_ground();
        std::sync::Arc::new(CaveLamp(std::sync::Arc::new(ground), lamp, None, false))
    };
    // Beside the lamp, in the fixture's domed cave.
    let at = [552.0, -20.0, 453.0];
    let dark = figure_lit(&gpu, cave(false), at, MIDDAY, "figure-cave-dark");
    let lit = figure_lit(&gpu, cave(true), at, MIDDAY, "figure-cave-lamp");
    assert!(lit[0] > dark[0] + 15, "{lit:?} vs {dark:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_character_indoors_takes_less_of_the_day() {
    use crate::day_night::MIDDAY;
    let gpu = Gpu::headless().unwrap();
    // In the middle of the cottage's ground floor, with the camera inside too; open to the sky,
    // the same spot takes the whole day.
    let at = [116.0, 0.0, 114.0];
    let roofed = figure_lit(
        &gpu,
        std::sync::Arc::new(Cottage(0.0)),
        at,
        MIDDAY,
        "figure-indoors",
    );
    let open = figure_lit(
        &gpu,
        std::sync::Arc::new(OneRoom { roofed: false }),
        at,
        MIDDAY,
        "figure-open",
    );
    assert!(open[0] > roofed[0] + 12, "{open:?} vs {roofed:?}");
    // Its mesh copied and the cottage's day worked out behind, it's drawn the same once ready.
    let behind = figure_picture(
        &gpu,
        std::sync::Arc::new(Cottage(0.0)),
        at,
        MIDDAY,
        Shown::Plain,
        |r| r.behind = true,
        "figure-indoors-behind",
    );
    assert_eq!(behind.get_pixel(64, 45).0.map(i32::from), roofed);
}

#[test]
#[ignore = "needs a GPU"]
fn creatures_stand_and_walk_on_their_own_frames() {
    use crate::characters::cast::{Cast, Kit, Stance, Unit};
    use crate::characters::clips::Baked;
    use crate::day_night::{MIDDAY, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    let testdata = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters");
    let mut kit = Kit::default();
    // The creatures the test models have, each drawn from its model.
    let names = ["wolf", "slime"];
    for name in names {
        let text = std::fs::read_to_string(testdata.join(format!("creatures/{name}.body.json"))).unwrap();
        kit.bodies
            .insert(name, crate::characters::bodies::BodyDef::parse(&text).unwrap());
        kit.models.insert(name.into(), crate::testing::model(name));
    }
    kit.baked = Some(Baked::parse(&std::fs::read_to_string(testdata.join("clips.json")).unwrap()).unwrap());
    let looks: Vec<serde_json::Value> = names.iter().map(|n| serde_json::json!({"body": n})).collect();
    let draw = |walking: bool, name: &str| {
        let stance = Stance {
            speed: if walking { 7.5 } else { 0.0 },
            walking,
            ..Stance::default()
        };
        let units: Vec<Unit<'_>> = looks
            .iter()
            .enumerate()
            .map(|(i, look)| Unit {
                id: i as i64 + 1,
                look,
                npc: true,
                variants: 0,
                at: [76.0 + 16.0 * (i % 4) as f64, 0.0, 100.0 + 18.0 * (i / 4) as f64],
                yaw: std::f64::consts::PI,
                stance: stance.clone(),
                act: None,
                hidden: false,
                stealthed: false,
                size: 0.0,
            })
            .collect();
        let mut cast = Cast::default();
        let figures = cast.frame(&kit, &units, 0.4);
        let count = figures.len();
        let camera = Camera {
            at: Vec3::new(100.0, 22.0, 52.0),
            heading: 0.0,
            tilt: -15.0,
            fov: 50.0,
            aspect: 1.0,
        };
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(Lawn));
        renderer.sky = Sky::at(&sky_at(MIDDAY));
        renderer.figures = Some(std::sync::Arc::new(std::sync::Mutex::new(figures)));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 480, 480);
        renderer.draw(&gpu, &camera, &picture.view(), (480, 480));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        (count, image)
    };
    let (count, standing) = draw(false, "creatures-idle");
    assert_eq!(count, names.len(), "every creature is drawn");
    let (_, walking) = draw(true, "creatures-walk");
    let moved = standing
        .pixels()
        .zip(walking.pixels())
        .filter(|(p, q)| p.0 != q.0)
        .count();
    assert!(moved > 500, "{moved} pixels moved");
}

#[test]
#[ignore = "needs a GPU"]
fn people_and_creatures_fight_standing_and_on_the_move() {
    use crate::characters::cast::{Act, Cast, Kit, Stance, Unit};
    use crate::characters::clips::Baked;
    use crate::day_night::{MIDDAY, sky_at};
    use crate::sky::Sky;
    use serde_json::json;
    let gpu = Gpu::headless().unwrap();
    let testdata = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters");
    let mut kit = Kit::default();
    let wolf = std::fs::read_to_string(testdata.join("creatures/wolf.body.json")).unwrap();
    kit.bodies
        .insert("wolf", crate::characters::bodies::BodyDef::parse(&wolf).unwrap());
    kit.models.insert("wolf".into(), crate::testing::model("wolf"));
    // The test packages' people, and the test models' one weapon, a fine sword.
    for (body_type, id) in wanderdelve_models::offers::PERSON_MODELS {
        kit.models
            .insert(id.into(), crate::testing::person_model(body_type));
    }
    kit.weapons
        .insert("sword-fine".into(), crate::testing::model("sword-fine"));
    kit.baked = Some(Baked::parse(&std::fs::read_to_string(testdata.join("clips.json")).unwrap()).unwrap());
    let running = || Stance {
        speed: 21.0,
        ..Stance::default()
    };
    let rows = [
        (json!({"weapon": "sword"}), Stance::default(), "attack"),
        (json!({"weapon": "sword"}), running(), "attack"),
        (json!({"weapon": "greatsword"}), running(), "bigAttack"),
        (json!({"weapon": "staff"}), Stance::default(), "cast"),
        (json!({"body": "wolf"}), Stance::default(), "attack"),
    ];
    // Each row someone else, each column a moment later, seen from a little off the front.
    let (wide, moments) = (200, 8);
    let mut sheet = image::RgbaImage::new(wide * moments, wide * rows.len() as u32);
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Lawn));
    renderer.sky = Sky::at(&sky_at(MIDDAY));
    let camera = Camera {
        at: Vec3::new(100.0, 5.0, 88.0),
        heading: 0.0,
        tilt: -8.0,
        fov: 45.0,
        aspect: 1.0,
    };
    for (row, (look, stance, role)) in rows.iter().enumerate() {
        let mut cast = Cast::default();
        for column in 0..moments {
            let mut figures = Vec::new();
            // Drawn every 30th of a second, the swing starting after the first picture.
            for frame in 0..3 {
                let at = f64::from(column * 3 + frame) / 30.0;
                let unit = Unit {
                    id: 1,
                    look,
                    npc: true,
                    variants: 0,
                    at: [100.0, 0.0, 100.0],
                    yaw: std::f64::consts::PI * 0.8,
                    stance: stance.clone(),
                    act: (column > 0).then_some(Act {
                        go: 1,
                        role,
                        since: at - 0.1,
                        looped: false,
                    }),
                    hidden: false,
                    stealthed: false,
                    size: 0.0,
                };
                figures = cast.frame(&kit, &[unit], 1.0 / 30.0);
            }
            renderer.figures = Some(std::sync::Arc::new(std::sync::Mutex::new(figures)));
            renderer.settle(&gpu, &camera);
            let picture = Offscreen::new(&gpu, wide, wide);
            renderer.draw(&gpu, &camera, &picture.view(), (wide, wide));
            let image = picture.read(&gpu);
            image::imageops::replace(
                &mut sheet,
                &image,
                i64::from(column * wide),
                row as i64 * i64::from(wide),
            );
        }
        let cell = |column: u32| {
            image::imageops::crop_imm(&sheet, column * wide, row as u32 * wide, wide, wide).to_image()
        };
        let (before, striking) = (cell(0), cell(4));
        let moved = before
            .pixels()
            .zip(striking.pixels())
            .filter(|(p, q)| p != q)
            .count();
        assert!(moved > 200, "{role}: {moved} pixels moved");
    }
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        sheet.save(format!("{dir}/fighting.png")).unwrap();
    }
}

#[test]
#[ignore = "needs a GPU"]
fn characters_hold_their_weapons_or_carry_them_put_away() {
    use serde_json::json;
    let gpu = Gpu::headless().unwrap();
    let armed = |sheathed: bool| {
        [
            // The test models' one weapon is a fine sword.
            json!({"weapon": "sword", "sheathed": sheathed}),
            json!({"weapon": "sword", "sheathed": sheathed}),
            json!({"weapon": "sword", "sheathed": sheathed}),
        ]
    };
    let bare = [json!({}), json!({}), json!({})];
    let unarmed = figures_picture(&gpu, &bare, "Idle_Loop", 0.5, "figures-unarmed");
    let held = figures_picture(&gpu, &armed(false), "Idle_Loop", 0.5, "figures-armed");
    let away = figures_picture(&gpu, &armed(true), "Idle_Loop", 0.5, "figures-sheathed");
    let changed = |a: &image::RgbaImage, b: &image::RgbaImage| {
        a.pixels().zip(b.pixels()).filter(|(p, q)| p.0 != q.0).count()
    };
    // Three swords, each a few hundred pixels.
    assert!(changed(&unarmed, &held) > 300, "weapons in hand show");
    assert!(changed(&held, &away) > 300, "put away, they're elsewhere");
}

#[test]
#[ignore = "needs a GPU"]
fn characters_stand_on_the_ground_posed_by_their_clips() {
    use serde_json::json;
    let gpu = Gpu::headless().unwrap();
    let looks = [
        json!({}),
        json!({"hair": "long", "bust": 0.7, "armor": {"chest": {"type": "chain", "style": "fine"}}}),
    ];
    let empty = figures_picture(&gpu, &[], "Idle_Loop", 0.0, "figures-none");
    let idle = figures_picture(&gpu, &looks, "Idle_Loop", 0.5, "figures-idle");
    let walking = figures_picture(&gpu, &looks, "Walk_Loop", 0.3, "figures-walk");
    let changed = |a: &image::RgbaImage, b: &image::RgbaImage| {
        a.pixels().zip(b.pixels()).filter(|(p, q)| p.0 != q.0).count()
    };
    // Each stands about 6 ft tall, so covers much of the middle of the picture.
    let covered = changed(&empty, &idle);
    assert!(covered > 320 * 320 / 20, "{covered} pixels show figures");
    let head = |x: u32| (40..120).any(|y| empty.get_pixel(x, y).0 != idle.get_pixel(x, y).0);
    assert!(head(120) || head(200), "their heads show near the top");
    // Walking moves their limbs.
    assert!(changed(&idle, &walking) > 800, "the walk poses them otherwise");
}

#[test]
#[ignore = "needs a GPU"]
fn timing_the_passes_draws_the_same_picture_and_gives_each_its_time() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 10.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let draw = |renderer: &mut Renderer| {
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        picture.read(&gpu)
    };
    let mut plain = Renderer::new(&gpu);
    let mut timed = Renderer::new(&gpu);
    if !timed.time_passes(&gpu) {
        eprintln!("this GPU takes no timestamps");
        return;
    }
    assert_eq!(plain.pass_times(), None, "only while timing");
    // Made a moment apart, their clouds have drifted a hair apart.
    let (a, b) = (draw(&mut plain), draw(&mut timed));
    let off = a
        .pixels()
        .zip(b.pixels())
        .map(|(p, q)| p.0.iter().zip(q.0).map(|(x, y)| x.abs_diff(y)).max().unwrap())
        .max()
        .unwrap();
    assert!(off <= 4, "the same picture, within {off}");
    // Its times come back a frame or two later.
    let mut times = None;
    for _ in 0..10 {
        draw(&mut timed);
        times = times.or(timed.pass_times());
    }
    let times = times.expect("the passes' times");
    let names: Vec<_> = times.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, timed.timed());
    assert_eq!(
        names.len(),
        timed.passes().len() + 4,
        "objects in four, and the halos"
    );
    assert!(
        times.iter().all(|(_, ms)| *ms >= 0.0 && *ms < 1000.0),
        "{times:?}"
    );
    // Whole, it's one time, the frame's as it's drawn untimed.
    assert!(timed.time_frames(&gpu));
    let mut whole = None;
    for _ in 0..10 {
        draw(&mut timed);
        whole = whole.or(timed.pass_times());
    }
    let whole = whole.expect("the frame's time");
    assert_eq!(whole.len(), 1);
    assert!(whole[0].0 == "frame" && whole[0].1 > 0.0, "{whole:?}");
}

/// A lawn with a row of boxes whose colour each picks from a blue range, and a red box beside them
/// that keeps its own.
struct RangedBoxes;

impl crate::ground::TileSource for RangedBoxes {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        if (tx, tz) != (0, 0) {
            return Vec::new();
        }
        let placed = |kind: &str, x: f64, z: f64| crate::ground::tiles::PlacedObject {
            kind: kind.into(),
            at: [x, 0.0, z],
            yaw: 0.0,
            tilt: 0.0,
            spin: 0.0,
            scale: 1.0,
            height: 1.0,
            looks: None,
            night: None,
            only_for: None,
        };
        let mut out: Vec<_> = (0..6)
            .map(|i| placed("ranged", 100.0 + 8.0 * f64::from(i), 100.0))
            .collect();
        out.push(placed("red", 120.0, 112.0));
        out
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        let ranged = br##"{"palette": [{"color": "#ff0000", "ranges": [{"hue": [200, 240], "sat": [50, 90], "light": [30, 70]}]}],
            "pieces": [{"type": "box", "size": [5, 1, 5], "at": [0, 0.5, 0]}]}"##;
        let red = br##"{"palette": [{"color": "#ff0000"}], "pieces": [{"type": "box", "size": [5, 1, 5], "at": [0, 0.5, 0]}]}"##;
        let bytes: &[u8] = match kind {
            "ranged" => ranged,
            "red" => red,
            _ => return None,
        };
        Some(std::sync::Arc::new(
            crate::objects::recipe::Recipe::parse(bytes).unwrap(),
        ))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn each_copy_picks_its_colour_from_its_ranges_and_a_plain_one_keeps_its_own() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(120.0, 60.0, 104.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(RangedBoxes));
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 256, 256);
    renderer.draw(&gpu, &camera, &picture.view(), (256, 256));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/ranged-boxes.png")).unwrap();
    }
    let at = |x: f32, z: f32| {
        let spot = camera.to_screen(Vec3::new(x, 1.0, z)).unwrap();
        let (px, py) = ((spot.x + 1.0) * 128.0, (1.0 - spot.y) * 128.0);
        image.get_pixel(px as u32, py as u32).0.map(i32::from)
    };
    let ranged: Vec<[i32; 4]> = (0..6).map(|i| at(100.0 + 8.0 * i as f32, 100.0)).collect();
    for c in &ranged {
        assert!(c[2] > c[0] + 20, "blue from its range, not its red: {c:?}");
    }
    assert!(
        ranged.iter().any(|c| c != &ranged[0]),
        "copies differ: {ranged:?}"
    );
    let red = at(120.0, 112.0);
    assert!(red[0] > red[2] + 40, "red as it is: {red:?}");
    // The same every time it's drawn.
    renderer.draw(&gpu, &camera, &picture.view(), (256, 256));
    let again = picture.read(&gpu);
    assert!(image.pixels().zip(again.pixels()).all(|(a, b)| a == b));
}

/// A lawn with tufts of grass, each nine leafset blades rising and leaning out, every tuft its own
/// green from a range.
struct Tufts;

impl crate::ground::TileSource for Tufts {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        if (tx, tz) != (0, 0) {
            return Vec::new();
        }
        (0..5)
            .flat_map(|i| (0..3).map(move |j| (i, j)))
            .map(|(i, j)| crate::ground::tiles::PlacedObject {
                kind: "tuft".into(),
                at: [98.0 + f64::from(i), 0.0, 100.0 + f64::from(j)],
                yaw: f64::from(i * 3 + j),
                tilt: 0.0,
                spin: 0.0,
                scale: 1.0,
                height: 1.0,
                looks: None,
                night: None,
                only_for: None,
            })
            .collect()
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        if kind != "tuft" {
            return None;
        }
        let strips: Vec<Vec<[f64; 5]>> = (0..9)
            .map(|b| {
                let a = f64::from(b) / 9.0 * std::f64::consts::TAU;
                let (dx, dz) = (a.cos(), a.sin());
                (0..=3)
                    .map(|s| {
                        let t = f64::from(s) / 3.0;
                        let out = 0.3 * t * t;
                        [dx * (0.05 + out), t, dz * (0.05 + out), 0.12 * (1.0 - t), 0.0]
                    })
                    .collect()
            })
            .collect();
        let recipe = serde_json::json!({
            "palette": [{"color": "#ff00ff", "ranges": [{"hue": [80, 120], "sat": [35, 60], "light": [25, 45]}]}],
            "pieces": [{"type": "leafset", "size": [1, 1, 1], "at": [0, 0, 0], "turn": [0, 0, 0], "color": 0, "strips": strips}]
        });
        Some(std::sync::Arc::new(serde_json::from_value(recipe).unwrap()))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn tufts_of_leafset_grass_stand_in_greens_of_their_own() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(100.0, 6.0, 101.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Tufts));
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 256, 256);
    renderer.draw(&gpu, &camera, &picture.view(), (256, 256));
    let image = picture.read(&gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/leafset-tufts.png")).unwrap();
    }
    // Not the magenta the palette names: the range's greens, and not all one green.
    let greens: Vec<[i32; 3]> = image
        .pixels()
        .map(|p| [0, 1, 2].map(|k| i32::from(p.0[k])))
        .filter(|c| c[1] > c[0] + 10 && c[1] > c[2] + 10)
        .collect();
    assert!(greens.len() > 500, "{} green pixels", greens.len());
    assert!(
        !image
            .pixels()
            .any(|p| p.0[0] > 150 && p.0[2] > 150 && p.0[1] < 80),
        "no magenta"
    );
}

/// A flat lawn with nothing placed on it, and a red box shown as a ghost at (100, 100) while it's
/// shown.
struct GhostLawn(std::sync::atomic::AtomicBool);

impl crate::ground::TileSource for GhostLawn {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn ghost_objects(&self) -> Vec<crate::ground::tiles::PlacedObject> {
        vec![crate::ground::tiles::PlacedObject {
            kind: "box".into(),
            at: [100.0, 0.0, 100.0],
            yaw: 0.0,
            tilt: 0.0,
            spin: 0.0,
            scale: 1.0,
            height: 4.0,
            looks: None,
            night: None,
            only_for: None,
        }]
    }
    fn ghosts_changed(&self) -> bool {
        self.0.swap(false, std::sync::atomic::Ordering::Relaxed)
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        let red = br##"{"palette": [{"color": "#ff0000"}], "pieces": [{"type": "box", "size": [8, 4, 8], "at": [0, 2, 0]}]}"##;
        (kind == "box").then(|| std::sync::Arc::new(crate::objects::recipe::Recipe::parse(red).unwrap()))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_ghost_shown_but_not_placed_is_drawn_where_it_stands() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(100.0, 40.0, 100.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(GhostLawn(true.into())));
    renderer.settle(&gpu, &camera);
    let picture = Offscreen::new(&gpu, 128, 128);
    renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
    let image = picture.read(&gpu);
    let [r, g, b, _] = image.get_pixel(64, 64).0;
    assert!(r > 120 && r > g + 60 && r > b + 60, "the middle is {r}, {g}, {b}");
}

/// The lawn with the brick cottage shown as a ghost, clashing or not, and nothing placed.
struct GhostCottage(bool);

impl crate::ground::TileSource for GhostCottage {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn ghost_structures(&self) -> Vec<crate::ground::tiles::GhostStructure> {
        Cottage(0.0)
            .plate_structures(0, 0)
            .into_iter()
            .map(|(placement, plan)| crate::ground::tiles::GhostStructure {
                placement,
                plan,
                clash: self.0,
            })
            .collect()
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_ghost_structure_is_drawn_where_it_stands_and_red_where_it_clashes() {
    let gpu = Gpu::headless().unwrap();
    // Outside its north wall, looking at it.
    let camera = Camera {
        at: Vec3::new(114.0, 7.0, 88.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 1.0,
    };
    // How many pixels are red, and the middle's.
    let seen = |clash: bool| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(GhostCottage(clash)));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 128, 128);
        renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
        let image = picture.read(&gpu);
        let red = image
            .pixels()
            .filter(|p| i32::from(p.0[0]) > i32::from(p.0[1]) + 60 && p.0[0] > p.0[2] + 60)
            .count();
        (red, image.get_pixel(64, 64).0)
    };
    let (red, wall) = seen(false);
    assert_eq!(red, 0);
    let [r, g, b, _] = wall;
    assert!(
        r < 120 && g < 120 && b < 120,
        "the wall is {r}, {g}, {b}, not the sky"
    );
    let (red, _) = seen(true);
    assert!(red > 2000, "{red} red pixels");
}

/// The lawn with a stone floor 20 ft square shown as a ghost over it, wrong or not.
struct GhostFloor(bool);

impl crate::ground::TileSource for GhostFloor {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn ghost_slabs(&self) -> Vec<crate::ground::tiles::GhostSlab> {
        let slab = wanderdelve_ground::Slab::read(serde_json::json!({
            "at": [90, 2, 90], "turn": [0, 0, 0], "thickness": 1, "surface": "stone",
            "outline": [[0, 0], [20, 0], [20, 20], [0, 20]]
        }))
        .unwrap();
        vec![crate::ground::tiles::GhostSlab { slab, wrong: self.0 }]
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_ghost_slab_is_drawn_where_it_lies_and_red_where_it_s_wrong() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(100.0, 40.0, 100.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 30.0,
        aspect: 1.0,
    };
    let middle = |wrong: bool| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(GhostFloor(wrong)));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 64, 64);
        renderer.draw(&gpu, &camera, &picture.view(), (64, 64));
        picture.read(&gpu).get_pixel(32, 32).0
    };
    let [r, g, b, _] = middle(false);
    assert!(!(g > r + 10 && g > b + 10), "stone, not the lawn: {r}, {g}, {b}");
    let [r, g, b, _] = middle(true);
    assert!(r > g + 60 && r > b + 60, "red: {r}, {g}, {b}");
}

/// One object, "thing", of recipe `0`, standing at (100, 100) over the lawn, or none.
struct Standing(Option<&'static str>);

impl crate::ground::TileSource for Standing {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        if self.0.is_none() || (tx, tz) != (0, 0) {
            return Vec::new();
        }
        vec![crate::ground::tiles::PlacedObject {
            kind: "thing".into(),
            at: [100.0, 0.0, 100.0],
            yaw: 0.0,
            tilt: 0.0,
            spin: 0.0,
            scale: 1.0,
            height: 8.0,
            looks: None,
            night: None,
            only_for: None,
        }]
    }
    fn object_recipe(&self, _kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        let recipe = crate::objects::recipe::Recipe::parse(self.0?.as_bytes());
        Some(std::sync::Arc::new(recipe.unwrap()))
    }
}

/// `thing` from 20 ft off by midnight, where what shines stands out.
fn thing_at_night(gpu: &Gpu, thing: Option<&'static str>, name: &str) -> image::RgbaImage {
    let camera = Camera {
        at: Vec3::new(100.0, 4.0, 80.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let mut renderer = Renderer::new(gpu);
    // The night sky shifts a little as time goes on, so each picture is of one moment.
    renderer.held_at = Some(1.0);
    renderer.ground = Some(std::sync::Arc::new(Standing(thing)));
    renderer.sky = crate::sky::Sky::at(&crate::day_night::sky_at(crate::day_night::MIDNIGHT));
    renderer.settle(gpu, &camera);
    let picture = Offscreen::new(gpu, 128, 128);
    renderer.draw(gpu, &camera, &picture.view(), (128, 128));
    let image = picture.read(gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/{name}.png")).unwrap();
    }
    image
}

#[test]
#[ignore = "needs a GPU"]
fn an_object_thats_only_a_flowing_surface_is_drawn_and_shines_by_its_glow() {
    let gpu = Gpu::headless().unwrap();
    // A fall of lava, 8 ft wide and 8 tall, and one of sand.
    let fall = |surface: &str| -> &'static str {
        format!(
            r##"{{"palette": [{{"color": "#ff8020"}}], "pieces": [{{"type": "flowingSurface", "size": [8, 8, 0.1],
                "at": [0, 4, 0], "surface": "{surface}", "speed": 2, "strips": [[[0, 4, 0, 8], [0, -4, 0, 8]]]}}]}}"##
        )
        .leak()
    };
    let middle = |image: &image::RgbaImage| {
        let sum = (54..74)
            .flat_map(|x| (54..74).map(move |y| (x, y)))
            .map(|(x, y)| u32::from(image.get_pixel(x, y).0[0]))
            .sum::<u32>();
        sum / 400
    };
    let none = middle(&thing_at_night(&gpu, None, "fall-none"));
    let lava = middle(&thing_at_night(&gpu, Some(fall("lava")), "fall-lava"));
    let sand = middle(&thing_at_night(&gpu, Some(fall("sand")), "fall-sand"));
    assert!(lava > 150, "lava shines by itself: {lava}");
    assert!(sand + 50 < lava, "sand is lit by the night alone: {sand}");
    assert!(sand.abs_diff(none) > 5, "but shows: {sand} against {none}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_clouds_puffs_show_where_its_box_is_and_glow_at_night() {
    let gpu = Gpu::headless().unwrap();
    let embers = r##"{"palette": [{"color": "#ff8020"}], "pieces": [{"type": "cloud", "size": [6, 6, 6], "at": [0, 4, 0],
        "puff": "soft", "count": 60, "cycle": 4, "motion": "wander", "sizes": [3, 3], "opacity": 0.8, "glow": 1}]}"##;
    let none = thing_at_night(&gpu, None, "cloud-none");
    let cloud = thing_at_night(&gpu, Some(embers), "cloud");
    let red = |image: &image::RgbaImage, x: u32, y: u32| i32::from(image.get_pixel(x, y).0[0]);
    assert!(red(&cloud, 64, 64) > red(&none, 64, 64) + 80, "its middle shines");
    for (x, y) in [(4, 64), (124, 64), (64, 4)] {
        assert_eq!(
            cloud.get_pixel(x, y),
            none.get_pixel(x, y),
            "past its box at {x}, {y}"
        );
    }
}

/// A broad leaf standing straight up at (100, 100) over the lawn, facing east, wearing a plain
/// green sheet, or bare.
struct Leaf {
    pictured: bool,
}

impl crate::ground::TileSource for Leaf {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        crate::ground::TileSource::placed_objects(&Standing(Some("")), tx, tz)
    }
    fn object_recipe(&self, _kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        let sheet = if self.pictured {
            r#""sheet": "leaf", "cell": 0,"#
        } else {
            ""
        };
        let recipe = format!(
            r##"{{"palette": [{{"color": "#80c060"}}], "pieces": [{{"type": "leafset", "size": [8, 8, 8],
                "at": [0, 0, 0], {sheet} "strips": [[[0, 0, 0, 8, 0], [0, 8, 0, 8, 0]]]}}]}}"##
        );
        let recipe = crate::objects::recipe::Recipe::parse(recipe.as_bytes());
        Some(std::sync::Arc::new(recipe.unwrap()))
    }
    fn object_picture(&self, key: &str) -> Option<std::sync::Arc<crate::objects::pictures::Picture>> {
        assert_eq!(key, "sheet:leaf");
        let mut bytes = Vec::new();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([255; 4]))
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        Some(std::sync::Arc::new(crate::objects::pictures::Picture {
            use_: crate::objects::pictures::Use::Sheet { columns: 1, rows: 1 },
            bytes,
        }))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_leafs_side_toward_the_sun_is_lit_and_its_other_side_isnt() {
    let gpu = Gpu::headless().unwrap();
    for pictured in [true, false] {
        // How green its middle's pixels are, seen aslant from 20 ft to its east or west, with the
        // sun low in the east or west.
        let greens = |from: f32, sun: f32| -> Vec<u8> {
            let mut renderer = Renderer::new(&gpu);
            renderer.ground = Some(std::sync::Arc::new(Leaf { pictured }));
            renderer.sky.sun_dir = Vec3::new(sun, 0.3, 0.0).normalize();
            let camera = Camera {
                at: Vec3::new(100.0 + 18.0 * from, 6.5, 92.0),
                heading: from * -66.0,
                tilt: -7.0,
                fov: 60.0,
                aspect: 1.0,
            };
            renderer.settle(&gpu, &camera);
            let picture = Offscreen::new(&gpu, 128, 128);
            renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
            let image = picture.read(&gpu);
            let middle = (54..74).flat_map(|x| (54..74).map(move |y| (x, y)));
            middle.map(|(x, y)| image.get_pixel(x, y).0[1]).collect()
        };
        for side in [1.0, -1.0] {
            let (lit, unlit) = (greens(side, side), greens(side, -side));
            let (dimmest, brightest) = (*lit.iter().min().unwrap(), *unlit.iter().max().unwrap());
            assert!(
                dimmest > brightest + 30,
                "pictured {pictured}, seen from {side}: {dimmest} at least with the sun behind you, {brightest} at most with it behind the leaf"
            );
        }
    }
}

/// A lawn that notes each time clutter looks for what to grow, and can say it's changed.
#[derive(Default)]
struct Growing {
    looked: std::sync::atomic::AtomicUsize,
    changed: std::sync::Mutex<Vec<(i64, i64)>>,
}

impl crate::ground::TileSource for Growing {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn clutter_changed(&self) -> Vec<(i64, i64)> {
        std::mem::take(&mut self.changed.lock().unwrap())
    }
    fn object_set(&self, _name: &str) -> Vec<String> {
        self.looked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Vec::new()
    }
}

#[test]
#[ignore = "needs a GPU"]
fn clutter_grows_again_where_the_ground_has_changed() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(100.0, 6.0, 101.0),
        heading: 0.0,
        tilt: -30.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let source = std::sync::Arc::new(Growing::default());
    let looked = || source.looked.load(std::sync::atomic::Ordering::Relaxed);
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(source.clone());
    renderer.settle(&gpu, &camera);
    let first = looked();
    assert!(first > 0);
    renderer.settle(&gpu, &camera);
    assert_eq!(looked(), first);
    source.changed.lock().unwrap().push((0, 0));
    renderer.settle(&gpu, &camera);
    assert!(looked() > first);
}

/// The downs, but for their eastern plates till they're added, read slowly while `slow`.
#[derive(Default)]
struct Growable {
    added: std::sync::atomic::AtomicBool,
    slow: std::sync::atomic::AtomicBool,
    heard: std::sync::atomic::AtomicBool,
}

impl Growable {
    fn there(&self, tx: i64) -> bool {
        tx < 64 || self.added.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl crate::ground::TileSource for Growable {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        if self.slow.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
        self.there(tx).then(|| Downs.tile(tx, tz))?
    }

    fn far_tiles(&self) -> Vec<(i64, i64)> {
        let mut all = Downs.far_tiles();
        all.retain(|t| self.there(t.0));
        all
    }

    fn far_changed(&self) -> Vec<(i64, i64)> {
        use std::sync::atomic::Ordering::Relaxed;
        match self.added.load(Relaxed) && !self.heard.swap(true, Relaxed) {
            true => vec![(64, 0)],
            false => Vec::new(),
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn ground_seen_from_afar_stays_while_more_is_added() {
    let gpu = Gpu::headless().unwrap();
    let source = std::sync::Arc::new(Growable::default());
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(source.clone());
    renderer.fogged = false;
    let camera = Camera {
        at: Vec3::new(32768.0, 9000.0, 60000.0),
        heading: 180.0,
        tilt: -60.0,
        fov: 50.0,
        aspect: 1.5,
    };
    renderer.settle(&gpu, &camera);
    let shot = |renderer: &mut Renderer| {
        let picture = Offscreen::new(&gpu, 720, 480);
        renderer.draw(&gpu, &camera, &picture.view(), (720, 480));
        picture.read(&gpu)
    };
    let green = |image: &image::RgbaImage| {
        let green = image.pixels().filter(|p| p.0[1] > p.0[2] + 10).count();
        green as f32 / (720.0 * 480.0)
    };
    let half = green(&shot(&mut renderer));
    assert!((0.4..0.6).contains(&half), "{half}");
    source.slow.store(true, std::sync::atomic::Ordering::Relaxed);
    source.added.store(true, std::sync::atomic::Ordering::Relaxed);
    // While the rest is still coming, what was there shows.
    let during = green(&shot(&mut renderer));
    assert!(renderer.busy());
    assert!(during >= half, "{during} of {half}");
    source.slow.store(false, std::sync::atomic::Ordering::Relaxed);
    renderer.settle(&gpu, &camera);
    assert_eq!(green(&shot(&mut renderer)), 1.0);
}

/// A source whose only objects' tile changes once it's told to, and is slow to read from then on.
#[derive(Default)]
struct Swapped {
    changed: std::sync::atomic::AtomicBool,
    heard: std::sync::atomic::AtomicBool,
    read: std::sync::atomic::AtomicBool,
}

impl crate::ground::TileSource for Swapped {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }

    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        use std::sync::atomic::Ordering::Relaxed;
        // The lights read it too, on a thread of their own, so they don't count.
        let drawing = std::thread::current().name() == Some("objects");
        if drawing && (tx, tz) == (0, 0) && self.changed.load(Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(50));
            self.read.store(true, Relaxed);
        }
        Vec::new()
    }

    fn objects_changed(&self) -> Vec<(i64, i64)> {
        use std::sync::atomic::Ordering::Relaxed;
        match self.changed.load(Relaxed) && !self.heard.swap(true, Relaxed) {
            true => vec![(0, 0)],
            false => Vec::new(),
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn settling_waits_for_objects_that_changed_to_be_made_again() {
    use std::sync::atomic::Ordering::Relaxed;
    let gpu = Gpu::headless().unwrap();
    let source = std::sync::Arc::new(Swapped::default());
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(source.clone());
    let camera = Camera {
        at: Vec3::new(100.0, 9.0, 72.0),
        heading: 0.0,
        tilt: -8.0,
        fov: 60.0,
        aspect: 1.5,
    };
    renderer.settle(&gpu, &camera);
    source.changed.store(true, Relaxed);
    renderer.settle(&gpu, &camera);
    assert!(source.read.load(Relaxed));
}

/// A red block 40 ft across and 60 tall on the lawn, with a lo-fi rendition or not.
struct Block {
    lofi: bool,
}

impl crate::ground::TileSource for Block {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        if (tx, tz) != (0, 0) {
            return Vec::new();
        }
        vec![crate::ground::tiles::PlacedObject {
            kind: "block".into(),
            at: [100.0, 0.0, 100.0],
            yaw: 0.0,
            tilt: 0.0,
            spin: 0.0,
            scale: 1.0,
            height: 60.0,
            looks: None,
            night: None,
            only_for: None,
        }]
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        if kind != "block" {
            return None;
        }
        let recipe = format!(
            r##"{{"lofi": {}, "palette": [{{"color": "#c02020"}}], "pieces": [{{"type": "box", "size": [40, 60, 40], "at": [0, 30, 0]}}]}}"##,
            self.lofi
        );
        Some(std::sync::Arc::new(
            crate::objects::recipe::Recipe::parse(recipe.as_bytes()).unwrap(),
        ))
    }
}

/// How red each pixel of the block's middle is, at most and at least, and how many pixels across
/// it is there, from `off` ft off.
fn block_from(gpu: &Gpu, renderer: &mut Renderer, off: f32) -> (i32, i32, usize) {
    let camera = Camera {
        at: Vec3::new(100.0, 30.0, 80.0 - off),
        heading: 0.0,
        tilt: 0.0,
        // As big from anywhere.
        fov: (2.0 * (40.0 / off).atan()).to_degrees(),
        aspect: 1.0,
    };
    renderer.settle(gpu, &camera);
    let picture = Offscreen::new(gpu, 256, 256);
    renderer.draw(gpu, &camera, &picture.view(), (256, 256));
    let image = picture.read(gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/block-{off}.png")).unwrap();
    }
    let red = |x: u32, y: u32| {
        let p = image.get_pixel(x, y).0;
        i32::from(p[0]) - i32::from(p[1])
    };
    let middle = || (90..166).flat_map(|x| (90..166).map(move |y| (x, y)));
    let reds = || middle().map(|(x, y)| red(x, y));
    let across = (0..256).filter(|&x| red(x, 128) > 30).count();
    (reds().min().unwrap(), reds().max().unwrap(), across)
}

#[test]
#[ignore = "needs a GPU"]
fn a_thing_changes_to_its_lofi_rendition_whole_and_its_own_size_and_fades_at_its_end() {
    let gpu = Gpu::headless().unwrap();
    let block = |lofi| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(Block { lofi }));
        renderer.fogged = false;
        renderer
    };
    let mut lofi = block(true);
    // The block's middle is 20 ft past its face.
    let (least, _, across) = block_from(&gpu, &mut lofi, 400.0);
    assert!(least > 30, "{least}");
    for off in [485.0, 492.0, 500.0, 508.0, 516.0, 600.0] {
        let (now, _, wide) = block_from(&gpu, &mut lofi, off);
        assert!((now - least).abs() <= 12, "no holes at {off}: {now} of {least}");
        assert!(wide.abs_diff(across) <= 3, "{wide} of {across} across at {off}");
    }
    // Where its reach ends it goes see-through in steps, with no pixel all block or all lawn.
    let mut plain = block(false);
    let (solid, _, _) = block_from(&gpu, &mut plain, 1500.0);
    let (low, high, _) = block_from(&gpu, &mut plain, 1560.0);
    assert!(
        solid > 30 && low > 0 && high < solid,
        "{low} to {high} of {solid}"
    );
    let (_, gone, _) = block_from(&gpu, &mut plain, 1590.0);
    assert!(gone < 20, "{gone}");
}

/// The fixture's domed cave in theme `theme` with `textures`, lit by a lamp, from inside it.
fn themed_cave(
    gpu: &Gpu,
    theme: &CaveTheme,
    textures: &std::sync::Arc<GroundTextures>,
    tilt: f32,
    name: &str,
) -> image::RgbaImage {
    let ground = std::sync::Arc::new(crate::testworld::fixture_ground());
    let mut renderer = Renderer::new(gpu);
    let themed = Some((theme.clone(), textures.clone()));
    renderer.ground = Some(std::sync::Arc::new(CaveLamp(ground, true, themed, false)));
    let camera = Camera {
        at: Vec3::new(550.0, -15.0, 425.0),
        heading: 20.0,
        tilt,
        fov: 60.0,
        aspect: 960.0 / 540.0,
    };
    renderer.settle(gpu, &camera);
    let picture = Offscreen::new(gpu, 960, 540);
    renderer.draw(gpu, &camera, &picture.view(), (960, 540));
    let image = picture.read(gpu);
    if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
        image.save(format!("{dir}/{name}.png")).unwrap();
    }
    image
}

/// Every texture the looks name, half dark and half light in 2 ft squares.
fn chequered() -> std::sync::Arc<GroundTextures> {
    use crate::ground::textures::{PX, Texture};
    let mut level: Vec<u8> = (0..PX * PX)
        .flat_map(|n| {
            let (x, y) = (n % PX, n / PX);
            let v = if (x * 8 / PX + y * 8 / PX).is_multiple_of(2) {
                60
            } else {
                180
            };
            [v, v, v, 128]
        })
        .collect();
    let mut levels = vec![level.clone()];
    let mut size = PX;
    while size > 1 {
        size /= 2;
        let row = size as usize * 2;
        level = (0..size as usize * size as usize)
            .flat_map(|n| {
                let (x, y) = (n % size as usize * 2, n / size as usize * 2);
                [0, 1, 2, 3].map(|c| {
                    let at = |x: usize, y: usize| u32::from(level[(y * row + x) * 4 + c]);
                    ((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4) as u8
                })
            })
            .collect();
        levels.push(level.clone());
    }
    let one = |_: &String| {
        Some(Texture {
            ft: 16.0,
            tint: [1.0; 3],
            levels: levels.clone(),
        })
    };
    std::sync::Arc::new(GroundTextures {
        textures: crate::looks::LOOKS.textures.iter().map(one).collect(),
        veins: Vec::new(),
    })
}

#[test]
#[ignore = "needs a GPU"]
fn cave_rock_has_its_themes_texture_all_round_and_keeps_its_colour() {
    let gpu = Gpu::headless().unwrap();
    let theme = CaveTheme::plain(false);
    let textures = chequered();
    for (tilt, what) in [(-60.0, "floor"), (0.0, "wall"), (70.0, "roof")] {
        let plain = themed_cave(&gpu, &theme, &Default::default(), tilt, &format!("plain-{what}"));
        let laid = themed_cave(&gpu, &theme, &textures, tilt, &format!("laid-{what}"));
        let grey = |image: &image::RgbaImage, x, y| i32::from(image.get_pixel(x, y).0[1]);
        let spots = || {
            (20..520)
                .step_by(4)
                .flat_map(|y| (20..940).step_by(4).map(move |x| (x, y)))
        };
        let edges = |image: &image::RgbaImage| {
            spots()
                .filter(|&(x, y)| (grey(image, x, y) - grey(image, x + 4, y)).abs() > 8)
                .count()
        };
        let mean = |image: &image::RgbaImage| {
            spots().map(|(x, y)| grey(image, x, y)).sum::<i32>() / spots().count() as i32
        };
        let (smooth, rough) = (edges(&plain), edges(&laid));
        assert!(rough > smooth + 500, "the {what}: {rough} edges, {smooth} plain");
        let (was, now) = (mean(&plain), mean(&laid));
        assert!((was - now).abs() < 20, "the {what}'s {now} bright, {was} plain");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_pass_left_out_isnt_drawn() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    assert!(renderer.can_leave_out().contains(&"sky"));
    let picture = Offscreen::new(&gpu, 32, 32);
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 0.5,
        fov: 60.0,
        aspect: 1.0,
    };
    renderer.draw(&gpu, &camera, &picture.view(), (32, 32));
    assert_ne!(picture.read(&gpu).get_pixel(16, 1).0[..3], [0, 0, 0]);
    renderer.left_out = renderer.can_leave_out();
    renderer.draw(&gpu, &camera, &picture.view(), (32, 32));
    assert_eq!(picture.read(&gpu).get_pixel(16, 1).0[..3], [0, 0, 0]);
}

#[test]
#[ignore = "needs a GPU"]
fn it_draws_the_same_sky_without_smooth_edges() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    let picture = Offscreen::new(&gpu, 32, 32);
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 0.5,
        fov: 60.0,
        aspect: 1.0,
    };
    renderer.draw(&gpu, &camera, &picture.view(), (32, 32));
    let smooth = picture.read(&gpu).get_pixel(16, 1).0;
    renderer.settings.smooth_edges = false;
    renderer.draw(&gpu, &camera, &picture.view(), (32, 32));
    assert_eq!(renderer.samples(), 1);
    let single = picture.read(&gpu).get_pixel(16, 1).0;
    for (a, b) in smooth.iter().zip(single) {
        assert!(a.abs_diff(b) <= 2, "{smooth:?} vs {single:?}");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_renderer_is_built_for_its_settings_smooth_edges_or_not() {
    let gpu = Gpu::headless().unwrap();
    assert_eq!(Renderer::drawing(&gpu, Settings::PHONE).samples(), 1);
    assert_eq!(Renderer::new(&gpu).samples(), crate::renderer::SAMPLES);
}

#[test]
#[ignore = "needs a GPU"]
fn a_mark_over_a_head_shows_unless_something_nearer_hides_it() {
    use crate::passes::marks::{Glyph, Mark};
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    let picture = Offscreen::new(&gpu, 320, 180);
    let camera = Camera {
        at: Vec3::new(0.0, 6.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let yellow = [1.0, 0.85, 0.1];
    // Over the sea, and under it, where the sea's surface is nearer.
    let (over, under) = (Vec3::new(0.0, 4.0, 60.0), Vec3::new(0.0, -30.0, 60.0));
    let mark = |at, glyph| Mark {
        at,
        lift: 0.0,
        height: 0.15,
        glyph,
        color: yellow,
    };
    let yellows = |renderer: &mut Renderer, at: Vec3| {
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        let seen = camera.to_screen(at).expect("it's ahead");
        let (x, y) = ((seen.x + 1.0) * 160.0, (1.0 - seen.y) * 90.0);
        let mut n = 0;
        for py in (y - 30.0).max(0.0) as u32..(y as u32).min(179) {
            for px in (x - 10.0).max(0.0) as u32..((x + 10.0) as u32).min(319) {
                let [r, g, b, _] = image.get_pixel(px, py).0;
                if r > 200 && g > 160 && b < 80 {
                    n += 1;
                }
            }
        }
        n
    };
    for glyph in [Glyph::Bang, Glyph::Ask] {
        renderer.marks = vec![mark(over, glyph)];
        assert!(yellows(&mut renderer, over) > 20, "{glyph:?} shows over the sea");
        renderer.marks = vec![mark(under, glyph)];
        assert_eq!(yellows(&mut renderer, under), 0, "{glyph:?} is hidden under it");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn the_buildings_round_where_you_stand_are_ready_once_made() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    assert!(
        renderer.ready_around(114.0, 108.0),
        "there's no ground to wait for"
    );
    renderer.ground = Some(std::sync::Arc::new(Cottage(0.0)));
    // In the cottage.
    let camera = Camera {
        at: Vec3::new(114.0, 7.0, 108.0),
        heading: 180.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let picture = Offscreen::new(&gpu, 32, 18);
    renderer.draw(&gpu, &camera, &picture.view(), (32, 18));
    assert!(
        !renderer.ready_around(114.0, 108.0),
        "its walls are still being made"
    );
    renderer.settle(&gpu, &camera);
    assert!(renderer.ready_around(114.0, 108.0));
}

/// A flat lawn at height 0, with a red post 20 ft tall standing at (100, 100), tilted `0` radians.
struct PostLawn(f64);

impl crate::ground::TileSource for PostLawn {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        crate::ground::TileSource::tile(&Lawn, tx, tz)
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        if (tx, tz) != (0, 0) {
            return Vec::new();
        }
        vec![crate::ground::tiles::PlacedObject {
            kind: "post".into(),
            at: [100.0, 0.0, 100.0],
            tilt: self.0,
            scale: 1.0,
            height: 20.0,
            ..Default::default()
        }]
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        let post = br##"{"palette": [{"color": "#ff0000"}], "pieces": [{"type": "box", "size": [1, 20, 1], "at": [0, 10, 0]}]}"##;
        (kind == "post").then(|| std::sync::Arc::new(crate::objects::recipe::Recipe::parse(post).unwrap()))
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_tilted_object_is_drawn_leaning() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::new(100.0, 60.0, 100.0),
        heading: 0.0,
        tilt: -89.9,
        fov: 60.0,
        aspect: 1.0,
    };
    // How many pixels are the post's red, and how far their middle is from the picture's.
    let draw = |tilt: f64, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(PostLawn(tilt)));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 128, 128);
        renderer.draw(&gpu, &camera, &picture.view(), (128, 128));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        let red: Vec<(f64, f64)> = image
            .enumerate_pixels()
            .filter(|(_, _, p)| {
                let [r, g, b, _] = p.0.map(f64::from);
                r > 60.0 && r > 1.6 * g && r > 1.6 * b
            })
            .map(|(x, y, _)| (f64::from(x), f64::from(y)))
            .collect();
        let n = red.len() as f64;
        let (mx, my) = red
            .iter()
            .fold((0.0, 0.0), |(a, b), (x, y)| (a + x / n, b + y / n));
        (red.len(), (mx - 64.0).hypot(my - 64.0))
    };
    let (upright, upright_off) = draw(0.0, "post-upright");
    let (leaning, leaning_off) = draw(60f64.to_radians(), "post-leaning");
    assert!(upright > 0 && leaning > 0, "{upright} and {leaning} red pixels");
    assert!(
        upright_off < 4.0,
        "upright, seen from above, it's in the middle: {upright_off}"
    );
    assert!(
        leaning > upright * 3,
        "leaning, it's seen along its length: {leaning} to {upright}"
    );
    assert!(leaning_off > 8.0, "and off to the side it leans: {leaning_off}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_dungeons_masses_are_seen_through_their_walls_in_the_dark() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(Walled));
    let hall: wanderdelve_world::masses::Mass = serde_json::from_value(serde_json::json!(
        {"id": "hall", "name": "Hall", "at": [400, 0, 460], "size": [60, 30], "height": 20}
    ))
    .unwrap();
    let camera = Camera {
        at: Vec3::new(400.0, 10.0, 400.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let mut draw = |shapes: Vec<crate::shapes::Shape>, name: &str| {
        renderer.shapes = Some(std::sync::Arc::new(std::sync::Mutex::new(shapes)));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 320, 180);
        renderer.draw(&gpu, &camera, &picture.view(), (320, 180));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let empty = draw(Vec::new(), "masses-none");
    let hall = draw(crate::masses::shapes(&[hall], &[]), "masses-hall");
    let bright = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    let middle = (160, 90);
    assert!(
        bright(hall.get_pixel(middle.0, middle.1).0) > bright(empty.get_pixel(middle.0, middle.1).0) + 20,
        "its near wall tints what's behind it"
    );
}

/// The lawn with the cottage, a mark of this kind on each side of its north wall west of its
/// window.
struct Marked(&'static str);

impl crate::ground::TileSource for Marked {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        Lawn.tile(tx, tz)
    }

    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        let mut placed = OneRoom { roofed: true }.plate_structures(px, pz);
        for (_, plan) in &mut placed {
            let plan = std::sync::Arc::make_mut(plan);
            for side in ["left", "right"] {
                let mark = serde_json::json!({"kind": self.0, "side": side, "along": 2, "up": 3,
                    "width": 9, "height": 6});
                plan.floors[0].walls[0]
                    .marks
                    .push(serde_json::from_value(mark).unwrap());
            }
        }
        placed
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_glowing_mark_shines_by_itself_at_night_and_a_plain_one_doesnt() {
    use crate::day_night::{MIDNIGHT, sky_at};
    let gpu = Gpu::headless().unwrap();
    // Indoors, looking at the north wall, its window in the middle.
    let camera = Camera {
        at: Vec3::new(114.0, 7.0, 108.0),
        heading: 180.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let glow = |kind: &'static str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(Marked(kind)));
        renderer.sky = crate::sky::Sky::at(&sky_at(MIDNIGHT));
        let image = shot(&gpu, &mut renderer, &camera, &format!("mark-{kind}"));
        // The brightest pixel either side of the window, low down where the marks are.
        let mut most = [0u8; 3];
        for y in 90..180 {
            for x in (0..90).chain(230..320) {
                let p = image.get_pixel(x, y).0;
                if u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
                    > u32::from(most[0]) + u32::from(most[1]) + u32::from(most[2])
                {
                    most = [p[0], p[1], p[2]];
                }
            }
        }
        most.map(i32::from)
    };
    let (cracks, seams, fungus) = (glow("cracks"), glow("seams"), glow("fungus"));
    assert!(seams[0] > cracks[0] + 100, "seams {seams:?}, cracks {cracks:?}");
    assert!(fungus[1] > cracks[1] + 80, "fungus {fungus:?}, cracks {cracks:?}");
}

/// `FarCave` with a wall in place of its floor, 40 ft high and facing south, untextured, drawn in
/// a theme with this rock variation.
struct VariedWall(wanderdelve_ground::cave_themes::Variation);

impl crate::ground::TileSource for VariedWall {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        FarCave.tile(tx, tz)
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        FarCave.caves()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        let mut theme = CaveTheme::plain(false);
        theme.variation = self.0.clone();
        let vary = crate::ground::caves::variation_id(&theme);
        let mut mesh = FarCave.cave_mesh(slug)?;
        for v in &mut mesh {
            v.at = [v.at[0], FAR[1] + (v.at[2] - FAR[2] + 40.0) / 2.0, FAR[2]];
            v.normal = [0.0, 0.0, -1.0];
            v.vary = [vary; 3];
        }
        Some(mesh)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        FarCave.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        FarCave.near_caves(x, z)
    }
}

/// `FarCave` drawn in a theme whose floors alone are blotted red, as its floor or, standing up, as
/// a wall facing south like `VariedWall`'s.
struct FacedCave {
    wall: bool,
}

impl crate::ground::TileSource for FacedCave {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        FarCave.tile(tx, tz)
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        FarCave.caves()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        use wanderdelve_ground::cave_themes::{Facing, Patches, Variation};
        let mut theme = CaveTheme::plain(false);
        let patches = Some(Patches {
            color: [220, 30, 20],
            size: 6.0,
            share: 0.9,
        });
        theme.floors = Some(Facing {
            variation: Variation {
                patches,
                ..Default::default()
            },
            ..Default::default()
        });
        let vary = crate::ground::caves::variation_ids(&theme);
        let mut mesh = FarCave.cave_mesh(slug)?;
        for v in &mut mesh {
            if self.wall {
                v.at = [v.at[0], FAR[1] + (v.at[2] - FAR[2] + 40.0) / 2.0, FAR[2]];
                v.normal = [0.0, 0.0, -1.0];
            }
            v.vary = vary;
        }
        Some(mesh)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        FarCave.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        FarCave.near_caves(x, z)
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_cave_theme_draws_its_floors_as_it_sets_them_apart_from_its_walls() {
    let gpu = Gpu::headless().unwrap();
    let redness = |wall: bool, camera: Camera, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(FacedCave { wall }));
        let image = shot(&gpu, &mut renderer, &camera, name);
        let pixels = (40..140).flat_map(|y| (60..260).map(move |x| (x, y)));
        let red: f64 = pixels
            .map(|(x, y)| {
                let p = image.get_pixel(x, y).0;
                f64::from(p[0]) - f64::from(p[1])
            })
            .sum();
        red / 20000.0
    };
    let floor = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 12.0, 0.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let wall = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 20.0, -30.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let on_floor = redness(false, floor, "cave-faced-floor");
    let on_wall = redness(true, wall, "cave-faced-wall");
    assert!(on_floor > on_wall + 20.0, "floor {on_floor}, wall {on_wall}");
}

/// `FarCave`'s floor blending east into a region blotted red.
struct RegionedCave;

impl crate::ground::TileSource for RegionedCave {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        FarCave.tile(tx, tz)
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        FarCave.caves()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        use wanderdelve_ground::cave_themes::{Patches, Variation};
        let mut hot = CaveTheme::plain(false);
        hot.variation = Variation {
            patches: Some(Patches {
                color: [220, 30, 20],
                size: 6.0,
                share: 0.9,
            }),
            ..Default::default()
        };
        let ids = crate::ground::caves::variation_ids(&hot);
        let mut mesh = FarCave.cave_mesh(slug)?;
        for v in &mut mesh {
            v.other = ids.map(|id| crate::ground::caves::other_of(-1.0, id));
            v.mix = if v.at[0] > FAR[0] { 1.0 } else { 0.0 };
        }
        Some(mesh)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        FarCave.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        FarCave.near_caves(x, z)
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_cave_region_draws_its_theme_blending_from_the_networks_own() {
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.ground = Some(std::sync::Arc::new(RegionedCave));
    let camera = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 12.0, 0.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let image = shot(&gpu, &mut renderer, &camera, "cave-region");
    let redness = |xs: std::ops::Range<u32>| {
        let n = xs.len() as f64 * 100.0;
        let red: f64 = (40..140)
            .flat_map(|y| xs.clone().map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = image.get_pixel(x, y).0;
                f64::from(p[0]) - f64::from(p[1])
            })
            .sum();
        red / n
    };
    let (west, east) = (redness(20..100), redness(220..300));
    assert!(
        (west - east).abs() > 10.0,
        "one side's blotted: west {west}, east {east}"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn a_cave_themes_strata_band_its_rock_its_streaks_run_down_it_and_its_patches_blot_it() {
    use wanderdelve_ground::cave_themes::{Patches, Strata, Streaks, Variation};
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 20.0, -30.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let seen = |variation: Variation, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(VariedWall(variation)));
        let image = shot(&gpu, &mut renderer, &camera, name);
        // How much redder than green it is: the rock's grey, the variations red.
        let red = |x: u32, y: u32| {
            let p = image.get_pixel(x, y).0;
            f64::from(p[0]) - f64::from(p[1])
        };
        let spread = |values: Vec<f64>| {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64
        };
        // How much rows differ from one another, and columns.
        let rows = spread(
            (20..160)
                .map(|y| (40..280).map(|x| red(x, y)).sum::<f64>() / 240.0)
                .collect(),
        );
        let columns = spread(
            (40..280)
                .map(|x| (20..160).map(|y| red(x, y)).sum::<f64>() / 140.0)
                .collect(),
        );
        let pixels = spread(
            (20..160)
                .flat_map(|y| (40..280).map(move |x| (x, y)))
                .map(|(x, y)| red(x, y))
                .collect(),
        );
        (rows, columns, pixels)
    };
    let plain = seen(Variation::default(), "cave-plain");
    let red = [200, 40, 30];
    let strata = seen(
        Variation {
            strata: Some(Strata {
                color: red,
                every: 4.0,
                strength: 0.8,
            }),
            ..Default::default()
        },
        "cave-strata",
    );
    let streaks = seen(
        Variation {
            streaks: Some(Streaks {
                color: red,
                strength: 0.9,
            }),
            ..Default::default()
        },
        "cave-streaks",
    );
    let patches = seen(
        Variation {
            patches: Some(Patches {
                color: red,
                size: 6.0,
                share: 0.4,
            }),
            ..Default::default()
        },
        "cave-patches",
    );
    assert!(
        strata.0 > plain.0 * 4.0 + 4.0 && strata.0 > strata.1 * 3.0,
        "strata {strata:?}, plain {plain:?}"
    );
    assert!(
        streaks.1 > plain.1 * 3.0 + 1.0 && streaks.1 > streaks.0 * 2.0,
        "streaks {streaks:?}, plain {plain:?}"
    );
    assert!(
        patches.2 > plain.2 * 4.0 + 20.0,
        "patches {patches:?}, plain {plain:?}"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn a_cave_themes_veins_line_its_rock_and_glowing_ones_shine_in_the_dark() {
    use wanderdelve_ground::cave_themes::{Variation, VeinGlow, Veins};
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 20.0, -30.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let veins = |glow: Option<VeinGlow>| Variation {
        veins: Some(Veins {
            color: [30, 30, 30],
            strength: 1.0,
            size: 12.0,
            width: 0.05,
            fine: 0.5,
            glow,
        }),
        ..Default::default()
    };
    let seen = |variation: Variation, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(VariedWall(variation)));
        let image = shot(&gpu, &mut renderer, &camera, name);
        let pixels: Vec<[u8; 4]> = (20..160)
            .flat_map(|y| (40..280).map(move |x| (x, y)))
            .map(|(x, y)| image.get_pixel(x, y).0)
            .collect();
        pixels
    };
    let plain = seen(Variation::default(), "cave-plain");
    let lined = seen(veins(None), "cave-veins");
    let glowing = seen(
        veins(Some(VeinGlow {
            color: [255, 110, 30],
            share: 0.9,
        })),
        "cave-veins-glowing",
    );
    let darkest = |p: &[[u8; 4]]| p.iter().map(|p| p[1]).min().unwrap();
    let plain_green = plain.iter().map(|p| u32::from(p[1])).sum::<u32>() / plain.len() as u32;
    let dark = lined
        .iter()
        .filter(|p| u32::from(p[1]) + 12 < plain_green)
        .count();
    let share = dark as f64 / lined.len() as f64;
    assert!(
        (0.03..0.4).contains(&share),
        "{share} of it veins, darkest {}",
        darkest(&lined)
    );
    let hot = glowing.iter().filter(|p| p[0] > 180 && p[0] > p[2] + 100).count();
    assert!(hot * 2 > dark, "{hot} glowing of {dark} on veins");
    assert_eq!(plain.iter().filter(|p| p[0] > 180).count(), 0);
}

/// `FarCave` with a pool of `liquid` 3 ft deep over the east half of its floor.
struct PooledCave(wanderdelve_ground::cave_pools::Liquid);

impl crate::ground::TileSource for PooledCave {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        FarCave.tile(tx, tz)
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        FarCave.caves()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        FarCave.cave_mesh(slug)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        FarCave.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        FarCave.near_caves(x, z)
    }
    fn cave_water(&self, tile: (i64, i64)) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
        let [x, y, z] = FAR.map(f64::from);
        let mut out = Vec::new();
        for i in 0..10 {
            for k in -10..10 {
                let at = [x + 4.0 * f64::from(i), z + 4.0 * f64::from(k)];
                let here = ((at[0] / 512.0).floor() as i64, (at[1] / 512.0).floor() as i64);
                if here != tile {
                    continue;
                }
                out.push((
                    at,
                    wanderdelve_ground::cave_pools::Wet {
                        bottom: y,
                        ceiling: y + 30.0,
                        level: y + 3.0,
                        liquid: self.0,
                        flow: None,
                        pool: 0,
                        light: Default::default(),
                    },
                ));
            }
        }
        out
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_caves_pools_show_dark_water_and_glowing_lava_over_its_floor() {
    use wanderdelve_ground::cave_pools::Liquid;
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 18.0, -30.0),
        heading: 0.0,
        tilt: -0.6,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let seen = |source: std::sync::Arc<dyn crate::ground::TileSource + Send + Sync>, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(source);
        shot(&gpu, &mut renderer, &camera, name)
    };
    let dry = seen(std::sync::Arc::new(FarCave), "cave-dry");
    let water = seen(std::sync::Arc::new(PooledCave(Liquid::Water)), "cave-water");
    let lava = seen(std::sync::Arc::new(PooledCave(Liquid::Lava)), "cave-lava");
    // The pool's on the east half, the screen's left as the camera looks north.
    let mean = |image: &image::RgbaImage, x0: u32, x1: u32| {
        let mut sum = [0u32; 3];
        let mut n = 0;
        for y in 90..170 {
            for x in x0..x1 {
                let p = image.get_pixel(x, y).0;
                for c in 0..3 {
                    sum[c] += u32::from(p[c]);
                }
                n += 1;
            }
        }
        sum.map(|s| s as f64 / f64::from(n))
    };
    let (dry_pool, dry_floor) = (mean(&dry, 20, 140), mean(&dry, 180, 300));
    let (wet_pool, wet_floor) = (mean(&water, 20, 140), mean(&water, 180, 300));
    let hot = (90..170)
        .flat_map(|y| (20..140).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = lava.get_pixel(x, y).0;
            p[0] > 200 && u16::from(p[0]) > u16::from(p[2]) + 100
        })
        .count();
    let blue = |c: [f64; 3]| c[2] - c[0];
    assert!(
        blue(wet_pool) > blue(dry_pool) + 6.0,
        "water {wet_pool:?}, dry {dry_pool:?}"
    );
    assert!(
        (wet_floor[1] - dry_floor[1]).abs() < 3.0,
        "the dry half's as it was: {wet_floor:?}, {dry_floor:?}"
    );
    assert!(hot > 120 * 80 / 6, "{hot} pixels of the lava glow");
}

/// FarCave with water falling across the camera's view, 12 ft to 3 ft over its floor.
struct FallingCave;

impl crate::ground::TileSource for FallingCave {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        FarCave.tile(tx, tz)
    }
    fn caves(&self) -> Vec<crate::ground::tiles::CaveNetwork> {
        FarCave.caves()
    }
    fn cave_mesh(&self, slug: &str) -> Option<Vec<crate::ground::caves::CaveVertex>> {
        FarCave.cave_mesh(slug)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        FarCave.cave_air(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        FarCave.near_caves(x, z)
    }
    fn cave_falls(&self, tile: (i64, i64)) -> Vec<wanderdelve_ground::cave_pools::Fall> {
        let [x, y, z] = FAR.map(f64::from);
        let at = [x, z + 6.0];
        if ((at[0] / 512.0).floor() as i64, (at[1] / 512.0).floor() as i64) != tile {
            return Vec::new();
        }
        vec![wanderdelve_ground::cave_pools::Fall {
            at,
            across: [1.0, 0.0],
            width: 16.0,
            top: y + 12.0,
            bottom: y + 3.0,
            liquid: wanderdelve_ground::cave_pools::Liquid::Water,
            flow: wanderdelve_ground::cave_pools::Flow { way: 0.0, speed: 3.0 },
        }]
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_fall_between_a_caves_pools_shows_white_where_it_rushes() {
    let gpu = Gpu::headless().unwrap();
    let camera = Camera {
        at: Vec3::from(FAR) + Vec3::new(0.0, 8.0, -20.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 70.0,
        aspect: 320.0 / 180.0,
    };
    let seen = |source: std::sync::Arc<dyn crate::ground::TileSource + Send + Sync>, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(source);
        shot(&gpu, &mut renderer, &camera, name)
    };
    let dry = seen(std::sync::Arc::new(FarCave), "cave-no-fall");
    let fall = seen(std::sync::Arc::new(FallingCave), "cave-fall");
    // It hangs in the middle, over the floor and the dark beyond, white in streaks.
    let changed = (70..120)
        .flat_map(|y| (130..190).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (a, b) = (dry.get_pixel(x, y).0, fall.get_pixel(x, y).0);
            (0..3).any(|c| a[c].abs_diff(b[c]) > 20)
        })
        .count();
    assert!(changed > 60 * 50 / 2, "{changed} pixels show the fall");
}

#[test]
#[ignore = "needs a GPU"]
fn a_caves_lava_lights_the_rock_round_it_warm() {
    use crate::day_night::{MIDDAY, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    // In the fixture's domed cave, looking up over the lava at its dome.
    let camera = Camera {
        at: Vec3::new(550.0, -16.0, 430.0),
        heading: 0.0,
        tilt: 10.0,
        fov: 60.0,
        aspect: 320.0 / 180.0,
    };
    let draw = |lava: bool, name: &str| {
        let ground = crate::testworld::fixture_ground();
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(CaveLamp(
            std::sync::Arc::new(ground),
            false,
            None,
            lava,
        )));
        renderer.sky = Sky::at(&sky_at(MIDDAY));
        shot(&gpu, &mut renderer, &camera, name)
    };
    let dark = draw(false, "cave-no-lava");
    let lit = draw(true, "cave-lava-lit");
    // The rock over the lava, the picture's top half, is lit warm.
    let sum = |image: &image::RgbaImage, c: usize| -> u64 {
        (0..80)
            .flat_map(|y| (0..320).map(move |x| (x, y)))
            .map(|(x, y)| u64::from(image.get_pixel(x, y).0[c]))
            .sum()
    };
    let (red, blue) = (
        sum(&lit, 0).saturating_sub(sum(&dark, 0)),
        sum(&lit, 2).saturating_sub(sum(&dark, 2)),
    );
    assert!(red > 80 * 320 * 8, "red up {red}");
    assert!(red > blue * 3, "warm: red up {red}, blue {blue}");
}

/// Flat ground at 0, with cells 10 to 19 each way of tile (0, 0) in terrain `.0`, a pond 2 ft deep
/// over them where `.1`.
struct LavaPond(u16, bool);

impl crate::ground::TileSource for LavaPond {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        use wanderdelve_ground::{CELL_CORNERS, TILE_CELLS};
        let mut level = vec![f32::NAN; TILE_CELLS * TILE_CELLS];
        let mut terrain = vec![0; TILE_CELLS * TILE_CELLS];
        if (tx, tz) == (0, 0) {
            for j in 10..20 {
                for i in 10..20 {
                    terrain[j * TILE_CELLS + i] = self.0;
                    if self.1 {
                        level[j * TILE_CELLS + i] = 2.0;
                    }
                }
            }
        }
        Some(wanderdelve_ground::DrawnTile {
            biomes: wanderdelve_ground::Biomes::stock(),
            heights: vec![0.0; CELL_CORNERS * CELL_CORNERS],
            terrain,
            level: self.1.then_some(level),
            kind: vec![1; TILE_CELLS * TILE_CELLS],
            flow: None,
            paint: None,
            mouth: None,
            road: None,
            ways: None,
        })
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_lava_lake_lights_its_shore_at_night() {
    use crate::day_night::{MIDNIGHT, sky_at};
    use crate::sky::Sky;
    let gpu = Gpu::headless().unwrap();
    let volcanic = wanderdelve_ground::Biomes::stock().first[26] as u16;
    // Straight down over its south shore, 8 ft out from it.
    let camera = Camera {
        at: Vec3::new(120.0, 40.0, 168.0),
        heading: 0.0,
        tilt: -89.0,
        fov: 20.0,
        aspect: 1.0,
    };
    let draw = |pond: bool, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.ground = Some(std::sync::Arc::new(LavaPond(volcanic, pond)));
        renderer.sky = Sky::at(&sky_at(MIDNIGHT));
        renderer.settle(&gpu, &camera);
        let picture = Offscreen::new(&gpu, 64, 64);
        renderer.draw(&gpu, &camera, &picture.view(), (64, 64));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        (image.get_pixel(32, 32).0.map(i32::from), renderer.lights.lights)
    };
    let (dry, none) = draw(false, "pond-dry");
    let (lit, nine) = draw(true, "pond-lava");
    assert_eq!((none, nine), (0, 9));
    // Brighter, though the night's grading greys light this dim.
    assert!(lit[0] > dry[0] + 30, "{lit:?} vs {dry:?}");
}
