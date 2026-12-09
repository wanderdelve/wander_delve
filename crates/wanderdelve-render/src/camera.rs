//! Where the camera is and which way it looks, as the old client's views give it.

use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};

/// How near the camera starts drawing, in feet.
pub const NEAR_FT: f32 = 0.5;

/// A camera in a continent's feet, y up, placed as the old client's views place it. With no
/// heading or tilt it looks toward +z; heading turns it round y, in degrees, and tilt raises it,
/// in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub at: Vec3,
    pub heading: f32,
    pub tilt: f32,
    /// The field of view top to bottom, in degrees.
    pub fov: f32,
    /// Width over height.
    pub aspect: f32,
}

impl Camera {
    /// Which way the camera faces: a turn round y by the heading (and half a turn, since its
    /// eye looks down its own -z), then a turn round x by the tilt.
    pub fn turn(&self) -> Quat {
        Quat::from_euler(
            EulerRot::YXZ,
            (self.heading + 180.0).to_radians(),
            self.tilt.to_radians(),
            0.0,
        )
    }

    /// The way the camera looks, a unit vector.
    pub fn forward(&self) -> Vec3 {
        self.turn() * Vec3::NEG_Z
    }

    /// From the world into the camera's own space.
    pub fn view(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.turn(), self.at).inverse()
    }

    /// From the camera's space to the screen: reversed-Z, depth 1 at `NEAR_FT` and 0 at infinity.
    pub fn projection(&self) -> Mat4 {
        Mat4::perspective_infinite_reverse_rh(self.fov.to_radians(), self.aspect, NEAR_FT)
    }

    /// From the world to the screen.
    pub fn view_projection(&self) -> Mat4 {
        self.projection() * self.view()
    }

    /// Where point `p` in the world shows on the screen, each of x and y -1 to 1 left to right and
    /// bottom to top, or None for a point behind the camera.
    pub fn to_screen(&self, p: Vec3) -> Option<glam::Vec2> {
        let clip = self.view_projection() * p.extend(1.0);
        (clip.w > 1e-4).then(|| glam::Vec2::new(clip.x / clip.w, clip.y / clip.w))
    }

    /// The way through the point (`x`, `y`) on the screen, each -1 to 1 left to right and bottom
    /// to top, from the camera: a unit vector.
    pub fn ray(&self, x: f32, y: f32) -> Vec3 {
        let near = self.view_projection().inverse() * Vec4::new(x, y, 1.0, 1.0);
        (near.truncate() / near.w - self.at).normalize()
    }

    /// From the screen back to a direction in the world, for things infinitely far off like the
    /// sky: the camera's turn only, with no move.
    pub fn sky_from_clip(&self) -> Mat4 {
        (self.projection() * Mat4::from_quat(self.turn().inverse())).inverse()
    }
}
