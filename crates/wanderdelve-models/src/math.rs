//! Small vector helpers and the number rules the old client's JavaScript follows where they
//! change what it builds: its rounding, its 32-bit integer hash, its `Math.hypot` and its
//! `toFixed`.

/// A point or direction, in feet.
pub type V3 = [f64; 3];

/// `a + b`.
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `a - b`.
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `a` times `k`.
pub fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// The dot product.
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The cross product.
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `a` made a unit long, as `mul(a, 1 / Math.hypot(...a))`.
pub fn norm(a: V3) -> V3 {
    mul(a, 1.0 / hypot(&a))
}

/// `a` to `b`, `t` of the way.
pub fn lerp(a: V3, b: V3, t: f64) -> V3 {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// The middle of a triangle, as `mul(add(add(a, b), c), 1 / 3)`.
pub fn middle(c: &[V3; 3]) -> V3 {
    mul(add(add(c[0], c[1]), c[2]), 1.0 / 3.0)
}

/// `Math.hypot` as V8 works it out: scaled by the largest value, summed with Kahan's
/// compensation.
pub fn hypot(values: &[f64]) -> f64 {
    let mut max = 0.0f64;
    let mut nan = false;
    for v in values {
        let a = v.abs();
        if a.is_nan() {
            nan = true;
        } else if a > max {
            max = a;
        }
    }
    if max == f64::INFINITY {
        return f64::INFINITY;
    }
    if nan {
        return f64::NAN;
    }
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0f64, 0.0f64);
    for v in values {
        let n = v.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// `Math.round`: the nearest whole number, halves rounding up.
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// A number as a 32-bit integer, as JavaScript's bit operators take it: wrapped round, and 0
/// for what isn't a finite number.
pub fn to_int32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc();
    let m = t.rem_euclid(4294967296.0);
    m as u32 as i32
}

/// `Number(x.toFixed(3))`: `x` to the nearest thousandth. Both round the exact value; only a
/// value exactly halfway, which tones never are, could round the other way.
pub fn to_fixed3(x: f64) -> f64 {
    format!("{x:.3}").parse().unwrap_or(x)
}

/// A number from 0 to 1 for a point and a seed, the same for the same point, so corners shared
/// by faces move and color alike.
pub fn hash_at(point: &[f64], seed: i64) -> f64 {
    let mut h = to_int32(seed as f64);
    for &v in point {
        h = (h ^ to_int32(js_round(v * 500.0))).wrapping_mul(0x27d4eb2d);
        h ^= ((h as u32) >> 15) as i32;
    }
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(0x85ebca6bu32 as i32);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4294967296.0
}

/// A `#rrggbb` color as numbers from 0 to 1.
pub fn hex(h: &str) -> V3 {
    let part = |i: usize| {
        h.get(i..i + 2)
            .and_then(|p| u8::from_str_radix(p, 16).ok())
            .map_or(f64::NAN, |v| v as f64 / 255.0)
    };
    [part(1), part(3), part(5)]
}

/// Whether a string is a `#rrggbb` color, in either case.
pub fn is_hex(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// `Math.max`: the largest, or not a number where any isn't.
pub fn js_max(values: &[f64]) -> f64 {
    let mut out = f64::NEG_INFINITY;
    for &v in values {
        if v.is_nan() {
            return f64::NAN;
        }
        if v > out {
            out = v;
        }
    }
    out
}

/// `Math.min(a, b)`: the smaller, or not a number where either isn't.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}
