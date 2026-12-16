//! What the editor's on-screen tools need of the 3D view, so they work the same in any view and
//! in tests.

use super::pick::FARTHEST_FT;
use glam::Vec3;
use wanderdelve_render::camera::Camera;

/// Where places show on the screen, the ground there, and how many feet a point covers.
pub trait View {
    /// Where x, z at height `y` shows on the screen, points; None behind the camera.
    fn screen(&self, at: [f64; 2], y: f64) -> Option<[f32; 2]>;
    /// The ground's height there, before any stroke being made, feet.
    fn ground(&self, at: [f64; 2]) -> f64;
    /// How many feet one point of the screen covers at x, z at height `y`.
    fn feet_per_point(&self, at: [f64; 2], y: f64) -> f64;
    /// Where the way through `at` on the screen meets the level at height `y`, x and z in feet,
    /// or None where it doesn't, or the view can't say.
    fn on_level(&self, _at: [f32; 2], _y: f64) -> Option<[f64; 2]> {
        None
    }
}

/// How far apart two places on the screen are, points.
pub fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far along the segment from `a` to `b` on the screen is nearest `p`, 0 to 1, and how far `p`
/// is from there, points.
pub fn along_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (t, distance(p, [a[0] + dx * t, a[1] + dy * t]))
}

/// How far `p` is from the segment from `a` to `b` on the screen, points.
pub fn to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    along_segment(p, a, b).1
}

/// What `camera` sees, shown in `rect` of the screen.
#[derive(Clone, Copy)]
pub struct Shown<'a> {
    pub camera: &'a Camera,
    pub rect: egui::Rect,
}

impl Shown<'_> {
    /// The way from the camera through `p` on the screen, a unit vector.
    pub fn ray(&self, p: egui::Pos2) -> Vec3 {
        let x = (p.x - self.rect.left()) / self.rect.width() * 2.0 - 1.0;
        let y = 1.0 - (p.y - self.rect.top()) / self.rect.height() * 2.0;
        self.camera.ray(x, y)
    }
}

/// The view over level ground at 0 ft.
impl View for Shown<'_> {
    fn screen(&self, at: [f64; 2], y: f64) -> Option<[f32; 2]> {
        let p = self
            .camera
            .to_screen(Vec3::new(at[0] as f32, y as f32, at[1] as f32))?;
        Some([
            self.rect.left() + (p.x + 1.0) / 2.0 * self.rect.width(),
            self.rect.top() + (1.0 - p.y) / 2.0 * self.rect.height(),
        ])
    }

    fn ground(&self, _at: [f64; 2]) -> f64 {
        0.0
    }

    fn feet_per_point(&self, at: [f64; 2], y: f64) -> f64 {
        let far = Vec3::new(at[0] as f32, y as f32, at[1] as f32).distance(self.camera.at);
        let half = (self.camera.fov / 2.0).to_radians().tan();
        f64::from(far * half * 2.0 / self.rect.height().max(1.0))
    }

    fn on_level(&self, at: [f32; 2], y: f64) -> Option<[f64; 2]> {
        let way = self.ray(egui::pos2(at[0], at[1]));
        let t = (y as f32 - self.camera.at.y) / way.y;
        (t > 0.0 && t < FARTHEST_FT).then(|| {
            let at = self.camera.at + way * t;
            [f64::from(at.x), f64::from(at.z)]
        })
    }
}
