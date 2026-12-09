//! A flight of stairs drawn as its steps (the old client's `render/stairMeshes.js`): its top's
//! slope, which is what's walked on, runs through the middle of each riser, so the first tread
//! starts level with its bottom edge and the last ends level with its top. Treads, the sides and
//! the underside wear the slab's surface, risers their own. With risers open, treads are boards as
//! thick as the slab, at most a step's height, between solid sides and over nothing.

use wanderdelve_ground::Slab;

use crate::slabs::mesh::{SlabVertex, V3, add, scale, triangle};

/// A picture: its layer and the feet it spans.
pub type Wearing = (u32, f64);

/// Turns a point by a yaw alone, as the ground's turn does.
fn yawed(p: V3, yaw: f64) -> V3 {
    let (sy, cy) = yaw.to_radians().sin_cos();
    [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy]
}

/// Adds flight `slab`'s triangles to `out`: its treads, sides and underside wearing `treads`, its
/// risers `risers`, or none where they're open.
pub fn stairs_mesh(slab: &Slab, treads: Wearing, risers: Option<Wearing>, out: &mut Vec<SlabVertex>) {
    let (Some(a), Some(b)) = (slab.outline.get(1), slab.outline.get(2)) else {
        return;
    };
    let (width, length) = (a[0], b[1]);
    let pitch = -slab.turn[1].to_radians();
    let (run, rise) = (length * pitch.cos(), length * pitch.sin());
    let steps = slab.steps.max(1);
    let (d, h) = (run / f64::from(steps), rise / f64::from(steps));
    let yaw = slab.turn[0];
    let place = |u: f64, x: f64, y: f64| add(slab.at, yawed([u, y, x], yaw));
    let across = yawed([1.0, 0.0, 0.0], yaw);
    let along = yawed([0.0, 0.0, 1.0], yaw);
    let up = [0.0, 1.0, 0.0];
    let open = risers.is_none();
    let quad =
        |out: &mut Vec<SlabVertex>, c: [V3; 4], t: [[f64; 2]; 4], facing: V3, (layer, feet): Wearing| {
            triangle(out, [c[0], c[1], c[2]], [t[0], t[1], t[2]], facing, layer, feet);
            triangle(out, [c[0], c[2], c[3]], [t[0], t[2], t[3]], facing, layer, feet);
        };
    // The profile along the top, [x, y] from the bottom edge: level treads and upright risers.
    let mut profile = vec![[0.0, 0.0]];
    for k in 0..steps {
        let k = f64::from(k);
        profile.push([k * d + d / 2.0, k * h]);
        profile.push([k * d + d / 2.0, (k + 1.0) * h]);
    }
    profile.push([run, rise]);
    let board = slab.thickness.min(h);
    for k in (0..profile.len() - 1).step_by(2) {
        let ([x0, y], [x1, _]) = (profile[k], profile[k + 1]);
        let flat = [[0.0, x0], [width, x0], [width, x1], [0.0, x1]];
        quad(
            out,
            [
                place(0.0, x0, y),
                place(width, x0, y),
                place(width, x1, y),
                place(0.0, x1, y),
            ],
            flat,
            up,
            treads,
        );
        if !open {
            continue;
        }
        // A board's underside and front.
        let yb = y - board;
        quad(
            out,
            [
                place(0.0, x0, yb),
                place(width, x0, yb),
                place(width, x1, yb),
                place(0.0, x1, yb),
            ],
            flat,
            scale(up, -1.0),
            treads,
        );
        let front = [[0.0, 0.0], [width, 0.0], [width, -board], [0.0, -board]];
        quad(
            out,
            [
                place(0.0, x0, y),
                place(width, x0, y),
                place(width, x0, yb),
                place(0.0, x0, yb),
            ],
            front,
            scale(along, -1.0),
            treads,
        );
    }
    if let Some(risers) = risers {
        for k in (1..profile.len() - 1).step_by(2) {
            let ([x, y0], [_, y1]) = (profile[k], profile[k + 1]);
            let flat = [[0.0, y0], [width, y0], [width, y1], [0.0, y1]];
            quad(
                out,
                [
                    place(0.0, x, y0),
                    place(width, x, y0),
                    place(width, x, y1),
                    place(0.0, x, y1),
                ],
                flat,
                scale(along, -1.0),
                risers,
            );
        }
    }
    // The underside, the slope's thickness below its top, and the sides between the two.
    let angle = rise.atan2(run);
    let below = [angle.sin() * slab.thickness, -angle.cos() * slab.thickness];
    let (b0, b1) = (below, [run + below[0], rise + below[1]]);
    let side: Vec<[f64; 2]> = profile.iter().copied().chain([b1, b0]).collect();
    let coords: Vec<f64> = side.iter().flat_map(|p| [p[0], p[1]]).collect();
    let tris = earcutr::earcut(&coords, &[], 2).unwrap_or_default();
    for (u, facing) in [(0.0, scale(across, -1.0)), (width, across)] {
        for t in tris.as_chunks::<3>().0 {
            let corners = t.map(|i| place(u, side[i][0], side[i][1]));
            triangle(out, corners, t.map(|i| side[i]), facing, treads.0, treads.1);
        }
    }
    if !open {
        let slope = (run * run + rise * rise).sqrt();
        let down = scale(slab.up(), -1.0);
        quad(
            out,
            [
                place(0.0, b0[0], b0[1]),
                place(width, b0[0], b0[1]),
                place(width, b1[0], b1[1]),
                place(0.0, b1[0], b1[1]),
            ],
            [[0.0, 0.0], [width, 0.0], [width, slope], [0.0, slope]],
            down,
            treads,
        );
        // The ends: the bottom edge down to the underside, and the top.
        let ends = [[0.0, 0.0], [width, 0.0], [width, below[1]], [0.0, below[1]]];
        quad(
            out,
            [
                place(0.0, 0.0, 0.0),
                place(width, 0.0, 0.0),
                place(width, b0[0], b0[1]),
                place(0.0, b0[0], b0[1]),
            ],
            ends,
            scale(along, -1.0),
            treads,
        );
        quad(
            out,
            [
                place(0.0, run, rise),
                place(width, run, rise),
                place(width, b1[0], b1[1]),
                place(0.0, b1[0], b1[1]),
            ],
            ends,
            along,
            treads,
        );
    }
}
