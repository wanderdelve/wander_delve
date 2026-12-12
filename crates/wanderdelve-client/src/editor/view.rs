//! What the editor's on-screen tools need of the 3D view, so they work the same in any view and
//! in tests.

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
