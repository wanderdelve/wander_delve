//! The views the tools' tests look through.

use super::view::View;

/// Looking straight down: a foot a point, x across and z down the screen.
pub struct Down;

impl View for Down {
    fn screen(&self, at: [f64; 2], _y: f64) -> Option<[f32; 2]> {
        Some([at[0] as f32, at[1] as f32])
    }
    fn ground(&self, _at: [f64; 2]) -> f64 {
        0.0
    }
    fn feet_per_point(&self, _at: [f64; 2], _y: f64) -> f64 {
        1.0
    }
}

/// Looking straight down, 10 ft to a point, on flat ground at 10 ft.
pub struct Flat;

impl View for Flat {
    fn screen(&self, at: [f64; 2], _y: f64) -> Option<[f32; 2]> {
        Some([(at[0] / 10.0) as f32, (at[1] / 10.0) as f32])
    }
    fn ground(&self, _at: [f64; 2]) -> f64 {
        10.0
    }
    fn feet_per_point(&self, _at: [f64; 2], _y: f64) -> f64 {
        10.0
    }
}
