//! Crawlers, a port of the old client's `character/crawler.js`: a body low between many jointed
//! legs. A spider has eight long legs round a round body, fangs, a cluster of eyes and a great
//! abdomen behind; a scorpion has eight short legs, two pincers ahead and a tail curled up over
//! its back with a sting at the end; a beetle has six legs, a horn, jaws, and a hard shell over its
//! back that opens in halves. A crab has two great pincers before a wide flat shell, its eyes on
//! stalks; an ant (and a hivari, its great spined kin) a head, a narrow waist and a swollen
//! abdomen, with jaws and feelers; a wasp an ant's body with wings, hovering with its legs
//! hanging, a sting at its tail.
//!
//! A look gives its height (to the top of its knees or tail), build (thicker or thinner), limbs
//! (its legs' thickness) and its coloration. Shapes are in the species' own feet, scaled so the
//! top of it is the look's height. Each faces +z, its feet on y = 0, its left toward +x.
//!
//! A shape gives `y`, the body's height; `legs`, each leg's angle out from the side (degrees,
//! forward positive) and its hip's place along the body; `hipOut` and `reach`; `rise`, how far the
//! knees lift above the hips; `thick`; `kind`, the body plan; `hover`, off the ground, legs
//! hanging; and `spines`, a hivari's.

use std::f64::consts::PI;

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::super::math::{V3, add, lerp, mul};
use super::super::mesh::{Bones, MeshOut, Paint, PathOpts, Ring, TubeOpts, bone};
use super::super::paint::Painter;
use super::{
    Joint, Pose, Posed, Roles, Shape, TAU, ease, hump, index_of, joint, mirrored, scaled, shape_of, tag,
    top_of,
};

/// The areas its faces are tagged with, in named groups.
const AREA_GROUPS: &[(&str, &[&str])] = &[(
    "everything",
    &["carapace", "markings", "claws", "eyes", "dark", "wings"],
)];

const RAD: f64 = PI / 180.0;
const SCORPION_TAIL: [&str; 5] = ["tail_01", "tail_02", "tail_03", "tail_04", "tail_05"];

/// A crawler's shape, read once.
#[derive(Clone)]
struct Sp {
    kind: String,
    y: f64,
    legs: Vec<[f64; 2]>,
    hip_out: f64,
    reach: f64,
    rise: f64,
    thick: f64,
    hover: bool,
    spines: bool,
}

impl Sp {
    fn of(shape: &Shape) -> Self {
        let legs = shape
            .get("legs")
            .and_then(|v| v.as_array())
            .map(|legs| {
                legs.iter()
                    .map(|leg| [0, 1].map(|k| leg.get(k).and_then(|v| v.as_f64()).unwrap_or(f64::NAN)))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            kind: shape.text("kind").unwrap_or("").to_string(),
            y: shape.n("y", f64::NAN),
            legs,
            hip_out: shape.n("hipOut", f64::NAN),
            reach: shape.n("reach", f64::NAN),
            rise: shape.n("rise", f64::NAN),
            thick: shape.n("thick", f64::NAN),
            hover: shape.truthy("hover"),
            spines: shape.truthy("spines"),
        }
    }

    fn is(&self, kind: &str) -> bool {
        self.kind == kind
    }
}

fn crawler_of(look: &Look, bodies: &Bodies) -> Option<Sp> {
    shape_of(bodies, &look.body, &["crawler"], "spider").map(|s| Sp::of(&s))
}

/// Each leg's joints: hip, knee (up and out), ankle and foot (on the ground).
struct Leg {
    hip: V3,
    knee: V3,
    ankle: V3,
    foot: V3,
}

fn leg_joints(sp: &Sp, [angle, z]: [f64; 2]) -> Leg {
    let d = [(angle * RAD).cos(), 0.0, (angle * RAD).sin()];
    let hip = [sp.hip_out * d[0], sp.y - 0.1, z + 0.3 * sp.hip_out * d[2]];
    let knee = add(add(hip, mul(d, 0.38 * sp.reach)), [0.0, sp.rise, 0.0]);
    let mut foot = add(hip, mul(d, sp.reach));
    // A hovering crawler's legs hang below it, bent back a little.
    foot[1] = if sp.hover { hip[1] - 0.9 * sp.reach } else { 0.0 };
    if sp.hover {
        foot[2] -= 0.3 * sp.reach;
    }
    let ankle = add(lerp(knee, foot, 0.6), mul(d, 0.1 * sp.reach));
    Leg {
        hip,
        knee,
        ankle,
        foot,
    }
}

fn joints(sp: &Sp) -> Vec<Joint> {
    let y = sp.y;
    let head_z = if sp.is("scorpion") {
        1.0
    } else if sp.is("ant") {
        0.7
    } else {
        0.8
    };
    let mut out = vec![
        joint("root", None, [0.0, 0.0, 0.0]),
        joint("pelvis", Some("root"), [0.0, y, 0.0]),
        joint("head", Some("pelvis"), [0.0, y, head_z]),
        joint(
            "abdomen",
            Some("pelvis"),
            [0.0, y, if sp.is("ant") { -0.5 } else { -0.4 }],
        ),
    ];
    for (i, leg) in sp.legs.iter().enumerate() {
        let Leg { hip, knee, ankle, .. } = leg_joints(sp, *leg);
        let n = |k: usize| format!("leg_{}_0{k}_l", i + 1);
        out.push(joint(n(1), Some("pelvis"), hip));
        out.push(joint(n(2), Some(&n(1)), knee));
        out.push(joint(n(3), Some(&n(2)), ankle));
    }
    if sp.is("spider") {
        out.push(joint("fang_l", Some("head"), [0.14, y - 0.05, 1.05]));
    }
    if sp.is("beetle") {
        out.push(joint("jaw_l", Some("head"), [0.18, y - 0.1, 1.45]));
    }
    if sp.is("ant") {
        out.push(joint("jaw_l", Some("head"), [0.16, y - 0.05, 1.2]));
    }
    if sp.hover {
        out.push(joint("wing_l", Some("pelvis"), [0.12, y + 0.3, 0.2]));
    }
    if sp.is("scorpion") || sp.is("crab") {
        out.push(joint("claw_01_l", Some("pelvis"), [0.35, y, 1.0]));
        out.push(joint("claw_02_l", Some("claw_01_l"), [1.0, y + 0.15, 1.5]));
        out.push(joint("claw_03_l", Some("claw_02_l"), [0.8, y + 0.15, 2.2]));
        out.push(joint("finger_l", Some("claw_03_l"), [0.95, y + 0.15, 2.75]));
    }
    if sp.is("scorpion") {
        let tail = [
            [0.0, y + 0.1, -1.8],
            [0.0, y + 0.75, -2.35],
            [0.0, y + 1.5, -2.5],
            [0.0, y + 2.15, -2.2],
            [0.0, y + 2.5, -1.6],
        ];
        for (i, p) in tail.iter().enumerate() {
            let parent = if i > 0 { SCORPION_TAIL[i - 1] } else { "abdomen" };
            out.push(joint(SCORPION_TAIL[i], Some(parent), *p));
        }
        out.push(joint("tail_end", Some("tail_05"), [0.0, y + 2.4, -1.05]));
    }
    if sp.is("beetle") {
        out.push(joint("shell_l", Some("abdomen"), [0.1, y + 0.55, -0.1]));
    }
    out
}

/// How an egg shape is made: where it's widest along it (0 to 1), which faces it leaves out, and
/// how many rings.
struct BlobOpts {
    widest: f64,
    skip: Option<std::rc::Rc<dyn Fn(usize, f64) -> bool>>,
    rings: usize,
}

impl Default for BlobOpts {
    fn default() -> Self {
        Self {
            widest: 0.5,
            skip: None,
            rings: 7,
        }
    }
}

/// An egg shape along a line, `length` long, `rx` wide and `ry` deep at its widest.
#[allow(clippy::too_many_arguments)]
fn blob(
    out: &mut MeshOut,
    center: V3,
    dir: V3,
    length: f64,
    rx: f64,
    ry: f64,
    bones: &dyn Fn(f64) -> Bones,
    color: &dyn Fn(usize, f64) -> Paint,
    opts: BlobOpts,
) {
    let rows: Vec<Ring> = (0..opts.rings)
        .map(|k| {
            let t = k as f64 / (opts.rings - 1) as f64;
            let r = if t < opts.widest {
                ((t / opts.widest) * (PI / 2.0)).sin()
            } else {
                (((t - opts.widest) / (1.0 - opts.widest)) * (PI / 2.0)).cos()
            };
            let shape = r.max(0.08);
            Ring::new(
                add(center, mul(dir, (t - 0.5) * length)),
                dir,
                rx * shape,
                ry * shape,
                bones(t),
            )
        })
        .collect();
    out.tube(
        &rows,
        10,
        color,
        &TubeOpts {
            skip: opts.skip,
            ..TubeOpts::default()
        },
    );
}

/// A path's options with only carry set.
fn carried() -> PathOpts {
    PathOpts::carried()
}

/// The mesh of a look.
pub fn mesh(look: &Look, bodies: &Bodies) -> Option<BodyMesh> {
    let sp = crawler_of(look, bodies)?;
    let canonical = mirrored(&joints(&sp), 1.0);
    let index = index_of(&canonical);
    let at = |name: &str| canonical[index[name]].at;
    let build = 0.8 + 0.4 * look.build;
    let limb = (0.8 + 0.4 * look.limbs) * sp.thick;
    let (body, mark, horn, eyes) = (tag("carapace"), tag("markings"), tag("claws"), tag("eyes"));
    let mut out = MeshOut::new(index.clone());
    let painter = Painter::for_frame(look, bodies, AREA_GROUPS, 1.0);
    out.paint = Box::new(move |area, tone, at| painter.paint(area, tone, at));
    let y = sp.y;
    let forward = [0.0, 0.0, 1.0];
    let fixed = |b: Bones| move |_: f64| b.clone();

    // Legs: hip, knee, ankle, foot, thinning, banded at the joints.
    for (i, leg) in sp.legs.iter().enumerate() {
        for side in ["l", "r"] {
            let x = if side == "l" { 1.0 } else { -1.0 };
            let flip = |p: V3| [x * p[0], p[1], p[2]];
            let Leg {
                hip,
                knee,
                ankle,
                foot,
            } = leg_joints(&sp, *leg);
            let n = |k: usize| format!("leg_{}_0{k}_{side}", i + 1);
            let points = [
                hip,
                lerp(hip, knee, 0.5),
                knee,
                lerp(knee, ankle, 0.5),
                ankle,
                lerp(ankle, foot, 0.5),
                foot,
            ]
            .map(flip);
            let bones: [Bones; 7] = [
                bone(&n(1)),
                bone(&n(1)),
                vec![(n(1), 0.5), (n(2), 0.5)],
                bone(&n(2)),
                vec![(n(2), 0.5), (n(3), 0.5)],
                bone(&n(3)),
                bone(&n(3)),
            ];
            let radii = [0.13, 0.12, 0.1, 0.09, 0.07, 0.05, 0.015].map(|r| r * limb);
            out.path(
                &points,
                &radii,
                6,
                &|band, _| {
                    if band == 1 || band == 3 {
                        horn.shade_clamped(1.1)
                    } else {
                        body.clone()
                    }
                },
                &|k| bones[k].clone(),
                &carried(),
            );
        }
    }

    if sp.is("spider") {
        // The front body, with eyes and fangs; the great abdomen behind, marked on top.
        blob(
            &mut out,
            [0.0, y + 0.05, 0.3],
            forward,
            1.5,
            0.55,
            0.38,
            &|t| {
                if t > 0.75 {
                    vec![("pelvis".into(), 0.4), ("head".into(), 0.6)]
                } else {
                    bone("pelvis")
                }
            },
            &|_, _| body.clone(),
            BlobOpts::default(),
        );
        blob(
            &mut out,
            [0.0, y + 0.35, -1.45],
            [0.0, 0.15, 1.0],
            2.1,
            0.85 * build,
            0.72 * build,
            &fixed(bone("abdomen")),
            &|band, angle| {
                if angle.abs() > 2.3 && band % 2 == 0 {
                    mark.clone()
                } else {
                    body.clone()
                }
            },
            BlobOpts {
                widest: 0.45,
                ..BlobOpts::default()
            },
        );
        for [ex, ey, ez, r] in [
            [0.1, 0.32, 0.92, 0.07],
            [0.22, 0.28, 0.85, 0.05],
            [0.07, 0.38, 0.78, 0.04],
            [0.26, 0.3, 0.7, 0.035],
        ] {
            for x in [-1.0, 1.0] {
                out.gem([x * ex, y + ey - 0.1, ez + 0.05], r, &eyes, &bone("head"));
            }
        }
        for side in ["l", "r"] {
            let x = if side == "l" { 1.0 } else { -1.0 };
            let fang = format!("fang_{side}");
            let f = at(&fang);
            out.path(
                &[
                    add(f, [0.0, 0.05, -0.05]),
                    add(f, [0.0, -0.2, 0.08]),
                    add(f, [-x * 0.05, -0.42, 0.02]),
                ],
                &[0.09, 0.06, 0.01],
                5,
                &|band, _| if band != 0 { horn.clone() } else { body.clone() },
                &|_| bone(&fang),
                &PathOpts::capped(),
            );
        }
    }

    if sp.is("scorpion") {
        // Head and back, flat and in plates, the tail curled up over it to a sting.
        blob(
            &mut out,
            [0.0, y + 0.05, 0.75],
            forward,
            0.9,
            0.48,
            0.28,
            &|t| if t > 0.6 { bone("head") } else { bone("pelvis") },
            &|_, _| body.clone(),
            BlobOpts {
                widest: 0.4,
                ..BlobOpts::default()
            },
        );
        let mut plates: Vec<Ring> = [0.2, -0.2, -0.6, -1.0, -1.4, -1.75]
            .iter()
            .enumerate()
            .map(|(k, &zz)| {
                Ring::new(
                    [0.0, y + 0.05, zz],
                    forward,
                    (0.58 - 0.06 * (k as f64 - 3.0).max(0.0)) * build,
                    0.3 * build,
                    if zz > -0.4 {
                        bone("pelvis")
                    } else {
                        bone("abdomen")
                    },
                )
            })
            .collect();
        plates.reverse();
        out.tube(
            &plates,
            10,
            &|band, angle| {
                if angle.abs() > 1.8 && band % 2 == 1 {
                    body.shade_clamped(0.7)
                } else {
                    body.clone()
                }
            },
            &TubeOpts::default(),
        );
        let mut tail = vec![[0.0, y + 0.05, -1.6]];
        tail.extend(SCORPION_TAIL.iter().chain(&["tail_end"]).map(|n| at(n)));
        let mut tail_bones = vec![bone("abdomen")];
        tail_bones.extend(SCORPION_TAIL.iter().map(|n| bone(n)));
        tail_bones.push(bone("tail_05"));
        out.path(
            &tail,
            &[0.3, 0.24, 0.22, 0.2, 0.18, 0.16, 0.2].map(|r| r * build),
            8,
            &|band, _| {
                if band % 2 == 1 {
                    body.shade_clamped(0.75)
                } else {
                    body.clone()
                }
            },
            &|k| tail_bones[k].clone(),
            &carried(),
        );
        let end = at("tail_end");
        out.path(
            &[
                add(end, [0.0, 0.0, -0.15]),
                add(end, [0.0, -0.05, 0.25]),
                add(end, [0.0, -0.3, 0.5]),
                add(end, [0.0, -0.55, 0.45]),
            ],
            &[0.22, 0.2, 0.07, 0.01],
            6,
            &|band, _| if band > 1 { horn.clone() } else { mark.clone() },
            &|_| bone("tail_05"),
            &PathOpts::capped(),
        );
        for x in [-1.0, 1.0] {
            out.gem([x * 0.12, y + 0.32, 0.95], 0.05, &eyes, &bone("head"));
        }
    }
    if sp.is("scorpion") || sp.is("crab") {
        // Pincers: an arm forward, then a swollen hand with a fixed finger and one that opens.
        let big = if sp.is("crab") { 1.5 } else { 1.0 };
        for side in ["l", "r"] {
            let x = if side == "l" { 1.0 } else { -1.0 };
            let n = |name: &str| at(&format!("{name}_{side}"));
            let flipped = |b: &str| bone(&format!("{b}_{side}"));
            let arm = [
                flipped("claw_01"),
                vec![(format!("claw_01_{side}"), 0.5), (format!("claw_02_{side}"), 0.5)],
                flipped("claw_02"),
            ];
            out.path(
                &[n("claw_01"), n("claw_02"), n("claw_03")],
                &[0.14, 0.12, 0.13].map(|r| r * limb),
                6,
                &|_, _| body.clone(),
                &|k| arm[k].clone(),
                &carried(),
            );
            let hand = n("claw_03");
            blob(
                &mut out,
                add(hand, [0.0, 0.0, 0.25]),
                forward,
                0.75 * big,
                0.25 * limb * big,
                0.17 * limb * big,
                &fixed(flipped("claw_03")),
                &|_, _| body.clone(),
                BlobOpts::default(),
            );
            let tipped = |band: usize, _: f64| if band != 0 { horn.clone() } else { body.clone() };
            out.path(
                &[
                    add(hand, [-x * 0.08, 0.0, 0.5]),
                    add(hand, [-x * 0.1, 0.0, 0.85]),
                    add(hand, [-x * 0.02, 0.0, 1.05]),
                ],
                &[0.09, 0.06, 0.01].map(|r| r * limb),
                5,
                &tipped,
                &|_| flipped("claw_03"),
                &PathOpts::capped(),
            );
            let f = n("finger");
            out.path(
                &[
                    add(f, [0.0, 0.0, -0.15]),
                    add(f, [x * 0.02, 0.0, 0.15]),
                    add(f, [-x * 0.1, 0.0, 0.32]),
                ],
                &[0.09, 0.06, 0.01].map(|r| r * limb),
                5,
                &tipped,
                &|_| flipped("finger"),
                &PathOpts::capped(),
            );
        }
    }

    if sp.is("crab") {
        // A wide flat shell, paler beneath, eyes up on stalks at its front edge.
        blob(
            &mut out,
            [0.0, y + 0.1, -0.05],
            forward,
            1.5,
            1.05 * build,
            0.42 * build,
            &fixed(bone("pelvis")),
            &|band, angle| {
                if angle.abs() < 1.2 {
                    mark.clone()
                } else if band % 2 == 1 {
                    body.clone()
                } else {
                    body.shade_clamped(0.85)
                }
            },
            BlobOpts {
                rings: 8,
                ..BlobOpts::default()
            },
        );
        for x in [-1.0, 1.0] {
            out.path(
                &[[x * 0.18, y + 0.3, 0.6], [x * 0.22, y + 0.6, 0.68]],
                &[0.05, 0.04],
                5,
                &|_, _| body.clone(),
                &|_| bone("head"),
                &PathOpts::capped(),
            );
            out.gem([x * 0.22, y + 0.66, 0.68], 0.08, &eyes, &bone("head"));
        }
    }

    if sp.is("ant") {
        // A head with jaws, feelers and great eyes; a narrow waist; a swollen abdomen, ending in a
        // sting on a wasp.
        blob(
            &mut out,
            [0.0, y + 0.05, 0.15],
            forward,
            0.95,
            0.3 * build,
            0.28 * build,
            &fixed(bone("pelvis")),
            &|_, _| body.clone(),
            BlobOpts::default(),
        );
        out.path(
            &[
                [0.0, y + 0.02, -0.3],
                [0.0, y + 0.05, -0.5],
                [0.0, y + 0.1, -0.65],
            ],
            &[0.1, 0.07, 0.1].map(|r| r * build),
            6,
            &|_, _| body.shade_clamped(0.8),
            &|k| if k != 0 { bone("abdomen") } else { bone("pelvis") },
            &PathOpts::capped(),
        );
        blob(
            &mut out,
            [0.0, y + 0.18, -1.3],
            [0.0, 0.18, 0.98],
            1.5,
            0.55 * build,
            0.48 * build,
            &fixed(bone("abdomen")),
            &|band, angle| {
                if angle.abs() > 1.2 && band % 2 == 1 {
                    mark.clone()
                } else {
                    body.clone()
                }
            },
            BlobOpts {
                widest: 0.45,
                ..BlobOpts::default()
            },
        );
        blob(
            &mut out,
            [0.0, y + 0.1, 0.95],
            forward,
            0.65,
            0.34,
            0.3,
            &fixed(bone("head")),
            &|_, _| body.clone(),
            BlobOpts::default(),
        );
        for x in [-1.0, 1.0] {
            out.gem([x * 0.27, y + 0.2, 1.0], 0.1, &eyes, &bone("head"));
            out.path(
                &[
                    [x * 0.1, y + 0.3, 1.15],
                    [x * 0.25, y + 0.75, 1.35],
                    [x * 0.35, y + 0.95, 1.75],
                ],
                &[0.03, 0.025, 0.01],
                4,
                &|_, _| horn.clone(),
                &|_| bone("head"),
                &PathOpts::capped(),
            );
        }
        for side in ["l", "r"] {
            let x = if side == "l" { 1.0 } else { -1.0 };
            let jaw = format!("jaw_{side}");
            let j = at(&jaw);
            let k = if sp.spines { 1.6 } else { 1.0 };
            out.path(
                &[
                    add(j, [0.0, 0.0, -0.1]),
                    add(j, [x * 0.12 * k, 0.0, 0.25 * k]),
                    add(j, [-x * 0.14 * k, -0.02, 0.45 * k]),
                ],
                &[0.07, 0.05, 0.01].map(|r| r * k),
                5,
                &|_, _| horn.clone(),
                &|_| bone(&jaw),
                &PathOpts::capped(),
            );
        }
        if sp.spines {
            // Spines along the back and up from the abdomen.
            for [z, h] in [[0.4, 0.45], [0.05, 0.55], [-1.0, 0.5], [-1.4, 0.6], [-1.8, 0.45]] {
                let base = [0.0, y + if z < -0.5 { 0.55 } else { 0.28 }, z];
                out.path(
                    &[base, add(base, [0.0, h, -0.15])],
                    &[0.08, 0.005],
                    5,
                    &|_, _| horn.clone(),
                    &|_| bone(if z < -0.5 { "abdomen" } else { "pelvis" }),
                    &PathOpts::capped(),
                );
            }
        }
        if sp.hover {
            // A sting at the tail, and two wings on each side, see-through veins drawn as faces
            // both ways.
            out.path(
                &[[0.0, y + 0.05, -2.0], [0.0, y - 0.05, -2.3]],
                &[0.07, 0.005],
                5,
                &|_, _| horn.clone(),
                &|_| bone("abdomen"),
                &PathOpts::capped(),
            );
            let membrane = tag("wings");
            for side in ["l", "r"] {
                let x = if side == "l" { 1.0 } else { -1.0 };
                let wing = bone(&format!("wing_{side}"));
                let root = at(&format!("wing_{side}"));
                for [len, back, wide] in [[1.9, -0.35, 0.42], [1.4, -0.75, 0.32]] {
                    let tip = add(root, [x * len, 0.25, back]);
                    let front = add(lerp(root, tip, 0.5), [0.0, 0.02, wide * 0.6]);
                    let rear = add(lerp(root, tip, 0.55), [0.0, -0.02, -wide]);
                    for toward in [false, true] {
                        out.face(
                            [root, front, tip],
                            &membrane,
                            &wing,
                            add(root, [0.0, 5.0, 0.0]),
                            None,
                            toward,
                        );
                        out.face(
                            [root, tip, rear],
                            &membrane,
                            &wing,
                            add(root, [0.0, 5.0, 0.0]),
                            None,
                            toward,
                        );
                    }
                }
            }
        }
    }

    if sp.is("beetle") {
        // A hard front plate and head with a horn and jaws; the shell over the back in two halves,
        // with the soft body under them.
        blob(
            &mut out,
            [0.0, y + 0.1, 0.55],
            forward,
            0.85,
            0.62 * build,
            0.42 * build,
            &fixed(bone("pelvis")),
            &|_, _| body.clone(),
            BlobOpts::default(),
        );
        blob(
            &mut out,
            [0.0, y + 0.05, 1.15],
            forward,
            0.6,
            0.38,
            0.3,
            &fixed(bone("head")),
            &|_, _| body.clone(),
            BlobOpts::default(),
        );
        blob(
            &mut out,
            [0.0, y - 0.05, -0.85],
            forward,
            1.9,
            0.72 * build,
            0.45 * build,
            &fixed(bone("abdomen")),
            &|_, _| body.shade_clamped(0.6),
            BlobOpts::default(),
        );
        for side in ["l", "r"] {
            let x: f64 = if side == "l" { 1.0 } else { -1.0 };
            let half = move |angle: f64| if x > 0.0 { angle < 0.0 } else { angle > 0.0 };
            blob(
                &mut out,
                [0.0, y + 0.12, -0.85],
                forward,
                2.0,
                0.86 * build,
                0.66 * build,
                &fixed(bone(&format!("shell_{side}"))),
                &|_, angle| {
                    if (angle.abs() - PI).abs() < 0.4 {
                        mark.shade_clamped(0.75)
                    } else {
                        mark.clone()
                    }
                },
                BlobOpts {
                    widest: 0.4,
                    skip: Some(std::rc::Rc::new(move |_, angle| half(angle) || angle.abs() < 0.6)),
                    ..BlobOpts::default()
                },
            );
            let jaw = format!("jaw_{side}");
            let j = at(&jaw);
            out.path(
                &[
                    add(j, [0.0, 0.0, -0.1]),
                    add(j, [x * 0.1, 0.0, 0.2]),
                    add(j, [-x * 0.12, -0.02, 0.38]),
                ],
                &[0.07, 0.05, 0.01],
                5,
                &|_, _| horn.clone(),
                &|_| bone(&jaw),
                &PathOpts::capped(),
            );
            out.gem([x * 0.3, y + 0.15, 1.3], 0.06, &eyes, &bone("head"));
        }
        out.path(
            &[
                [0.0, y + 0.2, 1.25],
                [0.0, y + 0.55, 1.55],
                [0.0, y + 1.05, 1.75],
                [0.0, y + 1.4, 1.6],
            ],
            &[0.15, 0.11, 0.06, 0.01],
            6,
            &|_, _| horn.clone(),
            &|_| bone("head"),
            &carried(),
        );
    }

    // Scaled so the top of it is the look's height.
    let s = look.height / top_of(&out);
    Some(scaled(out, &canonical, s, false))
}

/// Turns `name_l` by `[x, y, z]` and `name_r` by `[x, -y, -z]`, mirrored.
fn both(q: &mut Pose, name: &str, [x, y, z]: V3) {
    q.turn(&format!("{name}_l"), [x, y, z]);
    q.turn(&format!("{name}_r"), [x, -y, -z]);
}

/// A leg's turn: swung forward by `swing`, its tip lifted by `lift`, on the leg pointing out at
/// `angle` degrees on its side.
fn leg_turn(angle: f64, side: &str, swing: f64, lift: f64) -> V3 {
    let (s, cos) = ((angle * RAD).sin(), (angle * RAD).cos());
    if side == "l" {
        [-s * lift, -swing, cos * lift]
    } else {
        [-s * lift, swing, -cos * lift]
    }
}

/// Every leg at once: `pose(i, side)` gives [swing, lift, knee] for leg i.
fn all_legs(q: &mut Pose, sp: &Sp, pose: impl Fn(usize, &str) -> V3) {
    for (i, [angle, _]) in sp.legs.iter().enumerate() {
        for side in ["l", "r"] {
            let [swing, lift, knee] = pose(i, side);
            q.turn(
                &format!("leg_{}_01_{side}", i + 1),
                leg_turn(*angle, side, swing, lift),
            );
            q.turn(
                &format!("leg_{}_02_{side}", i + 1),
                leg_turn(*angle, side, 0.0, knee),
            );
        }
    }
}

/// Walking: legs in two sets, each leg of a set stepping together, the sets taking turns.
fn gait(q: &mut Pose, sp: &Sp, u: f64, swing: f64, lift: f64) {
    all_legs(q, sp, |i, side| {
        let a = TAU * (u + 0.5 * ((i + if side == "l" { 0 } else { 1 }) % 2) as f64);
        [
            swing * a.sin(),
            lift * a.cos().max(0.0),
            -0.3 * lift * a.cos().max(0.0),
        ]
    });
}

/// The front legs raised and waving, the rest braced.
fn raised(q: &mut Pose, sp: &Sp, up: f64, wave: f64) {
    let many = sp.legs.len() > 3;
    all_legs(q, sp, |i, _| {
        if i == 0 {
            [0.3 * up, 0.9 * up + wave, -0.4 * up]
        } else if i == 1 && many {
            [0.1 * up, 0.35 * up, 0.0]
        } else {
            [0.0, -0.1 * up, 0.0]
        }
    });
}

/// The scorpion's tail lifted and swaying.
fn tail(q: &mut Pose, sp: &Sp, lift: f64, sway: f64) {
    if sp.is("scorpion") {
        for (i, n) in SCORPION_TAIL.iter().enumerate() {
            q.turn(n, [lift * if i > 0 { 1.0 } else { 0.4 }, sway, 0.0]);
        }
    }
}

/// Pincers reaching and opening.
fn claws(q: &mut Pose, sp: &Sp, open: f64, reach: f64) {
    if sp.is("scorpion") || sp.is("crab") {
        both(q, "claw_01", [0.0, -0.3 * reach, 0.1 * reach]);
        both(q, "claw_02", [0.0, 0.3 * reach, 0.0]);
        both(q, "finger", [0.0, open, 0.0]);
    }
}

/// Fangs or jaws opening.
fn fangs(q: &mut Pose, sp: &Sp, k: f64) {
    if sp.is("spider") {
        both(q, "fang", [k, 0.0, 0.0]);
    } else if sp.is("beetle") || sp.is("ant") {
        both(q, "jaw", [0.0, k, 0.0]);
    }
}

/// A beetle's shell opening.
fn shell(q: &mut Pose, sp: &Sp, k: f64) {
    if sp.is("beetle") {
        both(q, "shell", [-0.3 * k, -0.4 * k, 0.9 * k]);
    }
}

/// Puts a clip in, in place of one of the same name, or after the rest.
fn set(clips: &mut Vec<Posed>, clip: Posed) {
    match clips.iter_mut().find(|c| c.name == clip.name) {
        Some(c) => *c = clip,
        None => clips.push(clip),
    }
}

/// A clip whose pose is made from the shape.
fn posed(sp: &Sp, name: &str, duration: f64, speed: f64, pose: impl Fn(&Sp, f64) -> Pose + 'static) -> Posed {
    let sp = sp.clone();
    Posed::new(name, duration, speed, move |t| pose(&sp, t))
}

fn death(sp: &Sp, t: f64) -> Pose {
    let u = t / 2.2;
    let roll = ease(u / 0.5);
    let curl = ease((u - 0.3) / 0.6);
    let kick = hump(u, 0.1, 0.25, 0.45, 0.65) * (TAU * u * 5.0).sin();
    let mut q = Pose::default();
    all_legs(&mut q, sp, |i, _| {
        [
            0.2 * kick * if i % 2 == 1 { 1.0 } else { -1.0 },
            -0.6 * curl,
            -1.2 * curl,
        ]
    });
    q.turn("pelvis", [0.0, 0.0, PI * roll])
        .turn("abdomen", [-0.15 * curl, 0.0, 0.0]);
    tail(&mut q, sp, -0.3 * curl, 0.0);
    claws(&mut q, sp, 0.0, -0.5 * curl);
    shell(&mut q, sp, 0.0);
    q.lift([0.0, 0.25 * roll * sp.y - 0.8 * curl * sp.y, 0.0]);
    q
}

fn crawler_poses(sp: &Sp) -> Vec<Posed> {
    let stride = sp.reach;
    let mut clips = vec![
        posed(sp, "Idle_Loop", 3.0, 0.0, |sp, t| {
            let u = t / 3.0;
            let breathe = (TAU * u).sin();
            let mut q = Pose::default();
            all_legs(&mut q, sp, |i, side| {
                [
                    0.04 * (TAU * u + i as f64 + if side == "l" { 0.0 } else { 2.0 }).sin(),
                    0.0,
                    0.0,
                ]
            });
            q.turn("abdomen", [0.04 * breathe, 0.0, 0.0]);
            fangs(&mut q, sp, 0.1 * breathe.max(0.0));
            claws(&mut q, sp, 0.15 * (-breathe).max(0.0), 0.0);
            tail(&mut q, sp, 0.05 * breathe, 0.1 * (TAU * u * 0.5).sin());
            q.lift([0.0, 0.03 * breathe, 0.0]);
            q
        }),
        posed(sp, "Walk_Loop", 1.0, 1.2 * stride, |sp, t| {
            let mut q = Pose::default();
            gait(&mut q, sp, t, 0.22, 0.3);
            tail(&mut q, sp, 0.0, 0.08 * (TAU * t).sin());
            claws(&mut q, sp, 0.0, 0.2);
            q.lift([0.0, 0.03 * (TAU * t * 2.0).sin(), 0.0]);
            q
        }),
        posed(sp, "Run_Fwd_Loop", 0.5, 3.5 * stride, |sp, t| {
            let mut q = Pose::default();
            gait(&mut q, sp, t / 0.5, 0.32, 0.4);
            tail(&mut q, sp, 0.1, 0.1 * (TAU * t * 2.0).sin());
            claws(&mut q, sp, 0.0, 0.3);
            q.turn("abdomen", [0.06, 0.0, 0.0])
                .lift([0.0, 0.05 * (TAU * t * 4.0).sin(), 0.0]);
            q
        }),
        // Up on its front, then down and in at what's ahead.
        posed(sp, "Bite", 0.9, 0.0, |sp, t| {
            let u = t / 0.9;
            let rear = hump(u, 0.0, 0.3, 0.32, 0.45);
            let strike = hump(u, 0.32, 0.45, 0.6, 1.0);
            let open = hump(u, 0.1, 0.3, 0.42, 0.5);
            let mut q = Pose::default();
            raised(&mut q, sp, 0.4 * rear, 0.0);
            q.turn("pelvis", [-0.25 * rear + 0.15 * strike, 0.0, 0.0]);
            fangs(&mut q, sp, -0.5 * open + 0.4 * strike);
            claws(&mut q, sp, 0.6 * open, rear + strike);
            tail(&mut q, sp, 0.1 * rear, 0.0);
            q.lift([0.0, 0.1 * rear, 0.5 * strike]);
            q
        }),
        posed(sp, "Rear", 2.2, 0.0, |sp, t| {
            let u = t / 2.2;
            let up = hump(u, 0.0, 0.25, 0.75, 1.0);
            let wave = 0.25 * (TAU * u * 3.0).sin() * up;
            let mut q = Pose::default();
            raised(&mut q, sp, up, wave);
            q.turn("pelvis", [-0.45 * up, 0.0, 0.0])
                .turn("abdomen", [0.2 * up, 0.0, 0.0]);
            fangs(&mut q, sp, -0.4 * up);
            claws(&mut q, sp, 0.5 * up + 0.2 * wave, 1.4 * up);
            tail(&mut q, sp, 0.1 * up, 0.15 * (TAU * u * 9.0).sin() * up);
            shell(&mut q, sp, up);
            q.lift([0.0, 0.25 * up, -0.2 * up]);
            q
        }),
        posed(sp, "Hit", 0.5, 0.0, |sp, t| {
            let q0 = hump(t / 0.5, 0.0, 0.2, 0.35, 1.0);
            let mut q = Pose::default();
            all_legs(&mut q, sp, |_, _| [0.0, 0.2 * q0, 0.0]);
            q.turn("pelvis", [-0.2 * q0, 0.15 * q0, 0.0])
                .turn("abdomen", [0.15 * q0, 0.0, 0.0]);
            tail(&mut q, sp, -0.15 * q0, 0.0);
            q.lift([0.0, 0.05 * q0, -0.3 * q0]);
            q
        }),
        // Over onto its back, the legs curling in.
        posed(sp, "Death", 2.2, 0.0, death),
    ];
    if sp.is("spider") {
        // Down low, then a leap at what's ahead, the front legs up to seize it.
        set(
            &mut clips,
            posed(sp, "Pounce", 1.4, 0.0, |sp, t| {
                let u = t / 1.4;
                let crouch = hump(u, 0.0, 0.25, 0.3, 0.38) + hump(u, 0.7, 0.78, 0.82, 1.0) * 0.6;
                let air = hump(u, 0.3, 0.5, 0.55, 0.75);
                let mut q = Pose::default();
                all_legs(&mut q, sp, |i, _| {
                    if i < 2 {
                        [0.4 * air, 0.7 * air, -0.5 * air]
                    } else {
                        [-0.3 * air, -0.2 * crouch, 0.4 * crouch]
                    }
                });
                q.turn("pelvis", [-0.3 * air, 0.0, 0.0]);
                fangs(&mut q, sp, -0.5 * air);
                q.lift([0.0, -0.5 * crouch + 1.6 * air, 3.5 * ease((u - 0.3) / 0.45)]);
                q
            }),
        );
        // The abdomen brought under and forward, spinning a web at what's ahead.
        set(
            &mut clips,
            posed(sp, "Web", 1.6, 0.0, |sp, t| {
                let u = t / 1.6;
                let curl = hump(u, 0.1, 0.35, 0.7, 0.95);
                let mut q = Pose::default();
                raised(&mut q, sp, 0.5 * curl, 0.0);
                q.turn("pelvis", [-0.35 * curl, 0.0, 0.0])
                    .turn("abdomen", [-curl, 0.0, 0.0]);
                all_legs(&mut q, sp, |i, _| {
                    if i == 3 {
                        [-0.4 * curl, 0.5 * curl, 0.0]
                    } else if i == 0 {
                        [0.3 * curl, 0.9 * curl, -0.4 * curl]
                    } else {
                        [0.0, 0.0, 0.0]
                    }
                });
                q.lift([0.0, 0.3 * curl, 0.0]);
                q
            }),
        );
    }
    if sp.is("crab") {
        // Both pincers raised high, then brought down together on what's ahead.
        set(
            &mut clips,
            posed(sp, "Crush", 1.3, 0.0, |_, t| {
                let u = t / 1.3;
                let up = hump(u, 0.05, 0.35, 0.45, 0.55);
                let down = hump(u, 0.45, 0.55, 0.7, 1.0);
                let mut q = Pose::default();
                both(&mut q, "claw_01", [-up + 0.4 * down, 0.0, 0.0]);
                both(&mut q, "claw_02", [-0.5 * up, 0.0, 0.0]);
                both(&mut q, "finger", [0.0, 0.6 * up, 0.0]);
                q.turn("pelvis", [-0.2 * up + 0.15 * down, 0.0, 0.0])
                    .lift([0.0, 0.1 * up, 0.3 * down]);
                q
            }),
        );
    }
    if sp.is("ant") {
        // Down low, then a lunge with the jaws wide, snapping shut.
        set(
            &mut clips,
            posed(sp, "Lunge", 1.1, 0.0, |sp, t| {
                let u = t / 1.1;
                let crouch = hump(u, 0.0, 0.25, 0.3, 0.4);
                let go = hump(u, 0.3, 0.45, 0.6, 1.0);
                let mut q = Pose::default();
                all_legs(&mut q, sp, |i, _| {
                    if i == 0 {
                        [0.4 * go, 0.4 * go, 0.0]
                    } else {
                        [-0.2 * go, -0.15 * crouch, 0.3 * crouch]
                    }
                });
                fangs(&mut q, sp, -0.6 * hump(u, 0.2, 0.35, 0.5, 0.55) + 0.3 * go);
                q.turn("head", [0.15 * go, 0.0, 0.0])
                    .lift([0.0, -0.2 * crouch, 1.2 * go]);
                q
            }),
        );
        // The abdomen curled under and forward, spraying at what's ahead.
        set(
            &mut clips,
            posed(sp, "Spray", 1.4, 0.0, |sp, t| {
                let u = t / 1.4;
                let curl = hump(u, 0.1, 0.35, 0.7, 0.95);
                let mut q = Pose::default();
                q.turn("abdomen", [-0.9 * curl, 0.0, 0.0])
                    .turn("pelvis", [-0.25 * curl, 0.0, 0.0]);
                raised(&mut q, sp, 0.3 * curl, 0.0);
                q.lift([0.0, 0.15 * curl, 0.0]);
                q
            }),
        );
    }
    if sp.hover {
        // Flying: tipped forward, legs trailing.
        let flying = |name: &str, duration: f64, tip: f64, speed: f64| {
            posed(sp, name, duration, speed, move |sp, t| {
                let mut q = Pose::default();
                q.turn("pelvis", [tip, 0.0, 0.0]);
                all_legs(&mut q, sp, |_, _| [-0.3, 0.0, 0.0]);
                q.lift([0.0, 0.08 * ((TAU * t) / duration).sin(), 0.0]);
                q
            })
        };
        set(&mut clips, flying("Walk_Loop", 1.0, 0.15, 6.0));
        set(&mut clips, flying("Run_Fwd_Loop", 0.6, 0.3, 16.0));
        set(&mut clips, flying("Fly_Loop", 0.8, 0.25, 12.0));
        // The abdomen swung under and forward, the sting driven at what's ahead.
        set(
            &mut clips,
            posed(sp, "Sting", 0.9, 0.0, |_, t| {
                let u = t / 0.9;
                let draw = hump(u, 0.0, 0.3, 0.35, 0.45);
                let stab = hump(u, 0.35, 0.5, 0.65, 1.0);
                let mut q = Pose::default();
                q.turn("abdomen", [0.3 * draw - 1.3 * stab, 0.0, 0.0])
                    .turn("pelvis", [-0.2 * stab, 0.0, 0.0])
                    .lift([0.0, 0.2 * draw - 0.2 * stab, 0.4 * stab]);
                q
            }),
        );
        // Up, then a dive at what's ahead, sting first.
        set(
            &mut clips,
            posed(sp, "Dive", 1.4, 0.0, |_, t| {
                let u = t / 1.4;
                let up = hump(u, 0.0, 0.3, 0.4, 0.5);
                let dive = hump(u, 0.4, 0.55, 0.7, 1.0);
                let mut q = Pose::default();
                q.turn("pelvis", [0.7 * dive, 0.0, 0.0])
                    .turn("abdomen", [-dive, 0.0, 0.0])
                    .lift([0.0, 1.2 * up - 1.2 * dive, 2.0 * dive]);
                q
            }),
        );
        // Rising and hanging there, wings loud, abdomen pumping.
        set(
            &mut clips,
            posed(sp, "Buzz", 1.6, 0.0, |sp, t| {
                let u = t / 1.6;
                let up = hump(u, 0.0, 0.25, 0.75, 1.0);
                let mut q = Pose::default();
                q.turn("abdomen", [0.3 * (TAU * u * 6.0).sin() * up, 0.0, 0.0]);
                fangs(&mut q, sp, -0.4 * up);
                q.lift([0.0, 0.6 * up, 0.0]);
                q
            }),
        );
        // Falling out of the air onto its back.
        set(
            &mut clips,
            posed(sp, "Death", 2.2, 0.0, |sp, t| {
                let mut q = death(sp, t);
                q.lift([0.0, -sp.y * 0.85 * ease(t / 0.8), 0.0]);
                q
            }),
        );
    }
    if sp.is("scorpion") || sp.is("crab") {
        // Pincers out and snapping, the body pushed forward.
        set(
            &mut clips,
            posed(sp, "Pinch", 1.0, 0.0, |sp, t| {
                let u = t / 1.0;
                let reach = hump(u, 0.05, 0.35, 0.6, 0.95);
                let open = hump(u, 0.05, 0.25, 0.4, 0.48);
                let mut q = Pose::default();
                claws(&mut q, sp, 0.7 * open, 1.2 * reach);
                q.turn("pelvis", [0.1 * reach, 0.0, 0.0]);
                tail(&mut q, sp, 0.1 * reach, 0.0);
                q.lift([0.0, 0.0, 0.4 * reach]);
                q
            }),
        );
    }
    if sp.is("scorpion") {
        // The tail drawn back, then driven forward over the head, the sting at what's ahead.
        set(
            &mut clips,
            posed(sp, "Sting", 1.3, 0.0, |sp, t| {
                let u = t / 1.3;
                let draw = hump(u, 0.0, 0.3, 0.35, 0.45);
                let stab = hump(u, 0.35, 0.5, 0.65, 1.0);
                let back = [-0.3, -0.1, 0.0, 0.2, 0.2];
                let ahead = [0.9, 0.5, 0.0, -0.35, -0.4];
                let mut q = Pose::default();
                for (i, n) in SCORPION_TAIL.iter().enumerate() {
                    q.turn(n, [back[i] * draw + ahead[i] * stab, 0.0, 0.0]);
                }
                q.turn("pelvis", [0.15 * stab, 0.0, 0.0]);
                claws(&mut q, sp, 0.3 * draw, 0.6 * draw);
                q.lift([0.0, -0.1 * stab, 0.3 * stab]);
                q
            }),
        );
    }
    if sp.is("beetle") {
        // Head down, a rush forward, and the horn tossed up through what's ahead.
        set(
            &mut clips,
            posed(sp, "Charge", 1.5, 0.0, |sp, t| {
                let u = t / 1.5;
                let low = hump(u, 0.0, 0.2, 0.55, 0.65);
                let rush = ease((u - 0.15) / 0.45);
                let toss = hump(u, 0.55, 0.65, 0.75, 1.0);
                let mut q = Pose::default();
                gait(&mut q, sp, u * 3.0, 0.35 * (1.0 - toss), 0.4 * (1.0 - toss));
                q.turn("pelvis", [0.15 * low - 0.4 * toss, 0.0, 0.0])
                    .turn("head", [0.3 * low - 0.5 * toss, 0.0, 0.0]);
                fangs(&mut q, sp, 0.4 * toss);
                q.lift([0.0, -0.15 * low + 0.2 * toss, 3.0 * rush]);
                q
            }),
        );
    }
    clips
}

/// A look's clips: a hovering crawler's wings beat through every one, but still once it's dead.
pub fn clips(look: &Look, bodies: &Bodies) -> Vec<Posed> {
    let Some(sp) = crawler_of(look, bodies) else {
        return Vec::new();
    };
    let mut clips = crawler_poses(&sp);
    if sp.hover {
        for clip in &mut clips {
            let pose = std::mem::replace(&mut clip.pose, Box::new(|_| Pose::default()));
            let dead = clip.name == "Death";
            clip.pose = Box::new(move |t| {
                let mut q = pose(t);
                let beat = if dead { 0.6 * (1.0 - t / 0.8).max(0.0) } else { 0.6 };
                both(&mut q, "wing", [0.0, 0.0, beat * (TAU * t * 9.0).sin()]);
                q
            });
        }
    }
    clips
}

/// The clip for each creature role.
pub fn roles(look: &Look, bodies: &Bodies) -> Roles {
    let Some(sp) = crawler_of(look, bodies) else {
        return Vec::new();
    };
    let mut roles: Roles = vec![
        ("idle", Some("Idle_Loop")),
        ("walk", Some("Walk_Loop")),
        ("run", Some("Run_Fwd_Loop")),
        ("fly", None),
        ("cast", None),
        ("shoot", None),
        ("breath", None),
        ("battleCry", Some("Rear")),
        ("hit", Some("Hit")),
        ("death", Some("Death")),
    ];
    let mut over =
        |role: &'static str, clip: Option<&'static str>| match roles.iter_mut().find(|(r, _)| *r == role) {
            Some(entry) => entry.1 = clip,
            None => roles.push((role, clip)),
        };
    if sp.is("spider") {
        over("attack", Some("Bite"));
        over("bigAttack", Some("Pounce"));
        over("cast", Some("Web"));
    } else if sp.is("scorpion") {
        over("attack", Some("Pinch"));
        over("bigAttack", Some("Sting"));
    } else if sp.is("crab") {
        over("attack", Some("Pinch"));
        over("bigAttack", Some("Crush"));
    } else if sp.hover {
        over("fly", Some("Fly_Loop"));
        over("attack", Some("Sting"));
        over("bigAttack", Some("Dive"));
        over("battleCry", Some("Buzz"));
    } else if sp.is("ant") {
        over("attack", Some("Bite"));
        over("bigAttack", Some(if sp.spines { "Lunge" } else { "Spray" }));
        over("cast", if sp.spines { None } else { Some("Spray") });
    } else {
        over("attack", Some("Bite"));
        over("bigAttack", Some("Charge"));
    }
    roles
}

#[cfg(test)]
#[test]
fn crawlers_are_built_and_posed_as_the_old_client_did() {
    super::tests::check(&["crawler"]);
}
