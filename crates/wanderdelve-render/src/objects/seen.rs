//! Which placed copies a frame draws: those within their reach that the camera may see.

use glam::Vec3;

use crate::ground::cdlod::Frustum;
use crate::passes::objects::{Copy, FADE_FT};

/// How far a kind's meshes go from a copy's foot, unscaled, whichever way it's turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    /// Out from its foot, level.
    out: f32,
    low: f32,
    high: f32,
}

impl Extent {
    /// The extent of corners at `points`.
    pub fn of(points: impl IntoIterator<Item = [f32; 3]>) -> Extent {
        let none = Extent {
            out: 0.0,
            low: 0.0,
            high: 0.0,
        };
        points.into_iter().fold(none, |e, [x, y, z]| Extent {
            out: e.out.max(x.hypot(z)),
            low: e.low.min(y),
            high: e.high.max(y),
        })
    }
}

/// Whether `copy`, of a kind reaching `extent`, shows to a camera at `at` seeing `frustum`. Out of
/// its reach, the shaders would shrink it to nothing (`grown`, placed.wgsl).
pub fn shows(copy: &Copy, extent: &Extent, at: Vec3, frustum: &Frustum) -> bool {
    let foot = Vec3::from_array(copy.foot);
    let gone = (foot.x - at.x).hypot(foot.z - at.z);
    if gone >= copy.out_to || (copy.from > 0.0 && gone <= copy.from - FADE_FT) {
        return false;
    }
    let out = extent.out * copy.scale;
    frustum.sees(
        foot + Vec3::new(-out, extent.low * copy.scale, -out),
        foot + Vec3::new(out, extent.high * copy.scale, out),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;

    /// Whether a copy 10 ft wide and 20 tall, doubled, its foot at (x, 0, z), shows from the
    /// origin looking toward +z, drawn from `from` to 500 ft.
    fn shown(x: f32, z: f32, from: f32) -> bool {
        let extent = Extent::of([[3.0, 0.0, 4.0], [-1.0, 20.0, 0.0]]);
        let copy = Copy {
            foot: [x, 0.0, z],
            scale: 2.0,
            from,
            out_from: 460.0,
            out_to: 500.0,
            ..Default::default()
        };
        let camera = Camera {
            at: Vec3::new(0.0, 6.0, 0.0),
            heading: 0.0,
            tilt: 0.0,
            fov: 90.0,
            aspect: 1.0,
        };
        shows(&copy, &extent, camera.at, &Frustum::of(camera.view_projection()))
    }

    #[test]
    fn a_copy_shows_within_its_reach_alone() {
        assert!(shown(0.0, 100.0, 0.0));
        assert!(shown(0.0, 499.0, 0.0), "shrinking away");
        assert!(!shown(0.0, 500.0, 0.0), "gone");
        assert!(!shown(0.0, 300.0 - FADE_FT, 300.0), "not begun to grow in");
        assert!(shown(0.0, 301.0 - FADE_FT, 300.0), "growing in");
    }

    #[test]
    fn a_copy_shows_while_any_of_it_may_be_in_view() {
        assert!(!shown(0.0, -100.0, 0.0), "behind");
        assert!(shown(0.0, -9.0, 0.0), "its foot behind, some of it ahead");
        // The view's edge is at 45 degrees, and it reaches 10 ft from its foot.
        assert!(shown(108.0, 100.0, 0.0), "over the edge");
        assert!(!shown(125.0, 100.0, 0.0), "past it");
    }

    #[test]
    fn an_extent_takes_in_the_foot_and_the_farthest_corner_round_it() {
        let want = Extent {
            out: 5.0,
            low: -2.0,
            high: 20.0,
        };
        assert_eq!(Extent::of([[3.0, -2.0, 4.0], [0.0, 20.0, 0.0]]), want);
        assert_eq!(
            Extent::of([]),
            Extent {
                out: 0.0,
                low: 0.0,
                high: 0.0
            }
        );
    }
}
