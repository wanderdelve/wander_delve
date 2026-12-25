//! The undead on a person's body, so they play the people clips and hold what people hold: a
//! skeleton of bare bones; the drowned, bog-kept and grave-wrapped dressed over a person's body;
//! a spirit's body trailing away below the hips; a hooded wraith with no face; and a body
//! carrying its own head. The look's flesh picks which, `lower` `vortex` trails the body away and
//! `headless` takes the head off and puts it in the left hand.

use glam::Vec3;

use super::super::look::Look;
use super::{
    Armor, BODY, BODY_PART, Build, CHEST, Colors, HEAD, HEAD_PART, Joints, LEATHER, Shape, Skin, Style, bone,
    chain, cone, glow_of, headwear, one, shade, two,
};

/// The flesh of the dead, who wear their clothes torn.
const DEAD: [&str; 8] = [
    "bone", "rotting", "stitched", "drowned", "bog", "wrapped", "shadow", "spirit",
];

/// Whether a look's flesh is the dead's.
pub(super) fn is_dead(look: &Look) -> bool {
    DEAD.contains(&look.flesh.as_str())
}

/// Whether a look has something of the undead's that a person's model hasn't, so it's built
/// rather than put together from the model.
pub fn built_apart(look: &Look) -> bool {
    is_dead(look) || trails(look) || look.headless || look.hands == "claws"
}

/// Whether a look is built as bare bones.
pub(super) fn is_skeleton(look: &Look) -> bool {
    look.flesh == "bone"
}

/// Whether a look trails away below the hips, with no legs.
pub(super) fn trails(look: &Look) -> bool {
    look.lower == "vortex"
}

/// Whether a look wears a hood over a face that isn't there.
pub(super) fn hooded(look: &Look) -> bool {
    look.flesh == "shadow"
}

/// How long a person's bones are against a man's.
fn unit(shape: &Shape) -> f32 {
    shape.thigh / 1.42
}

/// A bone from `a` to `z`, `r` round, swelling at each end, on `skin` at each end.
fn rod(b: &mut Build, a: Vec3, z: Vec3, r: f32, color: [f32; 3], ends: (Skin, Skin)) {
    let dir = (z - a).normalize_or(Vec3::Y);
    let side = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    b.tube(
        a,
        z,
        side,
        6,
        &[0.0, 0.12, 0.5, 0.88, 1.0],
        move |f| {
            let w = r * (1.0 + 0.45 * ((f - 0.5).abs() * 2.0).powi(3));
            (w, w)
        },
        move |_| color,
        move |f| if f < 0.5 { ends.0 } else { ends.1 },
        true,
    );
}

/// A knob of bone round `c`.
fn knob(b: &mut Build, c: Vec3, r: f32, color: [f32; 3], on: u16) {
    b.ball(c, Vec3::splat(r), 0.0, color, on, 8);
}

/// A skeleton: a skull with dark sockets and pinpoint eyes, a spine, an open ribcage, a pelvis,
/// and arms and legs of bare bone with fingers and toes, wearing its helm and a tattered tabard
/// for its chest piece.
pub(super) fn skeleton(b: &mut Build, shape: &Shape, j: &Joints, armor: &Armor, c: &Colors) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let u = unit(shape);
    let white = c.skin;
    let pale = shade(white, 1.08);
    let dark = shade(white, 0.18);
    let (pelvis, s1, s2, s3, neck, head) = (
        bone("pelvis"),
        bone("spine_01"),
        bone("spine_02"),
        bone("spine_03"),
        bone("neck_01"),
        bone("head"),
    );
    b.region = BODY;
    b.part = BODY_PART;
    // The spine, a knob for each vertebra up the back, on the bone nearest it.
    let back = -fwd * (shape.torso[1][1] * 0.45);
    let low = j.pelvis - up * (0.1 * u);
    let top = j.neck;
    for i in 0..=10 {
        let f = i as f32 / 10.0;
        let at = low + (top - low) * f + back * (1.0 - (f - 0.5).abs());
        let on = match at.y {
            y if y < j.spine_01.y => pelvis,
            y if y < j.spine_02.y => s1,
            y if y < j.spine_03.y => s2,
            y if y < j.neck.y => s3,
            _ => neck,
        };
        knob(b, at, (0.075 - 0.02 * f) * u, white, on);
    }
    // The ribs, each a curve from the spine round the side toward the breastbone, sloping down
    // to the front, the lower ones shorter and narrower.
    let chest = shape.torso[2];
    let mid = Vec3::new(0.0, j.spine_03.y, 0.0);
    for i in 0..5 {
        let fi = i as f32;
        let y = 0.18 * u - fi * 0.17 * u;
        let w = chest[0] * (0.82 - 0.03 * fi - 0.012 * fi * fi);
        let d = chest[1] * (0.95 - 0.04 * fi);
        let reach = 0.86 - 0.06 * fi;
        let on = if i < 3 { s3 } else { s2 };
        for s in [1.0f32, -1.0] {
            let points: Vec<Vec3> = (0..7)
                .map(|k| {
                    let a = std::f32::consts::PI * (0.12 + reach * k as f32 / 6.0);
                    mid + up * (y - 0.16 * u * k as f32 / 6.0) + x * (s * w * a.sin()) - fwd * (d * a.cos())
                })
                .collect();
            chain(b, &points, 0.045 * u, 0.04 * u, white, on);
        }
    }
    // The breastbone, and the collarbones out from its top to the shoulders.
    let sternum = mid + fwd * (chest[1] * 0.92) - up * (0.12 * u);
    b.egg(
        sternum,
        Vec3::new(0.08 * u, 0.3 * u, 0.04 * u),
        x,
        up,
        0.3,
        white,
        s3,
        8,
    );
    for s in [1.0f32, -1.0] {
        let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
        let side = if s > 0.0 { "l" } else { "r" };
        let clav = bone(&format!("clavicle_{side}"));
        rod(
            b,
            sternum + up * (0.28 * u),
            m(j.shoulder) + fwd * (0.05 * u),
            0.04 * u,
            white,
            (one(s3), one(clav)),
        );
        // The shoulder blade, flat on the back.
        b.egg(
            m(j.shoulder) * Vec3::new(0.62, 1.0, 1.0) - fwd * (chest[1] * 0.75) - up * (0.22 * u),
            Vec3::new(0.2 * u, 0.26 * u, 0.04 * u),
            x,
            up,
            0.5,
            white,
            s3,
            8,
        );
    }
    // The pelvis: a wing of hip bone each side over a bar across the front, the tail of the
    // spine behind.
    for s in [1.0f32, -1.0] {
        b.egg(
            j.pelvis + x * (s * shape.hip_width * 0.85) + up * (0.12 * u),
            Vec3::new(0.24 * u, 0.2 * u, 0.17 * u),
            (x * s + up * 0.4).normalize(),
            (up - x * (s * 0.4)).normalize(),
            0.3,
            white,
            pelvis,
            10,
        );
    }
    rod(
        b,
        j.pelvis + Vec3::new(shape.hip_width * 0.8, -0.05 * u, 0.14 * u),
        j.pelvis + Vec3::new(-shape.hip_width * 0.8, -0.05 * u, 0.14 * u),
        0.05 * u,
        white,
        (one(pelvis), one(pelvis)),
    );
    // The neck's few bones up to the skull.
    for i in 0..3 {
        let at = j.neck + (j.head - j.neck) * (i as f32 / 2.0) - fwd * (0.04 * u);
        knob(b, at, 0.06 * u, white, if i == 2 { head } else { neck });
    }
    for side in ["l", "r"] {
        arm_bones(b, shape, j, side, white, u);
        leg_bones(b, shape, j, side, white, u);
    }
    // The skull.
    b.part = HEAD_PART;
    let h = shape.head;
    let hc = j.head + up * (h * 0.52);
    skull(b, hc, h, white, pale, dark, glow_of(c.eyes), head);
    b.part = BODY_PART;
    // What it wears: a helm, a tabard hung front and back in place of its chest piece, a belt.
    if let Some(p) = armor.head {
        b.part = p.part;
        b.region = HEAD;
        headwear(b, j, p, hc, h);
        b.part = BODY_PART;
        b.region = BODY;
    }
    if let Some(p) = armor.chest {
        b.part = p.part;
        b.region = CHEST;
        b.styles[p.part as usize] = Style::Tattered;
        let w = chest[0] * 0.62;
        for s in [1.0f32, -1.0] {
            let face = fwd * (s * chest[1] * 1.02);
            let shoulder = Vec3::new(0.0, j.shoulder.y + 0.02 * u, 0.0) + face;
            let waist = Vec3::new(0.0, j.pelvis.y, 0.0) + face * 1.12;
            let hem = Vec3::new(0.0, j.knee.y + 0.55 * shape.thigh, 0.0) + face * 1.05;
            panel(b, shoulder, waist, w, p.main, (one(s3), one(pelvis)));
            panel(b, waist, hem, w * 0.92, p.main, (one(pelvis), one(pelvis)));
        }
        b.ball(
            Vec3::new(0.0, j.pelvis.y + 0.05 * u, 0.0),
            Vec3::new(chest[0] * 0.85, 0.07 * u, chest[1] * 1.15),
            0.0,
            LEATHER,
            pelvis,
            12,
        );
        b.part = BODY_PART;
        b.region = BODY;
    }
}

/// A flat panel of cloth from `top` down to `bottom`, `w` wide each side, square to the front.
fn panel(b: &mut Build, top: Vec3, bottom: Vec3, w: f32, color: [f32; 3], ends: (Skin, Skin)) {
    b.tube(
        top,
        bottom,
        Vec3::X,
        4,
        &[0.0, 0.5, 1.0],
        move |_| (w, 0.02),
        move |_| color,
        move |f| if f < 0.5 { ends.0 } else { ends.1 },
        true,
    );
}

/// A skull round `hc`, `h` the head's height: its cranium, a narrower face below, dark sockets
/// with a pinpoint of `eye` in each, a nose hole, a row of teeth, and a jaw hanging a little
/// open.
#[allow(clippy::too_many_arguments)]
fn skull(
    b: &mut Build,
    hc: Vec3,
    h: f32,
    white: [f32; 3],
    pale: [f32; 3],
    dark: [f32; 3],
    eye: [f32; 3],
    on: u16,
) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    b.ball(
        hc + up * (h * 0.08),
        Vec3::new(h * 0.4, h * 0.4, h * 0.44),
        0.15,
        white,
        on,
        14,
    );
    b.ball(
        hc - up * (h * 0.14) + fwd * (h * 0.1),
        Vec3::new(h * 0.3, h * 0.2, h * 0.3),
        0.25,
        white,
        on,
        10,
    );
    // Cheekbones.
    for s in [1.0f32, -1.0] {
        b.ball(
            hc + Vec3::new(s * h * 0.25, -h * 0.08, h * 0.22),
            Vec3::new(h * 0.1, h * 0.07, h * 0.1),
            0.0,
            white,
            on,
            8,
        );
    }
    for s in [1.0f32, -1.0] {
        let at = hc + Vec3::new(s * h * 0.15, 0.0, h * 0.33);
        b.ball(at, Vec3::new(h * 0.11, h * 0.12, h * 0.08), 0.0, dark, on, 10);
        b.glowing = true;
        b.ball(at + fwd * (h * 0.04), Vec3::splat(h * 0.035), 0.0, eye, on, 6);
        b.glowing = false;
    }
    // The nose hole, a dark point down.
    cone(
        b,
        hc + Vec3::new(0.0, -h * 0.08, h * 0.37),
        hc + Vec3::new(0.0, -h * 0.2, h * 0.36),
        h * 0.05,
        h * 0.03,
        dark,
        on,
    );
    // The upper teeth, along the front of the face.
    let teeth = |b: &mut Build, y: f32, r: f32| {
        for k in 0..6 {
            let a = (k as f32 - 2.5) * 0.24;
            let at = hc + Vec3::new(a.sin() * r, y, a.cos() * r);
            b.ball(at, Vec3::new(h * 0.03, h * 0.045, h * 0.025), 0.0, pale, on, 6);
        }
    };
    teeth(b, -h * 0.28, h * 0.29);
    // The jaw, a U from hinge to hinge round the chin, hanging a little open, its own teeth on it.
    let points: Vec<Vec3> = (0..9)
        .map(|k| {
            let a = std::f32::consts::PI * (k as f32 / 8.0 - 0.5);
            let drop = 0.36 + 0.06 * a.cos();
            hc + x * (a.sin() * h * 0.27) - up * (h * drop) + fwd * (h * (0.02 + 0.28 * a.cos()))
        })
        .collect();
    chain(b, &points, h * 0.06, h * 0.06, white, on);
    teeth(b, -h * 0.37, h * 0.27);
}

/// An arm's bones: the upper arm, the forearm's two side by side, and a hand of bone with its
/// fingers spread.
fn arm_bones(b: &mut Build, shape: &Shape, j: &Joints, side: &str, white: [f32; 3], u: f32) {
    let s = if side == "l" { 1.0 } else { -1.0 };
    let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
    let n = |p: &str| bone(&format!("{p}_{side}"));
    let (ju, jl, jh) = (n("upperarm"), n("lowerarm"), n("hand"));
    let (sho, elb, wri) = (m(j.shoulder), m(j.elbow), m(j.wrist));
    knob(b, sho, 0.11 * u, white, ju);
    rod(b, sho, elb, 0.06 * u, white, (one(ju), two(ju, jl, 0.6)));
    knob(b, elb, 0.085 * u, white, jl);
    let across = Vec3::Z * (0.04 * u);
    for k in [1.0f32, -1.0] {
        rod(
            b,
            elb + across * k,
            wri + across * k * 0.8,
            0.035 * u,
            white,
            (one(jl), one(jl)),
        );
    }
    let dir = (wri - elb).normalize();
    let flat = Vec3::Z.cross(dir).normalize();
    let hr = shape.hand;
    let palm = wri + dir * (hr * 0.3);
    b.egg(
        palm,
        Vec3::new(hr * 0.3, hr * 0.3, hr * 0.12),
        flat,
        dir,
        0.0,
        white,
        jh,
        8,
    );
    for f in 0..4 {
        let spread = (f as f32 - 1.5) * 0.22;
        let way = (dir + flat * spread).normalize();
        let base = palm + dir * (hr * 0.25) + flat * (hr * 0.19 * (f as f32 - 1.5) / 1.5);
        let len = hr * (0.55 - 0.08 * (f as f32 - 1.0).abs());
        let points = [
            base,
            base + way * (len * 0.5),
            base + way * len + Vec3::Z * (len * 0.15),
        ];
        chain(b, &points, 0.025 * u, 0.02 * u, white, jh);
    }
    let thumb = palm - flat * (s * 0.0) + flat * (hr * 0.25) + Vec3::Z * (hr * 0.12);
    let way = (dir * 0.6 + Vec3::Z * 0.6).normalize();
    chain(
        b,
        &[thumb, thumb + way * (hr * 0.35)],
        0.028 * u,
        0.022 * u,
        white,
        jh,
    );
}

/// A leg's bones: the thigh bone, a kneecap, the shin's two bones and a foot of bone.
fn leg_bones(b: &mut Build, shape: &Shape, j: &Joints, side: &str, white: [f32; 3], u: f32) {
    let fwd = Vec3::Z;
    let s = if side == "l" { 1.0 } else { -1.0 };
    let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
    let n = |p: &str| bone(&format!("{p}_{side}"));
    let (jt, jc, jf, jb) = (n("thigh"), n("calf"), n("foot"), n("ball"));
    let (hip, kne, ank, ball) = (m(j.hip), m(j.knee), m(j.ankle), m(j.ball));
    knob(b, hip, 0.12 * u, white, jt);
    rod(b, hip, kne, 0.075 * u, white, (one(jt), two(jt, jc, 0.6)));
    knob(b, kne, 0.1 * u, white, jc);
    knob(b, kne + fwd * (0.09 * u), 0.065 * u, white, jc);
    let across = Vec3::X * (0.045 * u);
    for k in [1.0f32, -1.0] {
        let r = if k > 0.0 { 0.05 } else { 0.032 } * u;
        rod(
            b,
            kne + across * k,
            ank + across * k * 0.7,
            r,
            white,
            (one(jc), one(jc)),
        );
    }
    knob(b, ank, 0.075 * u, white, jf);
    let ahead = Vec3::new(ball.x - ank.x, 0.0, ball.z - ank.z).normalize_or(fwd);
    let heel = Vec3::new(ank.x, 0.07 * u, ank.z) - ahead * (shape.foot * 0.2);
    knob(b, heel, 0.075 * u, white, jf);
    let toes = Vec3::new(ank.x, 0.04 * u, ank.z) + ahead * (shape.foot * 0.75);
    for k in [-1.0f32, 0.0, 1.0] {
        let spread = ahead.cross(Vec3::Y) * (k * 0.07 * u);
        rod(
            b,
            heel + spread * 0.5,
            toes + spread,
            0.03 * u,
            white,
            (one(jf), one(jb)),
        );
    }
}

/// What dresses a body by its flesh: the drowned's kelp and barnacles, the bog-kept's noose and
/// reeds, the grave-wrapped's bands and loose ends, the rotting's bones showing through a rent in
/// the side.
pub(super) fn dress(b: &mut Build, shape: &Shape, look: &Look, j: &Joints, c: &Colors) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let u = unit(shape);
    let (s3, head, pelvis) = (bone("spine_03"), bone("head"), bone("pelvis"));
    let h = shape.head;
    let hc = j.head + up * (h * 0.52);
    let chest = shape.torso[2];
    b.region = BODY;
    b.part = BODY_PART;
    match look.flesh.as_str() {
        "drowned" => {
            // Kelp hanging from the crown past the shoulders, and barnacles crusting the shoulders.
            let kelp = shade(c.hair, 1.0);
            for k in 0..9 {
                let a = std::f32::consts::PI * (0.15 + 0.7 * k as f32 / 8.0);
                let out = Vec3::new(a.cos(), 0.0, -a.sin().abs() * 0.8 - 0.2).normalize();
                let base = hc + up * (h * 0.3) + out * (h * 0.38);
                let len = h * (0.9 + 0.35 * ((k * 7 % 5) as f32 / 4.0));
                let points: Vec<Vec3> = (0..5)
                    .map(|i| {
                        let f = i as f32 / 4.0;
                        base + out * (h * 0.15 * f) - up * (len * f)
                            + x * (0.04 * u * (f * 9.0 + k as f32).sin())
                    })
                    .collect();
                chain(b, &points, 0.05 * u, 0.02 * u, kelp, head);
            }
            let crust = [0.78, 0.76, 0.7];
            for s in [1.0f32, -1.0] {
                for k in 0..6 {
                    let a = k as f32 * 1.7;
                    let at = Vec3::new(
                        s * j.shoulder.x * (0.55 + 0.08 * a.cos()),
                        j.shoulder.y + 0.05 * u,
                        0.0,
                    ) + fwd * (chest[1] * 0.7 * a.sin())
                        + up * (0.08 * u);
                    cone(
                        b,
                        at - up * (0.04 * u),
                        at + up * (0.07 * u),
                        0.05 * u,
                        0.05 * u,
                        crust,
                        s3,
                    );
                }
            }
        }
        "bog" => {
            // A rope noose round the neck, its end hanging down the back, and reeds over a
            // shoulder.
            let rope = [0.55, 0.42, 0.25];
            let ring: Vec<Vec3> = (0..=12)
                .map(|k| {
                    let a = std::f32::consts::TAU * k as f32 / 12.0;
                    j.head - up * (0.04 * u) + Vec3::new(a.sin() * 0.21 * u, 0.0, a.cos() * 0.2 * u)
                })
                .collect();
            chain(b, &ring, 0.035 * u, 0.035 * u, rope, s3);
            let knot = j.head - up * (0.06 * u) - fwd * (0.22 * u);
            b.ball(knot, Vec3::new(0.06 * u, 0.09 * u, 0.06 * u), 0.0, rope, s3, 8);
            chain(
                b,
                &[
                    knot,
                    knot - up * (0.4 * u) - fwd * (0.06 * u),
                    knot - up * (0.9 * u) - fwd * (0.04 * u),
                ],
                0.035 * u,
                0.03 * u,
                rope,
                s3,
            );
            let reed = [0.45, 0.5, 0.25];
            for k in 0..5 {
                let z = (k as f32 - 2.0) * 0.08 * u;
                let base = Vec3::new(j.shoulder.x * 0.6, j.shoulder.y + 0.12 * u, z);
                let front = base + fwd * (chest[1] * 0.9) - up * (0.5 * u + 0.1 * u * k as f32);
                let rear = base - fwd * (chest[1] * 0.9) - up * (0.4 * u + 0.12 * u * k as f32);
                chain(b, &[front, base, rear], 0.02 * u, 0.02 * u, reed, s3);
            }
        }
        "wrapped" => {
            // Grave bands tilted round the head, the chest and each limb, and loose ends trailing
            // from the forearms and the waist.
            let band = shade(c.shirt, 0.82);
            let ring = |b: &mut Build, c0: Vec3, r: Vec3, tilt: f32, on: u16| {
                let axis = (up + fwd * tilt).normalize();
                b.egg(c0, r, x, axis, 0.0, band, on, 12);
            };
            for k in 0..4 {
                let y = hc.y + h * (0.25 - 0.17 * k as f32);
                ring(
                    b,
                    Vec3::new(0.0, y, hc.z),
                    Vec3::new(h * 0.47, h * 0.05, h * 0.49),
                    0.25 * if k % 2 == 0 { 1.0 } else { -1.0 },
                    head,
                );
            }
            for k in 0..4 {
                let y = j.pelvis.y + (j.spine_03.y + 0.2 * u - j.pelvis.y) * (k as f32 / 3.0);
                let w = shape.torso[(k).min(2)];
                ring(
                    b,
                    Vec3::new(0.0, y, 0.0),
                    Vec3::new(w[0] * 1.08, 0.05 * u, w[1] * 1.1),
                    0.2 * if k % 2 == 0 { 1.0 } else { -1.0 },
                    if k < 2 { pelvis } else { s3 },
                );
            }
            for side in ["l", "r"] {
                let s = if side == "l" { 1.0 } else { -1.0 };
                let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
                let n = |p: &str| bone(&format!("{p}_{side}"));
                let limbs = [
                    (m(j.shoulder), m(j.elbow), shape.limbs[0], n("upperarm")),
                    (m(j.elbow), m(j.wrist), shape.limbs[1], n("lowerarm")),
                    (m(j.hip), m(j.knee), shape.limbs[2], n("thigh")),
                    (m(j.knee), m(j.ankle), shape.limbs[3], n("calf")),
                ];
                for (a, z, r, on) in limbs {
                    let dir = (z - a).normalize();
                    for k in 1..4 {
                        let at = a + (z - a) * (k as f32 / 4.0);
                        let side = Vec3::X.cross(dir).normalize_or(Vec3::Z);
                        let axis = (dir + side * 0.25 * if k % 2 == 0 { 1.0 } else { -1.0 }).normalize();
                        b.egg(
                            at,
                            Vec3::new(r * 1.12, 0.045 * u, r * 1.12),
                            Vec3::X,
                            axis,
                            0.0,
                            band,
                            on,
                            10,
                        );
                    }
                }
                // A loose end off the forearm.
                let (elb, wri) = (m(j.elbow), m(j.wrist));
                let from = elb + (wri - elb) * 0.6 - fwd * (shape.limbs[1]);
                chain(
                    b,
                    &[
                        from,
                        from - up * (0.35 * u) - fwd * (0.1 * u),
                        from - up * (0.7 * u) - fwd * (0.05 * u),
                    ],
                    0.04 * u,
                    0.025 * u,
                    band,
                    n("lowerarm"),
                );
            }
            let from = Vec3::new(shape.torso[0][0] * 0.6, j.pelvis.y, shape.torso[0][1]);
            chain(
                b,
                &[
                    from,
                    from - up * (0.5 * u) + fwd * (0.05 * u),
                    from - up * (1.0 * u),
                ],
                0.045 * u,
                0.03 * u,
                band,
                pelvis,
            );
        }
        "rotting" => {
            // A rent in the left side, dark, with ribs showing across it.
            let at = Vec3::new(chest[0] * 0.72, j.spine_02.y + 0.1 * u, chest[1] * 0.78);
            let out = (x * 0.7 + fwd * 0.75).normalize();
            b.egg(
                at,
                Vec3::new(0.2 * u, 0.28 * u, 0.06 * u),
                out.cross(up).normalize(),
                up,
                0.0,
                shade(c.skin, 0.25),
                bone("spine_02"),
                10,
            );
            let rib = [0.85, 0.8, 0.68];
            for k in 0..3 {
                let y = (k as f32 - 1.0) * 0.14 * u;
                let side = out.cross(up).normalize();
                rod(
                    b,
                    at + up * y - side * (0.17 * u) + out * (0.04 * u),
                    at + up * (y - 0.04 * u) + side * (0.17 * u) + out * (0.05 * u),
                    0.03 * u,
                    rib,
                    (one(bone("spine_02")), one(bone("spine_02"))),
                );
            }
        }
        _ => {}
    }
    // Claws worn long, curving out of each hand.
    if look.hands == "claws" {
        let horn = shade(c.horn, 0.7);
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
            let jh = bone(&format!("hand_{side}"));
            let dir = m(j.fore);
            let flat = fwd.cross(dir).normalize();
            let tip = m(j.wrist) + dir * (shape.hand * 0.95);
            for k in 0..4 {
                let off = flat * (shape.hand * 0.22 * (k as f32 - 1.5) / 1.5);
                let base = tip + off - dir * (shape.hand * 0.1);
                let end = base + dir * (shape.hand * 0.55) + fwd * (shape.hand * 0.25);
                cone(b, base, end, 0.045 * u, 0.03 * u, horn, jh);
            }
        }
    }
}

/// A spirit's body below the hips: a robe or a wisp of itself tapering down and back from the
/// waist to a point above the ground, its end glowing.
pub(super) fn trail(b: &mut Build, shape: &Shape, j: &Joints, c: &Colors, robe: bool) {
    let up = Vec3::Y;
    let back = -Vec3::Z;
    let u = unit(shape);
    let pelvis = bone("pelvis");
    let top = j.pelvis + up * (0.15 * u);
    let end = Vec3::new(0.0, j.knee.y * 0.45, 0.0) + back * (0.9 * u);
    let [hips, _, _] = shape.torso;
    let color = if robe { c.shirt } else { c.skin };
    let glow = glow_of(color);
    b.region = BODY;
    b.part = BODY_PART;
    let pts: Vec<Vec3> = (0..=8)
        .map(|i| {
            let f = i as f32 / 8.0;
            let bend = f * f;
            top + (Vec3::new(0.0, end.y - top.y, 0.0)) * f + back * ((end.z - top.z).abs() * bend)
        })
        .collect();
    for i in 0..8 {
        let (fa, fz) = (i as f32 / 8.0, (i + 1) as f32 / 8.0);
        let r = |f: f32| (1.0 - f).powf(0.7) * 1.15 + 0.02;
        let (ra, rz) = (r(fa), r(fz));
        b.glowing = i >= 6;
        let c0 = if i >= 6 { glow } else { color };
        b.tube(
            pts[i],
            pts[i + 1],
            Vec3::X,
            10,
            &[0.0, 1.0],
            move |f| {
                let k = ra + (rz - ra) * f;
                (hips[0] * k, hips[1] * k)
            },
            move |_| c0,
            move |_| one(pelvis),
            i == 7,
        );
    }
    b.glowing = false;
}

/// A hood over a head `h` tall round `hc`: a deep cowl open at the front onto darkness, two
/// eyes glowing in it, and a drape down over the shoulders.
pub(super) fn hood(b: &mut Build, shape: &Shape, j: &Joints, c: &Colors) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let h = shape.head;
    let hc = j.head + up * (h * 0.52);
    let head = bone("head");
    let cloth = c.shirt;
    b.region = BODY;
    b.part = HEAD_PART;
    // The cowl, peaked a little, and the dark of its opening.
    b.egg(
        hc + up * (h * 0.06) - fwd * (h * 0.05),
        Vec3::new(h * 0.55, h * 0.62, h * 0.6),
        x,
        (up - fwd * 0.15).normalize(),
        -0.1,
        cloth,
        head,
        14,
    );
    b.egg(
        hc - up * (h * 0.02) + fwd * (h * 0.33),
        Vec3::new(h * 0.36, h * 0.44, h * 0.3),
        x,
        up,
        0.2,
        [0.02, 0.02, 0.03],
        head,
        12,
    );
    b.glowing = true;
    for s in [1.0f32, -1.0] {
        b.ball(
            hc + Vec3::new(s * h * 0.12, h * 0.02, h * 0.55),
            Vec3::new(h * 0.05, h * 0.03, h * 0.02),
            0.0,
            glow_of(c.eyes),
            head,
            6,
        );
    }
    b.glowing = false;
    // The drape down over the shoulders.
    let s3 = bone("spine_03");
    b.egg(
        Vec3::new(0.0, j.shoulder.y + 0.05 * h, -0.05 * h),
        Vec3::new(j.shoulder.x * 1.25, h * 0.32, shape.torso[2][1] * 1.3),
        x,
        up,
        -0.4,
        cloth,
        s3,
        14,
    );
    b.part = BODY_PART;
}

/// The head a headless body carries in its left hand, built as its own head is and moved there.
pub(super) fn carried(b: &mut Build, head_build: Build, j: &Joints, shape: &Shape) {
    let hand = bone("hand_l");
    let at = j.wrist + j.fore * (shape.hand * 0.9) + Vec3::Z * (shape.head * 0.25);
    let from = j.head + Vec3::Y * (shape.head * 0.5);
    let n = head_build.corners.len();
    for i in 0..n {
        b.corners.push(head_build.corners[i] - from + at);
        b.colors.push(head_build.colors[i]);
        b.skins.push(one(hand));
        b.parts.push(head_build.parts[i]);
        b.regions.push(BODY);
        b.wears.push(0);
        b.mails.push(head_build.mails[i]);
        b.glows.push(head_build.glows[i]);
        if !b.flows.is_empty() {
            b.flows.push([0.0; 6]);
        }
    }
    // A stump at the top of the neck.
    let neck = bone("neck_01");
    b.ball(
        j.head + Vec3::Y * 0.02,
        Vec3::new(0.16, 0.06, 0.15),
        0.0,
        [0.12, 0.1, 0.1],
        neck,
        8,
    );
}
