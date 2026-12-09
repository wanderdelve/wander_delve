//! Small geometry the ground's parts share.

pub type Vec3 = [f64; 3];

pub fn add3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn dot3(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Turns a point by [yaw, pitch, roll] degrees: roll, then pitch, then yaw
/// (client/src/world/builtObjects.js turnPoint).
pub fn turn_point(p: Vec3, turn: Vec3) -> Vec3 {
    let (sz, cz) = turn[2].to_radians().sin_cos();
    let (sx, cx) = turn[1].to_radians().sin_cos();
    let (sy, cy) = turn[0].to_radians().sin_cos();
    let (x, y, z) = (p[0], p[1], p[2]);
    let (x, y) = (x * cz - y * sz, x * sz + y * cz);
    let (y, z) = (y * cx - z * sx, y * sx + z * cx);
    let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
    [x, y, z]
}

/// Whether [x, z] is inside a polygon, by crossings.
pub fn in_polygon(polygon: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut into = false;
    let n = polygon.len();
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < a[0] + (point[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            into = !into;
        }
    }
    into
}

/// How far along the line from p in direction d (using their [0] and [2]) it crosses the edge a
/// to b, if it does.
pub fn crossing(p: Vec3, d: Vec3, a: [f64; 2], b: [f64; 2]) -> Option<f64> {
    let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
    let cross = d[0] * ez - d[2] * ex;
    if cross.abs() < 1e-12 {
        return None;
    }
    let (fx, fz) = (a[0] - p[0], a[1] - p[2]);
    let t = (fx * ez - fz * ex) / cross;
    let s = (fx * d[2] - fz * d[0]) / cross;
    (-1e-9..=1.0 + 1e-9).contains(&s).then_some(t)
}

/// The vector at length 1, or itself where it's 0.
pub fn unit3(a: Vec3) -> Vec3 {
    let mut l = dot3(a, a).sqrt();
    if l == 0.0 {
        l = 1.0;
    }
    [a[0] / l, a[1] / l, a[2] / l]
}
