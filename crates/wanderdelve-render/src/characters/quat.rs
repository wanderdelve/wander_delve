//! Three.js's vector and quaternion math, as the old client's characters use it: each worked
//! out as three.js works it out, so poses match the old client's to the last digit.

use super::math::{V3, cross, dot, mul};

/// A turn, as x, y, z and w.
pub(super) type Quat = [f64; 4];

/// No turn.
pub(super) const IDENTITY: Quat = [0.0, 0.0, 0.0, 1.0];

/// `v`'s length, as Vector3.length works it out.
pub(super) fn length(v: V3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// `v` made a unit long, as Vector3.normalize does it.
pub(super) fn unit(v: V3) -> V3 {
    let l = length(v);
    mul(v, 1.0 / if l == 0.0 { 1.0 } else { l })
}

/// `a + b * k`, as Vector3.addScaledVector does it.
pub(super) fn add_scaled(a: V3, b: V3, k: f64) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

/// `v` turned by `q`, as Vector3.applyQuaternion does it.
pub(super) fn rotate(v: V3, q: Quat) -> V3 {
    let [qx, qy, qz, qw] = q;
    let tx = 2.0 * (qy * v[2] - qz * v[1]);
    let ty = 2.0 * (qz * v[0] - qx * v[2]);
    let tz = 2.0 * (qx * v[1] - qy * v[0]);
    [
        v[0] + qw * tx + qy * tz - qz * ty,
        v[1] + qw * ty + qz * tx - qx * tz,
        v[2] + qw * tz + qx * ty - qy * tx,
    ]
}

/// `a` then `b`, as Quaternion.multiplyQuaternions does it.
pub(super) fn qmul(a: Quat, b: Quat) -> Quat {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        ax * bw + aw * bx + ay * bz - az * by,
        ay * bw + aw * by + az * bx - ax * bz,
        az * bw + aw * bz + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The turn undone, as Quaternion.invert does it.
pub(super) fn invert(q: Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}

/// `q` made a unit long, as Quaternion.normalize does it.
pub(super) fn qnormalize(q: Quat) -> Quat {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l == 0.0 {
        IDENTITY
    } else {
        let l = 1.0 / l;
        q.map(|v| v * l)
    }
}

/// A turn of `angle` about `axis`, as Quaternion.setFromAxisAngle makes it.
pub(super) fn axis_angle(axis: V3, angle: f64) -> Quat {
    let s = (angle / 2.0).sin();
    [axis[0] * s, axis[1] * s, axis[2] * s, (angle / 2.0).cos()]
}

/// The turn from unit vector `from` to unit vector `to`, as Quaternion.setFromUnitVectors makes
/// it.
pub(super) fn unit_vectors(from: V3, to: V3) -> Quat {
    let r = dot(from, to) + 1.0;
    let q = if r < 1e-8 {
        if from[0].abs() > from[2].abs() {
            [-from[1], from[0], 0.0, 0.0]
        } else {
            [0.0, -from[2], from[1], 0.0]
        }
    } else {
        [
            from[1] * to[2] - from[2] * to[1],
            from[2] * to[0] - from[0] * to[2],
            from[0] * to[1] - from[1] * to[0],
            r,
        ]
    };
    qnormalize(q)
}

/// The turn taking the axes to `x`, `y` and `z`, as Quaternion.setFromRotationMatrix makes it
/// from Matrix4.makeBasis.
pub(super) fn basis(x: V3, y: V3, z: V3) -> Quat {
    let (m11, m12, m13) = (x[0], y[0], z[0]);
    let (m21, m22, m23) = (x[1], y[1], z[1]);
    let (m31, m32, m33) = (x[2], y[2], z[2]);
    let trace = m11 + m22 + m33;
    if trace > 0.0 {
        let s = 0.5 / (trace + 1.0).sqrt();
        [(m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s]
    } else if m11 > m22 && m11 > m33 {
        let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
        [0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s]
    } else if m22 > m33 {
        let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
        [(m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s]
    } else {
        let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
        [(m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s]
    }
}

/// A turn whose +y points along `dir` and +z toward `front`.
pub(super) fn frame(dir: V3, front: V3) -> Quat {
    let y = unit(dir);
    let z = unit(add_scaled(front, y, -dot(front, y)));
    let x = cross(y, z);
    basis(x, y, z)
}

/// Spherical interpolation from `a` to `b` by `t`, as three.js's Quaternion.slerp does it.
pub(super) fn slerp(a: Quat, b: Quat, t: f64) -> Quat {
    if a == b {
        return a;
    }
    let mut b = b;
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        b = b.map(|v| -v);
        dot = -dot;
    }
    let (mut s, mut t) = (1.0 - t, t);
    if dot < 0.9995 {
        let theta = dot.acos();
        let sin = theta.sin();
        s = (s * theta).sin() / sin;
        t = (t * theta).sin() / sin;
        [0, 1, 2, 3].map(|k| a[k] * s + b[k] * t)
    } else {
        let q = [0, 1, 2, 3].map(|k| a[k] * s + b[k] * t);
        let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        if length == 0.0 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            q.map(|v| v / length)
        }
    }
}

/// A turn by Euler angles about x, then y, then z, as three.js's Quaternion.setFromEuler makes it.
pub(super) fn euler_xyz([x, y, z]: [f64; 3]) -> Quat {
    let (c1, c2, c3) = ((x / 2.0).cos(), (y / 2.0).cos(), (z / 2.0).cos());
    let (s1, s2, s3) = ((x / 2.0).sin(), (y / 2.0).sin(), (z / 2.0).sin());
    [
        s1 * c2 * c3 + c1 * s2 * s3,
        c1 * s2 * c3 - s1 * c2 * s3,
        c1 * c2 * s3 + s1 * s2 * c3,
        c1 * c2 * c3 - s1 * s2 * s3,
    ]
}
