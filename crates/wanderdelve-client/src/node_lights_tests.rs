//! The columns of light over nodes revealed from afar, and the motes off those near you.

use std::cell::Cell;
use std::sync::{Arc, Mutex};

use glam::{Vec3, Vec4};
use wanderdelve_protocol::messages::GatherNode;
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::Shape;

use crate::clickables::{Clickable, Does, Standing, Stands};
use crate::cursors::Kind;
use crate::node_lights::{Columns, motes};

fn node(key: &str, profession: &str, at: [f64; 2], revealed: bool) -> GatherNode {
    GatherNode {
        key: key.into(),
        profession: profession.into(),
        at,
        revealed,
        ..Default::default()
    }
}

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

/// How far across a shape is, its foot's height and its top's.
fn size(s: &Shape) -> (f32, f32, f32) {
    let m = s.look.model;
    let foot = m[3][1];
    (Vec4::from(m[0]).length() * 2.0, foot, foot + m[1][1])
}

#[test]
fn each_revealed_node_has_a_column_in_its_professions_color_and_near_ones_none() {
    let nodes = [
        node("vein", "mining", [0.0, 500.0], true),
        node("herb", "herbalism", [50.0, 500.0], true),
        node("log", "lumbering", [90.0, 500.0], true),
        node("near", "mining", [5.0, 20.0], false),
    ];
    let shapes = Columns::default().shapes(&nodes, &camera(), |_, _| Some(30.0));
    let colors: Vec<_> = shapes.iter().map(|s| &s.look.color[..3]).collect();
    assert_eq!(shapes.len(), 3);
    assert!(
        colors[0][0] > colors[0][1] && colors[0][1] > colors[0][2],
        "orange"
    );
    assert!(
        colors[1][1] > colors[1][0] && colors[1][1] > colors[1][2],
        "green"
    );
    assert!(colors[2][0] > 0.9 && colors[2][1] > 0.8, "yellow");
    let (_, foot, top) = size(&shapes[0]);
    assert!(foot < 30.0, "it goes into the ground");
    assert_eq!(top, 150.0, "and stands 120 ft over it");
}

#[test]
fn a_column_stands_at_its_nodes_own_height_or_the_grounds_found_once_while_its_there() {
    let mut inside = node("in", "mining", [0.0, 500.0], true);
    inside.y = Some(-40.0);
    let nodes = [inside, node("on", "mining", [9.0, 500.0], true)];
    let asked = Cell::new(0);
    let height = |_: f64, _: f64| {
        asked.set(asked.get() + 1);
        Some(10.0)
    };
    let mut columns = Columns::default();
    for _ in 0..3 {
        let tops: Vec<_> = columns
            .shapes(&nodes, &camera(), height)
            .iter()
            .map(|s| size(s).2)
            .collect();
        assert_eq!(tops, [80.0, 130.0]);
    }
    assert_eq!(asked.get(), 1);
    assert!(columns.shapes(&[], &camera(), height).is_empty());
    columns.shapes(&nodes, &camera(), height);
    assert_eq!(asked.get(), 2, "found again once it's back");
    let none = Columns::default().shapes(&nodes[1..], &camera(), |_, _| None);
    assert!(none.is_empty(), "nowhere to stand");
}

#[test]
fn a_column_far_off_is_wider_so_it_can_be_seen() {
    let at = |z: f64| {
        let nodes = [node("n", "mining", [0.0, z], true)];
        size(&Columns::default().shapes(&nodes, &camera(), |_, _| Some(0.0))[0]).0
    };
    assert!((at(200.0) - 2.4).abs() < 1e-4);
    assert!(at(3000.0) > 10.0, "{}", at(3000.0));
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
fn a_column_and_motes_show_in_the_world() {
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
    let vein = [node("vein", "mining", [0.0, 600.0], true)];
    let column = Columns::default().shapes(&vein, &camera, |_, _| Some(0.0));
    let seen = changed(column);
    assert!(seen > 60, "the column, {seen} pixels");
    let herb = standing([0.0, 3.0, 12.0], Some(Kind::Gather));
    let seen = changed(motes(&[herb], &camera, 0.4));
    assert!(seen > 60, "the motes, {seen} pixels");
}
