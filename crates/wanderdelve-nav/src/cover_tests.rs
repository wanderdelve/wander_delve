use crate::cover::{COVER_REACH_FT, Cover, Form, covers, surfaces};
use crate::testing::{GroundOf, sample};

fn shape(form: Form) -> Cover {
    Cover {
        form,
        center: [0.0, 0.0, 0.0],
        radius: 10.0,
        width: 4.0,
        dir: [1.0, 0.0],
        height: 0.0,
        cone: 90.0,
    }
}

#[test]
fn a_circle_holds_whats_round_it_and_not_far_over_it() {
    let c = shape(Form::Circle);
    assert!(c.holds([9.0, 0.0, 0.0], 0.0));
    assert!(!c.holds([11.0, 0.0, 0.0], 0.0), "past its radius");
    assert!(c.holds([11.0, 0.0, 0.0], 1.5), "a body reaching in");
    assert!(c.holds([0.0, COVER_REACH_FT - 1.0, 0.0], 0.0));
    assert!(
        !c.holds([0.0, COVER_REACH_FT + 1.0, 0.0], 0.0),
        "the floor over it"
    );
}

#[test]
fn each_form_holds_its_own_shape() {
    let line = shape(Form::Line);
    assert!(line.holds([9.0, 0.0, 1.5], 0.0));
    assert!(!line.holds([9.0, 0.0, 3.0], 0.0), "past its width");
    assert!(!line.holds([-1.0, 0.0, 0.0], 0.0), "behind it");
    let sphere = shape(Form::Sphere);
    assert!(sphere.holds([6.0, 6.0, 0.0], 0.0));
    assert!(!sphere.holds([8.0, 8.0, 0.0], 0.0), "past its round");
    let tube = shape(Form::Tube);
    assert!(tube.holds([5.0, 1.5, 0.0], 0.0));
    assert!(!tube.holds([5.0, 3.0, 0.0], 0.0), "over it");
    let cone = shape(Form::Cone);
    assert!(cone.holds([5.0, 0.0, 4.0], 0.0));
    assert!(!cone.holds([5.0, 0.0, 6.0], 0.0), "outside its opening");
    assert!(!cone.holds([-5.0, 0.0, 0.0], 0.0), "behind it");
}

#[test]
fn surfaces_are_what_faces_up_the_water_over_the_ground_and_caves_floors() {
    let mut s = sample(5.0, f64::NAN);
    s.footholds = vec![8.0];
    s.floors = vec![-20.0, -40.0];
    s.floor_slopes = vec![0.2, 3.0];
    assert_eq!(surfaces(&s), vec![-20.0, 5.0, 8.0], "the steep floor's left out");
    s.steep = 2.0;
    assert_eq!(surfaces(&s), vec![-20.0, 8.0], "the ground's too steep");
    let wet = sample(2.0, 4.0);
    assert_eq!(surfaces(&wet), vec![4.0], "the water, not the bed");
}

#[test]
fn a_unit_is_covered_by_where_it_stands_not_where_its_feet_are() {
    let g = GroundOf::new(|_, _| (0.0, f64::NAN));
    let c = Cover {
        height: 2.0,
        ..shape(Form::Circle)
    };
    assert!(covers(&c, Some(&g), [5.0, 3.0, 0.0], 0.0), "jumping over it");
    assert!(
        !covers(&c, None, [5.0, 3.0, 0.0], 0.0),
        "with no ground, by its feet"
    );
    assert!(!covers(&c, Some(&g), [12.0, 0.0, 0.0], 0.0));
}
