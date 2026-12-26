//! The scaled folk's bodies on a person's skeleton: lizardfolk, kobolds and drakels, whose heads
//! toon.rs runs out into a reptile's snout. Their hands are bare, three long clawed fingers and a
//! clawed thumb each. They go barefoot on a reptile's legs: heavy thighs, slim shins and feet of
//! three long clawed toes splayed on the ground, a dewclaw behind. Their scales are the shader's
//! reticulated marks, their tails toon/extras.rs.

use glam::Vec3;

use super::super::look::Look;
use super::{BODY, Build, Colors, FEET, Joints, LEGS, Shape, bone, cone, one, shade, two};

const FWD: Vec3 = Vec3::Z;

/// Whether a look is one of the scaled folk with a reptile's head.
pub(super) fn is_scaled(look: &Look) -> bool {
    ["reptile", "dragon", "snub"].contains(&look.muzzle.as_str())
}

/// What a scaled body puts on a person's: clawed hands.
pub(super) fn dress(b: &mut Build, shape: &Shape, look: &Look, j: &Joints, c: &Colors) {
    if !is_scaled(look) {
        return;
    }
    let hr = shape.hand;
    let claw = shade(c.horn, 0.45);
    for s in [1.0f32, -1.0] {
        let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
        let hand = bone(if s > 0.0 { "hand_l" } else { "hand_r" });
        let dir = m(j.fore);
        let flat = FWD.cross(dir).normalize();
        let wrist = m(j.wrist);
        // Three long fingers, each curling a little at its claw.
        for k in [-1.0f32, 0.0, 1.0] {
            let base = wrist + dir * (hr * 0.85) + flat * (k * hr * 0.24);
            let end = base + (dir + flat * (k * 0.25)).normalize() * (hr * 0.55);
            cone(b, base, end, hr * 0.13, hr * 0.09, c.skin, hand);
            cone(
                b,
                end,
                end + (dir + FWD * 0.6).normalize() * (hr * 0.32),
                hr * 0.08,
                hr * 0.01,
                claw,
                hand,
            );
        }
        // The thumb, out from the side of the palm toward the front.
        let base = wrist + dir * (hr * 0.45) + FWD * (hr * 0.22);
        let end = base + (dir + FWD * 0.9).normalize() * (hr * 0.4);
        cone(b, base, end, hr * 0.12, hr * 0.08, c.skin, hand);
        cone(
            b,
            end,
            end + (dir + FWD).normalize() * (hr * 0.25),
            hr * 0.07,
            hr * 0.01,
            claw,
            hand,
        );
    }
}

/// A reptile's bare leg on side `side`: a heavy thigh, a shin tapering to a slim ankle, and its
/// clawed foot.
pub(super) fn leg(b: &mut Build, shape: &Shape, j: &Joints, c: &Colors, side: &str) {
    let up = Vec3::Y;
    let s = if side == "l" { 1.0 } else { -1.0 };
    let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
    let n = |p: &str| bone(&format!("{p}_{side}"));
    let [_, _, th, sh] = shape.limbs;
    let (hip, kne, ank) = (m(j.hip), m(j.knee), m(j.ankle));
    let (jt, jc) = (n("thigh"), n("calf"));
    let skin = c.skin;
    b.region = LEGS;
    b.tube(
        hip + up * 0.1,
        kne,
        Vec3::X,
        8,
        &[0.0, 0.2, 0.5, 0.8, 1.0],
        move |f| {
            let r = th * (1.3 - 0.45 * f);
            (r, r)
        },
        move |_| skin,
        move |f| if f > 0.85 { two(jt, jc, 0.5) } else { one(jt) },
        true,
    );
    b.tube(
        kne,
        ank,
        Vec3::X,
        8,
        &[0.0, 0.15, 0.5, 1.0],
        move |f| {
            let r = sh * (1.05 - 0.4 * f);
            (r, r)
        },
        move |_| skin,
        move |f| if f < 0.1 { two(jt, jc, 0.5) } else { one(jc) },
        true,
    );
    foot(b, shape, j, c, side);
    b.region = BODY;
}

/// A reptile's foot on side `side`: from the ankle down to a pad on the ground, three long toes
/// splayed forward from it, each ending in a dark claw, and a dewclaw up the back of the ankle.
pub(super) fn foot(b: &mut Build, shape: &Shape, j: &Joints, c: &Colors, side: &str) {
    let up = Vec3::Y;
    let s = if side == "l" { 1.0 } else { -1.0 };
    let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
    let n = |p: &str| bone(&format!("{p}_{side}"));
    let (ank, ball) = (m(j.ankle), m(j.ball));
    let (jf, jb) = (n("foot"), n("ball"));
    let sh = shape.limbs[3];
    let fl = shape.foot;
    let skin = c.skin;
    let claw = shade(c.horn, 0.45);
    b.region = FEET;
    let ahead = Vec3::new(ball.x - ank.x, 0.0, ball.z - ank.z).normalize_or(FWD);
    let across = up.cross(ahead).normalize();
    let pad = Vec3::new(ank.x, 0.1, ank.z) + ahead * (fl * 0.3);
    b.tube(
        ank,
        pad,
        Vec3::X,
        8,
        &[0.0, 1.0],
        move |f| {
            let r = sh * (0.62 - 0.05 * f);
            (r, r)
        },
        move |_| skin,
        move |f| if f < 0.5 { one(jf) } else { one(jb) },
        true,
    );
    b.ball(pad, Vec3::new(sh * 0.75, 0.1, sh * 0.8), 0.0, skin, jb, 8);
    for k in [-1.0f32, 0.0, 1.0] {
        let way = (ahead + across * (k * 0.42)).normalize();
        let len = fl * if k == 0.0 { 0.6 } else { 0.48 };
        let end = pad + way * len - up * 0.04;
        cone(b, pad, end, sh * 0.32, sh * 0.2, skin, jb);
        cone(
            b,
            end,
            end + way * (fl * 0.16) - up * 0.04,
            sh * 0.16,
            sh * 0.02,
            claw,
            jb,
        );
    }
    // The dewclaw, up the back of the ankle.
    let dew = Vec3::new(ank.x, 0.3, ank.z) - ahead * (sh * 0.5);
    cone(
        b,
        dew,
        dew - ahead * (fl * 0.18) - up * 0.12,
        sh * 0.15,
        sh * 0.02,
        claw,
        jf,
    );
    b.region = BODY;
}
