//! Dragons, a port of the old client's `character/dragon.js`: a long neck and tail, horns, and
//! wings on the back, each wing an arm (shoulder, elbow, wrist) with three long fingers and skin
//! between them and back to the flank. A dragon stands on four legs; a wyvern stands on two, its
//! body tipped up, with a sting on its tail. A `mouth` bone sits at the tip of the snout, for
//! breath and other effects to come out of.
//!
//! A look gives its height (to the top of the skull), build (thicker or thinner), limbs (its
//! legs' and wings' thickness), head (its head's size) and its coloration. Shapes are in the
//! species' own feet, scaled to the look's height. Each faces +z, its feet on y = 0, its left
//! toward +x. Wings rest spread; clips fold them.

use std::f64::consts::PI;

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::super::math::{V3, add, hypot, lerp, mul, sub};
use super::super::mesh::{Bones, MeshOut, PathOpts, Ring, TubeOpts, bone};
use super::super::paint::Painter;
use super::{
    Joint, Pose, Posed, Roles, Shape, TAU, ease, hump, index_of, joint, mirrored, scaled, shape_of, tag,
};

/// The areas its faces are tagged with, in named groups.
const AREA_GROUPS: &[(&str, &[&str])] = &[(
    "everything",
    &["scales", "belly", "horns", "eyes", "dark", "teeth"],
)];

const TAIL: [&str; 6] = ["tail_01", "tail_02", "tail_03", "tail_04", "tail_05", "tail_06"];

/// A look's species: its body's shape, or a dragon's.
fn dragon_of(look: &Look, bodies: &Bodies) -> Option<Shape> {
    shape_of(bodies, &look.body, &["dragon"], "dragon")
}

/// Turns a point about the hips, the front up by the species' tilt.
fn tipper(sp: &Shape) -> impl Fn(V3) -> V3 + use<> {
    let pivot = [0.0, sp.n("H", f64::NAN), -sp.n("L", f64::NAN) / 2.0];
    let tilt = sp.n("tilt", f64::NAN);
    let (c, s) = (tilt.cos(), tilt.sin());
    move |p: V3| {
        let (dy, dz) = (p[1] - pivot[1], p[2] - pivot[2]);
        [p[0], pivot[1] + dy * c + dz * s, pivot[2] + dz * c - dy * s]
    }
}

/// A direction tipped as the body is: where `p` goes less where the origin goes.
fn tipped_dir(tip: &impl Fn(V3) -> V3, p: V3) -> V3 {
    sub(tip(p), tip([0.0; 3]))
}

/// Whether a species stands on four legs.
fn four(sp: &Shape) -> bool {
    sp.num("legs") == Some(4.0)
}

/// The skeleton for a species, in its own feet. Everything but the legs is tipped by the tilt.
fn joints(sp: &Shape) -> Vec<Joint> {
    let (h, l, w) = (sp.n("H", f64::NAN), sp.n("L", f64::NAN), sp.n("w", f64::NAN));
    let (neck, size) = (sp.n("neck", f64::NAN), sp.n("head", f64::NAN));
    let (hz, cz) = (-l / 2.0, l / 2.0);
    let s3 = [0.0, h + 0.15, cz];
    let n1 = add(s3, mul([0.0, 0.75, 0.6], neck));
    let n2 = add(n1, mul([0.0, 0.95, 0.65], neck));
    let n3 = add(n2, mul([0.0, 0.75, 0.6], neck));
    let head = add(n3, mul([0.0, 0.45, 0.6], size));
    let mut out = vec![
        joint("root", None, [0.0, 0.0, 0.0]),
        joint("pelvis", Some("root"), [0.0, h, hz]),
        joint("spine_01", Some("pelvis"), [0.0, h + 0.25, hz + 0.33 * l]),
        joint("spine_02", Some("spine_01"), [0.0, h + 0.3, hz + 0.66 * l]),
        joint("spine_03", Some("spine_02"), s3),
        joint("neck_01", Some("spine_03"), n1),
        joint("neck_02", Some("neck_01"), n2),
        joint("neck_03", Some("neck_02"), n3),
        joint("head", Some("neck_03"), head),
        joint("jaw", Some("head"), add(head, mul([0.0, -0.3, 0.2], size))),
        joint("mouth", Some("head"), add(head, mul([0.0, -0.28, 1.75], size))),
    ];
    let mut at = [0.0, h + 0.05, hz - 0.45];
    let steps = [
        [-0.25, -1.3],
        [-0.3, -1.35],
        [-0.25, -1.35],
        [-0.15, -1.25],
        [-0.05, -1.15],
        [0.0, -1.05],
    ];
    for (i, [dy, dz]) in steps.iter().enumerate() {
        let parent = if i > 0 { TAIL[i - 1] } else { "pelvis" };
        out.push(joint(TAIL[i], Some(parent), at));
        at = add(at, mul([0.0, *dy, *dz], sp.n("tail", f64::NAN)));
    }
    out.push(joint("tail_end", Some("tail_06"), at));
    // The wing: shoulder on the back behind the front legs, the elbow up and out, the wrist out
    // and a little forward.
    let k = sp.n("span", f64::NAN);
    let shoulder = [0.55, h + 0.55, cz - 0.45];
    let elbow = add(shoulder, mul([2.3, 1.2, -0.9], k));
    out.push(joint("wing_01_l", Some("spine_03"), shoulder));
    out.push(joint("wing_02_l", Some("wing_01_l"), elbow));
    out.push(joint(
        "wing_03_l",
        Some("wing_02_l"),
        add(elbow, mul([2.4, -0.5, 1.1], k)),
    ));
    let tip = tipper(sp);
    let mut tipped: Vec<Joint> = out
        .into_iter()
        .map(|(name, parent, p)| {
            let p = if name == "root" { p } else { tip(p) };
            (name, parent, p)
        })
        .collect();
    // Legs stand under the tipped body: under the shoulders, and under the hips.
    let hip = tip([w, h - 0.3, hz]);
    let hind = 0.5 * (hip[1] - 0.12);
    tipped.push(joint("thigh_l", Some("pelvis"), hip));
    tipped.push(joint(
        "calf_l",
        Some("thigh_l"),
        [w + 0.1, hip[1] - hind * 0.85, hz + 0.8],
    ));
    tipped.push(joint("foot_l", Some("calf_l"), [w + 0.1, 0.5, hz - 0.15]));
    tipped.push(joint("ball_l", Some("foot_l"), [w + 0.1, 0.12, hz + 0.45]));
    if four(sp) {
        tipped.push(joint("upperarm_l", Some("spine_03"), [w, h - 0.5, cz - 0.1]));
        tipped.push(joint(
            "lowerarm_l",
            Some("upperarm_l"),
            [w + 0.1, 0.52 * h, cz + 0.3],
        ));
        tipped.push(joint("hand_l", Some("lowerarm_l"), [w + 0.1, 0.3, cz + 0.05]));
    }
    tipped
}

/// The wing's finger tips, as offsets from the wrist, before the tilt.
const FINGERS: [V3; 3] = [[3.1, -0.4, -1.4], [1.6, -0.7, -3.1], [-0.4, -0.8, -3.4]];

fn tall_of(sp: &Shape) -> f64 {
    let bones = mirrored(&joints(sp), 1.0);
    let head = bones.iter().find(|b| b.name == "head").expect("a head").at;
    head[1] + 0.45 * sp.n("head", f64::NAN)
}

/// The mesh of a look, and the scale its clips move the pelvis by.
pub fn mesh(look: &Look, bodies: &Bodies) -> Option<BodyMesh> {
    let sp = dragon_of(look, bodies)?;
    let s = look.height / tall_of(&sp);
    let canonical = mirrored(&joints(&sp), 1.0);
    let index = index_of(&canonical);
    let at = |name: &str| canonical[index[name]].at;
    let tip = tipper(&sp);
    let build = 0.85 + 0.3 * look.build;
    let limb = 0.85 + 0.3 * look.limbs;
    let big = sp.n("head", f64::NAN) * (0.8 + 0.4 * look.head);
    let (scales, belly, horn, dark) = (tag("scales"), tag("belly"), tag("horns"), tag("dark"));
    let ridge = scales.shade_clamped(0.7);
    let mut out = MeshOut::new(index.clone());
    let painter = Painter::for_frame(look, bodies, AREA_GROUPS, look.height / s);
    out.paint = Box::new(move |area, tone, at| painter.paint(area, tone, at));
    let scaled_by = |angle: f64| {
        if angle.abs() < 0.9 {
            belly.clone()
        } else if angle.abs() > 2.5 {
            ridge.clone()
        } else {
            scales.clone()
        }
    };
    let (h, l, span) = (sp.n("H", f64::NAN), sp.n("L", f64::NAN), sp.n("span", f64::NAN));
    let hz = -l / 2.0;
    let dir = tipped_dir(&tip, [0.0, 0.0, 1.0]);

    // The body, rump to chest, a ring at a time, tipped with the rest; the neck along its bones.
    let two =
        |a: &str, wa: f64, b: &str, wb: f64| -> Bones { vec![(a.to_string(), wa), (b.to_string(), wb)] };
    let trunk_rows: [(f64, f64, f64, f64, Bones); 7] = [
        (-0.14, 0.05, 0.42, 0.45, bone("pelvis")),
        (0.0, 0.0, 0.8, 0.85, bone("pelvis")),
        (0.3, -0.05, 0.95, 1.0, two("pelvis", 0.4, "spine_01", 0.6)),
        (0.55, -0.1, 1.0, 1.08, two("spine_01", 0.5, "spine_02", 0.5)),
        (0.8, -0.1, 1.0, 1.12, two("spine_02", 0.5, "spine_03", 0.5)),
        (1.0, -0.05, 0.9, 1.0, bone("spine_03")),
        (1.12, 0.15, 0.6, 0.62, two("spine_03", 0.5, "neck_01", 0.5)),
    ];
    let trunk: Vec<Ring> = trunk_rows
        .iter()
        .map(|(t, dy, rx, rz, bones)| {
            Ring::new(
                tip([0.0, h + 0.5 - rz * build + dy, hz + t * l]),
                dir,
                rx * build,
                rz * build,
                bones.clone(),
            )
        })
        .collect();
    out.tube(&trunk, 12, &|_, angle| scaled_by(angle), &TubeOpts::default());
    let neck_names = ["spine_03", "neck_01", "neck_02", "neck_03", "head"];
    let neck_points: Vec<V3> = neck_names
        .iter()
        .enumerate()
        .map(|(i, n)| if i > 0 { at(n) } else { add(at(n), mul(dir, -0.3)) })
        .collect();
    let thick = sp.n("neck", f64::NAN).powf(0.3);
    out.path(
        &neck_points,
        &[0.6, 0.5, 0.42, 0.36, 0.3].map(|r| r * build * thick),
        10,
        &|_, angle| scaled_by(angle),
        &|i| two(neck_names[i.saturating_sub(1)], 0.4, neck_names[i], 0.6),
        &PathOpts::carried(),
    );

    // The head: a long snout ahead of the skull, tipped down a little, the jaw on its own bone.
    let face = tipped_dir(&tip, [0.0, -0.22, 1.0]);
    let head_at = at("head");
    let hp = |x: f64, dy: f64, dz: f64| add(head_at, mul(add([x, dy, 0.0], mul(face, dz)), big));
    let head_ring = |dz: f64, dy: f64, rx: f64, rz: f64, bones: Bones| {
        Ring::new(hp(0.0, dy, dz), face, rx * big, rz * big, bones)
    };
    let skull: Vec<Ring> = [
        [-0.35, 0.05, 0.22, 0.22],
        [-0.15, 0.06, 0.4, 0.36],
        [0.2, 0.04, 0.38, 0.32],
        [0.65, -0.02, 0.28, 0.22],
        [1.15, -0.05, 0.22, 0.17],
        [1.6, -0.07, 0.17, 0.13],
    ]
    .iter()
    .map(|&[dz, dy, rx, rz]| head_ring(dz, dy, rx, rz, bone("head")))
    .collect();
    out.tube(
        &skull,
        10,
        &|band, angle| {
            if band >= 2 && angle.abs() < 1.0 {
                belly.clone()
            } else {
                scaled_by(angle)
            }
        },
        &TubeOpts {
            end_color: Some(dark.clone()),
            ..TubeOpts::default()
        },
    );
    let jaw: Vec<Ring> = [
        [0.0, -0.2, 0.33, 0.2],
        [0.6, -0.26, 0.27, 0.15],
        [1.15, -0.27, 0.2, 0.11],
        [1.55, -0.27, 0.14, 0.08],
    ]
    .iter()
    .map(|&[dz, dy, rx, rz]| head_ring(dz, dy, rx, rz, bone("jaw")))
    .collect();
    out.tube(
        &jaw,
        8,
        &|_, angle| {
            if angle.abs() < 1.2 {
                belly.clone()
            } else {
                scales.clone()
            }
        },
        &TubeOpts::default(),
    );
    // Horns of a kind the old client didn't know would have broken it; they're left off.
    let horns: Option<&[[f64; 4]]> = match sp.text("horns") {
        Some("swept") => Some(&[
            [0.22, 0.3, -0.05, 0.13],
            [0.36, 0.55, -0.6, 0.09],
            [0.42, 0.68, -1.25, 0.05],
            [0.4, 0.82, -1.7, 0.008],
        ]),
        Some("short") => Some(&[
            [0.2, 0.28, -0.05, 0.1],
            [0.3, 0.45, -0.45, 0.06],
            [0.33, 0.55, -0.8, 0.008],
        ]),
        _ => None,
    };
    for side in [-1.0, 1.0] {
        out.gem(
            hp(side * 0.3, 0.14, 0.35),
            0.06 * big,
            &tag("eyes"),
            &bone("head"),
        );
        out.gem(hp(side * 0.33, 0.15, 0.37), 0.025 * big, &dark, &bone("head"));
        // Teeth down the upper jaw.
        for dz in [0.7, 1.0, 1.3] {
            out.path(
                &[hp(side * 0.17, -0.12, dz), hp(side * 0.17, -0.26, dz + 0.03)],
                &[0.035 * big, 0.004 * big],
                4,
                &|_, _| tag("teeth"),
                &|_| bone("head"),
                &PathOpts::capped(),
            );
        }
        if let Some(horns) = horns {
            let points: Vec<V3> = horns.iter().map(|&[x, dy, dz, _]| hp(side * x, dy, dz)).collect();
            let radii: Vec<f64> = horns.iter().map(|r| r[3] * big).collect();
            out.path(
                &points,
                &radii,
                6,
                &|_, _| horn.clone(),
                &|_| bone("head"),
                &PathOpts::carried(),
            );
        }
    }

    // Spines down the back of the neck, the back and the tail.
    let spine = |out: &mut MeshOut, base: V3, up: V3, size: f64, bones: &Bones| {
        out.path(
            &[base, add(base, mul(up, size))],
            &[0.16 * size, 0.01],
            4,
            &|_, _| horn.clone(),
            &|_| bones.clone(),
            &PathOpts::deep(vec![0.05 * size, 0.005]),
        );
    };
    let upward = tipped_dir(&tip, [0.0, 1.0, -0.5]);
    let lifted = tipped_dir(&tip, [0.0, 1.0, 0.0]);
    for (ring, row) in trunk.iter().zip(&trunk_rows).skip(1).take(5) {
        spine(
            &mut out,
            add(ring.center, mul(lifted, ring.rz * 0.92)),
            upward,
            0.55,
            &row.4,
        );
    }
    for (i, n) in ["neck_01", "neck_02", "neck_03"].iter().enumerate() {
        let i = i as f64;
        spine(
            &mut out,
            add(at(n), [0.0, 0.38 - i * 0.05, -0.12]),
            [0.0, 0.7, -0.7],
            0.45 - i * 0.07,
            &bone(n),
        );
    }

    // The tail, tapering along its bones, with a spade or a sting at the end.
    let tail_points: Vec<V3> = TAIL.iter().chain(["tail_end"].iter()).map(|n| at(n)).collect();
    let tail_radii = [0.48, 0.4, 0.31, 0.23, 0.16, 0.1, 0.05].map(|r| r * build);
    out.path(
        &tail_points,
        &tail_radii,
        8,
        &|_, angle| scaled_by(angle),
        &|i| bone(TAIL[i.min(TAIL.len() - 1)]),
        &PathOpts::carried(),
    );
    for (i, p) in tail_points.iter().take(5).enumerate() {
        spine(
            &mut out,
            add(*p, [0.0, tail_radii[i] * 0.9, 0.0]),
            [0.0, 0.8, -0.6],
            0.4 - i as f64 * 0.06,
            &bone(TAIL[i]),
        );
    }
    let end = at("tail_end");
    let along = sub(end, at("tail_06"));
    let forth = mul(along, 1.0 / hypot(&along));
    if sp.text("tip") == Some("spade") {
        // A flat diamond, both faces drawn.
        let (a, b, lft, rgt) = (
            sub(end, mul(forth, 0.1)),
            add(end, mul(forth, 0.85)),
            add(end, [0.38, 0.0, 0.25 * forth[2]]),
            add(end, [-0.38, 0.0, 0.25 * forth[2]]),
        );
        let b6 = bone("tail_06");
        let inside = add(end, [0.0, 1.0, 0.0]);
        for toward in [false, true] {
            out.face([a, lft, b], &horn, &b6, inside, None, toward);
            out.face([a, b, rgt], &horn, &b6, inside, None, toward);
        }
    } else {
        out.path(
            &[
                sub(end, mul(forth, 0.1)),
                add(end, add(mul(forth, 0.5), [0.0, 0.15, 0.0])),
                add(end, add(mul(forth, 0.8), [0.0, 0.45, 0.0])),
            ],
            &[0.14, 0.08, 0.005],
            6,
            &|_, _| horn.clone(),
            &|_| bone("tail_06"),
            &PathOpts::carried(),
        );
    }

    // Wings: the arm, three fingers, and skin between them and back to the flank, both faces drawn.
    let membrane = belly.shade_clamped(0.85);
    for side in ["l", "r"] {
        let x = if side == "l" { 1.0 } else { -1.0 };
        let n = |name: &str| format!("{name}_{side}");
        let (sh, el, wr) = (at(&n("wing_01")), at(&n("wing_02")), at(&n("wing_03")));
        let tips: Vec<V3> = FINGERS
            .iter()
            .map(|f| add(wr, mul(tipped_dir(&tip, [x * f[0], f[1], f[2]]), span)))
            .collect();
        let flank = tip([x * 0.75, h + 0.05, hz + 0.15 * l]);
        let (ws, we, ww, wf) = (
            bone(&n("wing_01")),
            bone(&n("wing_02")),
            bone(&n("wing_03")),
            bone("spine_01"),
        );
        let arm = [&ws, &ws, &we, &ww];
        out.path(
            &[add(sh, [-x * 0.3, -0.25, 0.0]), sh, el, wr],
            &[0.3, 0.24, 0.17, 0.11].map(|r| r * limb),
            8,
            &|_, angle| scaled_by(angle),
            &|i| arm[i].clone(),
            &PathOpts::carried(),
        );
        for f in &tips {
            out.path(
                &[wr, lerp(wr, *f, 0.5), *f],
                &[0.08 * limb, 0.05 * limb, 0.01],
                5,
                &|_, _| ridge.clone(),
                &|_| ww.clone(),
                &PathOpts::capped(),
            );
        }
        out.path(
            &[wr, add(wr, tipped_dir(&tip, [x * 0.05, 0.25, 0.35]))],
            &[0.08, 0.005],
            5,
            &|_, _| horn.clone(),
            &|_| ww.clone(),
            &PathOpts::capped(),
        );
        // Each edge between tips sags in toward the wrist, a scallop.
        let mut edge = tips.clone();
        edge.push(flank);
        let mut corners: Vec<(V3, &Bones)> = vec![(wr, &ww)];
        for (i, p) in edge.iter().enumerate() {
            corners.push((*p, if i < 3 { &ww } else { &wf }));
            if let Some(next) = edge.get(i + 1) {
                let toward = if i < 2 { wr } else { lerp(wr, el, 0.5) };
                corners.push((
                    lerp(lerp(*p, *next, 0.5), toward, 0.28),
                    if i < 2 { &ww } else { &we },
                ));
            }
        }
        let above = add(wr, [0.0, 3.0, 0.0]);
        let mut panel = |a: (V3, &Bones), b: (V3, &Bones), cc: (V3, &Bones)| {
            for toward in [false, true] {
                out.face(
                    [a.0, b.0, cc.0],
                    &membrane,
                    a.1,
                    above,
                    Some([a.1, b.1, cc.1]),
                    toward,
                );
            }
        };
        for i in 1..corners.len() - 1 {
            panel(corners[0], corners[i], corners[i + 1]);
        }
        // From the wrist back to the elbow and the shoulder, down to the flank.
        panel((wr, &ww), (flank, &wf), (el, &we));
        panel((el, &we), (flank, &wf), (sh, &ws));
    }

    // Legs, each a row of [point, radius, bones], with claws.
    let leg = |out: &mut MeshOut, rows: Vec<(V3, f64, Bones)>| {
        let n = rows.len();
        let points: Vec<V3> = rows.iter().map(|r| r.0).collect();
        let radii: Vec<f64> = rows.iter().map(|r| 1.35 * r.1 * limb * build).collect();
        out.path(
            &points,
            &radii,
            8,
            &|band, _| {
                if band + 3 >= n {
                    scales.shade_clamped(0.85)
                } else {
                    scales.clone()
                }
            },
            &|i| rows[i].2.clone(),
            &PathOpts::carried(),
        );
    };
    let claws = |out: &mut MeshOut, base: V3, name: &str, x: f64| {
        for spread in [-0.18, 0.0, 0.18] {
            out.path(
                &[
                    add(base, [spread + x * 0.04, 0.05, 0.12]),
                    add(base, [spread * 1.4 + x * 0.06, 0.0, 0.5]),
                ],
                &[0.07, 0.008],
                5,
                &|_, _| horn.clone(),
                &|_| bone(name),
                &PathOpts::capped(),
            );
        }
    };
    for side in ["l", "r"] {
        let n = |name: &str| format!("{name}_{side}");
        let x = if side == "l" { 1.0 } else { -1.0 };
        if four(&sp) {
            let (ua, la, ha) = (n("upperarm"), n("lowerarm"), n("hand"));
            leg(
                &mut out,
                vec![
                    (
                        add(at(&ua), [-x * 0.35, 0.35, 0.0]),
                        0.5,
                        two("spine_03", 0.6, &ua, 0.4),
                    ),
                    (at(&ua), 0.45, bone(&ua)),
                    (lerp(at(&ua), at(&la), 0.5), 0.36, bone(&ua)),
                    (at(&la), 0.27, two(&ua, 0.5, &la, 0.5)),
                    (lerp(at(&la), at(&ha), 0.5), 0.22, bone(&la)),
                    (at(&ha), 0.22, two(&la, 0.5, &ha, 0.5)),
                    (add(at(&ha), [0.0, -0.15, 0.25]), 0.2, bone(&ha)),
                ],
            );
            claws(&mut out, add(at(&ha), [0.0, -0.3, 0.2]), &ha, x);
        }
        let thick = if sp.num("legs") == Some(2.0) { 1.2 } else { 1.0 };
        let (th, ca, fo, ba) = (n("thigh"), n("calf"), n("foot"), n("ball"));
        leg(
            &mut out,
            vec![
                (
                    add(at(&th), [-x * 0.3, 0.35, 0.0]),
                    0.62 * thick,
                    two("pelvis", 0.6, &th, 0.4),
                ),
                (at(&th), 0.58 * thick, bone(&th)),
                (lerp(at(&th), at(&ca), 0.5), 0.46 * thick, bone(&th)),
                (at(&ca), 0.3 * thick, two(&th, 0.5, &ca, 0.5)),
                (lerp(at(&ca), at(&fo), 0.5), 0.22 * thick, bone(&ca)),
                (at(&fo), 0.2 * thick, two(&ca, 0.5, &fo, 0.5)),
                (at(&ba), 0.17 * thick, two(&fo, 0.5, &ba, 0.5)),
            ],
        );
        claws(&mut out, at(&ba), &ba, x);
    }

    Some(scaled(out, &canonical, s, false))
}

/// Turns `name_l` by `[x, y, z]` and `name_r` by its mirror, `[x, -y, -z]`.
fn both(q: &mut Pose, name: &str, [x, y, z]: V3) {
    q.turn(&format!("{name}_l"), [x, y, z]);
    q.turn(&format!("{name}_r"), [x, -y, -z]);
}

/// The wings: folded along the body by `fold` (0 spread, 1 folded), raised by `lift` (radians, up
/// positive), each part lagging the one before by `lag` of a flap.
fn wings(q: &mut Pose, fold: f64, lift: f64, lag: f64) {
    both(q, "wing_01", [0.0, 1.05 * fold, -0.75 * fold + lift]);
    both(q, "wing_02", [0.0, 1.5 * fold, 0.35 * fold + lift * lag]);
    both(q, "wing_03", [0.0, 1.25 * fold, -0.2 * fold + lift * lag * 0.6]);
}

/// The legs' turns for a gait at phase `u`: each swings `swing` radians at its own phase, folding
/// as it comes forward by `lift`.
fn gait(q: &mut Pose, u: f64, swing: f64, lift: f64, phases: &[(&str, f64)]) {
    for (leg, at) in phases {
        let a = TAU * (u + at);
        let angle = swing * a.sin();
        let fold = lift * (-a.cos()).max(0.0);
        let side = if leg.ends_with('l') { "l" } else { "r" };
        if leg.starts_with("front") {
            q.turn(&format!("upperarm_{side}"), [angle, 0.0, 0.0])
                .turn(&format!("lowerarm_{side}"), [fold, 0.0, 0.0])
                .turn(&format!("hand_{side}"), [fold * 0.5, 0.0, 0.0]);
        } else {
            q.turn(&format!("thigh_{side}"), [angle - fold * 0.3, 0.0, 0.0])
                .turn(&format!("calf_{side}"), [fold * 0.8, 0.0, 0.0])
                .turn(&format!("foot_{side}"), [-fold * 0.8, 0.0, 0.0]);
        }
    }
}

fn tail_sway(q: &mut Pose, u: f64, amount: f64, lift: f64) {
    for (i, n) in TAIL.iter().enumerate() {
        q.turn(n, [lift, amount * (TAU * u - 0.7 * i as f64).sin(), 0.0]);
    }
}

fn neck_bend(q: &mut Pose, x: f64, y: f64) {
    q.turn("neck_01", [x * 0.4, y * 0.3, 0.0])
        .turn("neck_02", [x * 0.35, y * 0.35, 0.0])
        .turn("neck_03", [x * 0.25, y * 0.35, 0.0]);
}

const FOUR_WALK: [(&str, f64); 4] = [
    ("back_l", 0.0),
    ("front_l", 0.25),
    ("back_r", 0.5),
    ("front_r", 0.75),
];
const TWO_WALK: [(&str, f64); 2] = [("back_l", 0.0), ("back_r", 0.5)];
const GALLOP: [(&str, f64); 4] = [
    ("back_l", 0.0),
    ("back_r", 0.08),
    ("front_l", 0.5),
    ("front_r", 0.58),
];

/// How long each clip lasts, its pose at each moment, and its speed along the ground in the
/// species' own feet a second; a breath also says when the breath comes out, in seconds.
fn dragon_poses(sp: &Shape) -> Vec<Posed> {
    let h = sp.n("H", f64::NAN);
    let tilt = sp.n("tilt", f64::NAN);
    let k = h / 4.0;
    let four = four(sp);
    let walk_legs = move |q: &mut Pose, u: f64, swing: f64, lift: f64| {
        gait(q, u, swing, lift, if four { &FOUR_WALK } else { &TWO_WALK });
    };
    let mut clips = vec![
        Posed::new("Idle_Loop", 4.0, 0.0, move |t| {
            let u = t / 4.0;
            let mut q = Pose::default();
            wings(&mut q, 1.0, 0.05 * (TAU * u).sin(), 0.0);
            neck_bend(&mut q, 0.05 * (TAU * u).sin(), 0.15 * (TAU * u * 0.5).sin());
            q.turn("spine_02", [0.02 * (TAU * u * 2.0).sin(), 0.0, 0.0]);
            tail_sway(&mut q, u, 0.08, 0.0);
            q.lift([0.0, 0.02 * k * (TAU * u * 2.0).sin(), 0.0]);
            q
        }),
        Posed::new("Walk_Loop", 1.6, 4.0 * k, move |t| {
            let u = t / 1.6;
            let mut q = Pose::default();
            walk_legs(&mut q, u, 0.3, 0.6);
            wings(&mut q, 1.0, 0.0, 0.0);
            neck_bend(&mut q, 0.05 * (TAU * u * 2.0).sin(), 0.08 * (TAU * u).sin());
            q.turn("pelvis", [0.0, 0.0, 0.04 * (TAU * u).sin()]);
            tail_sway(&mut q, u, 0.15, 0.0);
            q.lift([0.0, -0.04 * k * (TAU * u * 2.0).cos(), 0.0]);
            q
        }),
        Posed::new("Run_Fwd_Loop", 0.8, 14.0 * k, move |t| {
            let u = t / 0.8;
            let flex = (TAU * u).sin();
            let mut q = Pose::default();
            if four {
                gait(&mut q, u, 0.55, 0.9, &GALLOP);
            } else {
                walk_legs(&mut q, u, 0.6, 1.0);
            }
            wings(&mut q, 0.55, 0.15 + 0.1 * flex, 0.5);
            q.turn("spine_01", [-0.08 * flex, 0.0, 0.0]);
            neck_bend(&mut q, 0.25 + 0.05 * flex, 0.0);
            tail_sway(&mut q, u, 0.08, -0.05);
            q.lift([0.0, 0.12 * k * (TAU * u - 1.0).sin(), 0.0]);
            q
        }),
        // A snap: the neck drawn back, then thrown forward and down, the jaw shutting at the end.
        Posed::new("Bite", 1.0, 0.0, move |t| {
            let u = t / 1.0;
            let back = hump(u, 0.0, 0.25, 0.3, 0.4);
            let strike = hump(u, 0.3, 0.45, 0.55, 0.95);
            let open = hump(u, 0.15, 0.3, 0.42, 0.5);
            let mut q = Pose::default();
            wings(&mut q, 1.0, 0.2 * back, 0.0);
            neck_bend(&mut q, -0.5 * back + 0.75 * strike, 0.0);
            q.turn("head", [-0.2 * strike, 0.0, 0.0])
                .turn("jaw", [0.8 * open, 0.0, 0.0]);
            walk_legs(&mut q, 0.0, 0.0, 0.0);
            tail_sway(&mut q, u, 0.1, 0.0);
            q.lift([0.0, -0.1 * strike * k, 0.5 * strike * k]);
            q
        }),
        // A sweep: the body turns, the tail swinging round from one side across to the other.
        Posed::new("Tail_Sweep", 1.5, 0.0, move |t| {
            let u = t / 1.5;
            let wind = hump(u, 0.0, 0.25, 0.3, 0.45);
            let swing = hump(u, 0.3, 0.55, 0.65, 1.0);
            let amount = 0.5 * wind - 0.75 * swing;
            let mut q = Pose::default();
            q.turn("pelvis", [0.0, -0.35 * amount, 0.0]);
            neck_bend(&mut q, 0.1, 0.5 * amount);
            wings(&mut q, 0.8, 0.2 * swing, 0.0);
            for (i, n) in TAIL.iter().enumerate() {
                q.turn(n, [0.05 * swing, amount * (0.6 + 0.12 * i as f64), 0.0]);
            }
            q.lift([0.0, -0.05 * swing * k, 0.0]);
            q
        }),
        // A roar: up off the front, wings spread and raised, head thrown back, jaw wide.
        Posed::new("Roar", 2.4, 0.0, move |t| {
            let u = t / 2.4;
            let up = hump(u, 0.0, 0.25, 0.75, 1.0);
            let open = hump(u, 0.15, 0.25, 0.7, 0.8);
            let shake = 0.05 * (TAU * u * 9.0).sin() * open;
            let mut q = Pose::default();
            wings(&mut q, 1.0 - up, 0.35 * up, 0.0);
            q.turn("spine_02", [-0.15 * up, 0.0, 0.0])
                .turn("spine_03", [-0.12 * up, 0.0, 0.0]);
            neck_bend(&mut q, -0.55 * up, shake * 3.0);
            q.turn("head", [-0.2 * up, 0.0, 0.0])
                .turn("jaw", [0.6 * open, 0.0, 0.0]);
            if four {
                both(&mut q, "upperarm", [-0.4 * up, 0.0, 0.0]);
            }
            both(&mut q, "thigh", [-0.1 * up, 0.0, 0.0]);
            tail_sway(&mut q, u, 0.12 * up, 0.0);
            q.lift([0.0, 0.05 * up * k, 0.0]);
            q
        }),
        Posed::new("Hit", 0.55, 0.0, move |t| {
            let q0 = hump(t / 0.55, 0.0, 0.2, 0.35, 1.0);
            let mut q = Pose::default();
            wings(&mut q, 1.0, 0.3 * q0, 0.0);
            neck_bend(&mut q, -0.35 * q0, 0.4 * q0);
            q.turn("spine_02", [0.0, 0.12 * q0, 0.06 * q0])
                .turn("jaw", [0.4 * q0, 0.0, 0.0]);
            tail_sway(&mut q, 0.0, 0.0, 0.0);
            q.lift([0.0, 0.0, -0.25 * q0 * k]);
            q
        }),
        // Down onto the belly, then over onto its side, the wings and neck going limp.
        Posed::new("Death", 2.2, 0.0, move |t| {
            let u = t / 2.2;
            let buckle = ease(u / 0.4);
            let roll = ease((u - 0.3) / 0.5);
            let mut q = Pose::default();
            if four {
                both(&mut q, "upperarm", [-0.5 * buckle, 0.0, 0.0]);
                both(&mut q, "lowerarm", [1.0 * buckle, 0.0, 0.0]);
            }
            both(&mut q, "thigh", [-0.5 * buckle, 0.0, 0.0]);
            both(&mut q, "calf", [1.1 * buckle, 0.0, 0.0]);
            both(&mut q, "foot", [-0.6 * buckle, 0.0, 0.0]);
            q.turn("pelvis", [tilt * buckle, 0.0, 0.9 * roll]);
            wings(&mut q, 1.0 - 0.4 * roll, -0.3 * roll, 0.0);
            neck_bend(&mut q, 0.5 * buckle, -0.6 * roll);
            q.turn("jaw", [0.4 * roll, 0.0, 0.0]);
            tail_sway(&mut q, 0.25, 0.3 * roll, 0.0);
            q.lift([0.0, -0.48 * h * buckle - 0.08 * h * roll, 0.0]);
            q
        }),
        // Flying: up off the ground, legs tucked, the wings beating, the tail out straight behind.
        Posed::new("Fly_Loop", 1.2, 20.0 * k, move |t| {
            let u = t / 1.2;
            let beat = (TAU * u).sin();
            let mut q = Pose::default();
            if four {
                both(&mut q, "upperarm", [-0.9, 0.0, 0.0]);
                both(&mut q, "lowerarm", [1.6, 0.0, 0.0]);
            }
            both(&mut q, "thigh", [0.9, 0.0, 0.0]);
            both(&mut q, "calf", [0.6, 0.0, 0.0]);
            both(&mut q, "foot", [0.4, 0.0, 0.0]);
            q.turn("pelvis", [tilt, 0.0, 0.0]);
            wings(&mut q, 0.0, 0.65 * beat, 0.6);
            neck_bend(&mut q, 0.35 - 0.05 * beat, 0.0);
            tail_sway(&mut q, u, 0.06, 0.1);
            q.lift([0.0, (0.9 + 0.12 * -beat) * h, 0.0]);
            q
        }),
    ];
    if sp.truthy("breath") {
        // Drawing breath (the head back and up, the chest lifting, wings half open), then fire:
        // the neck thrust forward and low, the jaw wide, the head sweeping across, then closing.
        let mut breath = Posed::new("Breath", 3.2, 0.0, move |t| {
            let u = t / 3.2;
            let draw = hump(u, 0.0, 0.2, 0.25, 0.32);
            let blow = hump(u, 0.25, 0.32, 0.82, 0.92);
            let open = hump(u, 0.26, 0.31, 0.83, 0.9);
            let sweep = (TAU * ((u - 0.3) / 0.55) * 0.5 - PI / 2.0).sin() * blow;
            let mut q = Pose::default();
            wings(&mut q, 1.0 - 0.5 * draw - 0.3 * blow, 0.35 * draw, 0.0);
            q.turn("spine_02", [-0.12 * draw + 0.05 * blow, 0.0, 0.0])
                .turn("spine_03", [-0.12 * draw, 0.0, 0.0]);
            neck_bend(&mut q, -0.6 * draw + 0.45 * blow, 0.7 * sweep);
            q.turn("head", [0.25 * draw - 0.15 * blow, 0.2 * sweep, 0.0])
                .turn("jaw", [0.55 * open, 0.0, 0.0]);
            if four {
                both(&mut q, "upperarm", [-0.15 * draw, 0.0, 0.0]);
            }
            tail_sway(&mut q, u, 0.1, 0.0);
            q.lift([0.0, 0.05 * draw * k, -0.15 * blow * k]);
            q
        });
        breath.breath = Some([0.32 * 3.2, 0.85 * 3.2]);
        clips.push(breath);
    } else {
        // A wyvern stabs with its tail, up over its back and down ahead of it.
        clips.push(Posed::new("Sting", 1.3, 0.0, move |t| {
            let u = t / 1.3;
            let raise = hump(u, 0.0, 0.35, 0.45, 0.6);
            let stab = hump(u, 0.4, 0.55, 0.65, 1.0);
            let mut q = Pose::default();
            for (i, n) in TAIL.iter().enumerate() {
                q.turn(
                    n,
                    [
                        -(0.35 * raise + 0.5 * stab) * if i < 2 { 0.5 } else { 1.0 },
                        0.0,
                        0.0,
                    ],
                );
            }
            wings(&mut q, 0.7, 0.3 * raise, 0.0);
            neck_bend(&mut q, 0.2 * stab - 0.2 * raise, 0.0);
            q.turn("spine_01", [0.1 * stab, 0.0, 0.0])
                .lift([0.0, -0.05 * stab * k, 0.2 * stab * k]);
            q
        }));
    }
    clips
}

/// A look's clips.
pub fn clips(look: &Look, bodies: &Bodies) -> Vec<Posed> {
    dragon_of(look, bodies).map_or_else(Vec::new, |sp| dragon_poses(&sp))
}

/// The clip for each creature role.
pub fn roles(look: &Look, bodies: &Bodies) -> Roles {
    let Some(sp) = dragon_of(look, bodies) else {
        return Vec::new();
    };
    let breath = sp.truthy("breath");
    vec![
        ("idle", Some("Idle_Loop")),
        ("walk", Some("Walk_Loop")),
        ("run", Some("Run_Fwd_Loop")),
        ("fly", Some("Fly_Loop")),
        ("attack", Some("Bite")),
        ("bigAttack", Some(if breath { "Tail_Sweep" } else { "Sting" })),
        ("cast", None),
        ("shoot", None),
        ("breath", breath.then_some("Breath")),
        ("battleCry", Some("Roar")),
        ("hit", Some("Hit")),
        ("death", Some("Death")),
    ]
}

#[cfg(test)]
#[test]
fn dragons_are_built_and_posed_as_the_old_client_did() {
    super::tests::check(&["dragon"]);
}
