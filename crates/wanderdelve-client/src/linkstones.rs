//! Linkstones as you see them: each a glowing sphere, with the portals' patterns and colors running up
//! or down it. It lights nothing round it. One that's dormant, open and connected to nothing, is
//! unlit.

use std::sync::{Arc, LazyLock};

use glam::{Mat4, Vec3};
use wanderdelve_render::shapes::{Geometry, Mesh, Shape, ShapeLook, ShapeVertex};
use wanderdelve_world::dungeons::{Color, Dungeon, Pattern, Place};
use wanderdelve_world::linkstones::{Flow, Linkstone, RADIUS_FT};
use wanderdelve_world::source::Source;

use crate::portals::pattern_number;

/// How far out a stone's halo goes, in its radii, and the ball the stone's drawn in, a little bigger
/// so its flat sides don't cut into the stone.
const HALO: f32 = 2.0;
const OVER: f32 = 1.01;
/// How many sides a ball has round it, and from its bottom to its top.
const ROUND: u32 = 48;
const UP: u32 = 24;

/// The two balls a stone's drawn in, round its middle, a radius of 1 being the stone's.
static BALLS: LazyLock<Arc<Mesh>> = LazyLock::new(|| {
    let mut mesh = Mesh {
        corners: Vec::new(),
        triangles: Vec::new(),
    };
    for (radius, halo) in [(OVER, 0.0), (HALO, 1.0)] {
        let first = mesh.corners.len() as u32;
        for j in 0..=UP {
            let (out, up) = (std::f32::consts::PI * j as f32 / UP as f32).sin_cos();
            for i in 0..=ROUND {
                let (z, x) = (std::f32::consts::TAU * i as f32 / ROUND as f32).sin_cos();
                let place = [x * out * radius, -up * radius, z * out * radius];
                mesh.corners.push(ShapeVertex {
                    place,
                    normal: place,
                    uv: [halo, 0.0],
                });
            }
        }
        for j in 0..UP {
            for i in 0..ROUND {
                let a = first + j * (ROUND + 1) + i;
                let b = a + ROUND + 1;
                mesh.triangles.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    Arc::new(mesh)
});

/// The light of a stone with its middle at `middle`, `clock` seconds in, its fog running down with
/// `down`.
pub fn light(middle: [f64; 3], (pattern, color): (Pattern, Color), down: bool, clock: f64) -> Shape {
    let at = glam::DVec3::from(middle).as_vec3();
    let model = Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(RADIUS_FT as f32));
    let [r, g, b] = color.0.map(|c| f32::from(c) / 255.0);
    let [hr, hg, hb] = [r, g, b].map(|c| 0.85 + 0.15 * c);
    Shape {
        geometry: Geometry::Mesh(BALLS.clone()),
        look: ShapeLook {
            model: model.to_cols_array_2d(),
            color: [r, g, b, 1.0],
            hot: [hr, hg, hb, 1.0],
            repeat_scroll: [
                RADIUS_FT as f32,
                pattern_number(pattern),
                f32::from(u8::from(down)),
                0.0,
            ],
            play: [clock as f32, 0.0, 0.0, 0.0],
            misc: [0.0, 0.0, 0.0, 2.0],
        },
    }
}

/// The Linkstones on continent `land`, or in `inside` for one in a dungeon.
pub fn here(source: &Source, land: &str, inside: Option<&Dungeon>) -> Vec<Linkstone> {
    let place = match inside {
        Some(dungeon) => Place::Dungeon(dungeon.id.clone()),
        None => Place::Land(land.into()),
    };
    let mut all = wanderdelve_world::linkstones::linkstones(source);
    all.retain(|s| s.place == place);
    all
}

/// The light in each of `stones` but the dormant ones, `clock` seconds in.
pub fn shapes(stones: &[Linkstone], clock: f64) -> Vec<Shape> {
    let lit = |s: &Linkstone| light(s.middle(), (s.pattern, s.color), s.flow == Flow::Down, clock);
    stones.iter().filter(|s| !s.dormant).map(lit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stones_where_you_are_are_lit_as_theyre_set() {
        use wanderdelve_world::linkstones::LINKSTONES;
        let mut package = wanderdelve_source::testing::dungeon_world();
        let record = |x: f64, flow: &str| {
            let record = serde_json::json!({"id": "a", "name": "a", "at": [x, 10.0, 110.0], "flow": flow});
            record.as_object().unwrap().clone()
        };
        let land = package.lands.get_mut("main").unwrap();
        land.records.insert(LINKSTONES, "a", record(30.0, "up")).unwrap();
        let cellar = package
            .lands
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        cellar
            .records
            .insert(LINKSTONES, "a", record(110.0, "down"))
            .unwrap();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        for (inside, x, down) in [(None, 30.0, 0.0), (dungeons.values().next(), 110.0, 1.0)] {
            let lit = shapes(&here(&source, "main", inside), 2.0);
            assert_eq!(lit.len(), 1);
            assert_eq!(lit[0].look.model[3][..3], [x, 13.9, 110.0]);
            assert_eq!((lit[0].look.repeat_scroll[2], lit[0].look.play[0]), (down, 2.0));
        }
    }
    use wanderdelve_world::linkstones::{Holder, MIDDLE_FT};
    #[test]
    fn an_open_stone_connected_to_nothing_is_unlit_till_one_is() {
        use wanderdelve_world::linkstones::LINKSTONES;
        let mut package = wanderdelve_source::testing::dungeon_world();
        let stone = |id: &str, links: &[&str]| {
            let record = serde_json::json!({"id": id, "name": id, "at": [30.0, 10.0, 110.0], "open": true, "links": links});
            record.as_object().unwrap().clone()
        };
        let land = package.lands.get_mut("main").unwrap();
        land.records
            .insert(LINKSTONES, "dark", stone("dark", &[]))
            .unwrap();
        land.records
            .insert(LINKSTONES, "lit", stone("lit", &["other"]))
            .unwrap();
        land.records
            .insert(LINKSTONES, "other", stone("other", &[]))
            .unwrap();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = Source::package(set, &package.manifest.slug).unwrap();
        let here = here(&source, "main", None);
        let dormant: Vec<(&str, bool)> = here.iter().map(|s| (s.name.as_str(), s.dormant)).collect();
        assert_eq!(dormant, [("dark", true), ("lit", false), ("other", false)]);
        assert_eq!(shapes(&here, 0.0).len(), 2);
    }

    #[test]
    fn a_stones_light_is_round_its_middle_and_runs_the_way_its_set() {
        let look = |down| {
            light(
                [10.0, 5.0, -3.0],
                (Pattern::PoolRings, Color([255, 0, 0])),
                down,
                4.0,
            )
        };
        let up = look(false);
        assert_eq!(up.look.repeat_scroll, [1.25, 2.0, 0.0, 0.0]);
        assert_eq!(look(true).look.repeat_scroll[2], 1.0);
        assert_eq!(up.look.play[0], 4.0);
        let model = Mat4::from_cols_array_2d(&up.look.model);
        let middle = Vec3::new(10.0, 5.0, -3.0);
        let (corners, triangles) = up.geometry.mesh();
        for c in &corners {
            let far = model.transform_point3(c.place.into()).distance(middle);
            let want = RADIUS_FT as f32 * if c.uv[0] > 0.5 { HALO } else { OVER };
            assert!((far - want).abs() < 0.001, "{far}");
            let off = model.transform_vector3(c.normal.into());
            assert!((middle + off).distance(model.transform_point3(c.place.into())) < 0.001);
        }
        assert!(triangles.iter().all(|&i| (i as usize) < corners.len()));
    }

    #[test]
    #[ignore = "needs a GPU; run by hand to look the stones over"]
    fn picture_of_a_stone_in_every_pattern() {
        use wanderdelve_render::day_night::{MIDNIGHT, sky_at};
        let gpu = wanderdelve_render::Gpu::headless().unwrap();
        let mut renderer = wanderdelve_render::Renderer::new(&gpu);
        let camera = wanderdelve_render::Camera {
            at: Vec3::new(0.0, 4.0, 12.0),
            heading: 180.0,
            tilt: 0.0,
            fov: 45.0,
            aspect: 2.0,
        };
        let colors = [[26, 173, 168], [84, 125, 255], [235, 41, 36], [150, 84, 255]];
        let stone = |n: usize, down| {
            let (pattern, _) = Pattern::ALL[n];
            let middle = [(n % 4) as f64 * 4.0 - 6.0, 6.2 - (n / 4) as f64 * 4.4, 0.0];
            light(middle, (pattern, Color(colors[n % 4])), down, 12.3)
        };
        for (name, night, down) in [
            ("day", false, false),
            ("night", true, false),
            ("down", true, true),
        ] {
            if night {
                renderer.sky = wanderdelve_render::sky::Sky::at(&sky_at(MIDNIGHT));
            }
            let stones = (0..8).map(|n| stone(n, down)).collect();
            renderer.shapes = Some(Arc::new(std::sync::Mutex::new(stones)));
            let picture = wanderdelve_render::Offscreen::new(&gpu, 1440, 720);
            renderer.draw(&gpu, &camera, &picture.view(), (1440, 720));
            let file = crate::testing::pictures_dir().join(format!("linkstones-{name}.png"));
            picture.read(&gpu).save(file).unwrap();
        }
    }

    /// A flat Land with each holder in a row on it, 9 ft apart.
    struct Row(Arc<wanderdelve_ground::Ground>);

    impl Row {
        fn new() -> (tempfile::TempDir, Row) {
            let mut package = wanderdelve_source::testing::bare();
            let land = package.lands.get_mut("main").unwrap();
            for (cx, cz) in (0..3).flat_map(|x| (0..3).map(move |z| (x, z))) {
                land.ground.insert(cx, cz, wanderdelve_source::Chunk::flat(40));
            }
            let (dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
            let source = wanderdelve_world::source::Source::package(set, "bare").unwrap();
            let ground = wanderdelve_ground::Ground::of(Arc::new(source), "main");
            (dir, Row(Arc::new(ground)))
        }
    }

    impl wanderdelve_render::ground::tiles::TileSource for Row {
        fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
            self.0.tile(tx, tz)
        }
        fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
            self.0.ground_height(x, z)
        }
        fn placed_objects(&self, tx: i64, tz: i64) -> Vec<wanderdelve_render::ground::tiles::PlacedObject> {
            if (tx, tz) != (0, 0) {
                return Vec::new();
            }
            let stood = |(n, (holder, _)): (usize, (Holder, &str))| {
                let place = wanderdelve_ground::ObjectPlacement {
                    kind: holder.kind().into(),
                    x: 20.0 + 9.0 * n as f64,
                    z: 20.0,
                    scale: 1.0,
                    ..Default::default()
                };
                self.0.stood(&place).unwrap().unwrap().into()
            };
            Holder::ALL.into_iter().enumerate().map(stood).collect()
        }
        fn object_recipe(&self, kind: &str) -> Option<Arc<wanderdelve_render::objects::recipe::Recipe>> {
            let holder = Holder::of_kind(kind)?;
            wanderdelve_render::objects::recipe::Recipe::parse(holder.definition().as_bytes())
                .ok()
                .map(Arc::new)
        }
    }

    #[test]
    #[ignore = "needs a GPU; run by hand to look the holders over"]
    fn pictures_of_a_stone_in_every_holder() {
        use wanderdelve_render::day_night::{MIDNIGHT, sky_at};
        let gpu = wanderdelve_render::Gpu::headless().unwrap();
        let (_dir, row) = Row::new();
        let mut renderer = wanderdelve_render::Renderer::new(&gpu);
        renderer.ground = Some(Arc::new(row));
        let violet = Color([150, 84, 255]);
        let stones = (0..6).map(|n| {
            light(
                [20.0 + 9.0 * f64::from(n), 10.0 + MIDDLE_FT, 20.0],
                (Pattern::DeepWell, violet),
                false,
                12.3,
            )
        });
        renderer.shapes = Some(Arc::new(std::sync::Mutex::new(stones.collect())));
        for (name, night) in [("day", false), ("night", true)] {
            if night {
                renderer.sky = wanderdelve_render::sky::Sky::at(&sky_at(MIDNIGHT));
            }
            for (half, x) in [("a", 29.0), ("b", 56.0)] {
                let camera = wanderdelve_render::Camera {
                    at: Vec3::new(x, 18.0, 44.0),
                    heading: 180.0,
                    tilt: -9.0,
                    fov: 30.0,
                    aspect: 2.0,
                };
                renderer.settle(&gpu, &camera);
                let picture = wanderdelve_render::Offscreen::new(&gpu, 1440, 720);
                renderer.draw(&gpu, &camera, &picture.view(), (1440, 720));
                let file =
                    crate::testing::pictures_dir().join(format!("linkstone-holders-{name}-{half}.png"));
                picture.read(&gpu).save(file).unwrap();
            }
        }
    }

    #[test]
    #[ignore = "needs a GPU; run by hand to look the stones over"]
    fn picture_of_a_stone_hung_from_a_ceiling() {
        use wanderdelve_world::linkstones::LINKSTONES;
        let gpu = wanderdelve_render::Gpu::headless().unwrap();
        let mut package = wanderdelve_source::testing::dungeon_world();
        let mut plan = package.records.get("structures", "cellar").unwrap().clone();
        let mut upper = plan["floors"][0].clone();
        (upper["id"], upper["y"]) = ("upper".into(), 14.into());
        plan["floors"].as_array_mut().unwrap().push(upper);
        package.records.insert("structures", "cellar", plan).unwrap();
        let record =
            serde_json::json!({"id": "a", "name": "a", "at": [110.0, 10.0, 110.0], "holder": "chains"});
        let cellar = package
            .lands
            .get_mut(wanderdelve_source::testing::DUNGEON)
            .unwrap();
        cellar
            .records
            .insert(LINKSTONES, "a", record.as_object().unwrap().clone())
            .unwrap();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let catalogue = crate::packages::catalogue(&set);
        let source = Arc::new(Source::package(set, &package.manifest.slug).unwrap());
        let dungeons = wanderdelve_world::dungeons::dungeons_in(&source);
        let dungeon = dungeons.values().next().unwrap();
        let ground = wanderdelve_ground::Ground::of_dungeon(source.clone(), dungeon).unwrap();
        let mut renderer = wanderdelve_render::Renderer::new(&gpu);
        renderer.ground = Some(Arc::new(wanderdelve_render::objects::WithObjects {
            inner: Arc::new(ground),
            catalogue,
            grounds: Arc::default(),
            yours: None,
            caves_as: Default::default(),
        }));
        let lit = shapes(&here(&source, "main", Some(dungeon)), 12.3);
        renderer.shapes = Some(Arc::new(std::sync::Mutex::new(lit)));
        let camera = wanderdelve_render::Camera {
            at: Vec3::new(110.0, 16.0, 124.0),
            heading: 180.0,
            tilt: 8.0,
            fov: 70.0,
            aspect: 1.0,
        };
        renderer.settle(&gpu, &camera);
        let picture = wanderdelve_render::Offscreen::new(&gpu, 900, 900);
        renderer.draw(&gpu, &camera, &picture.view(), (900, 900));
        let file = crate::testing::pictures_dir().join("linkstone-hung.png");
        picture.read(&gpu).save(file).unwrap();
    }
}
