//! The motes off gathering nodes near you.

use std::sync::{Arc, Mutex};

use glam::Vec3;
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::Shape;

use crate::clickables::{Clickable, Does, Standing, Stands};
use crate::cursors::Kind;
use crate::node_lights::motes;

/// A node standing with its foot at `foot`, 2 ft tall, with `pointer` over it.
fn standing(foot: [f64; 3], pointer: Option<Kind>) -> Standing {
    Standing {
        clickable: Clickable {
            does: Does::Use("n".into()),
            pointer,
            words: String::new(),
            at: [foot[0], foot[2]],
            stands: Stands::Placed,
            reach: 15.0,
            glows: false,
            mark: None,
        },
        middle: [foot[0], foot[1] + 1.0, foot[2]],
        height: 2.0,
    }
}

/// Looking along +z from 5 ft up.
fn camera() -> Camera {
    Camera {
        at: Vec3::new(0.0, 5.0, 0.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 1.0,
    }
}

#[test]
fn motes_rise_off_quest_objects_too() {
    let mut quest = standing([0.0; 3], Some(Kind::Use));
    quest.clickable.glows = true;
    assert_eq!(motes(&[quest], &camera(), 0.0).len(), 16);
}

#[test]
fn motes_rise_only_off_nodes_you_can_gather_and_stay_by_them() {
    let foot = [10.0, 3.0, 20.0];
    let things = [
        standing(foot, Some(Kind::Gather)),
        standing(foot, None),
        standing(foot, Some(Kind::Use)),
    ];
    assert!(motes(&things[1..], &camera(), 0.0).is_empty());
    let at = |now: f64| motes(&things, &camera(), now);
    assert_eq!(at(0.0).len(), 16);
    for s in (0..40).flat_map(|i| at(f64::from(i) * 0.17)) {
        let [x, y, z, _] = s.look.model[3];
        assert!((x - 10.0).hypot(z - 20.0) <= 0.71, "{x} {z}");
        assert!((3.0..=7.5).contains(&y), "{y}");
        assert!((0.0..=1.0).contains(&s.look.color[3]));
    }
    // One partway up has climbed a little later, and is brightest half way.
    let (then, later) = (at(0.0)[4].look, at(0.2)[4].look);
    assert!(later.model[3][1] > then.model[3][1]);
    assert!(at(0.0)[8].look.color[3] > at(0.0)[1].look.color[3]);
}

#[test]
#[ignore = "needs a GPU"]
fn motes_show_in_the_world() {
    use wanderdelve_render::{Gpu, Offscreen, Renderer};
    let gpu = Gpu::headless().unwrap();
    let camera = camera();
    let mut renderer = Renderer::new(&gpu);
    let mut lit = |shapes: Vec<Shape>| {
        renderer.shapes = Some(Arc::new(Mutex::new(shapes)));
        let picture = Offscreen::new(&gpu, 300, 300);
        renderer.draw(&gpu, &camera, &picture.view(), (300, 300));
        picture.read(&gpu)
    };
    let sky = lit(Vec::new());
    let mut changed = |shapes: Vec<Shape>| {
        let image = lit(shapes);
        let pairs = image.pixels().zip(sky.pixels());
        pairs.filter(|(a, b)| a.0[0] > b.0[0].saturating_add(20)).count()
    };
    let herb = standing([0.0, 3.0, 12.0], Some(Kind::Gather));
    let seen = changed(motes(&[herb], &camera, 0.4));
    assert!(seen > 60, "the motes, {seen} pixels");
}
