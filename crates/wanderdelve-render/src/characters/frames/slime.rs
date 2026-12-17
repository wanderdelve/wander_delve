//! Slimes, a port of the old client's `character/slime.js`: a dome of jelly that squashes and
//! stretches as it moves, hopping, eyes on its front. Its `body` bone sits at the middle of its
//! base, so stretching it squashes the slime onto the ground; its `top` bone sways the upper half.
//!
//! A wisp is a glowing orb on the same bones, floating, motes of light circling it on an `orbit`
//! bone. It's drawn glowing.
//!
//! A look gives its height (to the top of the dome, or the wisp's float), build (wider or
//! narrower) and its coloration. Shapes are in the slime's own feet, a slime 1ft tall, scaled to
//! the look's height. It faces +z.

use std::f64::consts::PI;

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::super::math::js_round;
use super::super::mesh::{MeshOut, PathOpts, Ring, TubeOpts, bone};
use super::super::paint::Painter;
use super::{Joint, Pose, Posed, Roles, TAU, ease, hump, index_of, joint, mirrored, scaled, shape_of, tag};

/// The areas its faces are tagged with, in named groups.
const AREA_GROUPS: &[(&str, &[&str])] = &[("everything", &["jelly", "eyes", "dark", "eyeWhites"])];

/// How high a wisp's middle floats, in the wisp's own feet.
const FLOAT: f64 = 0.55;

/// Whether a look's body is a wisp.
fn is_wisp(look: &Look, bodies: &Bodies) -> bool {
    shape_of(bodies, &look.body, &["slime"], "slime").is_some_and(|sp| sp.truthy("wisp"))
}

fn joints(wisp: bool) -> Vec<Joint> {
    if wisp {
        return vec![
            joint("root", None, [0.0, 0.0, 0.0]),
            joint("pelvis", Some("root"), [0.0, FLOAT, 0.0]),
            joint("body", Some("pelvis"), [0.0, FLOAT, 0.0]),
            joint("top", Some("body"), [0.0, FLOAT + 0.1, 0.0]),
            joint("orbit", Some("pelvis"), [0.0, FLOAT, 0.0]),
        ];
    }
    vec![
        joint("root", None, [0.0, 0.0, 0.0]),
        joint("pelvis", Some("root"), [0.0, 0.0, 0.0]),
        joint("body", Some("pelvis"), [0.0, 0.0, 0.0]),
        joint("top", Some("body"), [0.0, 0.45, 0.0]),
    ]
}

/// The mesh of a look, its scale the look's height.
pub fn mesh(look: &Look, bodies: &Bodies) -> Option<BodyMesh> {
    let sp = shape_of(bodies, &look.body, &["slime"], "slime")?;
    let wisp = sp.truthy("wisp");
    let s = look.height;
    let canonical = mirrored(&joints(wisp), 1.0);
    let wide = 0.8 + 0.4 * look.build;
    let mut out = MeshOut::painted(
        index_of(&canonical),
        Painter::for_frame(look, bodies, AREA_GROUPS, 1.0),
    );
    if wisp {
        wisp_body(&mut out, wide);
        return Some(scaled(out, &canonical, s, true));
    }
    let jelly = tag("jelly");
    // The dome, flat underneath, base to crown: [height, radius]; the upper rings sway with the top.
    let rows = [
        [0.0, 0.02],
        [0.0, 0.85],
        [0.12, 1.0],
        [0.35, 0.98],
        [0.6, 0.82],
        [0.82, 0.55],
        [0.95, 0.25],
        [1.0, 0.04],
    ];
    let bones_at = |y: f64| {
        if y < 0.3 {
            bone("body")
        } else if y < 0.6 {
            vec![("body".into(), (0.6 - y) / 0.3), ("top".into(), (y - 0.3) / 0.3)]
        } else {
            bone("top")
        }
    };
    let rings: Vec<Ring> = rows
        .iter()
        .map(|&[y, r]| {
            Ring::new(
                [0.0, y, 0.0],
                [0.0, 1.0, 0.0],
                r * 0.6 * wide,
                r * 0.6 * wide,
                bones_at(y),
            )
        })
        .collect();
    out.tube(
        &rings,
        12,
        &|band, angle| {
            if band < 2 {
                jelly.shade_clamped(0.7)
            } else if (band as f64 + js_round(angle * 2.0)) % 5.0 == 0.0 {
                jelly.shade_clamped(1.15)
            } else {
                jelly.clone()
            }
        },
        &TubeOpts::default(),
    );
    // Eyes and a mouth.
    for x in [-1.0, 1.0] {
        out.gem(
            [x * 0.16, 0.6, 0.46 * wide],
            0.07,
            &tag("eyeWhites"),
            &bone("top"),
        );
        out.gem(
            [x * 0.16, 0.6, 0.46 * wide + 0.05],
            0.035,
            &tag("eyes"),
            &bone("top"),
        );
    }
    out.path(
        &[
            [-0.12, 0.42, 0.53 * wide],
            [0.0, 0.39, 0.56 * wide],
            [0.12, 0.42, 0.53 * wide],
        ],
        &[0.025, 0.03, 0.025],
        4,
        &|_, _| tag("dark"),
        &|_| vec![("body".into(), 0.5), ("top".into(), 0.5)],
        &PathOpts::capped(),
    );
    Some(scaled(out, &canonical, s, false))
}

/// A ball of light: a pale core inside a shell of the glow color, wisps of it trailing below, and
/// three motes circling.
fn wisp_body(out: &mut MeshOut, wide: f64) {
    let ball = |out: &mut MeshOut, y0: f64, r: f64, color: &str, bones: &str, bands: usize| {
        let rows: Vec<Ring> = (0..=bands)
            .map(|i| {
                let a = (PI * i as f64) / bands as f64;
                let w = (r * a.sin()).max(0.01);
                Ring::new([0.0, y0 - r * a.cos(), 0.0], [0.0, 1.0, 0.0], w, w, bone(bones))
            })
            .collect();
        let color = tag(color);
        out.tube(
            &rows,
            10,
            &|band, _| color.shade_clamped(1.0 + 0.08 * (band as f64).sin()),
            &TubeOpts::default(),
        );
    };
    ball(out, FLOAT, 0.2 * wide, "jelly", "body", 8);
    ball(out, FLOAT + 0.02, 0.1 * wide, "eyes", "top", 6);
    // Trailing flames below, thinning to points.
    for [x, z, len] in [[0.0, 0.0, 0.3], [0.07, 0.04, 0.22], [-0.06, -0.05, 0.24]] {
        out.path(
            &[
                [x, FLOAT - 0.1, z],
                [x * 1.3, FLOAT - 0.1 - len / 2.0, z * 1.3],
                [x * 1.6, FLOAT - 0.1 - len, z * 1.6],
            ],
            &[0.09, 0.05, 0.01].map(|r| r * wide),
            6,
            &|_, _| tag("jelly").shade_clamped(0.85),
            &|_| bone("body"),
            &PathOpts::capped(),
        );
    }
    for i in 0..3 {
        let a = (TAU * i as f64) / 3.0;
        out.gem(
            [0.34 * a.cos(), FLOAT + 0.08 * (2.0 * a).sin(), 0.34 * a.sin()],
            0.045,
            &tag("eyes"),
            &bone("orbit"),
        );
    }
}

/// Squashed by `k` (positive flatter and wider, negative taller and thinner), keeping its volume.
fn squash(pose: &mut Pose, k: f64) {
    let y = 1.0 - k;
    let across = 1.0 / y.max(0.05).sqrt();
    pose.stretch("body", [across, y, across]);
}

/// A hop at phase `u`: squashed as it lands and pushes off, stretched in the air.
fn hop(u: f64, high: f64, forward: f64) -> Pose {
    let air = (PI * u).sin();
    let squeeze = 0.25 * (TAU * u).cos().max(0.0) - 0.15 * air;
    let mut q = Pose::default();
    q.turn("top", [-0.15 * forward * (TAU * u).cos(), 0.0, 0.0]);
    squash(&mut q, squeeze);
    q.lift([0.0, high * air * air, 0.0]);
    q
}

fn slime_poses() -> Vec<Posed> {
    vec![
        Posed::new("Idle_Loop", 2.5, 0.0, |t| {
            let u = t / 2.5;
            let mut q = Pose::default();
            q.turn("top", [0.06 * (TAU * u * 2.0).sin(), 0.0, 0.08 * (TAU * u).sin()]);
            squash(&mut q, 0.06 * (TAU * u).sin());
            q
        }),
        Posed::new("Walk_Loop", 0.9, 1.4, |t| hop(t / 0.9, 0.35, 1.0)),
        Posed::new("Run_Fwd_Loop", 0.55, 3.5, |t| hop(t / 0.55, 0.6, 1.6)),
        // Up tall, then over and down onto what's ahead.
        Posed::new("Engulf", 1.2, 0.0, |t| {
            let u = t / 1.2;
            let rise = hump(u, 0.0, 0.3, 0.35, 0.5);
            let over = hump(u, 0.35, 0.55, 0.75, 1.0);
            let mut q = Pose::default();
            q.turn("top", [0.9 * over, 0.0, 0.0])
                .turn("body", [0.2 * over, 0.0, 0.0]);
            squash(&mut q, -0.45 * rise + 0.3 * over);
            q.lift([0.0, 0.0, 0.45 * over]);
            q
        }),
        // Squashed flat, a leap high, and down hard, spreading wide.
        Posed::new("Slam", 1.6, 0.0, |t| {
            let u = t / 1.6;
            let crouch = hump(u, 0.0, 0.2, 0.25, 0.3);
            let air = hump(u, 0.25, 0.45, 0.5, 0.65);
            let splat = hump(u, 0.62, 0.68, 0.8, 1.0);
            let mut q = Pose::default();
            q.turn("top", [0.2 * air, 0.0, 0.0]);
            squash(&mut q, 0.35 * crouch - 0.35 * air + 0.55 * splat);
            q.lift([0.0, 2.2 * air, 0.8 * ease((u - 0.25) / 0.4)]);
            q
        }),
        // Swelling up, shaking all over.
        Posed::new("Quiver", 2.0, 0.0, |t| {
            let u = t / 2.0;
            let up = hump(u, 0.0, 0.2, 0.75, 1.0);
            let shake = (TAU * u * 10.0).sin() * up;
            let swell = 1.0 + 0.3 * up;
            let mut q = Pose::default();
            q.turn("top", [0.12 * shake, 0.0, 0.15 * shake]).stretch(
                "body",
                [
                    swell * (1.0 + 0.05 * shake),
                    swell * (1.0 - 0.05 * shake),
                    swell * (1.0 + 0.05 * shake),
                ],
            );
            q
        }),
        Posed::new("Hit", 0.5, 0.0, |t| {
            let q0 = hump(t / 0.5, 0.0, 0.15, 0.3, 1.0);
            let wobble = (TAU * (t / 0.5) * 3.0).sin() * (1.0 - t / 0.5);
            let mut q = Pose::default();
            q.turn("top", [-0.4 * q0, 0.0, 0.1 * wobble]);
            squash(&mut q, 0.25 * q0 - 0.1 * wobble);
            q.lift([0.0, 0.0, -0.15 * q0]);
            q
        }),
        // Melting into a puddle.
        Posed::new("Death", 2.2, 0.0, |t| {
            let u = t / 2.2;
            let melt = ease(u / 0.85);
            let shake = hump(u, 0.0, 0.1, 0.25, 0.4) * (TAU * u * 8.0).sin();
            let mut q = Pose::default();
            q.turn("top", [0.15 * shake, 0.0, 0.0])
                .stretch("body", [1.0 + 1.1 * melt, 1.0 - 0.9 * melt, 1.0 + 1.1 * melt]);
            q
        }),
    ]
}

/// A wisp bobs and drifts, its motes circling; `spin` turns them faster.
fn drift(u: f64, bob: f64, spin: f64, lean: f64) -> Pose {
    let mut q = Pose::default();
    q.turn("orbit", [0.0, TAU * spin * u, 0.0])
        .turn("body", [lean, 0.0, 0.0])
        .lift([0.0, bob * (TAU * u).sin(), 0.0]);
    q
}

fn wisp_poses() -> Vec<Posed> {
    let even = |v: f64| [v, v, v];
    vec![
        Posed::new("Idle_Loop", 2.0, 0.0, move |t| {
            let mut q = drift(t / 2.0, 0.06, 1.0, 0.0);
            q.stretch("body", even(1.0 + 0.05 * (TAU * (t / 2.0) * 2.0).sin()));
            q
        }),
        Posed::new("Walk_Loop", 1.5, 1.6, |t| drift(t / 1.5, 0.05, 1.0, 0.15)),
        Posed::new("Run_Fwd_Loop", 1.0, 4.0, |t| drift(t, 0.04, 2.0, 0.3)),
        // A dart forward to touch, flaring, and back.
        Posed::new("Touch", 0.9, 0.0, move |t| {
            let u = t / 0.9;
            let dart = hump(u, 0.15, 0.4, 0.5, 0.85);
            let mut q = drift(u, 0.03, 1.5, 0.4 * dart);
            let bob = q.pelvis.unwrap_or_default()[1];
            q.stretch("body", even(1.0 + 0.35 * hump(u, 0.35, 0.45, 0.5, 0.7)))
                .lift([0.0, bob, 0.5 * dart]);
            q
        }),
        // Drawing in small and dim, then bursting wide, the motes flung out.
        Posed::new("Flare", 1.5, 0.0, move |t| {
            let u = t / 1.5;
            let draw = hump(u, 0.0, 0.35, 0.45, 0.55);
            let burst = hump(u, 0.45, 0.55, 0.7, 1.0);
            let k = 1.0 - 0.35 * draw + 0.9 * burst;
            let mut q = drift(u, 0.02, 3.0, 0.0);
            q.stretch("body", [k, k, k])
                .stretch("orbit", even(1.0 + 1.2 * burst));
            q
        }),
        // The motes whirling fast, the orb pulsing.
        Posed::new("Whirl", 1.6, 0.0, move |t| {
            let u = t / 1.6;
            let up = hump(u, 0.0, 0.15, 0.8, 1.0);
            let mut q = drift(u, 0.1 * up, 1.0 + 5.0 * up, 0.0);
            q.stretch("body", even(1.0 + 0.15 * up * (TAU * u * 6.0).sin()))
                .lift([0.0, 0.25 * up, 0.0]);
            q
        }),
        Posed::new("Hit", 0.5, 0.0, move |t| {
            let u = t / 0.5;
            let q0 = hump(u, 0.0, 0.15, 0.3, 1.0);
            let mut q = drift(u, 0.0, 0.5, -0.4 * q0);
            q.stretch("body", even(1.0 - 0.3 * q0))
                .lift([0.0, 0.0, -0.2 * q0]);
            q
        }),
        // Guttering and sinking to an ember on the ground, its motes settled round it, so there's a
        // body to loot.
        Posed::new("Death", 2.0, 0.0, move |t| {
            let u = t / 2.0;
            let fade = ease(u / 0.9);
            let flicker = 1.0 + 0.2 * (TAU * u * 9.0).sin() * (1.0 - fade);
            let [wide, tall] = [1.0 - 0.3 * fade, 1.0 - 0.7 * fade].map(|k| k * flicker);
            let mut q = drift(u, 0.0, 0.5, 0.0);
            q.stretch("body", [wide, tall, wide])
                .stretch("orbit", [1.0 + 0.3 * fade, 1.0 - 0.7 * fade, 1.0 + 0.3 * fade])
                .lift([0.0, -0.45 * fade, 0.0]);
            q
        }),
    ]
}

/// A look's clips.
pub fn clips(look: &Look, bodies: &Bodies) -> Vec<Posed> {
    if is_wisp(look, bodies) {
        wisp_poses()
    } else {
        slime_poses()
    }
}

/// The clip for each creature role.
pub fn roles(look: &Look, bodies: &Bodies) -> Roles {
    if is_wisp(look, bodies) {
        return vec![
            ("idle", Some("Idle_Loop")),
            ("walk", Some("Walk_Loop")),
            ("run", Some("Run_Fwd_Loop")),
            ("fly", Some("Walk_Loop")),
            ("attack", Some("Touch")),
            ("bigAttack", Some("Flare")),
            ("cast", None),
            ("shoot", None),
            ("breath", None),
            ("battleCry", Some("Whirl")),
            ("hit", Some("Hit")),
            ("death", Some("Death")),
        ];
    }
    vec![
        ("idle", Some("Idle_Loop")),
        ("walk", Some("Walk_Loop")),
        ("run", Some("Run_Fwd_Loop")),
        ("fly", None),
        ("attack", Some("Engulf")),
        ("bigAttack", Some("Slam")),
        ("cast", None),
        ("shoot", None),
        ("breath", None),
        ("battleCry", Some("Quiver")),
        ("hit", Some("Hit")),
        ("death", Some("Death")),
    ]
}

#[cfg(test)]
#[test]
fn slimes_are_built_and_posed_as_the_old_client_did() {
    super::tests::check(&["slime"]);
}
