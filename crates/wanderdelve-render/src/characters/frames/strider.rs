//! Striders, a port of the old client's `character/strider.js`: a body held level on two big legs,
//! balanced by a long tail, a neck forward to a long head with jaws. Each leg bends three ways: the
//! thigh forward to the knee, the shin back to the ankle, the long foot forward to the toes. Arms
//! are small, or there are none. A `jaw` bone opens the mouth and a `mouth` bone sits at its tip.
//!
//! A look gives its height (to the top of its head), build (stouter or slighter), head (its head's
//! size) and its coloration. Shapes are in the species' own units, scaled so its highest point is
//! at the look's height. Each faces +z, its left toward +x.
//!
//! Species settings: hip (how high the hips are), body (its length), fat (its thickness), neck
//! ([forward, up]), head (its length), skull (its depth), tail (its length), arms (their length, 0
//! for none), and features: sickle (a raised claw on each foot), crest (feathers along the head and
//! neck), stripes, beak (a bird's head), feathered, kick.

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::super::math::{V3, add, js_round, lerp};
use super::super::mesh::{Bones, MeshOut, Paint, PathOpts, Ring, TubeOpts};
use super::super::paint::Painter;
use super::{
    Joint, Pose, Posed, Roles, Shape, TAU, ease, hump, index_of, joint, mirrored, scaled, shape_of, tag,
    top_of,
};

/// The areas its faces are tagged with, in named groups.
const AREA_GROUPS: &[(&str, &[&str])] = &[(
    "everything",
    &["hide", "markings", "claws", "eyes", "dark", "teeth"],
)];

const TAIL: [&str; 4] = ["tail_01", "tail_02", "tail_03", "tail_04"];

fn shape(look: &Look, bodies: &Bodies) -> Option<Shape> {
    shape_of(bodies, &look.body, &["strider"], "raptor")
}

/// The settings a strider is shaped by.
struct Sp {
    hip: f64,
    body: f64,
    fat: f64,
    neck: [f64; 2],
    head: f64,
    skull: f64,
    tail: f64,
    arms: f64,
}

impl Sp {
    fn of(sp: &Shape) -> Self {
        let neck = sp.nums("neck");
        Self {
            hip: sp.n("hip", f64::NAN),
            body: sp.n("body", f64::NAN),
            fat: sp.n("fat", f64::NAN),
            neck: [
                neck.first().copied().unwrap_or(f64::NAN),
                neck.get(1).copied().unwrap_or(f64::NAN),
            ],
            head: sp.n("head", f64::NAN),
            skull: sp.n("skull", f64::NAN),
            tail: sp.n("tail", f64::NAN),
            arms: sp.n("arms", f64::NAN),
        }
    }
}

/// The skeleton, in the species' own units.
fn joints(sp: &Sp) -> Vec<Joint> {
    let p = [0.0, sp.hip + 0.1, 0.0];
    let c = add(p, [0.0, 0.05, sp.body * 0.55]);
    let n = add(p, [0.0, 0.1, sp.body * 0.8]);
    let h = add(n, [0.0, sp.neck[1], sp.neck[0]]);
    let x = sp.fat * 0.6;
    let mut out = vec![
        joint("root", None, [0.0, 0.0, 0.0]),
        joint("pelvis", Some("root"), p),
        joint("spine_01", Some("pelvis"), c),
        joint("neck", Some("spine_01"), n),
        joint("head", Some("neck"), h),
        joint(
            "jaw",
            Some("head"),
            add(h, [0.0, -sp.skull * 0.45, sp.skull * 0.2]),
        ),
        joint("mouth", Some("head"), add(h, [0.0, -sp.skull * 0.3, sp.head])),
    ];
    for (i, name) in TAIL.iter().enumerate() {
        let parent = if i > 0 { TAIL[i - 1] } else { "pelvis" };
        let fi = i as f64;
        out.push(joint(
            *name,
            Some(parent),
            add(
                p,
                [
                    0.0,
                    -0.12 * sp.hip * (fi + 1.0) * 0.25,
                    -sp.body * 0.3 - (sp.tail * fi) / 4.0,
                ],
            ),
        ));
    }
    out.extend([
        joint(
            "arm_l",
            Some("spine_01"),
            add(c, [sp.fat * 0.75, -sp.fat * 0.35, sp.body * 0.15]),
        ),
        joint(
            "hand_l",
            Some("arm_l"),
            add(
                c,
                [
                    sp.fat * 0.85,
                    -sp.fat * 0.35 - sp.arms * 0.6,
                    sp.body * 0.15 + sp.arms * 0.5,
                ],
            ),
        ),
        joint("thigh_l", Some("pelvis"), [x, sp.hip, 0.0]),
        joint("shin_l", Some("thigh_l"), [x, sp.hip * 0.58, sp.hip * 0.22]),
        joint("ankle_l", Some("shin_l"), [x, sp.hip * 0.24, -sp.hip * 0.12]),
        joint("foot_l", Some("ankle_l"), [x, 0.04, sp.hip * 0.04]),
    ]);
    out
}

fn b(name: &str) -> Bones {
    vec![(name.to_string(), 1.0)]
}

/// The mesh of a look, scaled so its highest point is at the look's height.
pub fn mesh(look: &Look, bodies: &Bodies) -> Option<BodyMesh> {
    let shape = shape(look, bodies)?;
    let sp = Sp::of(&shape);
    let feathered = shape.truthy("feathered");
    let beak = shape.truthy("beak");
    let canonical = mirrored(&joints(&sp), 1.0);
    let index = index_of(&canonical);
    let at = |name: &str| canonical[index[name]].at;
    let build = 0.85 + 0.3 * look.build;
    let big = 0.85 + 0.3 * look.head;
    let (hide, mark, claw, dark) = (tag("hide"), tag("markings"), tag("claws"), tag("dark"));
    let pale = hide.shade_clamped(1.35);
    let tooth = tag("teeth");
    let eyes = tag("eyes");
    let mut out = MeshOut::new(index.clone());
    let painter = Painter::for_frame(look, bodies, AREA_GROUPS, 1.0);
    out.paint = Box::new(move |area, tone, at| painter.paint(area, tone, at));
    let (p, c, n, h) = (at("pelvis"), at("spine_01"), at("neck"), at("head"));
    let w = sp.fat * build;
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

    // Tail tip to the shoulders in one piece, pale beneath, striped across the back. A feathered
    // body is round, its tail a short tuft.
    let underside = |angle: f64| angle.abs() < 1.1;
    let stripes = shape.truthy("stripes");
    let coat = |band: usize, angle: f64| {
        if underside(angle) {
            if feathered { mark.clone() } else { pale.clone() }
        } else if stripes && band % 2 == 1 && angle.abs() > 2.0 {
            mark.clone()
        } else {
            hide.clone()
        }
    };
    let tail_at: Vec<V3> = TAIL.iter().map(|t| at(t)).collect();
    let tip = add(tail_at[3], [0.0, -0.05, -sp.tail / 4.0]);
    let ring_at = |center: V3, r: f64, bones: Bones, ry: f64| {
        Ring::new(center, [0.0, 0.0, 1.0], r * w, r * w * ry, bones)
    };
    let deep = if feathered { 1.15 } else { 1.1 };
    let fe = |a: f64, z: f64| if feathered { a } else { z };
    let rings = vec![
        ring_at(tip, 0.04, b("tail_04"), 1.0),
        ring_at(tail_at[3], fe(0.2, 0.18), b("tail_04"), 1.0),
        ring_at(tail_at[2], fe(0.4, 0.3), b("tail_03"), 1.0),
        ring_at(tail_at[1], fe(0.65, 0.45), b("tail_02"), 1.0),
        ring_at(tail_at[0], fe(0.9, 0.7), b("tail_01"), 1.0),
        ring_at(add(p, [0.0, 0.0, -sp.body * 0.1]), 0.95, b("pelvis"), deep),
        ring_at(
            lerp(p, c, 0.5),
            1.0,
            vec![("pelvis".into(), 0.5), ("spine_01".into(), 0.5)],
            deep,
        ),
        ring_at(c, 0.92, b("spine_01"), deep),
        ring_at(
            lerp(c, n, 0.6),
            0.65,
            vec![("spine_01".into(), 0.5), ("neck".into(), 0.5)],
            1.0,
        ),
    ];
    out.tube(&rings, 12, &coat, &TubeOpts::default());
    // The neck, up and forward to the head.
    let nr = if beak { 0.18 } else { 0.42 };
    let neck_bones = [
        b("spine_01"),
        b("neck"),
        vec![("neck".into(), 0.5), ("head".into(), 0.5)],
        b("head"),
    ];
    out.path(
        &[
            lerp(c, n, 0.5),
            n,
            lerp(n, h, 0.5),
            add(h, [0.0, 0.0, -sp.skull * 0.4]),
        ],
        &[w * 0.6, w * nr * 1.3, w * nr, sp.skull * 0.8 * big],
        10,
        &|_, _| hide.clone(),
        &|i| neck_bones[i].clone(),
        &PathOpts::capped(),
    );

    // The head: a long skull tapering to the snout, the lower jaw beneath it; or a bird's small
    // round head and beak.
    let hb = b("head");
    let jb = b("jaw");
    let l = sp.head * big;
    let k = sp.skull * big;
    if beak {
        let rings: Vec<Ring> = [-0.8, -0.3, 0.2, 0.7]
            .iter()
            .map(|&z: &f64| {
                let r = k * (1.0 - z * z * 0.8).sqrt();
                Ring::new(add(h, [0.0, 0.0, z * k]), [0.0, 0.0, 1.0], r, r, hb.clone())
            })
            .collect();
        out.tube(&rings, 8, &|_, _| hide.clone(), &TubeOpts::default());
        out.path(
            &[
                add(h, [0.0, 0.0, k * 0.6]),
                add(h, [0.0, -0.04, l * 1.4]),
                add(h, [0.0, -0.12, l * 2.2]),
            ],
            &[0.09 * big, 0.06 * big, 0.01],
            6,
            &|_, _| claw.clone(),
            &|_| hb.clone(),
            &PathOpts::capped(),
        );
        let lower = claw.shade_clamped(0.85);
        out.path(
            &[add(h, [0.0, -0.08, k * 0.5]), add(h, [0.0, -0.15, l * 1.9])],
            &[0.06 * big, 0.01],
            5,
            &|_, _| lower.clone(),
            &|_| jb.clone(),
            &PathOpts::capped(),
        );
        for x in [-1.0, 1.0] {
            out.gem(add(h, [x * k * 0.75, 0.05, k * 0.2]), 0.05 * big, &eyes, &hb);
        }
        // A plume of feathers rising from the crown.
        for x in [-0.05, 0.05] {
            out.path(
                &[
                    add(h, [x, k * 0.8, -k * 0.2]),
                    add(h, [x * 4.0, k * 1.6, -k * 2.4]),
                ],
                &[0.06, 0.01],
                4,
                &|_, _| mark.clone(),
                &|_| hb.clone(),
                &PathOpts::capped(),
            );
        }
    } else {
        let skull_ring = |z: f64, rx: f64, ry: f64, dy: f64| {
            Ring::new(
                add(h, [0.0, dy * k, z * l]),
                [0.0, 0.0, 1.0],
                rx * k,
                ry * k,
                hb.clone(),
            )
        };
        let rings = vec![
            skull_ring(-0.25, 0.4, 0.4, 0.05),
            skull_ring(-0.1, 0.85, 0.95, 0.1),
            skull_ring(0.2, 0.8, 0.85, 0.05),
            skull_ring(0.6, 0.55, 0.55, -0.1),
            skull_ring(0.95, 0.35, 0.32, -0.25),
            skull_ring(1.02, 0.15, 0.12, -0.3),
        ];
        out.tube(
            &rings,
            10,
            &|_, angle| {
                if underside(angle) {
                    pale.clone()
                } else {
                    hide.clone()
                }
            },
            &TubeOpts::default(),
        );
        let jaw_ring = |z: f64, rx: f64, ry: f64, dy: f64| {
            Ring::new(
                add(h, [0.0, dy * k, z * l]),
                [0.0, 0.0, 1.0],
                rx * k,
                ry * k,
                jb.clone(),
            )
        };
        let rings = vec![
            jaw_ring(-0.05, 0.6, 0.35, -0.6),
            jaw_ring(0.4, 0.5, 0.25, -0.7),
            jaw_ring(0.9, 0.28, 0.15, -0.65),
        ];
        out.tube(&rings, 8, &|_, _| pale.clone(), &TubeOpts::default());
        // Teeth down the upper jaw and up the lower.
        let count = js_round(4.0 + 3.0 * sp.head);
        let brow = hide.shade_clamped(0.8);
        for x in [-1.0, 1.0] {
            let mut i = 0.0;
            while i < count {
                let z = 0.25 + (0.7 * i) / count;
                let half = (0.75 - 0.45 * z).max(0.2);
                let top = add(h, [x * half * k, (-0.3 - 0.2 * z) * k, z * l]);
                out.path(
                    &[top, add(top, [0.0, -0.2 * k, 0.02])],
                    &[0.05 * k, 0.005],
                    3,
                    &|_, _| tooth.clone(),
                    &|_| hb.clone(),
                    &PathOpts::capped(),
                );
                let low = add(h, [x * half * 0.85 * k, (-0.55 - 0.15 * z) * k, z * l]);
                out.path(
                    &[low, add(low, [0.0, 0.15 * k, 0.02])],
                    &[0.04 * k, 0.005],
                    3,
                    &|_, _| tooth.clone(),
                    &|_| jb.clone(),
                    &PathOpts::capped(),
                );
                i += 1.0;
            }
            out.gem(add(h, [x * 0.6 * k, 0.4 * k, 0.05 * l]), 0.12 * k, &eyes, &hb);
            out.path(
                &[
                    add(h, [x * 0.45 * k, 0.6 * k, -0.08 * l]),
                    add(h, [x * 0.55 * k, 0.65 * k, 0.15 * l]),
                ],
                &[0.1 * k, 0.04 * k],
                4,
                &|_, _| brow.clone(),
                &|_| hb.clone(),
                &PathOpts::capped(),
            );
        }
        if shape.truthy("crest") {
            for i in 0..5 {
                let i = f64::from(i);
                flat(
                    &mut out,
                    &[
                        (add(h, [0.0, k * 0.75, (0.2 - 0.18 * i) * l]), hb.clone()),
                        (add(h, [0.0, k * 1.3, (0.05 - 0.18 * i) * l]), hb.clone()),
                        (add(h, [0.0, k * 0.7, (0.02 - 0.18 * i) * l]), hb.clone()),
                    ],
                    &claw,
                    [1.0, 0.0, 0.0],
                );
            }
        }
    }

    let arms = sp.arms != 0.0 && !sp.arms.is_nan();
    for side in ["l", "r"] {
        let x = if side == "l" { 1.0 } else { -1.0 };
        let bn = |name: &str| b(&format!("{name}_{side}"));
        let at_n = |name: &str| at(&format!("{name}_{side}"));
        // An arm, a small clawed hand.
        if arms {
            let (a, hd) = (at_n("arm"), at_n("hand"));
            let arm_bones = [bn("arm"), bn("arm"), bn("hand")];
            out.path(
                &[a, lerp(a, hd, 0.5), hd],
                &[0.1, 0.07, 0.05].map(|v| (v * w) / 0.36),
                6,
                &|_, _| hide.clone(),
                &|i| arm_bones[i].clone(),
                &PathOpts::capped(),
            );
            for spread in [-0.05, 0.05, 0.12] {
                out.path(
                    &[hd, add(hd, [x * spread, -0.08, 0.1 * sp.arms * 2.0])],
                    &[0.03 * w * 2.0, 0.004],
                    4,
                    &|_, _| claw.clone(),
                    &|_| bn("hand"),
                    &PathOpts::capped(),
                );
            }
        }
        // A leg: a thick thigh forward to the knee, the shin back to the ankle, the long foot down
        // to the toes.
        let (t, kn, a, f) = (at_n("thigh"), at_n("shin"), at_n("ankle"), at_n("foot"));
        let leg_r = if feathered { 0.4 } else { 1.0 };
        let thigh_bones = [b("pelvis"), bn("thigh"), bn("shin")];
        out.path(
            &[add(t, [0.0, 0.15 * sp.hip, -0.1]), t, kn],
            &[0.55 * w * leg_r, 0.5 * w * leg_r, 0.26 * w * leg_r],
            8,
            &|_, _| hide.clone(),
            &|i| thigh_bones[i].clone(),
            &PathOpts::capped(),
        );
        let lower = if feathered { claw.clone() } else { hide.clone() };
        let shin_bones = [bn("shin"), bn("ankle")];
        out.path(
            &[kn, a],
            &[0.24 * w * leg_r, 0.14 * w * leg_r],
            6,
            &|_, _| lower.clone(),
            &|i| shin_bones[i].clone(),
            &PathOpts::capped(),
        );
        let foot_bones = [bn("ankle"), bn("foot")];
        out.path(
            &[a, f],
            &[0.13 * w * leg_r, 0.1 * w * leg_r],
            6,
            &|_, _| lower.clone(),
            &|i| foot_bones[i].clone(),
            &PathOpts::capped(),
        );
        let toe_len = sp.hip * 0.28;
        let nail = if feathered { dark.clone() } else { claw.clone() };
        for [tx, tz] in [[0.35, 0.85], [0.0, 1.0], [-0.35, 0.85]] {
            let toe = add(f, [tx * toe_len * 0.6, -0.02, tz * toe_len]);
            out.path(
                &[f, toe],
                &[0.07 * w, 0.04 * w],
                4,
                &|_, _| lower.clone(),
                &|_| bn("foot"),
                &PathOpts::capped(),
            );
            out.path(
                &[toe, add(toe, [0.0, -0.02, 0.07 * sp.hip])],
                &[0.035 * w, 0.004],
                4,
                &|_, _| nail.clone(),
                &|_| bn("foot"),
                &PathOpts::capped(),
            );
        }
        if shape.truthy("sickle") {
            let root = add(f, [x * 0.05, 0.05, toe_len * 0.35]);
            out.path(
                &[root, add(root, [0.0, 0.14, 0.12]), add(root, [0.0, 0.08, 0.26])],
                &[0.04, 0.03, 0.004],
                4,
                &|_, _| claw.clone(),
                &|_| bn("foot"),
                &PathOpts::capped(),
            );
        }
    }

    // Scaled so its highest point is at the look's height.
    let s = look.height / top_of(&out);
    Some(scaled(out, &canonical, s, false))
}

/// A turn for `name_l`, and the mirror of it for `name_r`.
fn both(q: &mut Pose, name: &str, [x, y, z]: V3) {
    q.turn(&format!("{name}_l"), [x, y, z]);
    q.turn(&format!("{name}_r"), [x, -y, -z]);
}

/// The tail swaying side to side at phase `u`, each segment lagging, lifted by `lift`.
fn sway(q: &mut Pose, u: f64, amount: f64, lift: f64) {
    for (i, name) in TAIL.iter().enumerate() {
        let fi = i as f64;
        q.turn(
            name,
            [
                lift * if i > 0 { 0.5 } else { 1.0 },
                amount * (TAU * u - 0.7 * fi).sin(),
                0.0,
            ],
        );
    }
}

/// The legs stepping at phase `u`, `stride` radians each way: the knee bends on the lifted leg and
/// the ankle folds back under it.
fn step(q: &mut Pose, u: f64, stride: f64) {
    for (side, off) in [("l", 0.0), ("r", 0.5)] {
        let a = TAU * (u + off);
        let lift = a.sin().max(0.0);
        q.turn(
            &format!("thigh_{side}"),
            [-stride * a.cos() - 0.5 * stride * lift, 0.0, 0.0],
        );
        q.turn(&format!("shin_{side}"), [0.9 * stride * lift, 0.0, 0.0]);
        q.turn(&format!("ankle_{side}"), [-0.5 * stride * lift, 0.0, 0.0]);
        q.turn(
            &format!("foot_{side}"),
            [stride * a.cos() + 0.1 * stride * lift, 0.0, 0.0],
        );
    }
}

fn strider_poses(shape: &Shape) -> Vec<Posed> {
    let sp = Sp::of(shape);
    let (hip, fat) = (sp.hip, sp.fat);
    let rest = hip + 0.1;
    let beak = shape.truthy("beak");
    let mut clips = vec![Posed::new("Idle_Loop", 3.0, 0.0, |t| {
        let u = t / 3.0;
        let breathe = (TAU * u * 2.0).sin();
        let mut q = Pose::default();
        sway(&mut q, u, 0.08, 0.03 * breathe);
        q.turn("neck", [0.04 * breathe, 0.2 * (TAU * u).sin(), 0.0])
            .turn("head", [0.03 * breathe, 0.15 * (TAU * u - 0.5).sin(), 0.0]);
        both(&mut q, "arm", [0.1 * breathe, 0.0, 0.0]);
        q.stretch("spine_01", [1.0 + 0.02 * breathe, 1.0 + 0.02 * breathe, 1.0])
            .lift([0.0, 0.01 * breathe, 0.0]);
        q
    })];
    let walk = if hip > 2.0 { 1.1 } else { 1.0 };
    clips.push(Posed::new("Walk_Loop", walk, hip * 1.5, move |t| {
        let u = t / walk;
        let bob = (TAU * u * 2.0).cos();
        let mut q = Pose::default();
        step(&mut q, u, 0.35);
        sway(&mut q, u, 0.15, 0.0);
        q.turn("pelvis", [0.0, 0.08 * (TAU * u).sin(), 0.0])
            .turn("neck", [0.05 * bob, -0.06 * (TAU * u).sin(), 0.0])
            .turn("head", [-0.05 * bob, 0.0, 0.0])
            .lift([0.0, -0.03 * hip * bob.abs(), 0.0]);
        q
    }));
    // Low and long, the neck stretched out, the tail straight behind.
    clips.push(Posed::new("Run_Fwd_Loop", 0.55, hip * 5.0, move |t| {
        let u = t / 0.55;
        let bob = (TAU * u * 2.0).cos();
        let mut q = Pose::default();
        step(&mut q, u, 0.75);
        sway(&mut q, u, 0.05, 0.1);
        q.turn("pelvis", [0.12, 0.0, 0.0])
            .turn("neck", [0.1 - 0.05 * bob, 0.0, 0.0])
            .turn("head", [-0.1, 0.0, 0.0]);
        both(&mut q, "arm", [-0.4, 0.0, 0.0]);
        q.lift([0.0, -0.05 * hip + 0.06 * hip * (TAU * u).sin().abs(), 0.0]);
        q
    }));
    // The head drawn back, the jaws wide, then a snap forward.
    clips.push(Posed::new("Bite", 0.9, 0.0, move |t| {
        let u = t / 0.9;
        let draw = hump(u, 0.0, 0.25, 0.3, 0.4);
        let strike = hump(u, 0.3, 0.45, 0.55, 0.9);
        let open = hump(u, 0.15, 0.3, 0.4, 0.5);
        let mut q = Pose::default();
        q.turn("pelvis", [0.15 * strike, 0.0, 0.0])
            .turn("neck", [-0.3 * draw + 0.35 * strike, 0.0, 0.0])
            .turn("head", [-0.2 * draw + 0.15 * strike, 0.0, 0.0])
            .turn("jaw", [if beak { 0.4 } else { 0.8 } * open, 0.0, 0.0]);
        sway(&mut q, u, 0.05, 0.1 * strike);
        q.lift([0.0, -0.04 * hip * strike, 0.3 * hip * strike]);
        q
    }));
    // Head up, jaws wide, roaring, the tail lashing.
    clips.push(Posed::new("Roar", 2.2, 0.0, move |t| {
        let u = t / 2.2;
        let up = hump(u, 0.0, 0.2, 0.75, 1.0);
        let shake = 0.05 * (TAU * u * 12.0).sin() * up;
        let mut q = Pose::default();
        q.turn("pelvis", [-0.15 * up, 0.0, 0.0])
            .turn("neck", [-0.4 * up, shake, 0.0])
            .turn("head", [-0.3 * up + shake, 0.0, 0.0])
            .turn("jaw", [if beak { 0.5 } else { 0.85 } * up, 0.0, 0.0]);
        sway(&mut q, u * 2.0, 0.25 * up, 0.15 * up);
        both(&mut q, "arm", [-0.5 * up, 0.0, 0.3 * up]);
        q.lift([0.0, 0.03 * hip * up, 0.0]);
        q
    }));
    clips.push(Posed::new("Hit", 0.5, 0.0, move |t| {
        let q0 = hump(t / 0.5, 0.0, 0.15, 0.3, 1.0);
        let mut q = Pose::default();
        q.turn("pelvis", [-0.15 * q0, 0.1 * q0, 0.0])
            .turn("neck", [-0.3 * q0, 0.2 * q0, 0.0])
            .turn("head", [-0.2 * q0, 0.0, 0.0])
            .turn("jaw", [0.3 * q0, 0.0, 0.0]);
        sway(&mut q, 0.25, 0.2 * q0, 0.0);
        q.lift([0.0, 0.0, -0.15 * hip * q0]);
        q
    }));
    // Legs give way and it rolls onto its side.
    clips.push(Posed::new("Death", 2.0, 0.0, move |t| {
        let u = t / 2.0;
        let fall = ease(u / 0.6);
        let buckle = hump(u, 0.0, 0.2, 0.4, 0.6);
        let mut q = Pose::default();
        q.turn("pelvis", [0.0, 0.0, 1.45 * fall])
            .turn("neck", [0.2 * fall, 0.0, 0.3 * fall])
            .turn("head", [0.2 * fall, 0.0, 0.0])
            .turn("jaw", [0.4 * fall, 0.0, 0.0]);
        sway(&mut q, 0.1, 0.2 * fall, 0.0);
        both(&mut q, "thigh", [-0.6 * fall - 0.6 * buckle, 0.0, 0.0]);
        both(&mut q, "shin", [0.8 * buckle + 0.4 * fall, 0.0, 0.0]);
        q.lift([0.0, -(rest - fat * 0.9) * fall, 0.0]);
        q
    }));
    if shape.truthy("kick") {
        // Up on one leg, the other drawn up and struck forward.
        clips.push(Posed::new("Kick", 1.1, 0.0, |t| {
            let u = t / 1.1;
            let draw = hump(u, 0.05, 0.3, 0.35, 0.45);
            let strike = hump(u, 0.35, 0.45, 0.55, 0.9);
            let mut q = Pose::default();
            q.turn("pelvis", [-0.2 * draw - 0.1 * strike, 0.0, 0.0])
                .turn("thigh_r", [-0.9 * draw - 1.1 * strike, 0.0, 0.0])
                .turn("shin_r", [1.2 * draw, 0.0, 0.0])
                .turn("ankle_r", [-0.8 * draw + 0.3 * strike, 0.0, 0.0])
                .turn("neck", [0.3 * draw, 0.0, 0.0]);
            sway(&mut q, u, 0.1, 0.0);
            q.lift([0.0, 0.0, 0.3 * strike]);
            q
        }));
    } else if shape.truthy("sickle") {
        // A leap onto what's ahead, both feet forward, the sickle claws first.
        clips.push(Posed::new("Leap", 1.3, 0.0, move |t| {
            let u = t / 1.3;
            let crouch = hump(u, 0.0, 0.15, 0.2, 0.3);
            let air = hump(u, 0.2, 0.4, 0.55, 0.75);
            let land = hump(u, 0.6, 0.7, 0.8, 1.0);
            let mut q = Pose::default();
            q.turn("pelvis", [0.2 * crouch - 0.3 * air, 0.0, 0.0]);
            both(&mut q, "thigh", [-0.8 * crouch - 1.1 * air, 0.0, 0.0]);
            both(&mut q, "shin", [1.4 * crouch + 0.6 * air + 0.8 * land, 0.0, 0.0]);
            both(&mut q, "ankle", [-0.7 * crouch, 0.0, 0.0]);
            both(&mut q, "arm", [-0.9 * air, 0.0, 0.3 * air]);
            q.turn("jaw", [0.6 * air, 0.0, 0.0]);
            sway(&mut q, u, 0.05, 0.3 * air);
            q.lift([
                0.0,
                -0.25 * hip * (crouch + land) + hip * air,
                1.6 * hip * ease((u - 0.2) / 0.5),
            ]);
            q
        }));
    } else {
        // A great bite: the head swung low, jaws wide, clamped, then shaken side to side.
        clips.push(Posed::new("Chomp", 1.8, 0.0, move |t| {
            let u = t / 1.8;
            let low = hump(u, 0.05, 0.25, 0.8, 1.0);
            let open = hump(u, 0.05, 0.2, 0.25, 0.32);
            let shake = (TAU * u * 4.0).sin() * hump(u, 0.35, 0.45, 0.7, 0.85);
            let mut q = Pose::default();
            q.turn("pelvis", [0.1 * low, 0.0, 0.0])
                .turn("neck", [0.2 * low, 0.35 * shake, 0.0])
                .turn("head", [0.05 * low, 0.15 * shake, 0.2 * shake])
                .turn("jaw", [0.9 * open + 0.1 * low, 0.0, 0.0]);
            sway(&mut q, u, 0.12, 0.15 * low);
            q.lift([0.0, -0.05 * hip * low, 0.2 * hip * low]);
            q
        }));
    }
    clips
}

/// A look's clips.
pub fn clips(look: &Look, bodies: &Bodies) -> Vec<Posed> {
    shape(look, bodies)
        .map(|sp| strider_poses(&sp))
        .unwrap_or_default()
}

/// The clip for each creature role.
pub fn roles(look: &Look, bodies: &Bodies) -> Roles {
    let Some(sp) = shape(look, bodies) else {
        return Vec::new();
    };
    let big = if sp.truthy("kick") {
        "Kick"
    } else if sp.truthy("sickle") {
        "Leap"
    } else {
        "Chomp"
    };
    vec![
        ("idle", Some("Idle_Loop")),
        ("walk", Some("Walk_Loop")),
        ("run", Some("Run_Fwd_Loop")),
        ("fly", None),
        ("attack", Some("Bite")),
        ("bigAttack", Some(big)),
        ("cast", None),
        ("shoot", None),
        ("breath", None),
        ("battleCry", Some("Roar")),
        ("hit", Some("Hit")),
        ("death", Some("Death")),
    ]
}

#[cfg(test)]
#[test]
fn striders_are_built_and_posed_as_the_old_client_did() {
    super::tests::check(&["strider"]);
}
