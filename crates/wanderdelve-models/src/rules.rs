//! The rules a look is put together from a model by: where its sliders are, how big its head is
//! and which eyes it has.

use super::look::Look;

/// The heights a person's model reaches at either end of its `height` slider, in feet.
pub const HEIGHTS: [f64; 2] = [2.5, 7.5];

/// A look's setting of slider `name`, one of SLIDERS or a person's `height`, 0 to 1.
pub fn slider(look: &Look, name: &str) -> f64 {
    match name {
        "height" => (look.height - HEIGHTS[0]) / (HEIGHTS[1] - HEIGHTS[0]),
        "build" => look.build,
        "limbs" => look.limbs,
        "shoulders" => look.shoulders,
        "waist" => look.waist,
        "hips" => look.hips,
        "jaw" => look.jaw,
        "arms" => look.arms,
        "legs" => look.legs,
        "head" => look.head,
        "faceLength" => look.face_length,
        "chin" => look.chin,
        "eyeSize" => look.eye_size,
        "feet" => look.feet,
        "hornThickness" => look.horn_thickness,
        "snout" => look.snout,
        "brow" => look.brow,
        "bust" => look.bust,
        "rear" => look.rear,
        "muscle" => look.muscle,
        "fat" => look.fat,
        "young" => f64::from(u8::from(look.young)),
        _ => 0.5,
    }
}

/// How much a slider at `v`, 0 to 1, scales a measure: `low` times at 0, unchanged at 0.5 and
/// `high` times at 1.
pub fn slide(v: f64, low: f32, high: f32) -> f32 {
    let v = v.clamp(0.0, 1.0) as f32;
    if v < 0.5 {
        1.0 - (1.0 - low) * (0.5 - v) * 2.0
    } else {
        1.0 + (high - 1.0) * (v - 0.5) * 2.0
    }
}

/// How much smaller a head the head slider gives at its low end, and how much bigger at its high.
pub const HEAD_SIZES: (f32, f32) = (0.88, 1.12);
/// How much bigger a young head is than a grown one at the plain head slider.
pub const YOUNG_HEAD: f32 = 2.0;

/// How many times a plain head a look's head is: its head slider moves it from `HEAD_SIZES`' low
/// at 0 to their high at 1, and on past either end, and a young head is a plain head bigger. Each
/// adds to the rest, as a model's sliders do.
pub fn head_size(look: &Look) -> f32 {
    let slid = 1.0 + (HEAD_SIZES.1 - HEAD_SIZES.0) * (look.head as f32 - 0.5);
    if look.young { slid + YOUNG_HEAD - 1.0 } else { slid }
}

/// How a look's eyes are drawn: its own style, ringed where it leaves them plain.
pub fn eye_style_of(look: &Look) -> &str {
    match look.eye_style.as_str() {
        "" => "ring",
        style => style,
    }
}

/// Whether a look is a person's, built here, rather than a creature's.
pub fn is_person(look: &Look) -> bool {
    let body = look.body.strip_prefix("core:").unwrap_or(&look.body);
    body.is_empty() || body == "humanoid"
}
