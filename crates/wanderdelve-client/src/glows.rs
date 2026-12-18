//! Discs of light facing the camera, soft at the rim, as the motes rising off things are.

use std::sync::{Arc, LazyLock};

use glam::{Mat4, Vec3, Vec4};
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::{Geometry, Mesh, Shape, ShapeLook, disc};

static DISC: LazyLock<Arc<Mesh>> = LazyLock::new(|| {
    let flat = |_: f32, _: f32| None;
    Arc::new(disc(1.0, 0.0, 0.0, std::f32::consts::TAU, Vec3::ZERO, 0.0, &flat))
});

/// A disc of light `across` feet wide at `at`, facing `camera`, soft at its rim.
pub fn facing_disc(at: Vec3, across: f32, color: [f32; 3], opacity: f32, camera: &Camera) -> Shape {
    let back = (camera.at - at).normalize_or(Vec3::Y);
    let right = Vec3::Y.cross(back).normalize_or(Vec3::X);
    let up = back.cross(right);
    let half = across / 2.0;
    let model = Mat4::from_cols(
        (right * half).extend(0.0),
        back.extend(0.0),
        (-up * half).extend(0.0),
        Vec4::from((at, 1.0)),
    );
    let [r, g, b] = color;
    Shape {
        geometry: Geometry::Mesh(DISC.clone()),
        look: ShapeLook {
            model: model.to_cols_array_2d(),
            color: [r, g, b, opacity],
            // It only adds light.
            hot: [r, g, b, 0.0],
            repeat_scroll: [1.0, 1.0, 0.0, 0.0],
            // Its mesh runs from 0.5 at its middle to 1 at its rim, so only the rim fades.
            play: [0.0, 0.5, 0.0, 0.0],
            misc: [0.0, 0.0, 1.0, 0.0],
        },
    }
}
