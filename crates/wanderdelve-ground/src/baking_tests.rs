use wanderdelve_source::caves::{Span, Voxels};

use crate::CaveBake;
use crate::baking::{AirSpan, Network, bake, rim_at, rim_cut, rim_level};
use crate::mouths::piece_splits_down;

/// A network's voxels with air `height` voxels high from the box's bottom in columns
/// [i0, i1) x [k0, k1), open to the sky where `open`.
fn voxels(low: [i32; 3], high: [i32; 3], air: [usize; 4], height: u16, open: bool) -> Voxels {
    let mut v = Voxels::empty([0, 0, 0], low, high);
    let (w, _) = v.size();
    for k in air[2]..air[3] {
        for i in air[0]..air[1] {
            v.columns[k * w + i] = vec![Span {
                floor: 0,
                height,
                open,
            }];
        }
    }
    v
}

#[test]
fn a_network_is_read_from_its_voxels_in_continent_feet() {
    let mut v = voxels([100, -8, 200], [140, 24, 240], [1, 3, 2, 4], 3, false);
    v.origin = [8, 4, 16];
    let n = Network::of(&v);
    assert_eq!(n.origin, [8, 4, 16]);
    assert_eq!(n.bounds, [108, -4, 216, 148, 28, 256]);
    assert_eq!(
        n.spans_at(108.0 + 4.0 * 1.5, 216.0 + 4.0 * 2.5),
        [AirSpan {
            floor: -4,
            ceiling: 8,
            open: false
        }]
    );
    assert!(n.spans_at(108.0, 216.0).is_empty());
    assert!(n.spans_at(0.0, 0.0).is_empty(), "outside its box");
}

#[test]
fn a_room_across_two_sections_bakes_a_floor_that_meets_at_their_seam() {
    // 120 ft by 60 ft of air 8 ft high, its floor at 0, across the edge at x = 256.
    let n = Network::of(&voxels([200, 0, 0], [320, 16, 60], [0, 30, 0, 15], 2, false));
    let sections = bake(&n);
    let mut keys: Vec<_> = sections.keys().copied().collect();
    keys.sort();
    assert_eq!(keys, [(0, 0), (1, 0)]);
    let corners = |key| -> Vec<[f32; 3]> { sections[&key].positions.as_chunks::<3>().0.to_vec() };
    let (west, east) = (corners((0, 0)), corners((1, 0)));
    for c in east.iter().filter(|c| c[0] == 256.0) {
        assert!(west.contains(c), "the seam's corner {c:?} is in both");
    }
    for p in west.iter().chain(&east) {
        assert_eq!(
            p.map(|v| (v * 16.0).fract()),
            [0.0; 3],
            "kept to a sixteenth of a foot"
        );
    }
    let bake = CaveBake::of(n.origin, sections);
    for x in [210.0, 250.0, 262.0, 310.0] {
        let floors = bake.floors_at(x, 30.0);
        assert_eq!(floors.len(), 1, "at {x}");
        assert!(
            floors[0].height.abs() < 1e-9 && floors[0].slope < 1e-9,
            "at {x}: {:?}",
            floors[0]
        );
    }
    assert!(bake.floors_at(150.0, 30.0).is_empty(), "outside it");
}

#[test]
fn a_network_without_air_bakes_nothing() {
    let n = Network::of(&voxels([0, 0, 0], [40, 16, 40], [0, 0, 0, 0], 2, false));
    assert!(bake(&n).is_empty());
}

#[test]
fn a_rim_runs_round_open_columns_and_cuts_across_their_corners() {
    // One open column, (0, 0), its rim at 8 ft.
    let level = |ci: i64, ck: i64| ((ci, ck) == (0, 0)).then_some(8.0);
    let rim = rim_at(&level, 0, 0).expect("its northwest corner");
    assert_eq!((rim.low, rim.high, rim.at), (8.0, 8.0, 8.0));
    assert!(rim_at(&level, 5, 5).is_none(), "nothing open round it");
    let all = |_: i64, _: i64| Some(4.0);
    assert!(rim_at(&all, 0, 0).is_none(), "everything open round it");
    // An L of open columns: its inner corner is cut across the closed column it's on, from the
    // middle of the rims at that column's corners either side.
    let ell = |ci: i64, ck: i64| [(1, 0), (2, 0), (1, 1)].contains(&(ci, ck)).then_some(8.0);
    let cut = rim_cut(&ell, 2, 1, &piece_splits_down).expect("cut across column 2, 1");
    assert_eq!((cut.ci, cut.ck, cut.at), (2, 1, 8.0));
    assert!(rim_cut(&ell, 3, 1, &piece_splits_down).is_none());
    assert!(
        rim_cut(&level, 0, 0, &piece_splits_down).is_none(),
        "a lone column's corners stay"
    );
    assert_eq!(
        rim_level(&[
            AirSpan {
                floor: 0,
                ceiling: 8,
                open: false
            },
            AirSpan {
                floor: 12,
                ceiling: 24,
                open: true
            }
        ]),
        Some(20.0)
    );
    assert_eq!(
        rim_level(&[AirSpan {
            floor: 0,
            ceiling: 8,
            open: false
        }]),
        None
    );
}

/// How far each section's open edges are from any other section's, the farthest first, as
/// [feet, x, y, z]: nothing where the sections of a closed cave meet all the way along.
fn gaps(sections: &std::collections::HashMap<(i64, i64), crate::baking::Baked>) -> Vec<[f32; 4]> {
    use std::collections::HashMap;
    type Point = [f32; 3];
    let mut open: Vec<((i64, i64), Point, Point)> = Vec::new();
    for (&key, s) in sections {
        let at = |v: u32| -> Point {
            let v = v as usize * 3;
            [s.positions[v], s.positions[v + 1], s.positions[v + 2]]
        };
        let mut edges: HashMap<[[u32; 3]; 2], (i32, Point, Point)> = HashMap::new();
        for t in s.indices.as_chunks::<3>().0 {
            for e in 0..3 {
                let (a, b) = (at(t[e]), at(t[(e + 1) % 3]));
                let (p, q) = (a.map(f32::to_bits), b.map(f32::to_bits));
                let (k, by) = if p < q { ([p, q], 1) } else { ([q, p], -1) };
                edges.entry(k).or_insert((0, a, b)).0 += by;
            }
        }
        open.extend(edges.values().filter(|e| e.0 != 0).map(|&(_, a, b)| (key, a, b)));
    }
    let far = |p: Point, a: Point, b: Point| -> f32 {
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
        let l2: f32 = ab.iter().map(|v| v * v).sum();
        let t = if l2 > 0.0 {
            (ab.iter().zip(&ap).map(|(u, v)| u * v).sum::<f32>() / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (0..3).map(|k| (ap[k] - t * ab[k]).powi(2)).sum::<f32>().sqrt()
    };
    let mut out: Vec<[f32; 4]> = Vec::new();
    for &(key, a, b) in &open {
        let mid = [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0);
        for p in [a, mid] {
            let d = open
                .iter()
                .filter(|o| o.0 != key)
                .map(|o| far(p, o.1, o.2))
                .fold(f32::INFINITY, f32::min);
            if d > 0.1 {
                out.push([d, p[0], p[1], p[2]]);
            }
        }
    }
    out.sort_by(|a, b| b[0].total_cmp(&a[0]));
    out
}

#[test]
fn sections_meet_wherever_a_room_begins_and_ends() {
    let mut bad = Vec::new();
    for from in 5..7 {
        for past in 1..6 {
            // A room begun an odd or even number of cells before the edge at z = 256, its far wall
            // `past` cells over it, with steps in its floor.
            let air = [5, 54, from, 49 + past];
            let mut v = voxels([160, 0, 60], [420, 40, 340], air, 7, false);
            let (w, _) = v.size();
            for (c, spans) in v.columns.iter_mut().enumerate() {
                for s in spans {
                    s.floor = u16::from((c % w / 7 + c / w / 5) % 2 == 0);
                }
            }
            let n = Network::of(&v);
            if let Some(worst) = gaps(&bake(&n)).first() {
                bad.push((from, past, *worst));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
