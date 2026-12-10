//! Bats, a port of the old client's `character/bat.js`: a small furred body hanging between two
//! wide wings, always in the air. Each wing is an arm (shoulder, elbow, wrist) with four long
//! fingers and skin between them, back to the feet, which hang below. A `mouth` bone sits at the
//! tip of the snout.
//!
//! A look gives its height (for a bat, across its wings), build (thicker or thinner), head (its
//! head's and ears' size) and its coloration. Shapes are in the bat's own feet, a bat 10ft across,
//! scaled to the look's height. It faces +z, its left toward +x, its body tipped up, hovering.

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::super::math::{V3, add, hypot, lerp, mul};
use super::super::mesh::{Bones, MeshOut, PathOpts, Ring, TubeOpts, bone};
use super::super::paint::Painter;
use super::{Joint, Pose, Posed, Roles, TAU, ease, hump, index_of, joint, mirrored, scaled, tag};

/// The areas its faces are tagged with, in named groups.
const AREA_GROUPS: &[(&str, &[&str])] =
    &[("everything", &["fur", "wings", "claws", "eyes", "dark", "teeth"])];

const HOVER: f64 = 4.0;
const SPAN: f64 = 10.0;

/// The skeleton, in its own feet.
fn joints() -> Vec<Joint> {
    let y = HOVER;
    vec![
        joint("root", None, [0.0, 0.0, 0.0]),
        joint("pelvis", Some("root"), [0.0, y, 0.0]),
        joint("spine_01", Some("pelvis"), [0.0, y + 0.6, 0.3]),
        joint("head", Some("spine_01"), [0.0, y + 1.15, 0.55]),
        joint("jaw", Some("head"), [0.0, y + 1.0, 0.75]),
        joint("mouth", Some("head"), [0.0, y + 1.0, 1.15]),
        joint("wing_01_l", Some("spine_01"), [0.3, y + 0.85, 0.35]),
        joint("wing_02_l", Some("wing_01_l"), [1.6, y + 1.3, 0.1]),
        joint("wing_03_l", Some("wing_02_l"), [3.0, y + 1.05, 0.3]),
        joint("thigh_l", Some("pelvis"), [0.25, y - 0.1, -0.05]),
        joint("foot_l", Some("thigh_l"), [0.35, y - 0.95, -0.25]),
    ]
}

/// The finger tips, out from the wrist, before the clips turn them.
const FINGERS: [V3; 4] = [
    [2.0, 0.45, -0.7],
    [1.7, -0.75, -1.4],
    [0.7, -1.55, -1.25],
    [-0.6, -1.9, -0.75],
];

/// The mesh of a look, scaled from a bat 10ft across to its height.
pub fn mesh(look: &Look, bodies: &Bodies) -> Option<BodyMesh> {
    let s = look.height / SPAN;
    let canonical = mirrored(&joints(), 1.0);
    let index = index_of(&canonical);
    let at = |name: &str| canonical[index[name]].at;
    let build = 0.8 + 0.4 * look.build;
    let big = 0.8 + 0.4 * look.head;
    let (fur, skin, claw) = (tag("fur"), tag("wings"), tag("claws"));
    let mut out = MeshOut::new(index.clone());
    let painter = Painter::for_frame(look, bodies, AREA_GROUPS, look.height / s);
    out.paint = Box::new(move |area, tone, at| painter.paint(area, tone, at));
    let belly = fur.shade_clamped(1.2);

    // The body, rump to the neck, tipped up, furred, paler underneath.
    let (p, s1, h) = (at("pelvis"), at("spine_01"), at("head"));
    let rise = add(h, mul(p, -1.0));
    let up = mul(rise, 1.0 / hypot(&rise));
    let body = [
        Ring::new(
            add(p, mul(up, -0.45)),
            up,
            0.12 * build,
            0.1 * build,
            bone("pelvis"),
        ),
        Ring::new(
            add(p, mul(up, -0.15)),
            up,
            0.38 * build,
            0.34 * build,
            bone("pelvis"),
        ),
        Ring::new(
            lerp(p, s1, 0.6),
            up,
            0.48 * build,
            0.44 * build,
            vec![("pelvis".into(), 0.5), ("spine_01".into(), 0.5)],
        ),
        Ring::new(s1, up, 0.46 * build, 0.42 * build, bone("spine_01")),
        Ring::new(
            lerp(s1, h, 0.7),
            up,
            0.3 * build,
            0.3 * build,
            vec![("spine_01".into(), 0.5), ("head".into(), 0.5)],
        ),
    ];
    out.tube(
        &body,
        10,
        &|_, angle| {
            if angle.abs() > 2.2 {
                belly.clone()
            } else {
                fur.clone()
            }
        },
        &TubeOpts::default(),
    );

    // The head: round, a short snout, a jaw under it, tall ears, small eyes, fangs.
    let face = [0.0, -0.2, 1.0];
    let hp = |x: f64, dy: f64, dz: f64| add(h, mul(add([x, dy, 0.0], mul(face, dz)), big));
    let ring = |dz: f64, dy: f64, rx: f64, rz: f64, bones: &str| {
        Ring::new(hp(0.0, dy, dz), face, rx * big, rz * big, bone(bones))
    };
    out.tube(
        &[
            ring(-0.3, 0.0, 0.15, 0.15, "head"),
            ring(-0.15, 0.02, 0.32, 0.3, "head"),
            ring(0.15, 0.0, 0.3, 0.26, "head"),
            ring(0.4, -0.04, 0.16, 0.13, "head"),
            ring(0.55, -0.05, 0.1, 0.08, "head"),
        ],
        10,
        &|_, _| fur.clone(),
        &TubeOpts {
            end_color: Some(claw.clone()),
            ..TubeOpts::default()
        },
    );
    out.tube(
        &[
            ring(0.1, -0.2, 0.18, 0.06, "jaw"),
            ring(0.45, -0.17, 0.1, 0.04, "jaw"),
        ],
        6,
        &|_, _| fur.shade_clamped(0.8),
        &TubeOpts::default(),
    );
    let head = bone("head");
    for x in [-1.0, 1.0] {
        out.gem(hp(x * 0.17, 0.1, 0.3), 0.045 * big, &tag("eyes"), &head);
        out.path(
            &[hp(x * 0.07, -0.12, 0.45), hp(x * 0.07, -0.27, 0.45)],
            &[0.025 * big, 0.003],
            4,
            &|_, _| tag("teeth"),
            &|_| bone("head"),
            &PathOpts::capped(),
        );
        // An ear: a tall leaf, its inside darker, both faces drawn.
        let ear = [
            hp(x * 0.05, 0.24, -0.1),
            hp(x * 0.5, 0.9, -0.22),
            hp(x * 0.38, 0.06, -0.16),
        ];
        let inner = [
            hp(x * 0.12, 0.26, -0.09),
            hp(x * 0.44, 0.75, -0.19),
            hp(x * 0.34, 0.13, -0.13),
        ];
        for toward in [false, true] {
            let color = if toward {
                skin.shade_clamped(0.7)
            } else {
                fur.clone()
            };
            out.face(ear, &color, &head, hp(0.0, 0.4, -1.0), None, toward);
        }
        out.face(
            inner,
            &skin.shade_clamped(0.6),
            &head,
            hp(x * 0.3, 0.4, -1.0),
            None,
            false,
        );
    }

    // Wings: the arm, four fingers, and skin between them and back to the foot, both faces drawn.
    for side in ["l", "r"] {
        let x = if side == "l" { 1.0 } else { -1.0 };
        let n = |name: &str| format!("{name}_{side}");
        let (sh, el, wr, ft) = (
            at(&n("wing_01")),
            at(&n("wing_02")),
            at(&n("wing_03")),
            at(&n("foot")),
        );
        let (ws, we, ww, wf) = (
            bone(&n("wing_01")),
            bone(&n("wing_02")),
            bone(&n("wing_03")),
            bone(&n("foot")),
        );
        let tips: Vec<V3> = FINGERS
            .iter()
            .map(|&[fx, fy, fz]| add(wr, [x * fx, fy, fz]))
            .collect();
        let arm = [ws.clone(), ws.clone(), we.clone(), ww.clone()];
        out.path(
            &[add(sh, [-x * 0.15, -0.1, 0.0]), sh, el, wr],
            &[0.16, 0.13, 0.1, 0.07].map(|r| r * build),
            6,
            &|_, _| fur.clone(),
            &|i| arm[i].clone(),
            &PathOpts::carried(),
        );
        for &f in &tips {
            out.path(
                &[wr, lerp(wr, f, 0.5), f],
                &[0.05, 0.035, 0.008],
                4,
                &|_, _| skin.shade_clamped(0.7),
                &|_| ww.clone(),
                &PathOpts::capped(),
            );
        }
        out.path(
            &[wr, add(wr, [x * 0.05, 0.3, 0.25])],
            &[0.05, 0.004],
            4,
            &|_, _| claw.clone(),
            &|_| ww.clone(),
            &PathOpts::capped(),
        );
        // Each edge between tips sags in toward the wrist, a scallop; then down to the foot.
        let mut edge = tips.clone();
        edge.push(ft);
        let mut corners: Vec<(V3, Bones)> = vec![(wr, ww.clone())];
        for (i, &q) in edge.iter().enumerate() {
            corners.push((q, if i < 4 { ww.clone() } else { wf.clone() }));
            if let Some(&next) = edge.get(i + 1) {
                corners.push((
                    lerp(lerp(q, next, 0.5), wr, 0.22),
                    if i < 3 { ww.clone() } else { we.clone() },
                ));
            }
        }
        let front = add(wr, [0.0, 0.0, 3.0]);
        let mut panel = |a: &(V3, Bones), b: &(V3, Bones), cc: &(V3, Bones)| {
            for toward in [false, true] {
                out.face(
                    [a.0, b.0, cc.0],
                    &skin,
                    &a.1,
                    front,
                    Some([&a.1, &b.1, &cc.1]),
                    toward,
                );
            }
        };
        for i in 1..corners.len() - 1 {
            panel(&corners[0], &corners[i], &corners[i + 1]);
        }
        // From the wrist back to the elbow and the shoulder, and down the flank to the foot.
        let flank = (add(p, [x * 0.35 * build, 0.1, -0.05]), bone("pelvis"));
        let (w, f, e, s0) = (
            (wr, ww.clone()),
            (ft, wf.clone()),
            (el, we.clone()),
            (sh, ws.clone()),
        );
        panel(&w, &f, &e);
        panel(&e, &f, &flank);
        panel(&e, &flank, &s0);
        // A leg, thin, with a clawed foot.
        let t = at(&n("thigh"));
        let leg = [bone(&n("thigh")), bone(&n("thigh")), wf.clone()];
        out.path(
            &[t, lerp(t, ft, 0.5), ft],
            &[0.1, 0.07, 0.05].map(|r| r * build),
            5,
            &|_, _| fur.clone(),
            &|i| leg[i].clone(),
            &PathOpts::capped(),
        );
        for spread in [-0.08, 0.0, 0.08] {
            out.path(
                &[ft, add(ft, [spread, -0.2, 0.12])],
                &[0.03, 0.004],
                4,
                &|_, _| claw.clone(),
                &|_| wf.clone(),
                &PathOpts::capped(),
            );
        }
    }
    Some(scaled(out, &canonical, s, false))
}

/// Turns `name_l` by `[x, y, z]` and `name_r` mirrored, `[x, -y, -z]`.
fn both(q: &mut Pose, name: &str, [x, y, z]: V3) {
    q.turn(&format!("{name}_l"), [x, y, z]);
    q.turn(&format!("{name}_r"), [x, -y, -z]);
}

/// The wings beating at phase `u`, `amount` radians each way: the arm leads, the hand lags, and
/// the wing folds back a little on the way up.
fn flap(q: &mut Pose, u: f64, amount: f64, spread: f64) {
    let a = (TAU * u).sin();
    let fold = 0.25 * amount * (TAU * u).cos().max(0.0);
    both(q, "wing_01", [0.0, fold, amount * a + spread]);
    both(q, "wing_02", [0.0, fold, 0.6 * amount * (TAU * u - 0.6).sin()]);
    both(q, "wing_03", [0.0, -fold, 0.5 * amount * (TAU * u - 1.2).sin()]);
}

/// The wings drawn in along the body: 0 spread, 1 folded.
fn folded(q: &mut Pose, k: f64) {
    both(q, "wing_01", [0.0, 0.6 * k, -0.9 * k]);
    both(q, "wing_02", [0.0, 1.4 * k, 0.4 * k]);
    both(q, "wing_03", [0.0, 1.2 * k, -0.6 * k]);
}

/// Hovering at phase `u`, the wings beating `amount`, the body tipped by `pitch`.
fn hover(u: f64, amount: f64, pitch: f64) -> Pose {
    let mut q = Pose::default();
    flap(&mut q, u, amount, 0.0);
    q.turn("pelvis", [pitch, 0.0, 0.0])
        .turn("head", [-0.6 * pitch, 0.0, 0.0]);
    both(&mut q, "thigh", [0.3 * pitch, 0.0, 0.0]);
    q.lift([0.0, -0.25 * (TAU * u).sin(), 0.0]);
    q
}

/// A look's clips.
pub fn clips(_look: &Look, _bodies: &Bodies) -> Vec<Posed> {
    vec![
        Posed::new("Hover_Loop", 0.7, 0.0, |t| hover(t / 0.7, 0.75, 0.0)),
        Posed::new("Fly_Slow_Loop", 0.6, 7.0, |t| hover(t / 0.6, 0.8, 0.5)),
        Posed::new("Fly_Loop", 0.45, 18.0, |t| hover(t / 0.45, 0.85, 0.9)),
        // A dart forward, the head thrust out and the jaw wide, then back.
        Posed::new("Bite", 0.8, 0.0, |t| {
            let u = t / 0.8;
            let lunge = hump(u, 0.15, 0.4, 0.55, 0.9);
            let open = hump(u, 0.1, 0.3, 0.45, 0.55);
            let mut q = hover(u * 2.0, 0.6, 0.6 * lunge);
            let bob = q.pelvis.unwrap_or_default()[1];
            q.turn("jaw", [0.8 * open, 0.0, 0.0])
                .lift([0.0, bob, 1.6 * lunge]);
            q
        }),
        // Up high, then wings swept back and down through what's ahead, and round back up.
        Posed::new("Swoop", 1.8, 0.0, |t| {
            let u = t / 1.8;
            let rise = hump(u, 0.0, 0.3, 0.35, 0.5);
            let dive = hump(u, 0.35, 0.55, 0.6, 1.0);
            let open = hump(u, 0.4, 0.5, 0.6, 0.65);
            let mut q = Pose::default();
            flap(&mut q, u * 3.0, 0.8 * (1.0 - dive), 0.0);
            if dive > 0.0 {
                folded(&mut q, 0.6 * dive);
            }
            q.turn("pelvis", [-0.3 * rise + 1.0 * dive, 0.0, 0.0])
                .turn("head", [-0.6 * dive, 0.0, 0.0])
                .turn("jaw", [0.8 * open, 0.0, 0.0])
                .lift([0.0, 2.2 * rise - 1.6 * dive, 3.0 * dive]);
            q
        }),
        // Hanging still on wide-spread wings, trembling, the head back and the jaw wide.
        Posed::new("Screech", 2.0, 0.0, |t| {
            let u = t / 2.0;
            let up = hump(u, 0.0, 0.2, 0.8, 1.0);
            let shake = 0.06 * (TAU * u * 14.0).sin() * up;
            let mut q = Pose::default();
            flap(&mut q, u * 3.0, 0.75 * (1.0 - up) + 0.15 * up, 0.25 * up);
            q.turn("pelvis", [-0.2 * up, 0.0, 0.0])
                .turn("head", [-0.5 * up + shake, shake, 0.0])
                .turn("jaw", [0.9 * up, 0.0, 0.0])
                .lift([0.0, 0.6 * up, 0.0]);
            q
        }),
        Posed::new("Hit", 0.5, 0.0, |t| {
            let k = hump(t / 0.5, 0.0, 0.2, 0.35, 1.0);
            let mut q = Pose::default();
            flap(&mut q, 0.75, 0.6 * k, 0.0);
            q.turn("pelvis", [-0.4 * k, 0.3 * k, 0.0])
                .turn("head", [-0.3 * k, 0.0, 0.0])
                .turn("jaw", [0.4 * k, 0.0, 0.0])
                .lift([0.0, 0.2 * k, -0.6 * k]);
            q
        }),
        // The wings crumple and it drops, turning over, to lie on the ground.
        Posed::new("Death", 1.8, 0.0, |t| {
            let u = t / 1.8;
            let fall = ease(u / 0.6);
            let flail = hump(u, 0.0, 0.1, 0.3, 0.5);
            let mut q = Pose::default();
            flap(&mut q, u * 4.0, 0.6 * flail, 0.0);
            folded(&mut q, 0.5 * fall);
            q.turn("pelvis", [1.4 * fall, 0.0, 0.8 * fall])
                .turn("head", [0.4 * fall, 0.0, 0.0])
                .turn("jaw", [0.3 * fall, 0.0, 0.0])
                .lift([0.0, -(HOVER - 0.5) * fall, 0.5 * fall]);
            q
        }),
    ]
}

/// The clip for each creature role.
pub fn roles(_look: &Look, _bodies: &Bodies) -> Roles {
    vec![
        ("idle", Some("Hover_Loop")),
        ("walk", Some("Fly_Slow_Loop")),
        ("run", Some("Fly_Loop")),
        ("fly", Some("Fly_Loop")),
        ("attack", Some("Bite")),
        ("bigAttack", Some("Swoop")),
        ("cast", None),
        ("shoot", None),
        ("breath", None),
        ("battleCry", Some("Screech")),
        ("hit", Some("Hit")),
        ("death", Some("Death")),
    ]
}

#[cfg(test)]
#[test]
fn bats_are_built_and_posed_as_the_old_client_did() {
    super::tests::check(&["bat"]);
}
