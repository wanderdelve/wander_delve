//! Stairs and ramps between floors (the old client's `slopeFaces`): each straight flight as a ramp
//! or as its steps, each a block from its tread down the structure's slab thickness, and a
//! switchback's landing or a spiral's steps as flat slabs.

use serde_json::Value;
use wanderdelve_ground::{STAIR_STEP_FT, STRUCTURE_THICKNESS_FT, SlopeFlight, outline_points};

use crate::slabs::mesh::V3;
use crate::structures::faces::Faces;
use crate::structures::shapes::prism;
use crate::structures::walls::left_of;

/// A flight from its foot to its head: a ramp as one sloping block, or stairs as `steps` blocks,
/// or as many as its rise takes at about STAIR_STEP_FT each.
pub fn flight_faces(faces: &mut Faces, f: &SlopeFlight, ramp: bool, steps: i64, surface: &Value) {
    let run = (f.head[0] - f.foot[0]).hypot(f.head[1] - f.foot[1]);
    if run <= 0.0 {
        return;
    }
    let way = [(f.head[0] - f.foot[0]) / run, (f.head[1] - f.foot[1]) / run];
    let l = left_of(way);
    let left = [l[0] * f.width / 2.0, l[1] * f.width / 2.0];
    let at = |u: f64, side: f64| {
        [
            f.foot[0] + way[0] * u + left[0] * side,
            f.foot[1] + way[1] * u + left[1] * side,
        ]
    };
    let v3 = |[x, z]: [f64; 2], y: f64| -> V3 { [x, y, z] };
    let w = f.width;
    let mut block = |u0: f64, u1: f64, top0: f64, top1: f64, bottom0: f64, bottom1: f64| {
        let (a, b, d, e) = (at(u0, 1.0), at(u1, 1.0), at(u0, -1.0), at(u1, -1.0));
        let side = [left[0], 0.0, left[1]];
        let along = [[u0, 0.0], [u1, 0.0], [u1, w], [u0, w]];
        faces.quad(
            surface,
            [v3(a, top0), v3(b, top1), v3(e, top1), v3(d, top0)],
            along,
            [0.0, 1.0, 0.0],
        );
        faces.quad(
            surface,
            [v3(a, bottom0), v3(b, bottom1), v3(e, bottom1), v3(d, bottom0)],
            along,
            [0.0, -1.0, 0.0],
        );
        let up = [[u0, bottom0], [u1, bottom1], [u1, top1], [u0, top0]];
        faces.quad(
            surface,
            [v3(a, bottom0), v3(b, bottom1), v3(b, top1), v3(a, top0)],
            up,
            side,
        );
        faces.quad(
            surface,
            [v3(d, bottom0), v3(e, bottom1), v3(e, top1), v3(d, top0)],
            up,
            side.map(|v| -v),
        );
        faces.quad(
            surface,
            [v3(a, bottom0), v3(d, bottom0), v3(d, top0), v3(a, top0)],
            [[0.0, bottom0], [w, bottom0], [w, top0], [0.0, top0]],
            [-way[0], 0.0, -way[1]],
        );
        faces.quad(
            surface,
            [v3(b, bottom1), v3(e, bottom1), v3(e, top1), v3(b, top1)],
            [[0.0, bottom1], [w, bottom1], [w, top1], [0.0, top1]],
            [way[0], 0.0, way[1]],
        );
    };
    let (low, high) = (f.low, f.low + f.rise);
    if ramp {
        let t = STRUCTURE_THICKNESS_FT;
        block(0.0, run, low, high, low - t, high - t);
        return;
    }
    let steps = if steps > 0 {
        steps
    } else {
        ((f.rise / STAIR_STEP_FT).round() as i64).max(1)
    };
    for k in 0..steps {
        let top = low + f.rise * (k + 1) as f64 / steps as f64;
        let bottom = low + f.rise * k as f64 / steps as f64 - STRUCTURE_THICKNESS_FT;
        let (u0, u1) = (run * k as f64 / steps as f64, run * (k + 1) as f64 / steps as f64);
        block(u0, u1, top, top, bottom, bottom);
    }
}

/// A switchback's landing or a spiral's step: a flat slab from `top` down to `bottom`.
pub fn step_faces(faces: &mut Faces, outline: &[Vec<f64>], top: f64, bottom: f64, surface: &Value) {
    prism(
        faces,
        surface,
        &[vec![outline_points(outline)]],
        top,
        top - bottom,
    );
}
