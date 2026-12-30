//! The rules a look is put together from a model by: where its sliders are, which eyes it has
//! and which body type it's built on.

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
/// How much bigger a young head is than a grown one.
pub const YOUNG_HEAD: f32 = 2.0;
/// How much smaller a creature's head is than a person's of the same look.
pub const CREATURE_HEAD: f32 = 0.84;

/// Where a look's head slider would have to be to give its head's size on a person's model, past
/// its ends where it's a creature's, whose head is smaller, or a young one's.
pub fn head_slider(look: &Look) -> f64 {
    let v = look.head.clamp(0.0, 1.0);
    let creature = if is_person(look) { 1.0 } else { CREATURE_HEAD };
    let size = slide(v, HEAD_SIZES.0, HEAD_SIZES.1) * creature;
    // The slider moves a head by a share of a plain head's size, so a young one, bigger, needs
    // pulling as much further.
    let grown = if look.young { YOUNG_HEAD } else { 1.0 };
    let d = (size - 1.0) * grown;
    if d < 0.0 {
        f64::from(0.5 + d / (1.0 - HEAD_SIZES.0) * 0.5)
    } else {
        f64::from(0.5 + d / (HEAD_SIZES.1 - 1.0) * 0.5)
    }
}

/// The body type a look's built on: its own, but a creature with a bust, from before body types,
/// is a woman.
pub fn body_type_of(look: &Look) -> &str {
    if !is_person(look) && look.bust > 0.0 {
        "female"
    } else {
        &look.body_type
    }
}

/// How a look's eyes are drawn: its own style, or where it leaves them plain on a creature, a
/// glare, so a creature doesn't read cute.
pub fn eye_style_of(look: &Look) -> &str {
    match look.eye_style.as_str() {
        "ring" | "" if !is_person(look) => "glare",
        "" => "ring",
        style => style,
    }
}

/// Whether a look is a person's, built here, rather than a creature's.
pub fn is_person(look: &Look) -> bool {
    let body = look.body.strip_prefix("core:").unwrap_or(&look.body);
    body.is_empty() || body == "humanoid"
}
