use super::frame_handles::{Frame, FrameHandles, Grip, Mode, Pull, grip_place};
use super::view::{Shown, View};
use egui::{Pos2, Rect, pos2, vec2};
use glam::Vec3;
use wanderdelve_render::Camera;

/// Looks at the middle from 20 ft off, with north ahead when `heading` is 180.
fn camera(heading: f32, tilt: f32) -> Camera {
    let mut c = Camera {
        at: Vec3::ZERO,
        heading,
        tilt,
        fov: 40.,
        aspect: 1.,
    };
    c.at = -c.forward() * 20.;
    c
}

const FRAME: Frame = Frame {
    middle: [0.; 3],
    axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
    half: [2., 1., 2.],
};

fn shown(camera: &Camera) -> Shown<'_> {
    Shown {
        camera,
        rect: Rect::from_min_size(Pos2::ZERO, vec2(600., 600.)),
    }
}

fn spot(view: &Shown, [x, y, z]: [f64; 3]) -> Pos2 {
    let [x, y] = view.screen([x, z], y).unwrap();
    pos2(x, y)
}

fn pulled(mode: Mode, frame: &Frame, grip: Grip, view: &Shown, to: impl Fn(Pos2) -> Pos2) -> Pull {
    let mut h = FrameHandles::new(mode);
    let from = grip_place(view, frame, grip).unwrap();
    assert!(h.press(view, frame, from), "{grip:?}");
    assert_eq!(h.held(), Some(grip));
    let pull = h.drag_to(view, to(from)).unwrap();
    h.release();
    assert_eq!((h.held(), h.drag_to(view, from)), (None, None));
    pull
}

#[test]
fn an_arrow_follows_the_pointer_along_its_axis_whichever_way_its_turned() {
    let camera = camera(150., -30.);
    let view = shown(&camera);
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let turned = Frame {
        axes: [[half, half, 0.], [-half, half, 0.], [0., 0., 1.]],
        ..FRAME
    };
    for frame in [FRAME, turned] {
        for k in 0..3 {
            let by = spot(&view, frame.axes[k].map(|v| v * 3.)) - spot(&view, frame.axes[k]);
            let start = spot(&view, frame.axes[k]);
            let mut h = FrameHandles::default();
            assert!(h.press(&view, &frame, start));
            let Some(Pull::Move(axis, feet)) = h.drag_to(&view, start + by) else {
                panic!("{k}")
            };
            assert!(axis == k && (feet - 2.).abs() < 0.01, "{k}: {axis}, {feet}");
        }
    }
}

#[test]
fn a_ring_turns_by_how_far_round_the_pointer_goes_and_along_it_seen_edge_on() {
    let down = camera(180., -80.);
    let view = shown(&down);
    // The ring about up is taken between south and east, and dragged round to east.
    let eighth = pulled(Mode::Turn, &FRAME, Grip::Ring(1), &view, |_| {
        spot(&view, [2., 0., 0.])
    });
    let Pull::Turn(1, deg) = eighth else {
        panic!("{eighth:?}")
    };
    assert!((deg - 45.).abs() < 1., "{deg}");

    let level = camera(180., 0.);
    let view = shown(&level);
    let mut h = FrameHandles::new(Mode::Turn);
    // Seen level, that ring's a line, and its near side goes east as it turns.
    let start = spot(&view, [0., 0., 0.]) + vec2(20., 0.);
    assert!(h.press(&view, &FRAME, start));
    assert_eq!(h.held(), Some(Grip::Ring(1)));
    let Some(Pull::Turn(1, there)) = h.drag_to(&view, start + vec2(15., 0.)) else {
        panic!()
    };
    let Some(Pull::Turn(1, back)) = h.drag_to(&view, start - vec2(15., 0.)) else {
        panic!()
    };
    assert!(there.abs() > 5. && (there + back).abs() < 0.01, "{there} {back}");
}

#[test]
fn a_knob_takes_its_face_out_and_the_middle_one_grows_it_all() {
    let camera = camera(150., -30.);
    let view = shown(&camera);
    let out = pulled(Mode::Size, &FRAME, Grip::Face(0, -1.), &view, |_| {
        spot(&view, [-3., 0., 0.])
    });
    let Pull::Face(0, -1., feet) = out else {
        panic!("{out:?}")
    };
    assert!((feet - 1.).abs() < 0.01, "{feet}");
    let grown = pulled(Mode::Size, &FRAME, Grip::Middle, &view, |p| p + vec2(50., -50.));
    assert_eq!(grown, Pull::Grow(2.));
    let h = FrameHandles::default();
    assert_eq!(h.grip_at(&view, &FRAME, pos2(5., 5.)), None);
}
