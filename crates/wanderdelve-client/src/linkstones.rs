//! Linkstones as you see them: each a glowing sphere, with the portals' patterns and colors running up
//! or down it. It lights nothing round it.

use std::sync::{Arc, LazyLock};

use glam::{Mat4, Vec3};
use wanderdelve_render::shapes::{Geometry, Mesh, Shape, ShapeLook, ShapeVertex};
use wanderdelve_world::dungeons::{Color, Pattern};

use crate::portals::pattern_number;

/// How big every stone is, in feet.
pub const RADIUS_FT: f32 = 1.25;
/// How far out a stone's halo goes, in its radii, and the ball the stone's drawn in, a little bigger
/// so its flat sides don't cut into the stone.
const HALO: f32 = 2.0;
const OVER: f32 = 1.01;
/// How many sides a ball has round it, and from its bottom to its top.
const ROUND: u32 = 48;
const UP: u32 = 24;

/// The two balls a stone's drawn in, round its middle, a radius of 1 being the stone's.
static BALLS: LazyLock<Arc<Mesh>> = LazyLock::new(|| {
    let mut mesh = Mesh {
        corners: Vec::new(),
        triangles: Vec::new(),
    };
    for (radius, halo) in [(OVER, 0.0), (HALO, 1.0)] {
        let first = mesh.corners.len() as u32;
        for j in 0..=UP {
            let (out, up) = (std::f32::consts::PI * j as f32 / UP as f32).sin_cos();
            for i in 0..=ROUND {
                let (z, x) = (std::f32::consts::TAU * i as f32 / ROUND as f32).sin_cos();
                let place = [x * out * radius, -up * radius, z * out * radius];
                mesh.corners.push(ShapeVertex {
                    place,
                    normal: place,
                    uv: [halo, 0.0],
                });
            }
        }
        for j in 0..UP {
            for i in 0..ROUND {
                let a = first + j * (ROUND + 1) + i;
                let b = a + ROUND + 1;
                mesh.triangles.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    Arc::new(mesh)
});

/// The light of a stone with its middle at `middle`, `clock` seconds in, its fog running down with
/// `down`.
pub fn light(middle: [f64; 3], (pattern, color): (Pattern, Color), down: bool, clock: f64) -> Shape {
    let at = glam::DVec3::from(middle).as_vec3();
    let model = Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(RADIUS_FT));
    let [r, g, b] = color.0.map(|c| f32::from(c) / 255.0);
    let [hr, hg, hb] = [r, g, b].map(|c| 0.85 + 0.15 * c);
    Shape {
        geometry: Geometry::Mesh(BALLS.clone()),
        look: ShapeLook {
            model: model.to_cols_array_2d(),
            color: [r, g, b, 1.0],
            hot: [hr, hg, hb, 1.0],
            repeat_scroll: [RADIUS_FT, pattern_number(pattern), f32::from(u8::from(down)), 0.0],
            play: [clock as f32, 0.0, 0.0, 0.0],
            misc: [0.0, 0.0, 0.0, 2.0],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stones_light_is_round_its_middle_and_runs_the_way_its_set() {
        let look = |down| {
            light(
                [10.0, 5.0, -3.0],
                (Pattern::PoolRings, Color([255, 0, 0])),
                down,
                4.0,
            )
        };
        let up = look(false);
        assert_eq!(up.look.repeat_scroll, [1.25, 2.0, 0.0, 0.0]);
        assert_eq!(look(true).look.repeat_scroll[2], 1.0);
        assert_eq!(up.look.play[0], 4.0);
        let model = Mat4::from_cols_array_2d(&up.look.model);
        let middle = Vec3::new(10.0, 5.0, -3.0);
        let (corners, triangles) = up.geometry.mesh();
        for c in &corners {
            let far = model.transform_point3(c.place.into()).distance(middle);
            let want = RADIUS_FT * if c.uv[0] > 0.5 { HALO } else { OVER };
            assert!((far - want).abs() < 0.001, "{far}");
            let off = model.transform_vector3(c.normal.into());
            assert!((middle + off).distance(model.transform_point3(c.place.into())) < 0.001);
        }
        assert!(triangles.iter().all(|&i| (i as usize) < corners.len()));
    }

    #[test]
    #[ignore = "needs a GPU; run by hand to look the stones over"]
    fn picture_of_a_stone_in_every_pattern() {
        use wanderdelve_render::day_night::{MIDNIGHT, sky_at};
        let gpu = wanderdelve_render::Gpu::headless().unwrap();
        let mut renderer = wanderdelve_render::Renderer::new(&gpu);
        let camera = wanderdelve_render::Camera {
            at: Vec3::new(0.0, 4.0, 12.0),
            heading: 180.0,
            tilt: 0.0,
            fov: 45.0,
            aspect: 2.0,
        };
        let colors = [[26, 173, 168], [84, 125, 255], [235, 41, 36], [150, 84, 255]];
        let stone = |n: usize, down| {
            let (pattern, _) = Pattern::ALL[n];
            let middle = [(n % 4) as f64 * 4.0 - 6.0, 6.2 - (n / 4) as f64 * 4.4, 0.0];
            light(middle, (pattern, Color(colors[n % 4])), down, 12.3)
        };
        for (name, night, down) in [
            ("day", false, false),
            ("night", true, false),
            ("down", true, true),
        ] {
            if night {
                renderer.sky = wanderdelve_render::sky::Sky::at(&sky_at(MIDNIGHT));
            }
            let stones = (0..8).map(|n| stone(n, down)).collect();
            renderer.shapes = Some(Arc::new(std::sync::Mutex::new(stones)));
            let picture = wanderdelve_render::Offscreen::new(&gpu, 1440, 720);
            renderer.draw(&gpu, &camera, &picture.view(), (1440, 720));
            let file = crate::testing::pictures_dir().join(format!("linkstones-{name}.png"));
            picture.read(&gpu).save(file).unwrap();
        }
    }
}
