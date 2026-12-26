//! What some creatures on the person skeleton carry besides a person's parts: a tail and wings,
//! each on bones of their own, as the old client's `character/extras.js` puts them. Their joints
//! are the old client's, for a 6 ft body, moved onto a body's own proportions; the clips sway
//! them (clips.rs's `extra_sway`).

use glam::Vec3;

use super::super::body::Bone;
use super::super::look::Look;
use super::{BONES, Build, Colors, Joints, cone, one, shade};

/// A tail: its points from the base of the back toward the tip, a bone from each but the last,
/// and its thickness at each, as a 6 ft body's; a lizard's is as thick as the body.
struct Tail {
    points: &'static [[f32; 3]],
    radii: &'static [f32],
    scaled: bool,
    tuft: bool,
    hairy: bool,
    barb: bool,
}

const LIZARD: [[f32; 3]; 6] = [
    [0.0, 3.05, -0.32],
    [0.0, 2.55, -0.75],
    [0.0, 1.85, -1.2],
    [0.0, 1.05, -1.6],
    [0.0, 0.45, -2.0],
    [0.0, 0.25, -2.35],
];

fn tail_of(kind: &str) -> Option<Tail> {
    let plain = |points, radii| Tail {
        points,
        radii,
        scaled: false,
        tuft: false,
        hairy: false,
        barb: false,
    };
    Some(match kind {
        "reptile" | "spined" | "finned" | "whip" | "short" => Tail {
            scaled: true,
            ..plain(&LIZARD, &[0.24, 0.2, 0.15, 0.1, 0.05, 0.01])
        },
        "thin" => Tail {
            barb: true,
            ..plain(
                &[
                    [0.0, 3.05, -0.3],
                    [0.0, 2.6, -0.6],
                    [0.0, 2.0, -0.85],
                    [0.0, 1.4, -0.95],
                    [0.0, 0.95, -0.85],
                ],
                &[0.06, 0.045, 0.035, 0.03, 0.025],
            )
        },
        "tuft" => Tail {
            tuft: true,
            ..plain(
                &[
                    [0.0, 3.15, -0.35],
                    [0.0, 2.75, -0.55],
                    [0.0, 2.1, -0.6],
                    [0.0, 1.45, -0.55],
                ],
                &[0.08, 0.05, 0.04, 0.035],
            )
        },
        "bushy" => Tail {
            hairy: true,
            ..plain(
                &[
                    [0.0, 3.2, -0.35],
                    [0.0, 2.85, -0.6],
                    [0.0, 2.4, -0.7],
                    [0.0, 2.0, -0.7],
                ],
                &[0.08, 0.12, 0.11, 0.02],
            )
        },
        _ => return None,
    })
}

/// A wing's shoulder, elbow and wrist, the left one's, and its fingers out from the wrist.
const WING: [[f32; 3]; 3] = [[0.3, 4.55, -0.32], [1.35, 5.45, -0.85], [2.45, 5.0, -0.75]];
const FINGERS: [[f32; 3]; 3] = [[1.5, -0.35, -0.6], [0.9, -1.3, -0.85], [-0.2, -1.8, -0.75]];

/// The old 6 ft body's pelvis, shoulder and head heights, that its joints are placed against.
const OLD: [f32; 3] = [3.15, 4.72, 5.22];

/// Where a point placed on the old 6 ft body falls on this one: across and back as it's tall,
/// and up by the old pelvis, shoulders and head onto these.
fn place(p: [f32; 3], j: &Joints, k: f32) -> Vec3 {
    let marks = [
        (0.0, 0.0),
        (OLD[0], j.pelvis.y),
        (OLD[1], j.shoulder.y),
        (OLD[2], j.head.y),
    ];
    let y = p[1];
    let i = marks
        .iter()
        .rposition(|m| m.0 <= y)
        .unwrap_or(0)
        .min(marks.len() - 2);
    let ((a, a2), (b, b2)) = (marks[i], marks[i + 1]);
    Vec3::new(p[0] * k, a2 + (y - a) * (b2 - a2) / (b - a), p[2] * k)
}

/// The extra bones a look's tail, wings and four legs need, after a person's 23.
pub(super) fn bones(look: &Look, j: &Joints, k: f32) -> Vec<Bone> {
    let mut out = Vec::new();
    let mut put = |name: String, parent: &str, at: Vec3| {
        out.push(Bone {
            name,
            parent: Some(parent.to_string()),
            at: at.to_array().map(f64::from),
        });
    };
    if let Some(t) = tail_of(&look.tail) {
        for (i, p) in t.points[..t.points.len() - 1].iter().enumerate() {
            let parent = if i == 0 {
                "pelvis".to_string()
            } else {
                format!("tail_0{i}")
            };
            put(format!("tail_0{}", i + 1), &parent, place(*p, j, k));
        }
    }
    super::taur::bones(look, &|p| place(p, j, k), &mut |name, parent, at| {
        put(name, &parent, at)
    });
    if winged(look) {
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            for (n, p) in WING.iter().enumerate() {
                let parent = if n == 0 {
                    "spine_03".to_string()
                } else {
                    format!("wing_0{n}_{side}")
                };
                let at = place(*p, j, k) * Vec3::new(s, 1.0, 1.0);
                put(format!("wing_0{}_{side}", n + 1), &parent, at);
            }
        }
    }
    out
}

fn winged(look: &Look) -> bool {
    ["bat", "small", "feather"].contains(&look.wings.as_str())
}

/// A bone of the skeleton's, a person's or one of `extra`.
fn index(extra: &[Bone], name: &str) -> u16 {
    match BONES.iter().position(|(n, _)| *n == name) {
        Some(i) => i as u16,
        None => (BONES.len() + extra.iter().position(|b| b.name == name).expect("an extra bone")) as u16,
    }
}

/// Builds a look's tail and wings onto `b`.
pub(super) fn build(b: &mut Build, look: &Look, j: &Joints, k: f32, c: &Colors, extra: &[Bone]) {
    let at = |name: &str| {
        let b = &extra[extra.iter().position(|b| b.name == name).expect("an extra bone")];
        Vec3::new(b.at[0] as f32, b.at[1] as f32, b.at[2] as f32)
    };
    b.part = super::TAIL_PART;
    if let Some(t) = tail_of(&look.tail) {
        let n = t.points.len() - 1;
        let mut points: Vec<Vec3> = (1..=n).map(|i| at(&format!("tail_0{i}"))).collect();
        points.push(place(t.points[n], j, k));
        let thick = if t.scaled { k * 1.7 } else { k };
        for i in 0..n {
            let bone = index(extra, &format!("tail_0{}", i + 1));
            let (r0, r1) = (t.radii[i] * thick, t.radii[i + 1] * thick);
            let color = if t.hairy {
                c.hair
            } else if t.scaled && i > 2 {
                shade(c.skin, 0.85)
            } else {
                c.skin
            };
            let (a, z) = (points[i], points[i + 1]);
            b.tube(
                a,
                z,
                Vec3::X,
                8,
                &[0.0, 1.0],
                move |f| {
                    let r = r0 + (r1 - r0) * f;
                    (r, r)
                },
                move |_| color,
                move |_| one(bone),
                i + 1 == n,
            );
            b.ball(a, Vec3::splat(r0), 0.0, color, bone, 8);
        }
        let end = points[n];
        let last = index(extra, &format!("tail_0{n}"));
        if t.tuft {
            cone(
                b,
                end + Vec3::Y * (0.05 * k),
                end - Vec3::Y * (0.4 * k),
                0.1 * k,
                0.1 * k,
                c.hair,
                last,
            );
        }
        // A barb: a flat spade at the tip, pointing on.
        if t.barb {
            let way = (end - points[n - 1]).normalize();
            cone(b, end, end + way * (0.25 * k), 0.1 * k, 0.025 * k, c.skin, last);
        }
    }
    b.part = super::BODY_PART;
    let bone_of = |name: &str| index(extra, name);
    super::taur::build(b, look, k, c, (&|p| place(p, j, k), &bone_of, &at));
    b.part = super::WINGS_PART;
    match look.wings.as_str() {
        "bat" => bat(b, j, k, c, extra, 1.0, &at),
        "small" => bat(b, j, k, c, extra, 0.6, &at),
        "feather" => feather(b, k, c, extra, &at),
        _ => {}
    }
    b.part = super::BODY_PART;
}

/// A face seen from both sides, each corner on its own bone.
/// The two sides stand a hair apart, so each is lit as its own side faces.
fn sheet(b: &mut Build, p: [Vec3; 3], color: [f32; 3], bones: [u16; 3]) {
    let s = bones.map(one);
    let out = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero() * 0.006;
    b.tri(p.map(|v| v + out), color, s);
    b.tri([p[0] - out, p[2] - out, p[1] - out], color, [s[0], s[2], s[1]]);
}

/// Bat wings: an arm from the shoulder to the wrist, three fingers spread from it, and skin
/// stretched between them and down to the waist, `size` as big as a full one.
fn bat(b: &mut Build, j: &Joints, k: f32, c: &Colors, extra: &[Bone], size: f32, at: &dyn Fn(&str) -> Vec3) {
    let membrane = shade(c.skin, 0.7);
    let spine = index(extra, "spine_01");
    for side in ["l", "r"] {
        let s = if side == "l" { 1.0 } else { -1.0 };
        let w = |n: usize| index(extra, &format!("wing_0{n}_{side}"));
        let [sh, el, wr] = [1, 2, 3].map(|n| at(&format!("wing_0{n}_{side}")));
        let (el, wr) = (sh + (el - sh) * size, sh + (wr - sh) * size);
        let arm = [(sh, el, 0.09, 0.07, w(1)), (el, wr, 0.07, 0.045, w(2))];
        for (a, z, r0, r1, bone) in arm {
            let (r0, r1) = (r0 * k, r1 * k);
            b.tube(
                a,
                z,
                Vec3::Y,
                6,
                &[0.0, 1.0],
                move |f| {
                    let r = r0 + (r1 - r0) * f;
                    (r, r)
                },
                move |_| c.skin,
                move |_| one(bone),
                false,
            );
            b.ball(z, Vec3::splat(r1), 0.0, c.skin, bone, 6);
        }
        let tips: Vec<Vec3> = FINGERS
            .iter()
            .map(|f| wr + Vec3::new(s * f[0], f[1], f[2]) * (k * size))
            .collect();
        for tip in &tips {
            cone(b, wr, *tip, 0.03 * k, 0.03 * k, shade(c.skin, 0.8), w(3));
        }
        let waist = Vec3::new(s * 0.35 * k, j.spine_01.y + 0.2 * k, -0.25 * k);
        // The skin, in panels from the wrist between the fingers, then down to the waist and back
        // to the shoulder.
        for i in 0..2 {
            sheet(b, [wr, tips[i], tips[i + 1]], membrane, [w(3), w(3), w(3)]);
        }
        sheet(b, [wr, tips[2], waist], membrane, [w(3), w(3), spine]);
        sheet(b, [wr, waist, el], membrane, [w(3), spine, w(2)]);
        sheet(b, [el, waist, sh], membrane, [w(2), spine, w(1)]);
    }
}

/// Feathered wings: an arm in the hair's color, with flight feathers fanned from the wrist and
/// along the forearm and shorter coverts along the upper arm, light and dark in turn.
fn feather(b: &mut Build, k: f32, c: &Colors, extra: &[Bone], at: &dyn Fn(&str) -> Vec3) {
    let (light, dark) = (c.hair, shade(c.hair, 0.65));
    for side in ["l", "r"] {
        let s = if side == "l" { 1.0 } else { -1.0 };
        let w = |n: usize| index(extra, &format!("wing_0{n}_{side}"));
        let [sh, el, wr] = [1, 2, 3].map(|n| at(&format!("wing_0{n}_{side}")));
        for (a, z, r0, r1, bone) in [(sh, el, 0.12, 0.09, w(1)), (el, wr, 0.09, 0.06, w(2))] {
            let (r0, r1) = (r0 * k, r1 * k);
            b.tube(
                a,
                z,
                Vec3::Y,
                6,
                &[0.0, 1.0],
                move |f| {
                    let r = r0 + (r1 - r0) * f;
                    (r, r)
                },
                move |_| light,
                move |_| one(bone),
                false,
            );
            b.ball(z, Vec3::splat(r1), 0.0, light, bone, 6);
        }
        let mut plume = |root: Vec3, tip: Vec3, width: f32, color: [f32; 3], bone: u16| {
            let mid = root + (tip - root) * 0.45;
            let along = (tip - root).normalize();
            let across = Vec3::new(-along.y, along.x, 0.0).normalize_or_zero() * (width * k);
            sheet(b, [root, mid + across, tip], color, [bone; 3]);
            sheet(b, [root, tip, mid - across], color, [bone; 3]);
        };
        for i in 0..10 {
            let t = i as f32 / 9.0;
            let root = if i < 4 {
                wr
            } else {
                wr + (el - wr) * ((i as f32 - 3.0) / 6.0)
            };
            let way = Vec3::new(s * (1.35 - 1.25 * t), -0.35 - 1.2 * t, -0.35 - 0.25 * t) * k;
            plume(
                root,
                root + way,
                0.2,
                if i % 2 == 1 { dark } else { light },
                if i < 4 { w(3) } else { w(2) },
            );
        }
        for i in 0..5 {
            let root = el + (sh - el) * (i as f32 / 5.0);
            let way = Vec3::new(s * 0.1, -0.7, -0.15) * k;
            plume(
                root,
                root + way,
                0.16,
                if i % 2 == 0 { dark } else { light },
                w(1),
            );
        }
    }
}
