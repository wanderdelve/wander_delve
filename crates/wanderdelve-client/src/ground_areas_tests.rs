use wanderdelve_protocol::messages::{EffectAreaFromServer, EffectAreaGoneFromServer, ServerMessage};
use wanderdelve_render::shapes::Geometry;

use crate::ground_areas::GroundAreas;

fn area(id: i64, harmful: bool) -> ServerMessage {
    ServerMessage::EffectArea(EffectAreaFromServer {
        id,
        at: [0.0, 0.0, 0.0],
        radius: 5.0,
        dir: [1.0, 0.0],
        lasts: 10.0,
        harmful,
        ..Default::default()
    })
}

fn flat(_: f64, _: f64) -> Vec<f64> {
    vec![0.0]
}

fn nobody(_: i64) -> Option<[f64; 3]> {
    None
}

#[test]
fn an_area_is_drawn_till_it_ends_or_runs_out() {
    let mut areas = GroundAreas::default();
    areas.hear(&area(1, true), 0.0);
    let shapes = areas.shapes([0.0; 3], 1.0, &nobody, &flat);
    assert_eq!(shapes.len(), 5, "the sheet, three lifted copies and the curtain");
    let lifts: Vec<f32> = shapes[..4].iter().map(|s| s.look.model[3][1]).collect();
    assert_eq!(lifts, vec![0.0, 0.33, 0.66, 1.0]);
    let opacities: Vec<f32> = shapes[..4].iter().map(|s| s.look.color[3]).collect();
    assert!(
        opacities.windows(2).all(|w| w[1] < w[0]),
        "fainter as they rise: {opacities:?}"
    );
    areas.hear(
        &ServerMessage::EffectAreaGone(EffectAreaGoneFromServer { id: 1 }),
        2.0,
    );
    assert!(areas.shapes([0.0; 3], 2.0, &nobody, &flat).is_empty(), "it ended");
    areas.hear(&area(2, true), 3.0);
    assert!(
        areas.shapes([0.0; 3], 14.0, &nobody, &flat).is_empty(),
        "it ran out"
    );
    assert!(areas.is_empty());
}

#[test]
fn harm_and_help_look_different_and_far_ones_arent_drawn() {
    let mut areas = GroundAreas::default();
    areas.hear(&area(1, true), 0.0);
    let harm = areas.shapes([0.0; 3], 0.0, &nobody, &flat)[0].look.color;
    let mut areas = GroundAreas::default();
    areas.hear(&area(1, false), 0.0);
    let help = areas.shapes([0.0; 3], 0.0, &nobody, &flat)[0].look.color;
    assert!(
        harm[0] > harm[1] && help[1] > help[0],
        "red to keep out of, green to stand in"
    );
    assert!(
        areas.shapes([400.0, 0.0, 0.0], 0.0, &nobody, &flat).is_empty(),
        "too far"
    );
}

#[test]
fn an_area_that_follows_a_unit_is_built_again_where_it_goes() {
    let mut areas = GroundAreas::default();
    let ServerMessage::EffectArea(mut m) = area(1, true) else {
        unreachable!()
    };
    m.follows = 7;
    areas.hear(&ServerMessage::EffectArea(m), 0.0);
    let middle = |shapes: &[wanderdelve_render::shapes::Shape]| {
        let Geometry::Mesh(mesh) = &shapes[0].geometry else {
            panic!("not a mesh")
        };
        let xs: Vec<f32> = mesh.corners.iter().map(|c| c.place[0]).collect();
        (xs.iter().cloned().fold(f32::MAX, f32::min) + xs.iter().cloned().fold(f32::MIN, f32::max)) / 2.0
    };
    let here = areas.shapes([0.0; 3], 0.0, &|_| Some([0.0; 3]), &flat);
    assert!(middle(&here).abs() < 0.5);
    let soon = areas.shapes([0.0; 3], 0.05, &|_| Some([10.0, 0.0, 0.0]), &flat);
    assert!(middle(&soon).abs() < 0.5, "not built again so soon");
    let later = areas.shapes([0.0; 3], 0.5, &|_| Some([10.0, 0.0, 0.0]), &flat);
    assert!(
        (middle(&later) - 10.0).abs() < 0.5,
        "built again round where it's gone"
    );
}

/// A flat Land to draw areas on.
struct Lawn(std::sync::Arc<wanderdelve_ground::Ground>);

impl wanderdelve_render::ground::tiles::TileSource for Lawn {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        self.0.tile(tx, tz)
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.0.ground_height(x, z)
    }
}

#[test]
#[ignore = "needs a GPU; run by hand to look the areas over"]
fn pictures_of_areas_on_the_ground() {
    use glam::Vec3;
    use std::sync::Arc;
    let mut package = wanderdelve_source::testing::bare();
    let land = package.lands.get_mut("main").unwrap();
    for (cx, cz) in (0..3).flat_map(|x| (0..3).map(move |z| (x, z))) {
        land.ground.insert(cx, cz, wanderdelve_source::Chunk::flat(40));
    }
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
    let source = wanderdelve_world::source::Source::package(set, "bare").unwrap();
    let ground = Arc::new(wanderdelve_ground::Ground::of(Arc::new(source), "main"));
    let y = ground.height_at(40.0, 40.0).unwrap().unwrap();
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    renderer.ground = Some(Arc::new(Lawn(ground)));
    let mut areas = GroundAreas::default();
    let mut put = |id: i64, at: [f64; 3], harmful: bool, form: &str, radius: f64| {
        areas.hear(
            &ServerMessage::EffectArea(EffectAreaFromServer {
                id,
                at,
                radius,
                width: 5.0,
                dir: [1.0, 0.0],
                lasts: 100.0,
                harmful,
                form: form.into(),
                ..Default::default()
            }),
            0.0,
        );
    };
    put(1, [30.0, y, 40.0], true, "circle", 6.0);
    put(2, [46.0, y, 40.0], false, "circle", 6.0);
    put(3, [24.0, y, 52.0], true, "line", 20.0);
    // Stairs 1 ft a step up across x 54 to 60, then a landing 6 ft up: one layer up the steps.
    put(4, [58.0, y, 54.0], true, "circle", 7.0);
    let surfaces = |x: f64, z: f64| {
        if (51.0..65.0).contains(&x) && (47.0..61.0).contains(&z) {
            return vec![y + (x - 54.0).clamp(0.0, 6.0).floor()];
        }
        vec![y]
    };
    let shapes = areas.shapes([40.0, y, 40.0], 1.0, &|_| None, &surfaces);
    renderer.shapes = Some(Arc::new(std::sync::Mutex::new(shapes)));
    let camera = wanderdelve_render::Camera {
        at: Vec3::new(42.0, y as f32 + 22.0, 78.0),
        heading: 180.0,
        tilt: -30.0,
        fov: 50.0,
        aspect: 2.0,
    };
    renderer.settle(&gpu, &camera);
    let picture = wanderdelve_render::Offscreen::new(&gpu, 1440, 720);
    renderer.draw(&gpu, &camera, &picture.view(), (1440, 720));
    let file = crate::testing::pictures_dir().join("ground-areas.png");
    picture.read(&gpu).save(file).unwrap();
}

#[test]
fn an_area_can_say_its_colour_and_look() {
    use crate::ground_areas::{colors, texture};
    let mut a = EffectAreaFromServer {
        harmful: true,
        ..Default::default()
    };
    assert_eq!(texture(&a), "energy", "harm's flames");
    a.harmful = false;
    assert_eq!(texture(&a), "swirl", "help's mist");
    a.look = "ripples".into();
    assert_eq!(texture(&a), "ripple");
    a.color = "#3366ff".into();
    let (c, hot) = colors(&a);
    assert!((c[0] - 0.2).abs() < 0.01 && (c[2] - 1.0).abs() < 0.01, "{c:?}");
    assert!(hot[0] > c[0], "brighter toward white");
    a.color = "blue".into();
    assert_eq!(
        colors(&a).0,
        colors(&EffectAreaFromServer::default()).0,
        "not a colour, the standard one"
    );
}

#[test]
fn an_area_warns_faintly_and_flat_with_sweeps_before_it_lands() {
    let mut areas = GroundAreas::default();
    let ServerMessage::EffectArea(mut m) = area(1, true) else {
        unreachable!()
    };
    m.warning = 3.0;
    areas.hear(&ServerMessage::EffectArea(m), 0.0);
    let early = areas.shapes([0.0; 3], 0.5, &nobody, &flat);
    assert_eq!(early.len(), 1, "flat, no copies or curtain");
    assert!(early[0].look.color[3] < 0.1, "and faint");
    let count = |shapes: &[wanderdelve_render::shapes::Shape]| match &shapes[1].geometry {
        Geometry::Mesh(m) => m.triangles.len(),
        _ => 0,
    };
    // 2 s left at 1 s: sweeping out over 0.2 s.
    let starting = areas.shapes([0.0; 3], 1.05, &nobody, &flat);
    let further = areas.shapes([0.0; 3], 1.15, &nobody, &flat);
    assert_eq!(
        (starting.len(), further.len()),
        (2, 2),
        "a brighter copy sweeping"
    );
    assert!(count(&further) > count(&starting), "out from the middle");
    assert_eq!(
        areas.shapes([0.0; 3], 1.5, &nobody, &flat).len(),
        1,
        "between sweeps"
    );
    assert_eq!(areas.shapes([0.0; 3], 3.1, &nobody, &flat).len(), 5, "landed");
    assert!(!areas.shapes([0.0; 3], 9.5, &nobody, &flat).is_empty());
    assert!(
        areas.shapes([0.0; 3], 10.5, &nobody, &flat).is_empty(),
        "its lasts take in its warning"
    );
}
