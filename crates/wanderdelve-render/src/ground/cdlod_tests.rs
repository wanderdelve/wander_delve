use glam::Vec3;

use crate::Camera;
use crate::ground::cdlod::{Bounds, Frustum, LEVELS, Node, Ranges, node_ft, select};
use wanderdelve_ground::CELL_CORNERS;

fn flat() -> Bounds {
    Bounds::of(&vec![0.0; CELL_CORNERS * CELL_CORNERS])
}

/// The nodes drawn round (x, z), 6 ft up, over a flat 7 × 7 tiles, seen all round.
fn nodes_round(x: f32, z: f32, detail: f32) -> Vec<Node> {
    let bounds = flat();
    let mut out = Vec::new();
    for tz in -3..=3 {
        for tx in -3..=3 {
            let ranges = Ranges::new(detail);
            select(
                (tx, tz),
                0,
                &bounds,
                Vec3::new(x, 6.0, z),
                None,
                &ranges,
                &mut out,
            );
        }
    }
    out
}

#[test]
fn nodes_are_finest_near_and_coarser_off() {
    // At the least detail, so the 7 × 7 tiles reach the coarsest level.
    let nodes = nodes_round(100.0, 100.0, 0.5);
    let level_at = |x: f32, z: f32| {
        nodes
            .iter()
            .find(|n| {
                let size = node_ft(n.level as usize);
                (n.origin[0]..n.origin[0] + size).contains(&x)
                    && (n.origin[1]..n.origin[1] + size).contains(&z)
            })
            .unwrap()
            .level
    };
    assert_eq!(level_at(100.0, 100.0), 0);
    assert_eq!(level_at(2000.0, 2000.0), (LEVELS - 1) as u32);
    // The nodes cover the ground once: their areas add up to the 7 × 7 tiles.
    let area: f32 = nodes.iter().map(|n| node_ft(n.level as usize).powi(2)).sum();
    assert_eq!(area, 49.0 * 512.0 * 512.0);
}

#[test]
fn where_nodes_meet_they_differ_by_a_level_at_most_and_the_finer_has_finished_morphing() {
    for detail in [0.5, 1.0, 2.0] {
        let ranges = Ranges::new(detail);
        for (x, z) in [(100.0, 100.0), (37.0, 480.0), (511.0, 3.0)] {
            let nodes = nodes_round(x, z, detail);
            let at = Vec3::new(x, 6.0, z);
            for a in &nodes {
                for b in &nodes {
                    if a.level >= b.level {
                        continue;
                    }
                    let (sa, sb) = (node_ft(a.level as usize), node_ft(b.level as usize));
                    // Where they touch, if they do: a segment of a's edge.
                    let lo = [a.origin[0].max(b.origin[0]), a.origin[1].max(b.origin[1])];
                    let hi = [
                        (a.origin[0] + sa).min(b.origin[0] + sb),
                        (a.origin[1] + sa).min(b.origin[1] + sb),
                    ];
                    if lo[0] > hi[0] || lo[1] > hi[1] || (lo[0] < hi[0] && lo[1] < hi[1]) {
                        continue;
                    }
                    assert_eq!(b.level, a.level + 1, "{a:?} meets {b:?} at detail {detail}");
                    // Every point of the shared edge is past a's range, so a's vertices there have
                    // slid onto b's grid, and short of where b starts to slide onto the next.
                    let l = a.level as usize;
                    for t in 0..=8 {
                        let t = t as f32 / 8.0;
                        let p = Vec3::new(lo[0] + (hi[0] - lo[0]) * t, 0.0, lo[1] + (hi[1] - lo[1]) * t);
                        let ft = (p - at).length();
                        assert!(ft >= ranges.morph[l].1 - 1.0, "{ft} inside {l}'s range at {p:?}");
                        assert!(ft <= ranges.morph[l + 1].0, "{ft} past {}'s morph start", l + 1);
                    }
                }
            }
        }
    }
}

#[test]
fn nodes_out_of_view_arent_drawn() {
    let camera = Camera {
        at: Vec3::new(256.0, 6.0, 256.0),
        heading: 0.0,
        tilt: 0.0,
        fov: 60.0,
        aspect: 16.0 / 9.0,
    };
    let frustum = Frustum::of(camera.view_projection());
    assert!(frustum.sees(Vec3::new(200.0, 0.0, 400.0), Vec3::new(300.0, 10.0, 500.0)));
    assert!(!frustum.sees(Vec3::new(200.0, 0.0, 0.0), Vec3::new(300.0, 10.0, 100.0)));
    let (mut all, mut seen) = (Vec::new(), Vec::new());
    let ranges = Ranges::new(1.0);
    for tx in -2..=2 {
        for tz in -2..=2 {
            select((tx, tz), 0, &flat(), camera.at, None, &ranges, &mut all);
            select(
                (tx, tz),
                0,
                &flat(),
                camera.at,
                Some(&frustum),
                &ranges,
                &mut seen,
            );
        }
    }
    assert!(seen.len() < all.len() * 2 / 3, "{} of {}", seen.len(), all.len());
}

#[test]
fn bounds_hold_each_nodes_highest_and_lowest_corner() {
    let mut heights = vec![0.0; CELL_CORNERS * CELL_CORNERS];
    heights[3 * CELL_CORNERS + 64] = 9.0;
    heights[64 * CELL_CORNERS + 64] = -4.0;
    let bounds = Bounds::of(&heights);
    assert_eq!(bounds.node(0, 7, 0), (0.0, 9.0));
    assert_eq!(bounds.node(0, 6, 0), (0.0, 0.0));
    assert_eq!(bounds.node(0, 7, 7), (-4.0, 0.0));
    assert_eq!(bounds.node(LEVELS - 1, 0, 0), (-4.0, 9.0));
}

#[test]
fn the_shader_draws_the_same_grid() {
    let shader = include_str!("../passes/ground.wgsl");
    assert!(shader.contains(&format!("const GRID: u32 = {}u;", crate::ground::cdlod::GRID)));
    assert_eq!(crate::ground::cdlod::grid_indices().len(), 8 * 8 * 6);
}
