//! Your fishing line: a bobber where the server says it landed, and the line out to it from your
//! hand, as the old client's `play/fishingBobber.js` has it. It bobs while you wait, and dips and
//! makes ripples while something's biting. A right-click on it reels it in (clickables.rs).

use glam::{Mat4, Quat, Vec3};
use wanderdelve_render::shapes::{Geometry, Shape, ShapeLook};

/// How tall it stands over the water, in feet: bigger than life, so you can spot it.
pub const BOBBER_FT: f64 = 1.4;
/// How far it rises and falls as it waits, and how far a bite pulls it under, in feet, and how
/// long each takes, in seconds.
const BOB_FT: f64 = 0.08;
const BOB_S: f64 = 1.6;
const DIP_FT: f64 = 0.35;
const DIP_S: f64 = 0.35;
/// How wide a ripple grows, in feet, and how long it takes, in seconds.
const RIPPLE_FT: f32 = 3.0;
const RIPPLE_S: f64 = 0.9;
/// How high over your feet the line leaves your hand, and how thick it is.
const HAND_FT: f32 = 4.5;
const LINE_FT: f32 = 0.012;
const RED: [f32; 3] = [0.82, 0.23, 0.16];
const WHITE: [f32; 3] = [0.95, 0.94, 0.9];

/// The bobber at `at`, something `bite`ing or not, at `now` seconds, with the line from you, whose
/// feet are at `you`.
pub fn shapes(at: [f64; 3], bite: bool, you: [f64; 3], now: f64) -> Vec<Shape> {
    let rise = if bite {
        -DIP_FT * (now * std::f64::consts::PI / DIP_S).sin().abs()
    } else {
        BOB_FT * (now * std::f64::consts::TAU / BOB_S).sin()
    };
    let water = glam::DVec3::from(at).as_vec3();
    let float = water + Vec3::Y * rise as f32;
    let r = BOBBER_FT as f32 * 0.3;
    let top = float + Vec3::Y * r * 3.0;
    let hand = glam::DVec3::from(you).as_vec3() + Vec3::Y * HAND_FT;
    let mut out = vec![
        // The float, and the stem on it.
        plain(
            Geometry::Sphere,
            Mat4::from_translation(float + Vec3::Y * r * 0.4) * Mat4::from_scale(Vec3::splat(r)),
            RED,
            1.0,
        ),
        rod(float + Vec3::Y * r * 1.3, top, r * 0.22, WHITE, 1.0),
        rod(hand, top, LINE_FT, WHITE, 0.45),
    ];
    if bite {
        let t = (now / RIPPLE_S).fract() as f32;
        let wide = 0.5 + (RIPPLE_FT - 0.5) * t;
        out.push(plain(
            Geometry::Ring { inner: 0.8 },
            Mat4::from_translation(water + Vec3::Y * 0.05) * Mat4::from_scale(Vec3::new(wide, 1.0, wide)),
            [1.0; 3],
            0.9 * (1.0 - t),
        ));
    }
    out
}

/// A round rod `thick` feet through to its middle, from `from` to `to`.
fn rod(from: Vec3, to: Vec3, thick: f32, color: [f32; 3], opacity: f32) -> Shape {
    let along = to - from;
    let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
    let scale = Vec3::new(thick, along.length(), thick);
    let model = Mat4::from_scale_rotation_translation(scale, turn, from);
    plain(Geometry::Cylinder, model, color, opacity)
}

/// A shape all one colour, covering what's behind it as far as it's opaque.
fn plain(geometry: Geometry, model: Mat4, [r, g, b]: [f32; 3], opacity: f32) -> Shape {
    Shape {
        geometry,
        look: ShapeLook {
            model: model.to_cols_array_2d(),
            color: [r, g, b, opacity],
            hot: [r, g, b, 1.0],
            repeat_scroll: [1.0, 1.0, 0.0, 0.0],
            play: [0.0; 4],
            misc: [0.0, 0.0, 1.0, 0.0],
        },
    }
}
