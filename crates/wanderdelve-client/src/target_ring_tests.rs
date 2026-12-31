//! The ring round your target: its colour, what it lies on, and what hides it.

use std::sync::{Arc, Mutex};

use wanderdelve_ground::Sample;
use wanderdelve_protocol::messages::{Character, ServerMessage, SnapshotFromServer, WelcomeFromServer};
use wanderdelve_render::shapes::{Geometry, Shape};

use crate::scene::Scene;
use crate::target_ring::target_ring;
use crate::walker::WalkGround;

/// Ground at `height`, with a cave's or building's floor at `floor`, if any.
struct Land {
    height: fn(f64, f64) -> f64,
    floor: Option<f64>,
}

impl WalkGround for Land {
    fn sample(&self, x: f64, z: f64) -> Option<Sample> {
        Some(Sample {
            ground: (self.height)(x, z),
            water: f64::NAN,
            floors: self.floor.into_iter().collect(),
            ..Default::default()
        })
    }

    fn blocks(&self, _a: [f64; 3], _b: [f64; 3]) -> bool {
        false
    }
}

const FLAT: Land = Land {
    height: |_, _| 0.0,
    floor: None,
};

/// You, with `target` by you as your target.
fn scene(target: Character) -> Scene {
    let you = Character {
        id: 1,
        target: target.id,
        ..Default::default()
    };
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you,
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![target],
    }));
    scene
}

fn mob(at: [f64; 3], reaction: &str) -> Character {
    Character {
        id: -2,
        npc: true,
        at,
        reaction: reaction.into(),
        ..Default::default()
    }
}

/// The lowest and highest the ring lies in the world.
fn heights(ring: &Shape) -> (f32, f32) {
    let Geometry::Mesh(mesh) = &ring.geometry else {
        panic!("not a mesh of its own");
    };
    let up = ring.look.model[3][1];
    let over = mesh.corners.iter().map(|c| c.place[1] + up);
    over.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)))
}

#[test]
fn its_red_for_a_foe_and_gold_for_a_friend_and_gone_with_your_target() {
    let green = |c| target_ring(&scene(c), &FLAT).unwrap().look.color[1];
    let player = Character {
        id: 5,
        ..Default::default()
    };
    assert!(green(mob([0.0; 3], "hostile")) < 0.5);
    assert!(green(mob([0.0; 3], "friendly")) > 0.5 && green(player) > 0.5);
    let mut none = scene(mob([0.0; 3], "hostile"));
    none.you.as_mut().unwrap().target = 0;
    assert!(target_ring(&none, &FLAT).is_none());
}

#[test]
fn it_follows_the_ground_or_the_floor_underfoot_but_not_over_a_ledge() {
    let near = |(l, h): (f32, f32), low: f32, high: f32| {
        assert!((l - low).abs() < 0.3 && (h - high).abs() < 0.3, "{l} to {h}");
    };
    let hill = Land {
        height: |x, _| x,
        floor: None,
    };
    let at = |y| scene(mob([10.0, y, 10.0], "hostile"));
    near(heights(&target_ring(&at(10.0), &hill).unwrap()), 7.0, 13.0);
    let upstairs = Land {
        floor: Some(12.0),
        ..FLAT
    };
    near(heights(&target_ring(&at(12.0), &upstairs).unwrap()), 12.0, 12.0);
    near(heights(&target_ring(&at(0.0), &upstairs).unwrap()), 0.0, 0.0);
    let ledge = Land {
        height: |x, _| if x > 11.0 { -40.0 } else { 0.0 },
        floor: None,
    };
    near(heights(&target_ring(&at(0.0), &ledge).unwrap()), 0.0, 0.0);
}

#[test]
#[ignore = "needs a GPU"]
fn whoever_stands_in_front_of_it_hides_it() {
    use wanderdelve_render::characters::clips::Rig;
    use wanderdelve_render::characters::figures::{Figure, FigureMesh};
    use wanderdelve_render::characters::{Bodies, Look, assemble, gltf};
    use wanderdelve_render::{Camera, Gpu, Offscreen, Renderer};
    let gpu = Gpu::headless().unwrap();
    let look = Look::from_value(&serde_json::json!({"height": 6.0}));
    // The test packages' person, put together as the game puts anyone together.
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/packages/stock-models/assets/models/person-broad.glb");
    let model = gltf::read(&std::fs::read(file).unwrap()).unwrap();
    let body = assemble::put_together(&model, &look, &Bodies::new());
    let mesh = Arc::new(FigureMesh::of(&body));
    let pose = Rig::new(&body.bones, &look).pose(None, 0.0);
    // You at 100, your target 8 ft past you, and the camera behind you.
    let you = Figure::placed(mesh, &pose, [100.0, 400.0, 100.0], 0.0);
    let ring = target_ring(
        &scene(mob([100.0, 400.0, 108.0], "hostile")),
        &Land {
            height: |_, _| 400.0,
            floor: None,
        },
    )
    .unwrap();
    let camera = Camera {
        at: glam::Vec3::new(100.0, 407.0, 86.0),
        heading: 0.0,
        tilt: -14.0,
        fov: 40.0,
        aspect: 1.0,
    };
    let draw = |figures: Vec<Figure>, shapes: Vec<Shape>, name: &str| {
        let mut renderer = Renderer::new(&gpu);
        renderer.figures = Some(Arc::new(Mutex::new(figures)));
        renderer.shapes = Some(Arc::new(Mutex::new(shapes)));
        let picture = Offscreen::new(&gpu, 400, 400);
        renderer.draw(&gpu, &camera, &picture.view(), (400, 400));
        let image = picture.read(&gpu);
        if let Ok(dir) = std::env::var("WANDERDELVE_SHOTS") {
            image.save(format!("{dir}/{name}.png")).unwrap();
        }
        image
    };
    let empty = draw(Vec::new(), Vec::new(), "ring-empty");
    let alone = draw(Vec::new(), vec![ring.clone()], "ring-alone");
    let body = draw(vec![you.clone()], Vec::new(), "ring-body");
    let both = draw(vec![you], vec![ring], "ring-both");
    let apart = |a: &image::RgbaImage, b: &image::RgbaImage, x: u32, y: u32| {
        let (a, b) = (a.get_pixel(x, y).0, b.get_pixel(x, y).0);
        (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap() > 24
    };
    let (mut hidden, mut shown, mut through) = (0, 0, 0);
    for (x, y) in (0..400).flat_map(|x| (0..400).map(move |y| (x, y))) {
        if !apart(&alone, &empty, x, y) {
            continue;
        }
        if !apart(&body, &empty, x, y) {
            shown += u32::from(apart(&both, &empty, x, y));
        } else if apart(&both, &body, x, y) {
            through += 1;
        } else {
            hidden += 1;
        }
    }
    assert!(hidden > 50 && shown > 200, "{hidden} hidden, {shown} shown");
    // But the body's own edges, which are part ring.
    assert!(through * 4 < hidden, "{through} show through, {hidden} hidden");
}
