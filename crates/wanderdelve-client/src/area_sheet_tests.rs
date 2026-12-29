use wanderdelve_nav::cover::{Cover, Form};

use crate::area_sheet::{CURTAIN_FT, build};

fn circle(radius: f64, height: f64) -> Cover {
    Cover {
        form: Form::Circle,
        center: [0.0, 0.0, 0.0],
        radius,
        height,
        dir: [1.0, 0.0],
        ..Cover::default()
    }
}

/// The heights the sheet's floor lies at, rounded to a tenth of a foot.
fn heights(mesh: &wanderdelve_render::shapes::Mesh) -> Vec<i64> {
    let mut out: Vec<i64> = mesh
        .corners
        .iter()
        .map(|c| (c.place[1] * 10.0).round() as i64)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The floor's area seen from above, in square feet.
fn area(mesh: &wanderdelve_render::shapes::Mesh) -> f64 {
    mesh.triangles
        .chunks(3)
        .map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.corners[i as usize].place);
            (((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])) / 2.0).abs() as f64
        })
        .sum()
}

#[test]
fn a_circle_on_flat_ground_is_one_round_sheet_with_a_curtain_round_it() {
    let sheet = build(&circle(5.0, 0.0), &|_, _| vec![0.0]);
    let got = area(&sheet.floor);
    let round = std::f64::consts::PI * 25.0;
    assert!(
        (got - round).abs() < round * 0.1,
        "{got} sq ft, not about {round}"
    );
    assert_eq!(heights(&sheet.floor), vec![1], "laid just over the ground");
    let tops = sheet
        .curtain
        .corners
        .iter()
        .map(|c| c.place[1])
        .fold(0.0, f32::max);
    assert!(
        (tops - (CURTAIN_FT + 0.08)).abs() < 0.01,
        "its curtain stands {tops} ft"
    );
    // The curtain's as long as the rim, round it.
    let long: f64 = sheet
        .curtain
        .corners
        .chunks(4)
        .map(|q| ((q[1].place[0] - q[0].place[0]) as f64).hypot((q[1].place[2] - q[0].place[2]) as f64))
        .sum();
    let rim = 2.0 * std::f64::consts::PI * 5.0;
    assert!(
        (long - rim).abs() < rim * 0.15,
        "a curtain {long} ft round, not about {rim}"
    );
}

#[test]
fn a_floor_over_another_gets_its_own_layer_and_one_too_far_over_none() {
    // A slab 2 ft over the ground across x > 0: within 3 ft, so one layer stepping up.
    let stepped = build(&circle(5.0, 0.0), &|x, _| vec![if x > 0.0 { 2.0 } else { 0.0 }]);
    assert!(stepped.curtain.corners.len() < 200, "stepped up, it's one layer");
    // A floor 6 ft over the ground across half of it: two layers, each with its curtain.
    let storied = build(&circle(5.0, 0.0), &|x, _| {
        if x > 0.0 { vec![0.0, 6.0] } else { vec![0.0] }
    });
    assert_eq!(heights(&storied.floor), vec![1, 61]);
    // And one past the circle's height isn't covered.
    let over = build(&circle(5.0, 4.0), &|x, _| {
        if x > 0.0 { vec![0.0, 6.0] } else { vec![0.0] }
    });
    assert_eq!(heights(&over.floor), vec![1]);
}

#[test]
fn small_holes_are_filled_and_small_islands_dropped() {
    // A post 2 ft across in the middle: a hole of a few points, filled.
    let post = build(&circle(5.0, 0.0), &|x: f64, z: f64| {
        if x.abs() < 1.0 && z.abs() < 1.0 {
            vec![]
        } else {
            vec![0.0]
        }
    });
    let whole = build(&circle(5.0, 0.0), &|_, _| vec![0.0]);
    assert!(
        (area(&post.floor) - area(&whole.floor)).abs() < 0.5,
        "the post's hole is filled"
    );
    // A box top 8 ft up, 2 ft across: too small a layer to keep.
    let boxed = build(&circle(5.0, 0.0), &|x: f64, z: f64| {
        if x.abs() < 1.0 && z.abs() < 1.0 {
            vec![0.0, 8.0]
        } else {
            vec![0.0]
        }
    });
    assert_eq!(heights(&boxed.floor), vec![1]);
}

#[test]
fn a_line_is_a_strip_curtained_down_its_sides() {
    let line = Cover {
        form: Form::Line,
        radius: 10.0,
        width: 4.0,
        ..circle(0.0, 0.0)
    };
    let sheet = build(&line, &|_, _| vec![0.0]);
    let got = area(&sheet.floor);
    assert!((got - 40.0).abs() < 5.0, "{got} sq ft");
    assert!(!sheet.curtain.corners.is_empty());
}
