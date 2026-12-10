//! Eyeshaugs, a port of the old client's `character/eyeshaug.js`: a great round body hovering
//! above the ground, one huge eye on its front, a fanged mouth beneath it, and eye stalks writhing
//! from its crown, each with a small eye at its tip. The `body` bone carries the sphere and the
//! eye; the `jaw` bone opens the mouth; each stalk is two bones, `stalk_N` from the crown and
//! `stalk_N_tip`.
//!
//! A look gives its height (to its crown, hovering), build (rounder or smaller) and its
//! coloration. Shapes are in the eyeshaug's own units, a body 1 across, scaled so its highest
//! point is at the look's height. It faces +z.

use std::f64::consts::PI;

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::super::math::{V3, add, js_round, lerp, mul};
use super::super::mesh::{Bones, MeshOut, PathOpts, Ring, TubeOpts, bone};
use super::super::paint::Painter;
use super::{Joint, Pose, Posed, Roles, TAU, ease, hump, index_of, joint, mirrored, scaled, tag, top_of};

/// The areas its faces are tagged with, in named groups.
const AREA_GROUPS: &[(&str, &[&str])] = &[(
    "everything",
    &["hide", "mouth", "eyes", "eyeWhites", "dark", "teeth"],
)];

const HOVER: f64 = 1.2;
const R: f64 = 0.5;

/// The stalks' roots on the crown and their tips: [x, z] on the sphere, the tip [x, y, z] above.
const STALKS: [([f64; 2], V3); 6] = [
    ([0.22, 0.12], [0.55, 0.75, 0.35]),
    ([-0.22, 0.12], [-0.55, 0.75, 0.35]),
    ([0.3, -0.12], [0.8, 0.6, -0.2]),
    ([-0.3, -0.12], [-0.8, 0.6, -0.2]),
    ([0.08, -0.2], [0.25, 0.9, -0.45]),
    ([-0.08, -0.2], [-0.25, 0.9, -0.45]),
];

/// `Math.sign`.
fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

fn joints() -> Vec<Joint> {
    let c = [0.0, HOVER, 0.0];
    let mut out = vec![
        joint("root", None, [0.0, 0.0, 0.0]),
        joint("pelvis", Some("root"), c),
        joint("body", Some("pelvis"), c),
        joint("jaw", Some("body"), add(c, [0.0, -0.2, 0.3])),
        joint("mouth", Some("body"), add(c, [0.0, 0.0, R])),
    ];
    for (i, ([x, z], tip)) in STALKS.iter().enumerate() {
        let root = add(c, [*x, (R * R - x * x - z * z).sqrt() - 0.02, *z]);
        let name = format!("stalk_{i}");
        out.push(joint(name.clone(), Some("body"), root));
        out.push(joint(
            format!("stalk_{i}_tip"),
            Some(&name),
            add(lerp(root, add(c, *tip), 0.55), [0.0, 0.08, 0.0]),
        ));
    }
    out
}

/// The mesh of a look.
pub fn mesh(look: &Look, bodies: &Bodies) -> Option<BodyMesh> {
    let canonical = mirrored(&joints(), 1.0);
    let index = index_of(&canonical);
    let at = |name: &str| canonical[index[name]].at;
    let big = 0.85 + 0.3 * look.build;
    let (hide, inner, iris) = (tag("hide"), tag("mouth"), tag("eyes"));
    let (white, dark, tooth) = (tag("eyeWhites"), tag("dark"), tag("teeth"));
    let mut out = MeshOut::new(index.clone());
    let painter = Painter::for_frame(look, bodies, AREA_GROUPS, 1.0);
    out.paint = Box::new(move |area, tone, at| painter.paint(area, tone, at));
    let c = at("body");
    let r = R * big;
    let bb = bone("body");

    // The body: a sphere, mottled, its belly paler.
    let rows = 10;
    let rings: Vec<Ring> = (0..=rows)
        .map(|i| {
            let a = (PI * i as f64) / rows as f64;
            let w = (r * a.sin()).max(0.01);
            Ring::new(
                add(c, [0.0, -r * a.cos(), 0.0]),
                [0.0, 1.0, 0.0],
                w,
                w,
                bb.clone(),
            )
        })
        .collect();
    out.tube(
        &rings,
        14,
        &|band, angle| {
            if band < 3 {
                hide.shade_clamped(1.2)
            } else if (band as f64 * 3.0 + js_round(angle * 3.0)) % 7.0 == 0.0 {
                hide.shade_clamped(0.75)
            } else {
                hide.clone()
            }
        },
        &TubeOpts::default(),
    );
    // The great eye: a white bulging out of the front, a ring of lid round it, the iris and pupil.
    let front = |k: f64, dy: f64| add(c, [0.0, dy * r, r * k]);
    let widths = [0.5, 0.48, 0.36, 0.12];
    let eye: Vec<Ring> = [0.75, 0.9, 1.02, 1.08]
        .iter()
        .enumerate()
        .map(|(i, &k)| {
            Ring::new(
                front(k, 0.08),
                [0.0, 0.0, 1.0],
                r * widths[i],
                r * widths[i],
                bb.clone(),
            )
        })
        .collect();
    out.tube(&eye, 12, &|_, _| white.clone(), &TubeOpts::default());
    let lids = [0.6, 0.56, 0.5];
    let lid: Vec<Ring> = [0.72, 0.86, 0.9]
        .iter()
        .enumerate()
        .map(|(i, &k)| {
            Ring::new(
                front(k, 0.08),
                [0.0, 0.0, 1.0],
                r * lids[i],
                r * lids[i] * 0.95,
                bb.clone(),
            )
        })
        .collect();
    out.tube(
        &lid,
        12,
        &|_, _| hide.shade_clamped(0.8),
        &TubeOpts {
            cap_start: false,
            cap_end: false,
            ..TubeOpts::default()
        },
    );
    out.gem(front(1.05, 0.08), 0.2 * r, &iris, &bb);
    out.gem(front(1.22, 0.08), 0.1 * r, &dark, &bb);
    // The mouth: a wide dark gape beneath the eye, the lower lip on the jaw, teeth along both.
    let j = at("jaw");
    let mouth: Vec<Ring> = [-0.6, -0.3, 0.0, 0.3, 0.6]
        .iter()
        .map(|&x: &f64| {
            Ring::new(
                add(
                    j,
                    [
                        x * r,
                        -0.05 * r * (1.0 - x * x),
                        0.42 * r * (1.0 - x * x * 0.8).sqrt(),
                    ],
                ),
                [1.0, 0.0, 0.0],
                0.12 * r,
                0.1 * r,
                bone("jaw"),
            )
        })
        .collect();
    out.tube(&mouth, 6, &|_, _| inner.clone(), &TubeOpts::default());
    for i in 0..9 {
        let x = (i as f64 / 8.0 - 0.5) * 1.1;
        let z = 0.5 * r * (1.0 - x * x * 0.8).sqrt();
        let top = add(c, [x * r, -0.33 * r, z]);
        out.path(
            &[top, add(top, [0.0, -0.1 * r, 0.02])],
            &[0.035 * r, 0.004],
            3,
            &|_, _| tooth.clone(),
            &|_| bb.clone(),
            &PathOpts::capped(),
        );
        let low = add(j, [x * r, 0.02, z * 0.95]);
        out.path(
            &[low, add(low, [0.0, 0.08 * r, 0.02])],
            &[0.03 * r, 0.004],
            3,
            &|_, _| tooth.clone(),
            &|_| bone("jaw"),
            &PathOpts::capped(),
        );
    }
    // The stalks, thin and ringed, curling up to small eyes.
    for (i, (_, tip)) in STALKS.iter().enumerate() {
        let (stalk, tip_bone) = (format!("stalk_{i}"), format!("stalk_{i}_tip"));
        let (a, b) = (at(&stalk), at(&tip_bone));
        let end = add(c, mul(*tip, big));
        let tip_bones: Bones = bone(&tip_bone);
        out.path(
            &[a, lerp(a, b, 0.5), b, lerp(b, end, 0.6), end],
            &[0.07, 0.06, 0.05, 0.045, 0.04].map(|v| v * r * 2.0),
            6,
            &|band, _| {
                if band % 2 == 1 {
                    hide.shade_clamped(0.85)
                } else {
                    hide.clone()
                }
            },
            &|k| if k < 2 { bone(&stalk) } else { bone(&tip_bone) },
            &PathOpts::capped(),
        );
        out.gem(end, 0.09 * r * 2.0, &white, &tip_bones);
        out.gem(
            add(end, mul(add(end, mul(c, -1.0)), 0.06)),
            0.05 * r * 2.0,
            &iris,
            &tip_bones,
        );
    }

    // Scaled so its highest point is at the look's height.
    let s = look.height / top_of(&out);
    Some(scaled(out, &canonical, s, false))
}

/// The stalks writhing at time `t`, `amount` radians, or all pointed ahead by `aim`.
fn writhe(q: &mut Pose, t: f64, amount: f64, aim: f64) {
    for (i, ([x, _], _)) in STALKS.iter().enumerate() {
        let p = 1.3 * i as f64;
        q.turn(
            &format!("stalk_{i}"),
            [
                amount * (TAU * t * 0.7 + p).sin() + 0.9 * aim,
                amount * (TAU * t * 0.5 + p).sin(),
                amount * (TAU * t * 0.6 + p).cos() + 0.4 * aim * sign(*x),
            ],
        );
        q.turn(
            &format!("stalk_{i}_tip"),
            [
                amount * 1.4 * (TAU * t * 0.9 + p + 1.0).sin() + 0.6 * aim,
                0.0,
                amount * (TAU * t * 0.8 + p).sin(),
            ],
        );
    }
}

/// A pose of the stalks writhing.
fn writhing(t: f64, amount: f64, aim: f64) -> Pose {
    let mut q = Pose::default();
    writhe(&mut q, t, amount, aim);
    q
}

fn bob(t: f64, k: f64) -> V3 {
    [0.0, 0.05 * k * (TAU * t * 0.5).sin(), 0.0]
}

/// A look's clips.
pub fn clips(_look: &Look, _bodies: &Bodies) -> Vec<Posed> {
    vec![
        Posed::new("Idle_Loop", 4.0, 0.0, |t| {
            let mut q = writhing(t, 0.25, 0.0);
            q.turn(
                "body",
                [0.05 * (TAU * t * 0.25).sin(), 0.15 * (TAU * t * 0.25).sin(), 0.0],
            )
            .turn("jaw", [0.05 + 0.05 * (TAU * t * 0.5).sin(), 0.0, 0.0])
            .lift(bob(t, 1.0));
            q
        }),
        Posed::new("Walk_Loop", 2.0, 0.9, |t| {
            let mut q = writhing(t, 0.3, 0.0);
            q.turn("body", [0.15, 0.0, 0.0]).lift(bob(t, 1.0));
            q
        }),
        Posed::new("Run_Fwd_Loop", 1.0, 2.4, |t| {
            let mut q = writhing(t * 2.0, 0.2, 0.0);
            q.turn("body", [0.3, 0.0, 0.0]).lift(bob(t * 2.0, 0.5));
            q
        }),
        // A lunge, the mouth wide, and a snap.
        Posed::new("Bite", 0.9, 0.0, |t| {
            let u = t / 0.9;
            let lunge = hump(u, 0.15, 0.4, 0.5, 0.85);
            let open = hump(u, 0.05, 0.3, 0.4, 0.5);
            let mut q = writhing(t, 0.2, 0.0);
            q.turn("body", [0.35 * lunge, 0.0, 0.0])
                .turn("jaw", [0.9 * open, 0.0, 0.0])
                .lift([0.0, -0.1 * lunge, 0.35 * lunge]);
            q
        }),
        // Every stalk turned ahead and the great eye swelling, trembling: a gaze that burns.
        Posed::new("Gaze", 1.8, 0.0, |t| {
            let u = t / 1.8;
            let on = hump(u, 0.05, 0.3, 0.75, 0.95);
            let shake = 0.04 * (TAU * u * 15.0).sin() * on;
            let swell = 1.0 + 0.1 * on;
            let mut q = writhing(t, 0.25 * (1.0 - on), on);
            q.turn("body", [-0.05 * on + shake, shake, 0.0])
                .stretch("body", [swell, swell, swell])
                .lift([0.0, 0.1 * on, -0.1 * on]);
            q
        }),
        // Risen up, stalks flung wide, the mouth gaping.
        Posed::new("Glare", 2.0, 0.0, |t| {
            let u = t / 2.0;
            let up = hump(u, 0.0, 0.25, 0.75, 1.0);
            let mut q = writhing(t * 2.0, 0.25 + 0.3 * up, -0.6 * up);
            q.turn("body", [-0.25 * up, 0.0, 0.0])
                .turn("jaw", [0.8 * up, 0.0, 0.0])
                .lift([0.0, 0.25 * up, 0.0]);
            q
        }),
        Posed::new("Hit", 0.5, 0.0, |t| {
            let q0 = hump(t / 0.5, 0.0, 0.15, 0.3, 1.0);
            let mut q = writhing(t, 0.5 * q0, 0.0);
            q.turn("body", [-0.5 * q0, 0.2 * q0, 0.0])
                .turn("jaw", [0.3 * q0, 0.0, 0.0])
                .stretch("body", [1.0 + 0.05 * q0, 1.0 - 0.08 * q0, 1.0 + 0.05 * q0])
                .lift([0.0, 0.05 * q0, -0.2 * q0]);
            q
        }),
        // It sinks to the ground, rolls forward, and its stalks droop.
        Posed::new("Death", 2.0, 0.0, |t| {
            let u = t / 2.0;
            let fall = ease(u / 0.6);
            let droop = ease((u - 0.3) / 0.6);
            let shake = hump(u, 0.0, 0.1, 0.25, 0.4) * (TAU * u * 10.0).sin();
            let mut q = Pose::default();
            for (i, ([x, _], _)) in STALKS.iter().enumerate() {
                let side = sign(if *x != 0.0 { *x } else { 1.0 });
                q.turn(&format!("stalk_{i}"), [0.3 * shake, 0.0, 1.2 * droop * side]);
                q.turn(&format!("stalk_{i}_tip"), [0.0, 0.0, 0.8 * droop * side]);
            }
            q.turn("body", [0.7 * fall, 0.0, 0.2 * fall])
                .turn("jaw", [0.5 * fall, 0.0, 0.0])
                .lift([0.0, -(HOVER - R * 0.95) * fall, 0.1 * fall]);
            q
        }),
    ]
}

/// The clip for each creature role.
pub fn roles(_look: &Look, _bodies: &Bodies) -> Roles {
    vec![
        ("idle", Some("Idle_Loop")),
        ("walk", Some("Walk_Loop")),
        ("run", Some("Run_Fwd_Loop")),
        ("fly", Some("Walk_Loop")),
        ("attack", Some("Bite")),
        ("bigAttack", Some("Gaze")),
        ("cast", Some("Gaze")),
        ("shoot", None),
        ("breath", None),
        ("battleCry", Some("Glare")),
        ("hit", Some("Hit")),
        ("death", Some("Death")),
    ]
}

#[cfg(test)]
#[test]
fn eyeshaugs_are_built_and_posed_as_the_old_client_did() {
    super::tests::check(&["eyeshaug"]);
}
