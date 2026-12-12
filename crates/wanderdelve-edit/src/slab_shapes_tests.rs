//! Ported from the old browser editor's world/slabs.test.js and create/slabTool.test.js.

use serde_json::json;

use crate::slab_shapes::*;

type Vec3 = [f64; 3];

fn sq(n: f64) -> Vec<[f64; 2]> {
    vec![[0.0, 0.0], [n, 0.0], [n, n], [0.0, n]]
}

/// A 10 ft square floor at (100, 40, 200).
fn floor() -> SlabShape {
    SlabShape {
        at: [100.0, 40.0, 200.0],
        outline: sq(10.0),
        thickness: 1.0,
        surface: json!("floorboards"),
        ..SlabShape::default()
    }
}

/// A 20 ft wall along x on z = 0, 10 ft tall, 1 ft thick to the south.
fn wall() -> SlabShape {
    SlabShape {
        at: [0.0; 3],
        turn: [0.0, -90.0, 0.0],
        outline: vec![[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]],
        thickness: 1.0,
        surface: json!("brick"),
        ..SlabShape::default()
    }
}

fn stuff(thickness: f64, surface: &str) -> Stuff {
    Stuff {
        thickness,
        surface: json!(surface),
    }
}

fn near(points: Vec<Vec3>) -> Vec<Vec3> {
    points
        .into_iter()
        .map(|p| p.map(|v| (v * 100.0).round() / 100.0 + 0.0))
        .collect()
}

fn close(got: &[Vec3], want: &[Vec3]) {
    for (g, w) in got.iter().zip(want) {
        for k in 0..3 {
            assert!((g[k] - w[k]).abs() < 0.01, "{got:?} isn't {want:?}");
        }
    }
}

#[test]
fn a_slab_lies_level_or_stands_up_and_is_kept_by_its_north_west_corner() {
    let f = floor();
    assert_eq!(
        near(f.top()),
        [
            [100.0, 40.0, 200.0],
            [110.0, 40.0, 200.0],
            [110.0, 40.0, 210.0],
            [100.0, 40.0, 210.0]
        ]
    );
    assert!(f.bottom().iter().all(|p| p[1] == 39.0));
    let mut w = f.clone();
    w.turn = [0.0, -90.0, 0.0];
    assert_eq!(
        near(w.top()),
        [
            [100.0, 40.0, 200.0],
            [110.0, 40.0, 200.0],
            [110.0, 50.0, 200.0],
            [100.0, 50.0, 200.0]
        ]
    );
    assert!(w.bottom().iter().all(|p| (p[2] - 201.0).abs() < 1e-9));
    assert_eq!(f.home(), [100.0, 40.0, 200.0]);
}

#[test]
fn a_slab_says_whats_wrong_with_it() {
    assert!(floor().problems().is_empty());
    assert!(wall().problems().is_empty());
    let with = |change: &dyn Fn(&mut SlabShape)| {
        let mut s = floor();
        change(&mut s);
        s.problems()
    };
    assert_eq!(
        with(&|s| s.outline = vec![[0.0, 0.0], [1.0, 1.0]]),
        ["needs an outline of 3 to 32 [u, v] points"]
    );
    assert_eq!(
        with(&|s| s.outline = vec![[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]]),
        ["has an outline with no area"]
    );
    assert_eq!(
        with(&|s| s.thickness = 0.0),
        ["needs a thickness over 0 and at most 16 ft"]
    );
    assert_eq!(
        with(&|s| s.surface = json!({"color": "#fff"})),
        ["needs a surface: a preset's name, or { color }"]
    );
    assert_eq!(
        with(&|s| s.surface = json!("lava")),
        ["has surface \"lava\", which isn't a preset"]
    );
    assert!(
        with(&|s| s.surface =
            json!({"color": "#a0a0a0", "tile": {"image": "img00001", "every": 4, "jitter": 0.2}}))
        .is_empty()
    );
    assert_eq!(
        with(&|s| {
            s.thickness = 16.0;
            s.outline = vec![[0.0, 0.0], [250.0, 0.0], [250.0, 80.0]];
        }),
        ["reaches more than 256 ft from its home corner"]
    );
}

#[test]
fn holes_stay_inside_the_outline_and_apart() {
    let door = vec![[2.0, 0.5], [5.0, 0.5], [5.0, 7.0], [2.0, 7.0]];
    let window = vec![[10.0, 4.0], [13.0, 4.0], [13.0, 7.0], [10.0, 7.0]];
    let holed = |holes: Vec<Vec<[f64; 2]>>| {
        SlabShape {
            holes: Some(holes),
            ..wall()
        }
        .problems()
    };
    assert!(holed(vec![door.clone(), window]).is_empty());
    assert_eq!(
        holed(vec![vec![[2.0, -1.0], [5.0, -1.0], [5.0, 7.0], [2.0, 7.0]]]),
        ["has hole 1 reaching outside its outline"]
    );
    assert_eq!(
        holed(vec![
            door.clone(),
            vec![[4.0, 1.0], [8.0, 1.0], [8.0, 3.0], [4.0, 3.0]]
        ]),
        ["has hole 2 overlapping another"]
    );
    assert_eq!(
        holed(vec![door, vec![[2.5, 1.0], [3.0, 1.0], [3.0, 2.0]]]),
        ["has hole 2 overlapping another"]
    );
}

#[test]
fn ramps_are_slabs_through_their_corners() {
    let s = stuff(1.0, "stone");
    let ramps: [[Vec3; 4]; 5] = [
        [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 5.0, 12.0],
            [10.0, 5.0, 12.0],
        ],
        [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [4.0, 5.0, 12.0],
            [14.0, 5.0, 12.0],
        ],
        [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [3.0, 5.0, 12.0],
            [7.0, 5.0, 12.0],
        ],
        [
            [0.0, 2.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 7.0, 12.0],
            [10.0, 5.0, 12.0],
        ],
        [
            [5.0, 0.0, 5.0],
            [5.0, 0.0, -5.0],
            [-8.0, 4.0, 5.0],
            [-8.0, 4.0, -5.0],
        ],
    ];
    for [a, b, c, d] in ramps {
        let r = ramp_slab(a, b, c, d, &s).unwrap();
        assert!(r.problems().is_empty(), "{:?}", r.problems());
        close(&r.top(), &[a, b, d, c]);
        assert!(r.bottom()[0][1] < a[1]);
    }
    let swapped = ramp_slab(
        [0.0; 3],
        [10.0, 0.0, 0.0],
        [10.0, 5.0, 12.0],
        [0.0, 5.0, 12.0],
        &s,
    )
    .unwrap();
    close(
        &swapped.top(),
        &[[0.0; 3], [10.0, 0.0, 0.0], [10.0, 5.0, 12.0], [0.0, 5.0, 12.0]],
    );
    let flattened = ramp_slab(
        [0.0; 3],
        [10.0, 0.0, 0.0],
        [0.0, 5.0, 12.0],
        [10.0, 9.0, 12.0],
        &s,
    )
    .unwrap();
    assert!((flattened.top()[2][1] - 5.0).abs() < 0.1);
    assert!(
        ramp_slab([0.0; 3], [10.0, 0.0, 0.0], [0.0, 5.0, 0.0], [10.0, 5.0, 0.0], &s).is_none(),
        "upright"
    );
}

#[test]
fn stairs_rise_from_their_bottom_edge_with_steps_about_as_tall_as_a_stride() {
    let s = stuff(1.0, "stone");
    let flight = stair_slab([0.0, 0.0, 0.0], [4.0, 0.0, 0.0], 6.0, 6.0, &s, None, None).unwrap();
    assert!(flight.problems().is_empty(), "{:?}", flight.problems());
    assert_eq!(flight.steps, Some(10));
    assert_eq!(flight.turn, [0.0, -45.0, 0.0]);
    let top = flight.top();
    assert!((top[2][1] - 6.0).abs() < 0.01, "{top:?}");
    let open = stair_slab(
        [0.0; 3],
        [4.0, 0.0, 0.0],
        6.0,
        6.0,
        &s,
        Some(serde_json::Value::Null),
        Some(4),
    )
    .unwrap();
    assert!(open.problems().is_empty());
    assert!(stair_slab([0.0; 3], [4.0, 0.0, 0.0], 0.0, 6.0, &s, None, None).is_none());
    let steep = stair_slab([0.0; 3], [4.0, 0.0, 0.0], 2.0, 6.0, &s, None, None).unwrap();
    assert!(steep.problems()[0].contains("pitch"), "too steep to walk");
}

#[test]
fn a_rectangle_squares_up_to_its_yaw() {
    let r = rectangle_slab([0.0; 3], [3.0, 0.0, 9.0], 30.0, &stuff(1.0, "stone")).unwrap();
    assert_eq!(r.turn, [30.0, 0.0, 0.0]);
    assert_eq!(near(r.top())[2], [3.0, 1.0, 9.0]);
}

#[test]
fn long_floors_cut_into_pieces_whole_repeats_across() {
    let pieces = rectangle_pieces([0.0; 3], [400.0, 0.0, 30.0], 0.0, &stuff(1.0, "brick"));
    assert_eq!(
        pieces.iter().map(|p| p.outline[2]).collect::<Vec<_>>(),
        [[160.0, 30.0], [160.0, 30.0], [80.0, 30.0]]
    );
    assert_eq!(
        pieces.iter().map(|p| p.at[0]).collect::<Vec<_>>(),
        [0.0, 160.0, 320.0]
    );
    assert!(pieces.iter().all(|p| p.problems().is_empty()));
    let turned = rectangle_pieces([0.0; 3], [400.0, 0.0, 0.0], 45.0, &stuff(2.0, "stone"));
    assert!(turned.len() > 1 && turned.iter().all(|p| p.problems().is_empty()));
    assert_eq!(
        rectangle_pieces([0.0; 3], [3000.0, 0.0, 10.0], 0.0, &stuff(1.0, "brick")).len(),
        1
    );
}

#[test]
fn a_polygon_floor_covers_its_shape_with_level_slabs() {
    let s = stuff(1.0, "floorboards");
    let l = [
        [0.0, 0.0],
        [400.0, 0.0],
        [400.0, 120.0],
        [120.0, 120.0],
        [120.0, 360.0],
        [0.0, 360.0],
    ];
    let pieces = polygon_pieces(&l, 50.0, &s);
    assert!(pieces.len() > 1 && pieces.iter().all(|p| p.problems().is_empty()));
    let total: f64 = pieces.iter().map(|p| area(&p.outline).abs()).sum();
    assert!((total - (400.0 * 120.0 + 120.0 * 240.0)).abs() < 0.01);
    let top = |x: f64, z: f64| pieces.iter().find_map(|p| p.span_at(x, z)).map(|s| s[1]);
    assert!((top(40.0, 320.0).unwrap() - 50.0).abs() < 1e-6);
    assert!(top(320.0, 320.0).is_none());
    assert!(polygon_pieces(&[[0.0, 0.0], [10.0, 0.0]], 0.0, &s).is_empty());
    assert!(polygon_pieces(&[[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]], 0.0, &s).is_empty());
    let small = polygon_pieces(&[[5.0, 5.0], [15.0, 5.0], [10.0, 14.0]], 3.0, &s);
    assert_eq!(small.len(), 1);
    assert_eq!(small[0].outline.len(), 3);
}
