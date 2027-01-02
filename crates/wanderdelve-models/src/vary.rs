//! Each unit's own shade of its body's eyes and skin. A coloration's `range` names, for any of its
//! colors, the two ends a unit's shade is picked between: `{"eyes": ["#ff2a3a", "#c040ff"]}`.
//! One color, or none given for its eyes or skin, is a shade picked close round it, and the same
//! color twice keeps it as it is. Each corner painted a shade of the color takes the same shade of
//! the unit's.

use serde_json::Value;

use super::bodies::Bodies;
use super::body::BodyMesh;
use super::look::Look;
use super::math::{V3, hex, is_hex};

/// The colors that vary round their own when a coloration's range doesn't name them.
const ALWAYS: [&str; 2] = ["skin", "eyes"];

/// How far a shade picked round one color turns its hue, either way, as a share of a full turn.
const HUE: f64 = 0.03;
/// And how much lighter or darker it goes, as a share.
const VALUE: f64 = 0.12;

/// `mesh`, built for `look`, in unit `seed`'s shades of its coloration's colors. Seed 0 leaves it as
/// the look has it.
pub fn vary(mesh: &mut BodyMesh, look: &Look, bodies: &Bodies, seed: u32) {
    if seed == 0 {
        return;
    }
    let Some(body) = bodies.get(&look.body) else {
        return;
    };
    let Some(coloration) = body
        .colorations
        .iter()
        .find(|c| {
            c["name"]
                .as_str()
                .is_some_and(|n| Some(n) == look.coloration.as_deref())
        })
        .or(body.default_coloration())
    else {
        return;
    };
    let colors = coloration["colors"].as_object();
    let ranges = coloration["range"].as_object();
    let mut names: Vec<&str> = ranges
        .map(|r| r.keys().map(String::as_str).collect())
        .unwrap_or_default();
    for name in ALWAYS {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let mut random = randoms(seed);
    for name in names {
        // Each color's randoms are drawn whether it's on the body or not, so a range added to one
        // leaves the others' shades as they were.
        let (a, b, c) = (random(), random(), random());
        let Some(base) = colors
            .and_then(|c| c.get(name))
            .and_then(Value::as_str)
            .filter(|h| is_hex(h))
        else {
            continue;
        };
        let ends: Vec<V3> = ranges
            .and_then(|r| r.get(name))
            .and_then(Value::as_array)
            .map(|e| {
                e.iter()
                    .filter_map(Value::as_str)
                    .filter(|h| is_hex(h))
                    .map(hex)
                    .collect()
            })
            .unwrap_or_default();
        let shade = match ends.as_slice() {
            [from, to, ..] => [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * a),
            [one] => near(*one, b, c),
            [] => near(hex(base), b, c),
        };
        recolor(mesh, hex(base), shade);
    }
}

/// A shade near `color`: its hue turned and its value moved by up to HUE and VALUE, by `a` and `b`
/// from 0 to 1.
fn near(color: V3, a: f64, b: f64) -> V3 {
    let [h, s, v] = to_hsv(color);
    from_hsv([
        (h + (a * 2.0 - 1.0) * HUE).rem_euclid(1.0),
        s,
        (v * (1.0 + (b * 2.0 - 1.0) * VALUE)).min(1.0),
    ])
}

/// Each corner of `mesh` painted a shade of `from` (it times one number, a little either way) in the
/// same shade of `to`.
fn recolor(mesh: &mut BodyMesh, from: V3, to: V3) {
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let whole = dot(from, from);
    if whole < 1e-6 {
        return;
    }
    for c in mesh.colors.chunks_mut(3) {
        let was = [c[0], c[1], c[2]].map(f64::from);
        let k = dot(was, from) / whole;
        let shade_of =
            (0.2..=1.6).contains(&k) && (0..3).all(|i| (was[i] - (from[i] * k).min(1.0)).abs() < 0.006);
        if shade_of {
            for i in 0..3 {
                c[i] = (to[i] * k).clamp(0.0, 1.0) as f32;
            }
        }
    }
}

/// Numbers from 0 to 1, the same for the same seed.
fn randoms(seed: u32) -> impl FnMut() -> f64 {
    let mut s = u64::from(seed).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn to_hsv([r, g, b]: V3) -> V3 {
    let high = r.max(g).max(b);
    let low = r.min(g).min(b);
    let d = high - low;
    let h = if d <= 0.0 {
        0.0
    } else if high == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if high == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if high <= 0.0 { 0.0 } else { d / high };
    [h, s, high]
}

fn from_hsv([h, s, v]: V3) -> V3 {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i64 % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}
