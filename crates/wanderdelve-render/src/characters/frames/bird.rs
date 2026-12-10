//! Birds, a port of the old client's `character/bird.js`: a feathered body on two legs, wings
//! folded along its sides on the ground and spread to fly. The body tips up from the hips by the
//! species' `tilt`, a neck rising to a round head with a beak; a `jaw` bone opens the lower half, a
//! `mouth` bone sits at the beak's tip. Each wing is a shoulder, elbow and wrist, built spread wide;
//! clips fold it back along the body and squeeze it shorter there.
//!
//! A look gives its height (standing, to the top of its head), build (stouter or slighter), head
//! (its head's size) and its coloration. Shapes are in the species' own units, scaled so the head's
//! top is at the look's height. Each faces +z, its left toward +x.
//!
//! Species settings: tilt (radians the body rises from level), hip (how high the hips are), body
//! (its length), fat (its thickness), neck (its length), span (each wing's length from the
//! shoulder), chord (the wing's depth front to back), fingers (feathers splayed at the wing's tip),
//! beak (hook, straight, short), and features: bald and ruff, whiteHead, disk and tufts, comb and
//! plume, flipper (wings that don't fold), flightless.

use std::f64::consts::PI;

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::super::math::{V3, add, lerp, mul};
use super::super::mesh::{Bones, MeshOut, Paint, PathOpts, Ring, TubeOpts};
use super::super::paint::Painter;
use super::{
    Joint, Pose, Posed, Roles, Shape, TAU, ease, hump, index_of, joint, mirrored, scaled, shape_of, tag,
};

/// The areas its faces are tagged with, in named groups.
const AREA_GROUPS: &[(&str, &[&str])] = &[(
    "everything",
    &["plumage", "belly", "beak", "eyes", "dark", "comb"],
)];

/// The head's radius, for a head of size 1.
const HEAD: f64 = 0.3;

fn shape(look: &Look, bodies: &Bodies) -> Option<Shape> {
    shape_of(bodies, &look.body, &["bird"], "crow")
}

/// The body's direction from the hips, rising by tilt.
fn along(sp: &Shape) -> V3 {
    let tilt = sp.n("tilt", f64::NAN);
    [0.0, tilt.sin(), tilt.cos()]
}

/// The pelvis's height: above the hips, and high enough that an upright body clears the ground.
fn rest_height(sp: &Shape) -> f64 {
    let (hip, body, fat, tilt) = (
        sp.n("hip", f64::NAN),
        sp.n("body", f64::NAN),
        sp.n("fat", f64::NAN),
        sp.n("tilt", f64::NAN),
    );
    (hip + 0.2).max(body * 0.5 * tilt.sin() + fat * 0.15)
}

fn beak_length(sp: &Shape) -> f64 {
    match sp.text("beak") {
        Some("hook") => 0.32,
        Some("straight") => 0.38,
        Some("short") => 0.18,
        _ => f64::NAN,
    }
}

/// The skeleton, in the species' own units.
fn joints(sp: &Shape) -> Vec<Joint> {
    let d = along(sp);
    let (body, neck, w, span, hip) = (
        sp.n("body", f64::NAN),
        sp.n("neck", f64::NAN),
        sp.n("fat", f64::NAN),
        sp.n("span", f64::NAN),
        sp.n("hip", f64::NAN),
    );
    let p = [0.0, rest_height(sp), 0.0];
    let c = add(p, mul(d, body * 0.55));
    let n = add(p, mul(d, body * 0.85));
    let h = add(n, [0.0, neck + 0.1, 0.12 + 0.25 * neck]);
    let s = add(c, [w * 0.95, 0.1, 0.0]);
    vec![
        joint("root", None, [0.0, 0.0, 0.0]),
        joint("pelvis", Some("root"), p),
        joint("spine_01", Some("pelvis"), c),
        joint("neck", Some("spine_01"), n),
        joint("head", Some("neck"), h),
        joint("jaw", Some("head"), add(h, [0.0, -0.05, HEAD * 0.8])),
        joint(
            "mouth",
            Some("head"),
            add(h, [0.0, -0.05, HEAD + beak_length(sp)]),
        ),
        joint("tail", Some("pelvis"), add(p, mul(d, -body * 0.4))),
        joint("wing_01_l", Some("spine_01"), s),
        joint("wing_02_l", Some("wing_01_l"), add(s, [span * 0.3, 0.0, -0.05])),
        joint("wing_03_l", Some("wing_02_l"), add(s, [span * 0.6, 0.0, 0.0])),
        joint("thigh_l", Some("pelvis"), [0.25 * w / 0.45, hip, 0.05]),
        joint("shin_l", Some("thigh_l"), [0.27 * w / 0.45, hip * 0.5, -0.12]),
        joint("foot_l", Some("shin_l"), [0.27 * w / 0.45, 0.06, 0.02]),
    ]
}

/// The top of its head, in its own units.
fn top_of(sp: &Shape) -> f64 {
    joints(sp)
        .iter()
        .find(|(n, _, _)| n == "head")
        .map_or(f64::NAN, |(_, _, at)| at[1])
        + HEAD
}

fn b(name: &str) -> Bones {
    vec![(name.to_string(), 1.0)]
}

/// The mesh of a look, scaled so the top of its head is at the look's height.
pub fn mesh(look: &Look, bodies: &Bodies) -> Option<BodyMesh> {
    let sp = shape(look, bodies)?;
    let s = look.height / top_of(&sp);
    let canonical = mirrored(&joints(&sp), 1.0);
    let index = index_of(&canonical);
    let at = |name: &str| canonical[index[name]].at;
    let build = 0.85 + 0.3 * look.build;
    let big = 0.8 + 0.4 * look.head;
    let (plume, belly, horn, dark) = (tag("plumage"), tag("belly"), tag("beak"), tag("dark"));
    let red = tag("comb");
    let mut out = MeshOut::new(index.clone());
    let painter = Painter::for_frame(look, bodies, AREA_GROUPS, look.height / s);
    out.paint = Box::new(move |area, tone, at| painter.paint(area, tone, at));
    let d = along(&sp);
    let (p, n, h) = (at("pelvis"), at("neck"), at("head"));
    let (tilt, body, fat, span, chord) = (
        sp.n("tilt", f64::NAN),
        sp.n("body", f64::NAN),
        sp.n("fat", f64::NAN),
        sp.n("span", f64::NAN),
        sp.n("chord", f64::NAN),
    );
    let (bald, white_head, disk, flipper) = (
        sp.truthy("bald"),
        sp.truthy("whiteHead"),
        sp.truthy("disk"),
        sp.truthy("flipper"),
    );
    // A flat piece seen from both sides, fanned from its first corner.
    let flat = |out: &mut MeshOut, corners: &[(V3, Bones)], color: &Paint, side: V3| {
        for i in 1..corners.len() - 1 {
            let tri = [&corners[0], &corners[i], &corners[i + 1]];
            for toward in [false, true] {
                out.face(
                    tri.map(|c| c.0),
                    color,
                    &tri[0].1,
                    add(tri[0].0, side),
                    Some([&tri[0].1, &tri[1].1, &tri[2].1]),
                    toward,
                );
            }
        }
    };

    // The body, tail end to the neck, paler beneath.
    let w = fat * build;
    let ring =
        |k: f64, r: f64, bones: Bones| Ring::new(add(p, mul(d, body * k)), d, w * r, w * r * 0.95, bones);
    let underside = |angle: f64| angle.abs() < 1.2;
    let rings = vec![
        ring(-0.5, 0.12, b("pelvis")),
        ring(-0.35, 0.6, b("pelvis")),
        ring(-0.1, 0.95, b("pelvis")),
        ring(0.25, 1.0, vec![("pelvis".into(), 0.5), ("spine_01".into(), 0.5)]),
        ring(0.55, 0.92, b("spine_01")),
        ring(0.78, 0.7, b("spine_01")),
        ring(0.9, 0.45, vec![("spine_01".into(), 0.5), ("neck".into(), 0.5)]),
    ];
    out.tube(
        &rings,
        12,
        &|_, angle| {
            if underside(angle) {
                if bald || white_head {
                    plume.shade_clamped(1.15)
                } else {
                    belly.clone()
                }
            } else {
                plume.clone()
            }
        },
        &TubeOpts::default(),
    );
    // The neck up to the head.
    let neck_color = if white_head {
        belly.clone()
    } else if bald {
        belly.shade_clamped(0.95)
    } else {
        plume.clone()
    };
    let nr = if bald { 0.13 } else { 0.22 };
    let neck_bones = [
        b("neck"),
        vec![("neck".into(), 0.5), ("head".into(), 0.5)],
        b("head"),
    ];
    out.path(
        &[n, lerp(n, h, 0.5), h],
        &[w * 0.45, nr * big, 0.2 * big],
        8,
        &|_, _| neck_color.clone(),
        &|i| neck_bones[i].clone(),
        &PathOpts::capped(),
    );
    if sp.truthy("ruff") {
        let mut rings: Vec<Ring> = [0.3, 0.6, 0.9]
            .iter()
            .enumerate()
            .map(|(i, &k)| {
                let r = w * k * 0.9 + 0.05;
                Ring::new(
                    lerp(n, h, 0.1 + 0.08 * i as f64),
                    [0.0, 1.0, 0.2],
                    r,
                    r,
                    b("neck"),
                )
            })
            .collect();
        rings.reverse();
        let ruff = plume.shade_clamped(1.6);
        out.tube(&rings, 10, &|_, _| ruff.clone(), &TubeOpts::default());
    }

    // The head, round, the beak forward of it, the lower half on the jaw.
    let head_color = if white_head || bald {
        belly.clone()
    } else {
        plume.clone()
    };
    let r = HEAD * big;
    let hb = b("head");
    let rings: Vec<Ring> = [-0.9, -0.5, 0.0, 0.5, 0.9]
        .iter()
        .map(|&k: &f64| {
            let round = (1.0 - k * k).sqrt();
            Ring::new(
                add(h, [0.0, 0.0, k * r]),
                [0.0, 0.0, 1.0],
                r * round * if disk { 1.15 } else { 1.0 },
                r * round,
                hb.clone(),
            )
        })
        .collect();
    out.tube(
        &rings,
        10,
        &|band, _| {
            if disk && band == 3 {
                belly.clone()
            } else {
                head_color.clone()
            }
        },
        &TubeOpts::default(),
    );
    let bl = beak_length(&sp);
    let hook = sp.text("beak") == Some("hook");
    let beak_base = add(h, [0.0, -0.04, r * 0.75]);
    let tip = add(h, [0.0, if hook { -0.16 } else { -0.07 }, r + bl]);
    let top: Vec<V3> = if hook {
        vec![
            beak_base,
            add(beak_base, [0.0, 0.02, bl * 0.6]),
            add(beak_base, [0.0, -0.02, bl * 0.95]),
            tip,
        ]
    } else {
        vec![beak_base, lerp(beak_base, tip, 0.5), tip]
    };
    let radii: Vec<f64> = (0..top.len())
        .map(|i| if i == top.len() - 1 { 0.01 } else { 0.11 * (1.0 - i as f64 / top.len() as f64) } * big)
        .collect();
    out.path(
        &top,
        &radii,
        6,
        &|_, _| horn.clone(),
        &|_| hb.clone(),
        &PathOpts::capped(),
    );
    let jaw_base = add(h, [0.0, -0.1, r * 0.75]);
    let lower = horn.shade_clamped(0.85);
    out.path(
        &[jaw_base, add(jaw_base, [0.0, -0.01, bl * 0.75])],
        &[0.07 * big, 0.01],
        5,
        &|_, _| lower.clone(),
        &|_| b("jaw"),
        &PathOpts::capped(),
    );
    // Eyes: on the sides, an owl's big and forward in a pale disk.
    for x in [-1.0, 1.0] {
        if disk {
            out.gem(
                add(h, [x * 0.14 * big, 0.04, r * 0.88]),
                0.09 * big,
                &tag("eyes"),
                &hb,
            );
            out.gem(
                add(h, [x * 0.14 * big, 0.04, r * 0.88 + 0.06]),
                0.04 * big,
                &dark,
                &hb,
            );
        } else {
            out.gem(
                add(h, [x * r * 0.78, 0.06, r * 0.45]),
                0.05 * big,
                &tag("eyes"),
                &hb,
            );
        }
        if sp.truthy("tufts") {
            flat(
                &mut out,
                &[
                    (add(h, [x * 0.12, r * 0.8, 0.0]), hb.clone()),
                    (add(h, [x * 0.3, r * 1.45, -0.05]), hb.clone()),
                    (add(h, [x * 0.24, r * 0.7, -0.1]), hb.clone()),
                ],
                &plume,
                [0.0, 0.0, -1.0],
            );
        }
    }
    if sp.truthy("comb") {
        for i in 0..4 {
            let i = f64::from(i);
            out.gem(
                add(h, [0.0, r * (0.95 + 0.1 * (i * 1.3).sin()), r * (0.6 - 0.35 * i)]),
                0.09 * big,
                &red,
                &hb,
            );
        }
        out.gem(add(h, [0.0, -0.2 * big, r * 0.75]), 0.08 * big, &red, &b("jaw"));
    }

    // The tail: a fan behind, or a chicken's plumes rising.
    let t = at("tail");
    let tb = b("tail");
    let back = [0.0, -(0.45f64.min(tilt.sin())), -1.0];
    let tail_end = add(t, mul(back, 0.5 + 0.2 * if span > 3.0 { 1.0 } else { 0.0 }));
    if sp.truthy("plume") {
        let color = plume.shade_clamped(0.6);
        for x in [-0.12, 0.0, 0.12] {
            out.path(
                &[
                    t,
                    add(t, [x, 0.5, -0.35]),
                    add(t, [x * 1.5, 0.75, -0.75]),
                    add(t, [x * 2.0, 0.55, -1.05]),
                ],
                &[0.12, 0.1, 0.07, 0.02],
                5,
                &|_, _| color.clone(),
                &|_| tb.clone(),
                &PathOpts::capped(),
            );
        }
    } else if !flipper {
        flat(
            &mut out,
            &[
                (add(t, [0.15 * w, 0.0, 0.0]), tb.clone()),
                (add(tail_end, [0.32 * w, 0.0, 0.0]), tb.clone()),
                (add(tail_end, [0.0, 0.0, -0.08]), tb.clone()),
                (add(tail_end, [-0.32 * w, 0.0, 0.0]), tb.clone()),
                (add(t, [-0.15 * w, 0.0, 0.0]), tb.clone()),
            ],
            &plume.shade_clamped(0.85),
            [0.0, -1.0, 0.0],
        );
    }

    let fingers = sp.n("fingers", 0.0);
    for side in ["l", "r"] {
        let x = if side == "l" { 1.0 } else { -1.0 };
        let bn = |name: &str| b(&format!("{name}_{side}"));
        let at_n = |name: &str| at(&format!("{name}_{side}"));
        // The wing: its leading edge along the bones, feathers back from it, the tip splayed into
        // fingers or swept to a point. A flipper is narrow.
        let (ws, we, ww) = (at_n("wing_01"), at_n("wing_02"), at_n("wing_03"));
        let end = add(ws, [x * span, 0.0, -chord * 0.25]);
        let top = plume.shade_clamped(0.95);
        let pinion = plume.shade_clamped(0.72);
        let wing_bones = [bn("wing_01"), bn("wing_02"), bn("wing_03"), bn("wing_03")];
        out.path(
            &[ws, we, ww, end],
            &[0.12, 0.09, 0.07, 0.02].map(|v| v * build),
            5,
            &|_, _| top.clone(),
            &|i| wing_bones[i].clone(),
            &PathOpts::capped(),
        );
        flat(
            &mut out,
            &[
                (ws, bn("wing_01")),
                (we, bn("wing_02")),
                (ww, bn("wing_03")),
                (add(ww, [0.0, 0.0, -chord]), bn("wing_03")),
                (add(we, [0.0, 0.0, -chord]), bn("wing_02")),
                (add(ws, [0.0, 0.0, -chord * 0.85]), bn("wing_01")),
            ],
            &top,
            [0.0, -1.0, 0.0],
        );
        if fingers != 0.0 && !fingers.is_nan() {
            let mut i = 0.0;
            while i < fingers {
                let f = i / (fingers - 1.0);
                let root = add(ww, [0.0, 0.0, -chord * (0.1 + 0.85 * f)]);
                let finger_tip = add(
                    ww,
                    [x * (span * 0.4 + 0.15 - 0.35 * f), 0.0, -chord * (0.25 + 0.9 * f)],
                );
                let half = 0.08 + 0.04 * (1.0 - f);
                flat(
                    &mut out,
                    &[
                        (add(root, [0.0, 0.0, half]), bn("wing_03")),
                        (finger_tip, bn("wing_03")),
                        (add(root, [0.0, 0.0, -half]), bn("wing_03")),
                    ],
                    &pinion,
                    [0.0, -1.0, 0.0],
                );
                i += 1.0;
            }
        } else {
            flat(
                &mut out,
                &[
                    (ww, bn("wing_03")),
                    (end, bn("wing_03")),
                    (
                        add(
                            lerp(ww, end, 0.45),
                            [0.0, 0.0, -chord * if flipper { 0.4 } else { 0.9 }],
                        ),
                        bn("wing_03"),
                    ),
                    (add(ww, [0.0, 0.0, -chord]), bn("wing_03")),
                ],
                if flipper { &top } else { &pinion },
                [0.0, -1.0, 0.0],
            );
        }

        // A leg: a feathered drumstick down to the ankle, a scaly shank, toes forward and one back.
        let (th, sh, ft) = (at_n("thigh"), at_n("shin"), at_n("foot"));
        let feathered = sp.truthy("feathered");
        let thigh_color = if feathered {
            plume.clone()
        } else {
            plume.shade_clamped(0.9)
        };
        let leg_bones = [bn("thigh"), bn("shin")];
        out.path(
            &[th, sh],
            &[0.17 * build, 0.08 * build],
            6,
            &|_, _| thigh_color.clone(),
            &|i| leg_bones[i].clone(),
            &PathOpts::capped(),
        );
        let shank_color = if feathered {
            plume.shade_clamped(1.1)
        } else {
            horn.clone()
        };
        let shank_bones = [bn("shin"), bn("foot")];
        out.path(
            &[sh, ft],
            &[0.055 * build, 0.045 * build],
            5,
            &|_, _| shank_color.clone(),
            &|i| shank_bones[i].clone(),
            &PathOpts::capped(),
        );
        let talon = hook || disk;
        if flipper {
            flat(
                &mut out,
                &[
                    (ft, bn("foot")),
                    (add(ft, [0.18, -0.03, 0.3]), bn("foot")),
                    (add(ft, [-0.18, -0.03, 0.3]), bn("foot")),
                ],
                &horn,
                [0.0, 1.0, 0.0],
            );
        } else {
            for [tx, tz] in [[0.15, 0.32], [0.0, 0.38], [-0.15, 0.32], [0.0, -0.18]] {
                let toe = add(ft, [tx * build, -0.04, tz * build]);
                out.path(
                    &[ft, toe],
                    &[0.04 * build, 0.025 * build],
                    4,
                    &|_, _| horn.clone(),
                    &|_| bn("foot"),
                    &PathOpts::capped(),
                );
                if talon {
                    out.path(
                        &[toe, add(toe, [0.0, -0.03, if tz > 0.0 { 0.07 } else { -0.07 }])],
                        &[0.025, 0.004],
                        4,
                        &|_, _| dark.clone(),
                        &|_| bn("foot"),
                        &PathOpts::capped(),
                    );
                }
            }
        }
    }
    Some(scaled(out, &canonical, s, false))
}

/// A turn for `name_l`, and the mirror of it for `name_r`.
fn both(q: &mut Pose, name: &str, [x, y, z]: V3) {
    q.turn(&format!("{name}_l"), [x, y, z]);
    q.turn(&format!("{name}_r"), [x, -y, -z]);
}

/// The wings folded back along the body by `k` (0 spread, 1 folded): turned down, then back, the
/// feathers hanging below the leading edge. Flippers hang at its sides.
fn fold(sp: &Shape, k: f64) -> Pose {
    let mut q = Pose::default();
    if sp.truthy("flipper") {
        both(&mut q, "wing_01", [0.0, 0.0, -1.35 * k]);
        return q;
    }
    let (tilt, body, span) = (
        sp.n("tilt", f64::NAN),
        sp.n("body", f64::NAN),
        sp.n("span", f64::NAN),
    );
    let squeeze = 1.0 - (1.0 - 1f64.min((body * 0.9) / span)) * k;
    let narrow = 1.0 - 0.35 * k;
    both(&mut q, "wing_01", [-(PI / 2.0 + tilt) * 0.95 * k, 0.0, 1.5 * k]);
    q.stretch("wing_01_l", [squeeze, 1.0, narrow])
        .stretch("wing_01_r", [squeeze, 1.0, narrow]);
    q
}

/// The wings beating at phase `u`, `amount` radians each way, the outer wing lagging.
fn flap(q: &mut Pose, u: f64, amount: f64, lift: f64) {
    let a = (TAU * u).sin();
    both(q, "wing_01", [0.0, 0.0, amount * a + lift]);
    both(
        q,
        "wing_02",
        [
            0.0,
            0.15 * amount * (TAU * u).cos(),
            0.4 * amount * (TAU * u - 0.6).sin(),
        ],
    );
    both(q, "wing_03", [0.0, 0.0, 0.35 * amount * (TAU * u - 1.2).sin()]);
}

/// The legs stepping at phase `u`, `stride` radians each way; the shank bends back on the lifted leg.
fn step(q: &mut Pose, u: f64, stride: f64) {
    for (side, off) in [("l", 0.0), ("r", 0.5)] {
        let a = TAU * (u + off);
        let lift = a.sin().max(0.0);
        q.turn(&format!("thigh_{side}"), [-stride * a.cos(), 0.0, 0.0]);
        q.turn(&format!("shin_{side}"), [0.9 * stride * lift, 0.0, 0.0]);
        q.turn(
            &format!("foot_{side}"),
            [stride * a.cos() - 0.9 * stride * lift, 0.0, 0.0],
        );
    }
}

/// `base`'s turns and stretches with `over`'s set over them, its pelvis moved by both.
fn merge(base: &Pose, over: Pose) -> Pose {
    let mut q = base.clone();
    q.with(&over.bones);
    for (name, v) in &over.scale {
        q.stretch(name, *v);
    }
    let mut pelvis = [0.0; 3];
    for moved in [base.pelvis, over.pelvis].into_iter().flatten() {
        pelvis = add(pelvis, moved);
    }
    q.pelvis = Some(pelvis);
    q
}

fn bird_poses(sp: &Shape) -> Vec<Posed> {
    let folded = fold(sp, 1.0);
    let rest = rest_height(sp);
    let tilt = sp.n("tilt", f64::NAN);
    let fat = sp.n("fat", f64::NAN);
    let level = tilt * 0.85;
    let flipper = sp.truthy("flipper");
    let waddle = if flipper { 1.0 } else { 0.0 };
    let disk = sp.truthy("disk");
    let mut clips = Vec::new();
    let f = folded.clone();
    clips.push(Posed::new("Idle_Loop", 3.0, 0.0, move |t| {
        let u = t / 3.0;
        let look = if disk {
            1.3 * hump(u, 0.15, 0.3, 0.55, 0.7) - 1.1 * hump(u, 0.6, 0.72, 0.85, 0.95)
        } else {
            0.5 * (TAU * u).sin()
        };
        let mut q = Pose::default();
        q.turn("head", [0.05 * (TAU * u * 2.0).sin(), look, 0.0])
            .turn("neck", [0.04 * (TAU * u).sin(), 0.0, 0.0])
            .turn("tail", [0.08 * (TAU * u * 3.0).sin(), 0.0, 0.0])
            .lift([0.0, 0.015 * (TAU * u * 2.0).sin(), 0.0]);
        merge(&f, q)
    }));
    // Stepping, the head bobbing forward with each step; flippers rock side to side.
    let walk = if flipper { 0.8 } else { 0.9 };
    let f = folded.clone();
    clips.push(Posed::new(
        "Walk_Loop",
        walk,
        if flipper { 0.8 } else { 1.6 },
        move |t| {
            let u = t / walk;
            let bob = (TAU * u * 2.0).sin();
            let mut q = Pose::default();
            step(&mut q, u, if flipper { 0.25 } else { 0.4 });
            q.turn("pelvis", [0.0, 0.0, 0.15 * waddle * (TAU * u).sin()])
                .turn("neck", [0.15 * bob * (1.0 - waddle), 0.0, 0.0])
                .turn("head", [-0.1 * bob * (1.0 - waddle), 0.0, 0.0])
                .lift([0.0, 0.03 * bob.abs(), 0.0]);
            merge(&f, q)
        },
    ));
    // Running low, head out, the wings half open for balance.
    let s = sp.clone();
    clips.push(Posed::new(
        "Run_Fwd_Loop",
        0.5,
        if flipper { 2.5 } else { 5.0 },
        move |t| {
            let u = t / 0.5;
            let half = if flipper { fold(&s, 0.7) } else { fold(&s, 0.55) };
            let mut q = Pose::default();
            step(&mut q, u, 0.7);
            if !flipper {
                flap(&mut q, u * 2.0, 0.15, 0.0);
            }
            q.turn(
                "pelvis",
                [
                    0.3 * level + 0.2 * waddle * (TAU * u).sin() * 0.0,
                    0.0,
                    0.2 * waddle * (TAU * u).sin(),
                ],
            )
            .turn("neck", [0.2, 0.0, 0.0])
            .turn("head", [-0.3 * level, 0.0, 0.0])
            .lift([0.0, 0.08 * (TAU * u).sin().abs(), 0.0]);
            merge(&half, q)
        },
    ));
    // The head drawn back, then struck down and forward, the beak open, and back.
    let f = folded.clone();
    clips.push(Posed::new("Peck", 0.8, 0.0, move |t| {
        let u = t / 0.8;
        let draw = hump(u, 0.0, 0.25, 0.3, 0.4);
        let strike = hump(u, 0.3, 0.45, 0.55, 0.9);
        let open = hump(u, 0.25, 0.35, 0.45, 0.55);
        let mut q = Pose::default();
        q.turn("pelvis", [0.35 * strike - 0.1 * draw, 0.0, 0.0])
            .turn("neck", [-0.3 * draw + 0.6 * strike, 0.0, 0.0])
            .turn("head", [0.3 * strike, 0.0, 0.0])
            .turn("jaw", [0.5 * open, 0.0, 0.0])
            .lift([0.0, 0.0, 0.25 * strike]);
        merge(&f, q)
    }));
    // Wings flung wide and up, head high, the beak open.
    let s = sp.clone();
    clips.push(Posed::new("Cry", 1.8, 0.0, move |t| {
        let u = t / 1.8;
        let up = hump(u, 0.0, 0.25, 0.75, 1.0);
        let open = fold(&s, 1.0 - up);
        let call = up * (0.6 + 0.4 * (TAU * u * 4.0).sin());
        let mut q = Pose::default();
        both(
            &mut q,
            "wing_01",
            [
                -(PI / 2.0 + tilt) * 0.95 * (1.0 - up),
                0.0,
                1.5 * (1.0 - up) + 0.5 * up,
            ],
        );
        q.turn("pelvis", [-0.15 * up, 0.0, 0.0])
            .turn("neck", [-0.3 * up, 0.0, 0.0])
            .turn("head", [-0.4 * up, 0.0, 0.0])
            .turn("jaw", [0.6 * call, 0.0, 0.0])
            .turn("tail", [-0.3 * up, 0.0, 0.0]);
        merge(&open, q)
    }));
    let s = sp.clone();
    clips.push(Posed::new("Hit", 0.5, 0.0, move |t| {
        let q0 = hump(t / 0.5, 0.0, 0.15, 0.3, 1.0);
        let mut q = Pose::default();
        q.turn("pelvis", [-0.3 * q0, 0.0, 0.0])
            .turn("neck", [-0.4 * q0, 0.0, 0.0])
            .turn("head", [-0.3 * q0, 0.0, 0.0])
            .lift([0.0, 0.0, -0.25 * q0]);
        merge(&fold(&s, 1.0 - 0.5 * q0), q)
    }));
    // Down onto its side, the wing half open, the legs drawn up.
    let s = sp.clone();
    clips.push(Posed::new("Death", 1.6, 0.0, move |t| {
        let u = t / 1.6;
        let fall = ease(u / 0.55);
        let flail = hump(u, 0.0, 0.1, 0.25, 0.45);
        let mut q = Pose::default();
        if !flipper {
            flap(&mut q, u * 4.0, 0.5 * flail, 0.0);
        }
        q.turn("pelvis", [-0.3 * fall, 0.0, 1.45 * fall])
            .turn("neck", [0.3 * fall, 0.0, 0.0])
            .turn("head", [0.4 * fall, 0.0, 0.0]);
        both(&mut q, "thigh", [-0.7 * fall, 0.0, 0.0]);
        both(&mut q, "shin", [1.2 * fall, 0.0, 0.0]);
        q.lift([0.0, -(rest - fat * 0.9) * fall, 0.0]);
        merge(&fold(&s, 1.0 - 0.4 * fall), q)
    }));
    if flipper {
        // Down onto its belly, sliding forward, flippers back, and up again.
        let s = sp.clone();
        clips.push(Posed::new("Slide", 2.0, 0.0, move |t| {
            let u = t / 2.0;
            let down = hump(u, 0.0, 0.2, 0.75, 1.0);
            let mut q = Pose::default();
            q.turn("pelvis", [1.4 * down, 0.0, 0.0])
                .turn("head", [-down, 0.0, 0.0]);
            both(&mut q, "wing_01", [0.0, 0.6 * down, -0.4 * (1.0 - down)]);
            both(&mut q, "thigh", [1.2 * down, 0.0, 0.0]);
            q.lift([0.0, -(rest - fat * 0.85) * down, 2.5 * ease((u - 0.1) / 0.7)]);
            merge(&fold(&s, 1.0 - 0.6 * down), q)
        }));
        return clips;
    }
    // Up off the ground on beating wings, feet thrust forward, down onto what's ahead.
    let s = sp.clone();
    let flightless = sp.truthy("flightless");
    clips.push(Posed::new("Pounce", 1.4, 0.0, move |t| {
        let u = t / 1.4;
        let air = hump(u, 0.1, 0.35, 0.6, 0.85);
        let reach = hump(u, 0.35, 0.5, 0.65, 0.8);
        let spread = fold(&s, 1.0 - air);
        let mut q = Pose::default();
        flap(&mut q, u * 4.0, 0.8 * air, 0.0);
        q.turn("pelvis", [-0.3 * reach, 0.0, 0.0]);
        both(&mut q, "thigh", [-reach, 0.0, 0.0]);
        both(&mut q, "shin", [-0.4 * reach, 0.0, 0.0]);
        q.turn("head", [0.2 * reach, 0.0, 0.0]).lift([
            0.0,
            if flightless { 0.6 } else { 1.4 } * air,
            1.2 * ease((u - 0.2) / 0.55),
        ]);
        merge(&spread, q)
    }));
    if !flightless {
        // Up high on beating wings, body level, legs tucked back.
        let flying = move |u: f64, amount: f64| {
            let mut q = Pose::default();
            flap(&mut q, u, amount, 0.0);
            q.turn("pelvis", [level, 0.0, 0.0])
                .turn("neck", [-0.4 * level, 0.0, 0.0])
                .turn("head", [-0.5 * level, 0.0, 0.0]);
            both(&mut q, "thigh", [1.3, 0.0, 0.0]);
            both(&mut q, "shin", [0.8, 0.0, 0.0]);
            q.turn("tail", [-0.2, 0.0, 0.0])
                .lift([0.0, 3.0 + 0.2 * (TAU * u).sin(), 0.0]);
            q
        };
        clips.push(Posed::new("Fly_Loop", 0.7, 14.0, move |t| flying(t / 0.7, 0.75)));
        clips.push(Posed::new("Hover_Loop", 0.5, 0.0, move |t| flying(t / 0.5, 0.9)));
    }
    clips
}

/// A look's clips.
pub fn clips(look: &Look, bodies: &Bodies) -> Vec<Posed> {
    shape(look, bodies).map(|sp| bird_poses(&sp)).unwrap_or_default()
}

/// The clip for each creature role.
pub fn roles(look: &Look, bodies: &Bodies) -> Roles {
    let Some(sp) = shape(look, bodies) else {
        return Vec::new();
    };
    vec![
        ("idle", Some("Idle_Loop")),
        ("walk", Some("Walk_Loop")),
        ("run", Some("Run_Fwd_Loop")),
        (
            "fly",
            if sp.truthy("flightless") {
                None
            } else {
                Some("Fly_Loop")
            },
        ),
        ("attack", Some("Peck")),
        (
            "bigAttack",
            Some(if sp.truthy("flipper") { "Slide" } else { "Pounce" }),
        ),
        ("cast", None),
        ("shoot", None),
        ("breath", None),
        ("battleCry", Some("Cry")),
        ("hit", Some("Hit")),
        ("death", Some("Death")),
    ]
}

#[cfg(test)]
#[test]
fn birds_are_built_and_posed_as_the_old_client_did() {
    super::tests::check(&["bird"]);
}
