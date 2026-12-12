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
fn cutting_makes_a_hole_a_notch_or_pieces() {
    let [cut] = wall()
        .cut(&[vec![[10.0, 4.0], [13.0, 4.0], [13.0, 7.0], [10.0, 7.0]]])
        .try_into()
        .unwrap();
    assert_eq!(cut.holes.as_ref().unwrap().len(), 1);
    assert_eq!(area(&cut.outline).abs(), 200.0);
    assert!(cut.problems().is_empty());
    let notched = wall().cut(&[vec![[2.0, -1.0], [5.0, -1.0], [5.0, 7.0], [2.0, 7.0]]]);
    assert_eq!(notched.len(), 1);
    assert!(notched[0].holes.is_none());
    assert_eq!(area(&notched[0].outline).abs(), 200.0 - 21.0);
    assert!(notched[0].problems().is_empty());
    let split = wall().cut(&[vec![[8.0, -1.0], [12.0, -1.0], [12.0, 11.0], [8.0, 11.0]]]);
    let mut areas: Vec<f64> = split.iter().map(|p| area(&p.outline).abs()).collect();
    areas.sort_by(f64::total_cmp);
    assert_eq!(areas, [80.0, 80.0]);
}

#[test]
fn a_floor_fits_inside_the_walls_it_runs_into() {
    let room = SlabShape {
        at: [0.0, 1.0, 0.0],
        outline: sq(20.0),
        thickness: 1.0,
        surface: json!("floorboards"),
        ..SlabShape::default()
    };
    let north = wall();
    let west = SlabShape {
        at: [0.0, 0.0, 20.0],
        turn: [90.0, -90.0, 0.0],
        ..wall()
    };
    assert_eq!(
        wall_footprint(&north, 0.0, 1.0),
        [vec![[0.0, 0.0], [20.0, 0.0], [20.0, 1.0], [0.0, 1.0]]]
    );
    assert!(wall_footprint(&north, 11.0, 12.0).is_empty());
    assert!(wall_footprint(&room, 0.0, 1.0).is_empty());
    let door = SlabShape {
        outline: vec![
            [0.0, 0.0],
            [8.0, 0.0],
            [8.0, 7.0],
            [12.0, 7.0],
            [12.0, 0.0],
            [20.0, 0.0],
            [20.0, 10.0],
            [0.0, 10.0],
        ],
        ..wall()
    };
    let mut gaps: Vec<[f64; 2]> = wall_footprint(&door, 0.0, 1.0)
        .iter()
        .map(|r| [r[0][0], r[1][0]])
        .collect();
    gaps.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_eq!(gaps, [[0.0, 8.0], [12.0, 20.0]]);

    let [piece] = fit_floor(&room, &[north.clone(), west])
        .unwrap()
        .try_into()
        .unwrap();
    let (u0, u1) = piece
        .outline
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let (v0, v1) = piece
        .outline
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
    assert_eq!([u0, u1, v0, v1], [1.0, 20.0, 1.0, 20.0]);
    let over = SlabShape {
        at: [0.0, 1.0, -0.5],
        outline: vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.5], [0.0, 20.5]],
        ..room.clone()
    };
    let pieces = fit_floor(&over, std::slice::from_ref(&north)).unwrap();
    assert_eq!(pieces.len(), 1, "the thin strip outside goes");
    assert_eq!(
        pieces[0].outline.iter().map(|p| p[1]).fold(f64::MAX, f64::min),
        1.5
    );
    assert!(
        fit_floor(
            &room,
            &[SlabShape {
                at: [0.0, 0.0, 40.0],
                ..wall()
            }]
        )
        .is_none()
    );
    assert!(
        fit_floor(
            &SlabShape {
                at: [0.0, 11.0, 0.0],
                ..room
            },
            &[north]
        )
        .is_none()
    );
}

#[test]
fn a_wall_rises_to_meet_the_roofs_over_it() {
    let flat = |y: f64| SlabShape {
        at: [-5.0, y, -5.0],
        outline: vec![[0.0, 0.0], [30.0, 0.0], [30.0, 10.0], [0.0, 10.0]],
        thickness: 1.0,
        surface: json!("thatch"),
        ..SlabShape::default()
    };
    let tops = |s: &SlabShape| s.outline.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    assert_eq!(tops(&raise_wall(&wall(), &[flat(14.0)], false).unwrap()), 13.0);
    assert_eq!(tops(&raise_wall(&wall(), &[flat(8.0)], false).unwrap()), 7.0);

    let pitch = 0.5f64.atan().to_degrees();
    let slope = |side: f64| SlabShape {
        at: [10.0, 25.0, -5.0],
        turn: [0.0, 0.0, if side < 0.0 { pitch } else { -pitch }],
        outline: vec![[0.0, 0.0], [17.0 * side, 0.0], [17.0 * side, 10.0], [0.0, 10.0]],
        thickness: 1.0,
        surface: json!("thatch"),
        ..SlabShape::default()
    };
    let raised = raise_wall(&wall(), &[slope(-1.0), slope(1.0)], false).unwrap();
    let peak = raised
        .outline
        .iter()
        .cloned()
        .reduce(|b, p| if p[1] > b[1] { p } else { b })
        .unwrap();
    assert!((peak[0] - 10.0).abs() < 0.1 && peak[1] > 20.0, "{peak:?}");
    assert_eq!(raised.outline.iter().filter(|p| p[1] == 0.0).count(), 2);

    let top = 12.0 + 0.6 * std::f64::consts::SQRT_2;
    let across = ramp_slab(
        [-5.0, top - 5.0, -5.0],
        [25.0, top - 5.0, -5.0],
        [-5.0, top + 10.0, 10.0],
        [25.0, top + 10.0, 10.0],
        &stuff(0.6, "thatch"),
    )
    .unwrap();
    assert!((tops(&raise_wall(&wall(), &[across], false).unwrap()) - 12.0).abs() < 0.1);

    let door = SlabShape {
        outline: vec![
            [0.0, 0.0],
            [8.0, 0.0],
            [8.0, 7.0],
            [12.0, 7.0],
            [12.0, 0.0],
            [20.0, 0.0],
            [20.0, 10.0],
            [0.0, 10.0],
        ],
        ..wall()
    };
    let raised = raise_wall(&door, &[flat(14.0)], false).unwrap();
    assert!(raised.outline.contains(&[8.0, 7.0]) && raised.outline.contains(&[12.0, 0.0]));
    let off = raise_wall(
        &SlabShape {
            at: [0.0, 0.0, 40.0],
            ..wall()
        },
        &[flat(14.0)],
        false,
    )
    .unwrap_err();
    assert!(off.contains("under the roof"), "{off}");
}

#[test]
fn triangles_and_ramps_are_slabs_through_their_corners() {
    let s = stuff(1.0, "stone");
    let cases: [[Vec3; 3]; 6] = [
        [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 8.0]],
        [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [4.0, 6.0, 9.0]],
        [[3.0, 2.0, 1.0], [-6.0, 5.0, 4.0], [2.0, -7.0, 9.0]],
        [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [5.0, 8.0, 0.0]],
        [[0.0, 0.0, 0.0], [0.0, 6.0, 0.0], [0.0, 0.0, 10.0]],
        [[0.0, -4.0, 0.0], [12.0, 0.0, 0.0], [12.0, 0.0, 6.0]],
    ];
    for [a, b, c] in cases {
        let t = triangle_slab(a, b, c, &s, [0.0, 1.0, 0.0]).unwrap();
        assert!(t.problems().is_empty(), "{:?}", t.problems());
        close(&t.top(), &[a, b, c]);
    }
    for [a, b, c] in [cases[1], [cases[1][0], cases[1][2], cases[1][1]]] {
        let t = triangle_slab(a, b, c, &s, [0.0, 1.0, 0.0]).unwrap();
        assert!(
            t.bottom().iter().zip(t.top()).all(|(b, t)| b[1] < t[1]),
            "faces up"
        );
    }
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
fn a_slab_too_big_splits_into_pieces_that_are_slabs() {
    let big = SlabShape {
        outline: vec![[0.0, 0.0], [280.0, 0.0], [280.0, 80.0], [0.0, 80.0]],
        holes: Some(vec![vec![
            [120.0, 8.0],
            [136.0, 8.0],
            [136.0, 36.0],
            [120.0, 36.0],
        ]]),
        surface: json!("stone"),
        ..wall()
    };
    let pieces = big.split(REACH_FT / 2.0);
    assert_eq!(pieces.len(), 3);
    assert!(pieces.iter().all(|p| p.problems().is_empty()));
    let total: f64 = pieces.iter().map(|p| area(&p.outline).abs()).sum();
    assert!((total - (280.0 * 80.0 - 16.0 * 28.0)).abs() < 0.01);
    assert_eq!(wall().split(REACH_FT / 2.0).len(), 1);
}

#[test]
fn walls_floors_and_faces_stand_where_they_are_drawn() {
    let w = wall_slab(
        [100.0, 40.0, 200.0],
        [100.0, 40.0, 212.0],
        37.0,
        10.0,
        &stuff(1.0, "brick"),
    );
    assert_eq!(
        near(w.top()),
        [
            [100.0, 37.0, 200.0],
            [100.0, 37.0, 212.0],
            [100.0, 50.0, 212.0],
            [100.0, 50.0, 200.0]
        ]
    );
    let f = floor_slab(
        &[[10.0, 40.0, 20.0], [18.0, 40.0, 20.0], [18.0, 40.0, 26.0]],
        &stuff(1.0, "stone"),
    )
    .unwrap();
    assert_eq!(
        near(f.top()),
        [[10.0, 41.0, 20.0], [18.0, 41.0, 20.0], [18.0, 41.0, 26.0]]
    );
    let gable = face_slab(
        &[[0.0, 10.0, 0.0], [12.0, 10.0, 0.0], [6.0, 16.0, 0.0]],
        &stuff(1.0, "plaster"),
    )
    .unwrap();
    assert_eq!(
        near(gable.top()),
        [[0.0, 10.0, 0.0], [12.0, 10.0, 0.0], [6.0, 16.0, 0.0]]
    );
    let r = rectangle_slab([0.0; 3], [3.0, 0.0, 9.0], 30.0, &stuff(1.0, "stone")).unwrap();
    assert_eq!(r.turn, [30.0, 0.0, 0.0]);
    assert_eq!(near(r.top())[2], [3.0, 1.0, 9.0]);
}

#[test]
fn long_rectangles_cut_into_pieces_whole_repeats_across() {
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
    let walls = wall_pieces([0.0; 3], [0.0, 0.0, 520.0], 0.0, 12.0, &stuff(1.0, "stoneBlocks"));
    assert_eq!(
        walls.iter().map(|p| p.outline[1][0]).collect::<Vec<_>>(),
        [160.0, 160.0, 160.0, 40.0]
    );
    assert!(walls.iter().all(|p| p.problems().is_empty()));
    assert_eq!(
        rectangle_pieces([0.0; 3], [3000.0, 0.0, 10.0], 0.0, &stuff(1.0, "brick")).len(),
        1
    );
}

#[test]
fn a_room_stands_walls_inside_its_floor_and_rises_to_its_roof() {
    let s = stuff(1.0, "brick");
    let foot = |_: Vec3, _: Vec3| 38.0;
    let footprint = |slab: &SlabShape| {
        let c: Vec<Vec3> = slab.top().into_iter().chain(slab.bottom()).collect();
        let r = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
        [
            r(c.iter().map(|p| p[0]).fold(f64::MAX, f64::min)),
            r(c.iter().map(|p| p[0]).fold(f64::MIN, f64::max)),
            r(c.iter().map(|p| p[2]).fold(f64::MAX, f64::min)),
            r(c.iter().map(|p| p[2]).fold(f64::MIN, f64::max)),
        ]
    };
    for (a, b) in [
        ([0.0, 40.0, 0.0], [20.0, 40.0, 30.0]),
        ([20.0, 40.0, 30.0], [0.0, 40.0, 0.0]),
        ([20.0, 40.0, 0.0], [0.0, 40.0, 30.0]),
    ] {
        let slabs = room_pieces(a, b, 0.0, 10.0, &s, &foot, None);
        let mut walls: Vec<[f64; 4]> = slabs.iter().filter(|s| s.turn[1] != 0.0).map(footprint).collect();
        walls.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            walls,
            [
                [0.0, 1.0, 1.0, 29.0],
                [0.0, 20.0, 0.0, 1.0],
                [0.0, 20.0, 29.0, 30.0],
                [19.0, 20.0, 1.0, 29.0]
            ]
        );
        for w in slabs.iter().filter(|s| s.turn[1] != 0.0) {
            assert_eq!(w.top().iter().map(|p| p[1]).fold(f64::MIN, f64::max), 51.0);
        }
    }
    assert!(room_pieces([0.0, 40.0, 0.0], [20.0, 40.0, 0.0], 0.0, 10.0, &s, &foot, None).is_empty());
    let roof = Roof {
        style: "gable".into(),
        pitch: 30.0,
        overhang: 1.0,
        ridge: None,
        rising: None,
    };
    let slabs = room_pieces(
        [0.0, 40.0, 0.0],
        [20.0, 40.0, 30.0],
        0.0,
        10.0,
        &s,
        &foot,
        Some(&roof),
    );
    let walls: Vec<&SlabShape> = slabs.iter().filter(|s| s.turn[1] == -90.0).collect();
    assert_eq!(walls.len(), 4);
    let peaks: Vec<f64> = walls
        .iter()
        .map(|w| w.top().iter().map(|p| p[1]).fold(f64::MIN, f64::max))
        .collect();
    assert_eq!(peaks.iter().filter(|&&y| y > 55.0).count(), 2, "{peaks:?}");
    assert_eq!(peaks.iter().filter(|&&y| y < 52.0).count(), 2, "{peaks:?}");
}

#[test]
fn roofs_rest_on_the_walls_and_rise_as_their_style_says() {
    let roof = |style: &str, b: Vec3, ridge: Option<u8>, rising: Option<[f64; 2]>| {
        let r = Roof {
            style: style.into(),
            pitch: 30.0,
            overhang: 1.0,
            ridge,
            rising,
        };
        roof_pieces([0.0, 10.0, 0.0], b, 0.0, &r, &stuff(1.0, "slateTiles"))
    };
    let under = |pieces: &[SlabShape], x: f64, z: f64| {
        pieces
            .iter()
            .filter_map(|p| p.span_at(x, z))
            .map(|s| s[0])
            .fold(f64::MAX, f64::min)
    };
    let tan = (std::f64::consts::PI / 6.0).tan();
    let b = [30.0, 10.0, 20.0];
    for style in ROOF_STYLES {
        let pieces = roof(style, b, None, None);
        assert!(!pieces.is_empty());
        assert!(pieces.iter().all(|p| p.problems().is_empty()), "{style}");
        assert!((under(&pieces, 15.0, 0.0) - 10.0).abs() < 0.01, "{style}");
        if style != "shed" {
            assert!((under(&pieces, 15.0, 20.0) - 10.0).abs() < 0.01, "{style}");
        }
        if style == "hip" {
            assert!((under(&pieces, 0.0, 10.0) - 10.0).abs() < 0.01);
        }
    }
    let gable = roof("gable", b, None, None);
    assert!((under(&gable, 15.0, 9.9) - (10.0 + 9.9 * tan)).abs() < 0.01);
    let other_way = roof("gable", [-20.0, 10.0, -30.0], None, None);
    assert!((under(&other_way, -10.1, -15.0) - (10.0 + 9.9 * tan)).abs() < 0.01);
    assert!((under(&roof("hip", b, None, None), 2.0, 10.0) - (10.0 + 2.0 * tan)).abs() < 0.01);
    assert!((under(&roof("gable", b, Some(1), None), 14.9, 10.0) - (10.0 + 14.9 * tan)).abs() < 0.01);
    let shed = roof("shed", b, None, Some([0.0, -1.0]));
    assert!((under(&shed, 15.0, 0.1) - (10.0 + 19.9 * tan)).abs() < 0.01);
    assert!((under(&roof("shed", b, None, Some([1.0, 0.0])), 29.9, 10.0) - (10.0 + 29.9 * tan)).abs() < 0.01);
    let big = roof("gable", [400.0, 10.0, 240.0], None, None);
    assert!(big.len() > 4 && big.iter().all(|p| p.problems().is_empty()));
    assert!((under(&big, 200.0, 119.9) - (10.0 + 119.9 * tan)).abs() < 0.01);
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
