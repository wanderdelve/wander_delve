//! The glow on an object for your quests, which only you see: it pulses, brighter while you're
//! near enough to use it, and keeps a least size on screen so you can spot it from far off.

use std::sync::{Arc, LazyLock};

use glam::{Mat4, Vec3, Vec4};
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::{Geometry, Mesh, Shape, ShapeLook, disc};

use crate::clickables::Standing;

/// How far across one is, at least, in feet, and for its object's height; and the least share of
/// the view's height it's drawn across.
const ACROSS_FT: f32 = 5.0;
const ACROSS_TALL: f32 = 1.3;
const LEAST_SHARE: f32 = 0.028;
/// How opaque it is as it pulses, and how long a pulse takes, in seconds.
const DIM: f64 = 0.2;
const BRIGHT: f64 = 0.42;
const PULSE_S: f64 = 2.4;
/// How much of that shows out of reach.
const FAR: f64 = 0.65;
const COLOR: [f32; 3] = [1.0, 0.882, 0.51];

static DISC: LazyLock<Arc<Mesh>> = LazyLock::new(|| {
    let flat = |_: f32, _: f32| None;
    Arc::new(disc(1.0, 0.0, 0.0, std::f32::consts::TAU, Vec3::ZERO, 0.0, &flat))
});

/// The glows of those of `standing` that have one, seen from `camera` at `now` seconds, you at
/// `you`.
pub fn glows(standing: &[Standing], camera: &Camera, you: [f64; 3], now: f64) -> Vec<Shape> {
    let pulse = 0.5 + 0.5 * (now * std::f64::consts::TAU / PULSE_S).sin();
    let opacity = DIM + (BRIGHT - DIM) * pulse;
    standing
        .iter()
        .filter(|s| s.clickable.glows)
        .map(|s| {
            let opacity = if s.near(you) { opacity } else { opacity * FAR };
            glow(s, camera, opacity as f32)
        })
        .collect()
}

/// A disc facing `camera` just before the object, so the object doesn't hide it, soft at its rim.
fn glow(s: &Standing, camera: &Camera, opacity: f32) -> Shape {
    let middle = glam::DVec3::from(s.middle).as_vec3();
    let back = (camera.at - middle).normalize_or(Vec3::Y);
    let before = (s.height as f32 * 0.6).min(camera.at.distance(middle) * 0.5);
    let at = middle + back * before;
    let view_ft = 2.0 * camera.at.distance(at) * (camera.fov.to_radians() / 2.0).tan();
    let across = ACROSS_FT
        .max(s.height as f32 * ACROSS_TALL)
        .max(view_ft * LEAST_SHARE);
    facing_disc(at, across, COLOR, opacity, camera)
}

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
