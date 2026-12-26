//! A beast's body below a person's waist: a centaur's horse body or a drakesh's drake body,
//! standing on four legs of their own in place of a person's two. The person's hips sit on the
//! front of a barrel, the forelegs under them and the hind legs at its back, with a tail behind.
//! Its joints are the old client's (`character/extras.js`), for a 6 ft body, moved onto a body's
//! own proportions; the clips walk its legs and sway its tail (clips.rs's `extra_sway`).

use glam::Vec3;

use super::super::look::Look;
use super::{Build, Colors, LEGS, cone, one, shade, two};

/// A beast's body behind and below the waist: its barrel, front to back, as [forward, up, across,
/// deep], each leg's joints from the body down to the foot, and its tail.
pub(super) struct Beast {
    barrel: [[f32; 4]; 7],
    fore: [[f32; 3]; 4],
    hind: [[f32; 3]; 4],
    tail: &'static [[f32; 3]],
    drake: bool,
}

/// A horse's body, for a centaur.
const HORSE: Beast = Beast {
    barrel: [
        [0.35, 2.85, 0.35, 0.4],
        [0.15, 2.85, 0.62, 0.72],
        [-0.6, 2.8, 0.7, 0.8],
        [-1.5, 2.85, 0.68, 0.78],
        [-2.4, 2.95, 0.66, 0.75],
        [-3.0, 3.0, 0.55, 0.6],
        [-3.3, 3.0, 0.3, 0.32],
    ],
    fore: [
        [0.38, 2.5, -0.05],
        [0.4, 1.35, 0.02],
        [0.4, 0.35, 0.0],
        [0.4, 0.0, 0.08],
    ],
    hind: [
        [0.42, 2.7, -2.75],
        [0.44, 1.05, -3.0],
        [0.44, 0.35, -2.9],
        [0.44, 0.0, -2.82],
    ],
    tail: &[
        [0.0, 3.15, -3.35],
        [0.0, 2.75, -3.65],
        [0.0, 2.0, -3.8],
        [0.0, 1.35, -3.75],
    ],
    drake: false,
};

/// A drake's body, lower and longer, on sprawling clawed legs, with a heavy tail along the ground.
const DRAKE: Beast = Beast {
    barrel: [
        [0.35, 2.75, 0.35, 0.38],
        [0.1, 2.6, 0.6, 0.62],
        [-0.7, 2.45, 0.68, 0.62],
        [-1.6, 2.4, 0.64, 0.58],
        [-2.4, 2.42, 0.55, 0.5],
        [-2.9, 2.45, 0.4, 0.36],
        [-3.15, 2.45, 0.24, 0.22],
    ],
    fore: [
        [0.6, 2.2, -0.1],
        [1.05, 1.3, 0.15],
        [0.95, 0.35, 0.05],
        [0.95, 0.0, 0.35],
    ],
    hind: [
        [0.62, 2.25, -2.6],
        [1.0, 1.4, -2.2],
        [0.9, 0.45, -2.75],
        [0.9, 0.0, -2.45],
    ],
    tail: &[
        [0.0, 2.45, -3.15],
        [0.0, 2.2, -3.9],
        [0.0, 1.6, -4.7],
        [0.0, 0.85, -5.4],
        [0.0, 0.35, -6.0],
        [0.0, 0.15, -6.6],
    ],
    drake: true,
};

const DRAKE_TAIL: [f32; 6] = [0.3, 0.26, 0.2, 0.13, 0.07, 0.01];
const HORSE_TAIL: [f32; 4] = [0.12, 0.16, 0.14, 0.03];

/// The beast body that stands below the waist for a look's `lower`, if any.
pub(super) fn beast_of(look: &Look) -> Option<&'static Beast> {
    match look.lower.as_str() {
        "horse" => Some(&HORSE),
        "drake" => Some(&DRAKE),
        _ => None,
    }
}

/// Whether a look stands on a beast's four legs, with no person's legs.
pub(super) fn four_legged(look: &Look) -> bool {
    beast_of(look).is_some()
}

/// The bones a beast body needs, each leg's three and its tail's, with `place` putting an old
/// 6 ft body's point onto this one.
pub(super) fn bones(
    look: &Look,
    place: &dyn Fn([f32; 3]) -> Vec3,
    put: &mut dyn FnMut(String, String, Vec3),
) {
    let Some(beast) = beast_of(look) else {
        return;
    };
    for side in ["l", "r"] {
        let s = if side == "l" { 1.0 } else { -1.0 };
        for (leg, points) in [("fore", &beast.fore), ("hind", &beast.hind)] {
            for (i, p) in points[..3].iter().enumerate() {
                let parent = if i == 0 {
                    "pelvis".to_string()
                } else {
                    format!("{leg}_0{i}_{side}")
                };
                put(
                    format!("{leg}_0{}_{side}", i + 1),
                    parent,
                    place(*p) * Vec3::new(s, 1.0, 1.0),
                );
            }
        }
    }
    for (i, p) in beast.tail[..beast.tail.len() - 1].iter().enumerate() {
        let parent = if i == 0 {
            "pelvis".to_string()
        } else {
            format!("horsetail_0{i}")
        };
        put(format!("horsetail_0{}", i + 1), parent, place(*p));
    }
}

/// Where an old 6 ft body's point falls on this one, a bone's place in the skeleton by name,
/// and where an extra bone stands.
pub(super) type Placing<'a> = (
    &'a dyn Fn([f32; 3]) -> Vec3,
    &'a dyn Fn(&str) -> u16,
    &'a dyn Fn(&str) -> Vec3,
);

/// Builds a beast's barrel, legs and tail onto `b`, `k` times a 6 ft body's.
pub(super) fn build(b: &mut Build, look: &Look, k: f32, c: &Colors, (place, index, at): Placing) {
    let Some(beast) = beast_of(look) else {
        return;
    };
    let pelvis = index("pelvis");
    let was = b.region;
    b.region = LEGS;
    // A horse's coat is the look's secondary color, a drake's its scaled skin, paler beneath.
    let coat = if beast.drake { c.skin } else { c.trousers };
    let belly = [0, 1, 2].map(|i| coat[i] * 0.65 + [0.9, 0.85, 0.7][i] * 0.35);
    // A drake's body is heavier than a horse's, to carry its bigger torso.
    let girth = if beast.drake { 1.3 } else { 1.05 };
    let rings: Vec<(Vec3, f32, f32)> = beast
        .barrel
        .iter()
        .map(|&[z, y, rx, ry]| (place([0.0, y, z]), rx * k * girth, ry * k * girth))
        .collect();
    for w in rings.windows(2) {
        let ((a, ra, da), (z, rz, dz)) = (w[0], w[1]);
        b.tube(
            a,
            z,
            Vec3::X,
            14,
            &[0.0, 1.0],
            move |f| (ra + (rz - ra) * f, da + (dz - da) * f),
            move |_| coat,
            move |_| one(pelvis),
            false,
        );
    }
    // Its rump and chest, rounded off.
    let (front, back) = (rings[0], rings[rings.len() - 1]);
    b.egg(
        front.0,
        Vec3::new(front.1, front.2, front.1 * 0.8),
        Vec3::X,
        Vec3::Y,
        0.0,
        coat,
        pelvis,
        12,
    );
    b.egg(
        back.0,
        Vec3::new(back.1, back.2, back.1 * 1.2),
        Vec3::X,
        Vec3::Y,
        0.0,
        coat,
        pelvis,
        12,
    );
    // A drake's pale belly along the bottom of its barrel.
    if beast.drake {
        let (a, z) = (rings[1], rings[4]);
        let mid = (a.0 + z.0) * 0.5 - Vec3::Y * (a.2.min(z.2) * 0.86);
        let len = (z.0 - a.0).length() * 0.55;
        b.egg(
            mid,
            Vec3::new(a.1 * 0.6, a.2 * 0.18, len),
            Vec3::X,
            Vec3::Y,
            0.0,
            belly,
            pelvis,
            12,
        );
    }
    let foot_color = if beast.drake { c.skin } else { [0.12, 0.1, 0.09] };
    let claw = shade(c.horn, 0.45);
    let thick = k * if beast.drake { 1.7 } else { 1.2 };
    for side in ["l", "r"] {
        let s = if side == "l" { 1.0 } else { -1.0 };
        for (leg, shape) in [("fore", &beast.fore), ("hind", &beast.hind)] {
            let names: Vec<String> = [1, 2, 3].map(|i| format!("{leg}_0{i}_{side}")).to_vec();
            let bones: Vec<u16> = names.iter().map(|n| index(n)).collect();
            let mut points: Vec<Vec3> = names.iter().map(|n| at(n)).collect();
            points.push(place(shape[3]) * Vec3::new(s, 1.0, 1.0));
            let radii = if leg == "fore" {
                [0.24, 0.13, 0.09, 0.1]
            } else {
                [0.3, 0.14, 0.09, 0.1]
            }
            .map(|r| r * thick);
            // Up into the barrel from the top joint, so the leg grows out of the body.
            let top = points[0] + Vec3::Y * (0.35 * k);
            let mut path = vec![(top, radii[0] * 1.25, bones[0])];
            // The muscle where it meets the body: a shoulder in front, a heavier haunch behind.
            let mass = if leg == "fore" { 1.5 } else { 1.9 } * radii[0];
            let mid = (points[0] + points[1]) * 0.5;
            let along = (points[0] - points[1]).normalize();
            b.egg(
                points[0] * 0.65 + mid * 0.35,
                Vec3::new(mass * 0.6, (points[0] - points[1]).length() * 0.5, mass),
                Vec3::X,
                along,
                0.25,
                coat,
                bones[0],
                10,
            );
            path.extend((0..4).map(|i| (points[i], radii[i], bones[i.min(2)])));
            for i in 0..path.len() - 1 {
                let ((a, ra, ba), (z, rz, _)) = (path[i], path[i + 1]);
                let last = i == path.len() - 2;
                let color = if last && !beast.drake { foot_color } else { coat };
                b.tube(
                    a,
                    z,
                    Vec3::X,
                    8,
                    &[0.0, 1.0],
                    move |f| {
                        let r = ra + (rz - ra) * f;
                        (r, r)
                    },
                    move |_| color,
                    move |_| one(ba),
                    false,
                );
                b.ball(z, Vec3::splat(rz), 0.0, color, ba, 8);
            }
            let foot = points[3];
            let ankle = bones[2];
            if beast.drake {
                // Three clawed toes splayed ahead, and a dewclaw behind.
                for spread in [-0.45f32, 0.0, 0.45] {
                    let way = Vec3::new(spread.sin() * s, 0.0, spread.cos());
                    let len = if spread == 0.0 { 0.55 } else { 0.45 } * k;
                    let tip = foot + way * len + Vec3::Y * (0.03 * k);
                    cone(
                        b,
                        foot + Vec3::Y * (0.08 * k),
                        tip,
                        0.11 * k,
                        0.05 * k,
                        coat,
                        ankle,
                    );
                    cone(
                        b,
                        tip,
                        tip + way * (0.18 * k) - Vec3::Y * (0.05 * k),
                        0.05 * k,
                        0.003,
                        claw,
                        ankle,
                    );
                }
                let back = foot - Vec3::Z * (0.15 * k) + Vec3::Y * (0.12 * k);
                cone(
                    b,
                    back,
                    back - Vec3::Z * (0.12 * k) - Vec3::Y * (0.06 * k),
                    0.03 * k,
                    0.003,
                    claw,
                    ankle,
                );
            } else {
                // A hoof, a short dark cylinder on the ground, wider at its foot.
                cone(
                    b,
                    foot + Vec3::Y * (0.14 * k),
                    foot,
                    0.1 * k,
                    0.13 * k,
                    foot_color,
                    ankle,
                );
            }
        }
    }
    // The tail: a drake's heavy and scaled, running down to the ground, a horse's a fall of hair.
    let n = beast.tail.len() - 1;
    let mut points: Vec<Vec3> = (1..=n).map(|i| at(&format!("horsetail_0{i}"))).collect();
    points.push(place(beast.tail[n]));
    let (radii, color): (&[f32], [f32; 3]) = if beast.drake {
        (&DRAKE_TAIL, coat)
    } else {
        (&HORSE_TAIL, c.hair)
    };
    let thick = if beast.drake { k * 1.3 } else { k * 1.6 };
    for i in 0..n {
        let bone = index(&format!("horsetail_0{}", i + 1));
        let next = index(&format!("horsetail_0{}", (i + 2).min(n)));
        let (ra, rz) = (radii[i] * thick, radii[i + 1] * thick);
        b.tube(
            points[i],
            points[i + 1],
            Vec3::X,
            8,
            &[0.0, 1.0],
            move |f| {
                let r = ra + (rz - ra) * f;
                (r, r)
            },
            move |_| color,
            move |f| two(bone, next, f * 0.5),
            i + 1 == n,
        );
        b.ball(points[i], Vec3::splat(ra), 0.0, color, bone, 8);
    }
    b.region = was;
}
