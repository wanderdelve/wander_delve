//! An instanced Land's fog line, drawn as a curtain of drifting fog 10 ft inside its boundary,
//! where you're near it.

use std::sync::Arc;

use glam::Mat4;
use wanderdelve_render::shapes::{Geometry, Mesh, Shape, ShapeLook, ShapeVertex, repeating_layer};
use wanderdelve_world::boundary::Boundary;

/// How near the fog line you have to be to see it, and how near to see it whole, in feet.
const SEEN_FROM_FT: f64 = 120.0;
const WHOLE_FT: f64 = 30.0;

/// How tall the curtain stands over the ground, how far below it it reaches, and how far apart its
/// columns are, in feet.
const TALL_FT: f64 = 40.0;
const BELOW_FT: f64 = 4.0;
const STEP_FT: f64 = 8.0;

/// How wide the fog's texture repeats along it, in feet.
const REPEAT_FT: f64 = 30.0;

/// The fog's colour, sRGB, where the atmosphere names none, and how opaque it is at its thickest.
const FOG: [f32; 3] = [0.82, 0.84, 0.87];
const OPACITY: f32 = 0.55;

/// The fog line's curtain near `you`, [x, y, z], on ground whose height at (x, z) `height` gives,
/// `seconds` into play, in the fog of atmosphere `air`: none where you're far from it.
pub fn shapes(
    boundary: &Boundary,
    you: [f64; 3],
    height: &dyn Fn(f64, f64) -> Option<f64>,
    seconds: f32,
    air: &wanderdelve_render::frame::Air,
) -> Option<Shape> {
    let near = |a: [f64; 2], b: [f64; 2]| to_segment(a, b, [you[0], you[2]]);
    let segments: Vec<_> = boundary
        .fog_line()
        .into_iter()
        .filter(|(a, b)| near(*a, *b) < SEEN_FROM_FT)
        .collect();
    let nearest = segments
        .iter()
        .map(|(a, b)| near(*a, *b))
        .fold(f64::INFINITY, f64::min);
    if !nearest.is_finite() {
        return None;
    }
    let shown = ((SEEN_FROM_FT - nearest) / (SEEN_FROM_FT - WHOLE_FT)).clamp(0.0, 1.0) as f32;
    let mut mesh = Mesh {
        corners: Vec::new(),
        triangles: Vec::new(),
    };
    for (a, b) in segments {
        curtain(&mut mesh, a, b, you[1], height);
    }
    let [r, g, b] = colour(air);
    Some(Shape {
        geometry: Geometry::Mesh(Arc::new(mesh)),
        look: ShapeLook {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            color: [r, g, b, OPACITY * shown],
            hot: [1.0, 1.0, 1.0, 0.0],
            // Drifting slowly along it.
            repeat_scroll: [1.0, 1.0, 0.03, 0.01],
            // Soft at its top and foot.
            play: [seconds, 0.45, 0.0, 0.0],
            misc: [0.0, repeating_layer("swirl") as f32, 0.0, 0.0],
        },
    })
}

/// Adds to `mesh` a curtain from a to b, standing on the ground, or at `y` where there's none.
fn curtain(mesh: &mut Mesh, a: [f64; 2], b: [f64; 2], y: f64, height: &dyn Fn(f64, f64) -> Option<f64>) {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let long = dx.hypot(dz);
    if long < 1e-9 {
        return;
    }
    // Facing in, across the line.
    let normal = [(-dz / long) as f32, 0.0, (dx / long) as f32];
    let columns = (long / STEP_FT).ceil().max(1.0) as usize;
    let first = mesh.corners.len() as u32;
    for i in 0..=columns {
        let t = i as f64 / columns as f64;
        let (x, z) = (a[0] + dx * t, a[1] + dz * t);
        let foot = height(x, z).unwrap_or(y) - BELOW_FT;
        let u = (t * long / REPEAT_FT) as f32;
        for (up, v) in [(0.0, 0.0), (TALL_FT, 1.0)] {
            mesh.corners.push(ShapeVertex {
                place: [x as f32, (foot + up) as f32, z as f32],
                normal,
                uv: [u, v],
            });
        }
    }
    for i in 0..columns as u32 {
        let (l, r) = (first + i * 2, first + i * 2 + 2);
        mesh.triangles.extend([l, r, r + 1, l, r + 1, l + 1]);
    }
}

/// How far p is from the segment from a to b.
/// The curtain's colour: the fog of the atmosphere round you, where it names one.
pub fn colour(air: &wanderdelve_render::frame::Air) -> [f32; 3] {
    match air.dark {
        Some(dark) => dark.fog,
        None if air.tint.fog_share > 0.0 => air.tint.fog,
        None => FOG,
    }
}

fn to_segment(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let long2 = dx * dx + dz * dz;
    let t = match long2 > 0.0 {
        true => (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / long2).clamp(0.0, 1.0),
        false => 0.0,
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dz)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_render::frame::Air;

    /// A square 400 ft on a side, its corner at the origin, on flat ground at 20 ft.
    fn square() -> Boundary {
        Boundary::of(vec![[0.0, 0.0], [400.0, 0.0], [400.0, 400.0], [0.0, 400.0]]).unwrap()
    }

    fn flat(_: f64, _: f64) -> Option<f64> {
        Some(20.0)
    }

    #[test]
    fn the_curtain_shows_only_near_the_fog_line_and_whole_up_close() {
        let b = square();
        assert!(
            shapes(&b, [200.0, 20.0, 200.0], &flat, 0.0, &Air::default()).is_none(),
            "far off"
        );
        let near = shapes(&b, [200.0, 20.0, 30.0], &flat, 0.0, &Air::default()).unwrap();
        assert_eq!(near.look.color[3], OPACITY, "20 ft from it");
        let farther = shapes(&b, [200.0, 20.0, 100.0], &flat, 0.0, &Air::default()).unwrap();
        assert!(farther.look.color[3] < OPACITY && farther.look.color[3] > 0.0);
    }

    #[test]
    fn the_curtain_takes_the_fog_of_the_atmosphere_round_you() {
        assert_eq!(colour(&Air::default()), FOG);
        let mut air = Air::default();
        air.tint.fog = [0.1, 0.2, 0.3];
        air.tint.fog_share = 0.5;
        assert_eq!(colour(&air), [0.1, 0.2, 0.3]);
        air.dark = Some(Default::default());
        assert_eq!(
            colour(&air),
            wanderdelve_world::atmospheres::CAVE_FOG,
            "a black sky's whole"
        );
        let near = shapes(&square(), [200.0, 20.0, 30.0], &flat, 0.0, &air).unwrap();
        assert_eq!(
            &near.look.color[..3],
            &wanderdelve_world::atmospheres::CAVE_FOG[..]
        );
    }

    #[test]
    fn the_curtain_stands_on_the_ground_along_the_near_fog_line_only() {
        let near = shapes(&square(), [200.0, 20.0, 30.0], &flat, 0.0, &Air::default()).unwrap();
        let Geometry::Mesh(mesh) = &near.geometry else {
            panic!("a mesh")
        };
        // Only the south edge's line, 10 ft in, 380 ft long once moved in at both ends.
        assert!(
            mesh.corners.iter().all(|c| (c.place[2] - 10.0).abs() < 1e-4),
            "one line"
        );
        let feet: Vec<f32> = mesh.corners.iter().map(|c| c.place[1]).collect();
        assert!(feet.iter().all(|y| *y == 16.0 || *y == 56.0), "{feet:?}");
        assert_eq!(mesh.triangles.len() % 6, 0);
        assert!(mesh.triangles.iter().all(|i| (*i as usize) < mesh.corners.len()));
    }
}
