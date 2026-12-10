//! Fish, a port of the old client's `character/fish.js`: a shark, barracuda or piranha swims with
//! its body, a ray with its wings and a sea turtle with its flippers, as a ray does. Each floats
//! off the ground as if in water, a `mouth` bone at the front of its mouth.
//!
//! A look gives its height (for a fish, its length nose to tail; for a ray, across its wings),
//! build (thicker or thinner) and its coloration. Shapes are in the species' own feet, scaled to
//! the look's height. Each faces +z, its left toward +x.
//!
//! A fish's shape is 10ft long. rings: the body, nose to tail, as [z, half its width, half its
//! height, how far its middle sits above the swimming line]; jaw: rows of the same, the jaw's;
//! dorsal: fins on the back as [front, back, height, sweep back]; caudal: the tail fin's top tip,
//! bottom tip and how deep the notch between them is, as [up, back]; pectoral: the side fins' tip,
//! [out, down, back]; bars: dark bars down the back.

use std::f64::consts::PI;
use std::rc::Rc;

use serde_json::Value;

use super::super::bodies::Bodies;
use super::super::body::BodyMesh;
use super::super::look::Look;
use super::super::math::{V3, add, js_round};
use super::super::mesh::{Bones, MeshOut, Paint, PathOpts, Ring, TubeOpts, bone};
use super::super::paint::Painter;
use super::{
    Joint, Pose, Posed, Roles, Shape, TAU, ease, hump, index_of, joint, mirrored, scaled, shape_is, shape_of,
    tag,
};

/// The areas its faces are tagged with, in named groups.
const AREA_GROUPS: &[(&str, &[&str])] =
    &[("everything", &["back", "belly", "fins", "eyes", "dark", "teeth"])];

/// The fish's swimming line, above the ground.
const SWIM: f64 = 2.2;
const RAY_SWIM: f64 = 1.6;

const BACK: [&str; 6] = ["pelvis", "spine_01", "tail_01", "tail_02", "tail_03", "tail_end"];
const RAY_TAIL: [&str; 4] = ["tail_01", "tail_02", "tail_03", "tail_end"];

const SKELETONS: &[&str] = &["fish", "ray"];

/// A look's species, or a shark's where its body isn't a fish.
fn fish_of(look: &Look, bodies: &Bodies) -> Option<Shape> {
    shape_of(bodies, &look.body, SKELETONS, "shark")
}

/// Whether a look's body is the barracuda itself (by that name, as the old client compared them).
fn is_barracuda(look: &Look, bodies: &Bodies) -> bool {
    look.body == "barracuda" && shape_is(bodies, &look.body, SKELETONS)
}

/// A shape's rows of numbers.
fn rows(sp: &Shape, key: &str) -> Vec<Vec<f64>> {
    sp.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|r| {
                    r.as_array()
                        .map(|r| r.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect())
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The skeleton for a species, in its own feet.
fn joints(sp: &Shape) -> Vec<Joint> {
    if sp.family == "ray" {
        let y = RAY_SWIM;
        let turtle = sp.truthy("turtle");
        return vec![
            joint("root", None, [0.0, 0.0, 0.0]),
            joint("pelvis", Some("root"), [0.0, y, 0.0]),
            joint("head", Some("pelvis"), [0.0, y, if turtle { 1.35 } else { 1.0 }]),
            joint(
                "mouth",
                Some("head"),
                [0.0, y - 0.1, if turtle { 2.3 } else { 1.3 }],
            ),
            joint(
                "wing_01_l",
                Some("pelvis"),
                if turtle { [0.75, y, 0.6] } else { [0.9, y, 0.0] },
            ),
            joint(
                "wing_02_l",
                Some("wing_01_l"),
                if turtle {
                    [1.6, y - 0.05, 0.3]
                } else {
                    [2.0, y, -0.15]
                },
            ),
            joint("tail_01", Some("pelvis"), [0.0, y, -1.5]),
            joint("tail_02", Some("tail_01"), [0.0, y, -3.0]),
            joint("tail_03", Some("tail_02"), [0.0, y, -4.5]),
            joint("tail_end", Some("tail_03"), [0.0, y, -6.2]),
        ];
    }
    let y = SWIM;
    vec![
        joint("root", None, [0.0, 0.0, 0.0]),
        joint("pelvis", Some("root"), [0.0, y, 1.0]),
        joint("head", Some("pelvis"), [0.0, y, 2.6]),
        joint("jaw", Some("head"), [0.0, y - 0.35, 3.0]),
        joint("mouth", Some("head"), [0.0, y - 0.3, 4.4]),
        joint("fin_l", Some("pelvis"), [0.55, y - 0.45, 1.3]),
        joint("spine_01", Some("pelvis"), [0.0, y, -0.6]),
        joint("tail_01", Some("spine_01"), [0.0, y, -2.0]),
        joint("tail_02", Some("tail_01"), [0.0, y, -3.2]),
        joint("tail_03", Some("tail_02"), [0.0, y, -4.2]),
        joint("tail_end", Some("tail_03"), [0.0, y + 0.08, -4.7]),
    ]
}

/// A fish's length, or a ray's span, in its own feet.
fn size_of(sp: &Shape) -> f64 {
    if sp.family == "ray" { 6.0 } else { 10.0 }
}

/// What the bodies share while being built: the mesh, the bones' places and the build.
struct Build<'a> {
    out: MeshOut,
    at: &'a dyn Fn(&str) -> V3,
    build: f64,
}

impl Build<'_> {
    /// A flat fin, both faces drawn, its corners each on their own bones.
    fn fin(&mut self, corners: &[(V3, Bones)], color: &Paint, side: V3) {
        for i in 1..corners.len() - 1 {
            let tri = [&corners[0], &corners[i], &corners[i + 1]];
            let inside = add(tri[0].0, side);
            for toward in [false, true] {
                self.out.face(
                    [tri[0].0, tri[1].0, tri[2].0],
                    color,
                    &tri[0].1,
                    inside,
                    Some([&tri[0].1, &tri[1].1, &tri[2].1]),
                    toward,
                );
            }
        }
    }
}

/// The mesh of a look, scaled from its species' size to its height.
pub fn mesh(look: &Look, bodies: &Bodies) -> Option<BodyMesh> {
    let sp = fish_of(look, bodies)?;
    let s = look.height / size_of(&sp);
    let canonical = mirrored(&joints(&sp), 1.0);
    let index = index_of(&canonical);
    let at = |name: &str| canonical[index[name]].at;
    let mut out = MeshOut::new(index.clone());
    let painter = Painter::for_frame(look, bodies, AREA_GROUPS, look.height / s);
    out.paint = Box::new(move |area, tone, at| painter.paint(area, tone, at));
    let mut b = Build {
        out,
        at: &at,
        build: 0.8 + 0.4 * look.build,
    };
    if sp.truthy("turtle") {
        turtle_body(&mut b);
    } else if sp.family == "ray" {
        ray_body(&mut b);
    } else {
        fish_body(&sp, &mut b);
    }
    Some(scaled(b.out, &canonical, s, false))
}

fn fish_body(sp: &Shape, b: &mut Build) {
    let (back, belly, fins, dark) = (tag("back"), tag("belly"), tag("fins"), tag("dark"));
    let at = b.at;
    let build = b.build;
    let z = |name: &str| at(name)[2];
    // The bones a point along the body follows: half and half at a joint, the bone in front of it
    // alone halfway along.
    let chain: Vec<(&str, f64)> = BACK.iter().map(|&n| (n, z(n))).collect();
    let bones_at = |zz: f64| -> Bones {
        let (head, pelvis) = (z("head"), z("pelvis"));
        if zz >= head {
            let k = ((zz - head) / 0.8).min(1.0);
            return vec![("head".into(), 0.5 + 0.5 * k), ("pelvis".into(), 0.5 - 0.5 * k)];
        }
        if zz >= pelvis {
            let t = (zz - pelvis) / (head - pelvis);
            return if t < 0.5 {
                bone("pelvis")
            } else {
                vec![("pelvis".into(), 1.5 - t), ("head".into(), t - 0.5)]
            };
        }
        let i = chain
            .iter()
            .enumerate()
            .position(|(j, &(_, jz))| jz >= zz && zz > chain.get(j + 1).map_or(f64::NEG_INFINITY, |c| c.1))
            .unwrap_or(0);
        let ((a, za), (bn, zb)) = (chain[i], chain[(i + 1).min(chain.len() - 1)]);
        let t = if zb == za { 0.0 } else { (za - zz) / (za - zb) };
        if t < 0.5 {
            return if i > 0 {
                vec![(chain[i - 1].0.into(), 0.5 - t), (a.into(), 0.5 + t)]
            } else {
                bone(a)
            };
        }
        vec![(a.into(), 1.5 - t), (bn.into(), t - 0.5)]
    };
    let y = SWIM;
    let sp_rings = rows(sp, "rings");
    // Tail to nose, so a ring's angle 0 is underneath.
    let rings: Vec<Ring> = sp_rings
        .iter()
        .rev()
        .map(|r| {
            Ring::new(
                [0.0, y + r[3], r[0]],
                [0.0, 0.0, 1.0],
                r[1] * build,
                r[2] * build,
                bones_at(r[0]),
            )
        })
        .collect();
    let bars = sp.truthy("bars");
    let barred = |i: usize| bars && i % 2 == 1 && rings[i].center[2] < 3.0;
    b.out.tube(
        &rings,
        12,
        &|i, angle| {
            let a = angle.abs();
            if a < 1.3 {
                return belly.clone();
            }
            if barred(i) && a > 1.9 {
                back.shade_clamped(0.55)
            } else {
                back.clone()
            }
        },
        &TubeOpts::default(),
    );
    let sp_jaw = rows(sp, "jaw");
    let jaw: Vec<Ring> = sp_jaw
        .iter()
        .map(|r| {
            Ring::new(
                [0.0, y + r[3], r[0]],
                [0.0, 0.0, 1.0],
                r[1] * build,
                r[2] * build,
                bone("jaw"),
            )
        })
        .collect();
    b.out.tube(
        &jaw,
        8,
        &|_, angle| {
            if angle.abs() < 1.6 {
                belly.clone()
            } else {
                belly.shade_clamped(0.8)
            }
        },
        &TubeOpts::default(),
    );
    // Teeth: down from under the snout, up from the jaw.
    let tooth = tag("teeth");
    let (jaw_from, jaw_to) = (&sp_jaw[0], &sp_jaw[sp_jaw.len() - 1]);
    for k in 0..=4 {
        let t = 0.15 + 0.17 * f64::from(k);
        let [zz, half, dy] = [0, 1, 3].map(|n| jaw_from[n] + (jaw_to[n] - jaw_from[n]) * t);
        for x in [-half * build * 0.8, half * build * 0.8] {
            b.out.path(
                &[[x, y + dy + 0.12, zz], [x, y + dy - 0.06, zz + 0.03]],
                &[0.05, 0.004],
                4,
                &|_, _| tooth.clone(),
                &|_| bone("head"),
                &PathOpts::capped(),
            );
            b.out.path(
                &[
                    [x * 0.9, y + dy + 0.02, zz + 0.08],
                    [x * 0.9, y + dy + 0.18, zz + 0.1],
                ],
                &[0.04, 0.004],
                4,
                &|_, _| tooth.clone(),
                &|_| bone("jaw"),
                &PathOpts::capped(),
            );
        }
    }
    // Gill slits, a row of dark lines down each side behind the head.
    if sp.truthy("gills") {
        for x in [-1.0, 1.0] {
            for zz in [2.25, 2.45, 2.65, 2.85] {
                b.out.path(
                    &[
                        [x * 0.8 * build, y - 0.32, zz],
                        [x * 0.82 * build, y + 0.22, zz + 0.04],
                    ],
                    &[0.035, 0.035],
                    4,
                    &|_, _| dark.clone(),
                    &|_| bones_at(zz),
                    &PathOpts::capped(),
                );
            }
        }
    }
    let front = sp_rings.iter().find(|r| r[0] < 4.2).unwrap_or(&sp_rings[2]);
    for x in [-1.0, 1.0] {
        let eye = [x * front[1] * build * 0.92, y + 0.12, front[0] + 0.15];
        b.out.gem(eye, 0.09, &tag("eyes"), &bone("head"));
    }
    // Fins on the back, each a triangle swept back.
    let top_at = |zz: f64| y + sp_rings.iter().find(|r| r[0] <= zz).map_or(0.2, |r| r[2]) * build - 0.05;
    for d in rows(sp, "dorsal") {
        let (from, to, tall, sweep) = (d[0], d[1], d[2], d[3]);
        b.fin(
            &[
                ([0.0, top_at(from), from], bones_at(from)),
                ([0.0, top_at(from) + tall, to - sweep * 0.2], bones_at(to)),
                ([0.0, top_at(to), to], bones_at(to)),
            ],
            &fins,
            [1.0, 0.0, 0.0],
        );
    }
    // The tail fin, on the tail's last bone.
    let root = at("tail_end");
    let caudal = sp
        .get("caudal")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let pair = |i: usize, k: usize| {
        caudal
            .get(i)
            .and_then(|r| r.get(k))
            .and_then(Value::as_f64)
            .unwrap_or(f64::NAN)
    };
    let (up_y, up_z, down_y, down_z) = (pair(0, 0), pair(0, 1), pair(1, 0), pair(1, 1));
    let notch = caudal.get(2).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let tail = bone("tail_end");
    let half = || vec![("tail_03".to_string(), 0.5), ("tail_end".to_string(), 0.5)];
    b.fin(
        &[
            (add(root, [0.0, 0.0, 0.3]), bone("tail_03")),
            (add(root, [0.0, 0.22, 0.1]), half()),
            (add(root, [0.0, up_y, -up_z]), tail.clone()),
            (add(root, [0.0, (up_y + down_y) * 0.1, -notch]), tail.clone()),
            (add(root, [0.0, down_y, -down_z]), tail.clone()),
            (add(root, [0.0, -0.2, 0.1]), half()),
        ],
        &fins,
        [1.0, 0.0, 0.0],
    );
    // Side fins, out and down from under the chest.
    let pectoral = sp.nums("pectoral");
    let (out_, down, back_) = (pectoral[0], pectoral[1], pectoral[2]);
    for side in ["l", "r"] {
        let x = if side == "l" { 1.0 } else { -1.0 };
        let name = format!("fin_{side}");
        let base = at(&name);
        let fb = bone(&name);
        b.fin(
            &[
                (add(base, [0.0, 0.0, 0.35]), fb.clone()),
                (add(base, [x * out_, -down, -back_]), fb.clone()),
                (add(base, [0.0, -0.02, -0.45]), fb.clone()),
            ],
            &fins,
            [0.0, 1.0, 0.0],
        );
    }
    // Small fins under the tail.
    for x in [-1.0, 1.0] {
        b.fin(
            &[
                ([x * 0.2, y - 0.4, -2.2], bones_at(-2.2)),
                ([x * 0.55, y - 0.75, -2.9], bones_at(-2.6)),
                ([x * 0.15, y - 0.3, -2.8], bones_at(-2.8)),
            ],
            &fins,
            [0.0, 1.0, 0.0],
        );
    }
}

/// A ray: a flat disk, raised in the middle, wide wings each side, and a long thin tail with a
/// barb on it.
fn ray_body(b: &mut Build) {
    let (back, belly, mark) = (tag("back"), tag("belly"), tag("fins"));
    let at = b.at;
    let build = b.build;
    let y = RAY_SWIM;
    // The left edge, nose round to the back, in [x, z]; the right mirrors it.
    let edge: [[f64; 2]; 9] = [
        [0.0, 1.6],
        [0.8, 1.3],
        [1.8, 0.75],
        [2.6, 0.15],
        [3.0, -0.3],
        [2.5, -0.75],
        [1.5, -1.15],
        [0.6, -1.45],
        [0.0, -1.55],
    ];
    let mut outline: Vec<[f64; 2]> = edge.to_vec();
    outline.extend(edge[1..edge.len() - 1].iter().rev().map(|&[x, z]| [-x, z]));
    let bones_at = |x: f64| -> Bones {
        let side = if x >= 0.0 { "l" } else { "r" };
        let a = x.abs();
        let w1 = format!("wing_01_{side}");
        let w2 = format!("wing_02_{side}");
        if a < 0.6 {
            bone("pelvis")
        } else if a < 1.2 {
            vec![("pelvis".into(), (1.2 - a) / 0.6), (w1, (a - 0.6) / 0.6)]
        } else if a < 1.8 {
            vec![(w1, 1.0)]
        } else if a < 2.3 {
            vec![(w1, (2.3 - a) / 0.5), (w2, (a - 1.8) / 0.5)]
        } else {
            vec![(w2, 1.0)]
        }
    };
    let thick = 0.32 * build;
    let layer = |k: f64, up: f64| -> Vec<(V3, Bones)> {
        outline
            .iter()
            .map(|&[x, z]| ([x * k, y + up, z * k], bones_at(x * k)))
            .collect()
    };
    for (up, color) in [(1.0, &back), (-1.0, &belly)] {
        let rim = layer(1.0, 0.0);
        let mid = layer(0.5, up * thick * 0.75);
        let top: (V3, Bones) = ([0.0, y + up * thick, 0.0], bone("pelvis"));
        let inside = [0.0, y - up * 2.0, 0.0];
        let n = outline.len();
        for i in 0..n {
            let j = (i + 1) % n;
            b.out.face(
                [rim[i].0, rim[j].0, mid[j].0],
                color,
                &rim[i].1,
                inside,
                Some([&rim[i].1, &rim[j].1, &mid[j].1]),
                false,
            );
            b.out.face(
                [rim[i].0, mid[j].0, mid[i].0],
                color,
                &rim[i].1,
                inside,
                Some([&rim[i].1, &mid[j].1, &mid[i].1]),
                false,
            );
            b.out.face(
                [mid[i].0, mid[j].0, top.0],
                color,
                &mid[i].1,
                inside,
                Some([&mid[i].1, &mid[j].1, &top.1]),
                false,
            );
        }
    }
    // Eyes up on top toward the front.
    for x in [-1.0, 1.0] {
        b.out.gem(
            [x * 0.35, y + thick * 0.85, 0.75],
            0.09,
            &tag("eyes"),
            &bone("head"),
        );
    }
    // The tail, thin and long, a barb partway down it.
    let names = ["pelvis", "tail_01", "tail_02", "tail_03", "tail_end"];
    let mut points = vec![[0.0, y, -1.2]];
    points.extend(RAY_TAIL.iter().map(|&n| at(n)));
    b.out.path(
        &points,
        &[0.22, 0.14, 0.09, 0.05, 0.015].map(|r| r * build),
        6,
        &|_, _| back.shade_clamped(0.85),
        &|i| vec![(names[i.saturating_sub(1)].into(), 0.5), (names[i].into(), 0.5)],
        &PathOpts::carried(),
    );
    let barb = at("tail_02");
    b.out.path(
        &[
            add(barb, [0.0, 0.08, 0.3]),
            add(barb, [0.0, 0.14, -0.5]),
            add(barb, [0.0, 0.18, -0.9]),
        ],
        &[0.06, 0.04, 0.005],
        5,
        &|_, _| mark.clone(),
        &|_| bone("tail_02"),
        &PathOpts::capped(),
    );
}

/// A sea turtle: a domed shell in plates, pale beneath, a head on a short neck, long front
/// flippers on the wing bones and short back ones.
fn turtle_body(b: &mut Build) {
    let (back, belly, mark) = (tag("back"), tag("belly"), tag("fins"));
    let at = b.at;
    let build = b.build;
    let y = RAY_SWIM;
    let shell: Vec<Ring> = [
        [-1.45, 0.25, 0.12],
        [-1.2, 0.95, 0.42],
        [-0.6, 1.25, 0.6],
        [0.2, 1.3, 0.62],
        [0.9, 1.05, 0.5],
        [1.3, 0.6, 0.3],
        [1.45, 0.15, 0.08],
    ]
    .iter()
    .map(|&[z, rx, rz]| Ring {
        push: Some(Rc::new(move |angle: f64| {
            -angle.cos().max(0.0) * rz * build * 0.55
        })),
        ..Ring::new(
            [0.0, y + 0.05, z],
            [0.0, 0.0, 1.0],
            rx * build,
            rz * build,
            bone("pelvis"),
        )
    })
    .collect();
    b.out.tube(
        &shell,
        14,
        &|band, angle| {
            if angle.abs() < 1.2 {
                belly.clone()
            } else if (band as f64 + js_round(angle * 2.0)) % 2.0 != 0.0 {
                mark.clone()
            } else {
                back.clone()
            }
        },
        &TubeOpts::default(),
    );
    let skin = back.shade_clamped(1.15);
    b.out.path(
        &[
            [0.0, y, 1.1],
            [0.0, y + 0.03, 1.5],
            [0.0, y + 0.08, 1.9],
            [0.0, y + 0.06, 2.25],
        ],
        &[0.26, 0.24, 0.27, 0.1].map(|r| r * build),
        8,
        &|_, _| skin.clone(),
        &|_| bone("head"),
        &PathOpts::capped(),
    );
    for x in [-1.0, 1.0] {
        b.out.gem(
            [x * 0.2 * build, y + 0.16, 1.95],
            0.06,
            &tag("eyes"),
            &bone("head"),
        );
    }
    for side in ["l", "r"] {
        let x = if side == "l" { 1.0 } else { -1.0 };
        let (sh, wr) = (at(&format!("wing_01_{side}")), at(&format!("wing_02_{side}")));
        let wb = |n: u32| bone(&format!("wing_0{n}_{side}"));
        b.fin(
            &[
                (add(sh, [0.0, 0.0, 0.3]), wb(1)),
                (add(wr, [0.0, 0.0, 0.25]), wb(2)),
                (add(wr, [x * 1.8, -0.05, -0.9]), wb(2)),
                (add(wr, [0.0, 0.0, -0.35]), wb(2)),
                (add(sh, [0.0, 0.0, -0.35]), wb(1)),
            ],
            &skin,
            [0.0, 1.0, 0.0],
        );
        b.fin(
            &[
                ([x * 0.7, y, -0.9], bone("pelvis")),
                ([x * 1.5, y - 0.05, -1.6], bone("tail_01")),
                ([x * 0.4, y, -1.35], bone("pelvis")),
            ],
            &skin,
            [0.0, 1.0, 0.0],
        );
    }
}

/// Turns `name_l` by `[x, y, z]` and `name_r` mirrored, `[x, -y, -z]`.
fn both(q: &mut Pose, name: &str, [x, y, z]: V3) {
    q.turn(&format!("{name}_l"), [x, y, z]);
    q.turn(&format!("{name}_r"), [x, -y, -z]);
}

/// The body bent side to side in a wave running back to the tail, at phase `u`.
fn swim(q: &mut Pose, u: f64, amount: f64) {
    let wave = |k: f64, lag: f64| amount * k * (TAU * u - lag).sin();
    q.turn("head", [0.0, -wave(0.25, 0.0), 0.0])
        .turn("pelvis", [0.0, wave(0.1, 0.0), 0.0])
        .turn("spine_01", [0.0, wave(0.3, 0.6), 0.0])
        .turn("tail_01", [0.0, wave(0.5, 1.2), 0.0])
        .turn("tail_02", [0.0, wave(0.7, 1.8), 0.0])
        .turn("tail_03", [0.0, wave(0.8, 2.4), 0.0])
        .turn("tail_end", [0.0, wave(0.6, 3.0), 0.0]);
}

/// The side fins sculling.
fn scull(q: &mut Pose, u: f64, amount: f64, rest: f64) {
    both(q, "fin", [0.0, 0.0, rest + amount * (TAU * u).sin()]);
}

/// The wings rippling: each part beating up and down, the outer a little after the inner.
fn beat(q: &mut Pose, u: f64, amount: f64, lag: f64) {
    both(q, "wing_01", [0.0, 0.0, amount * (TAU * u).sin()]);
    both(q, "wing_02", [0.0, 0.0, 1.3 * amount * (TAU * u - lag).sin()]);
}

/// A ray's tail swaying.
fn tail_sway(q: &mut Pose, u: f64, amount: f64, lift: f64) {
    for (i, n) in RAY_TAIL.iter().enumerate() {
        let i = i as f64;
        q.turn(
            n,
            [
                lift * if i != 0.0 { 1.0 } else { 0.5 },
                amount * (TAU * u - 0.8 * i).sin(),
                0.0,
            ],
        );
    }
}

fn fish_poses(barracuda: bool) -> Vec<Posed> {
    let mut clips = vec![
        Posed::new("Idle_Loop", 3.0, 0.0, |t| {
            let u = t / 3.0;
            let mut q = Pose::default();
            swim(&mut q, u, 0.12);
            scull(&mut q, u * 2.0, 0.12, 0.0);
            q.lift([0.0, 0.08 * (TAU * u).sin(), 0.0]);
            q
        }),
        Posed::new("Swim_Loop", 1.2, 8.0, |t| {
            let u = t / 1.2;
            let mut q = Pose::default();
            swim(&mut q, u, 0.3);
            scull(&mut q, u, 0.08, 0.1);
            q.lift([0.0, 0.05 * (TAU * u * 2.0).sin(), 0.0]);
            q
        }),
        Posed::new("Swim_Fast_Loop", 0.6, 20.0, |t| {
            let u = t / 0.6;
            let mut q = Pose::default();
            swim(&mut q, u, 0.42);
            scull(&mut q, u, 0.05, 0.25);
            q
        }),
        // Snout up, jaw wide, thrown forward, then shut.
        Posed::new("Bite", 1.0, 0.0, |t| {
            let u = t / 1.0;
            let lunge = hump(u, 0.2, 0.45, 0.55, 0.95);
            let open = hump(u, 0.1, 0.35, 0.48, 0.55);
            let mut q = Pose::default();
            swim(&mut q, u, 0.15);
            q.turn("head", [-0.25 * open, 0.0, 0.0])
                .turn("jaw", [0.7 * open, 0.0, 0.0]);
            scull(&mut q, 0.0, 0.0, 0.3 * lunge);
            q.lift([0.0, 0.0, 1.6 * lunge]);
            q
        }),
    ];
    if barracuda {
        // Drawn back into an S, then shot forward its own length, jaw open, and snapped shut.
        clips.push(Posed::new("Dart", 1.2, 0.0, |t| {
            let u = t / 1.2;
            let coil = hump(u, 0.0, 0.3, 0.35, 0.45);
            let shoot = hump(u, 0.35, 0.5, 0.65, 1.0);
            let open = hump(u, 0.3, 0.42, 0.55, 0.6);
            let mut q = Pose::default();
            q.turn("spine_01", [0.0, -0.3 * coil, 0.0])
                .turn("tail_01", [0.0, 0.5 * coil, 0.0])
                .turn("tail_02", [0.0, 0.6 * coil, 0.0])
                .turn("tail_03", [0.0, -0.4 * coil, 0.0])
                .turn("head", [-0.15 * open, 0.0, 0.0])
                .turn("jaw", [0.8 * open, 0.0, 0.0]);
            scull(&mut q, 0.0, 0.0, 0.4 * shoot);
            q.lift([0.0, 0.0, -0.8 * coil + 6.0 * shoot]);
            q
        }));
    } else {
        // A bite, then a shake: the body thrown side to side, rolling, the jaw shut on it.
        clips.push(Posed::new("Thrash", 1.8, 0.0, |t| {
            let u = t / 1.8;
            let bite = hump(u, 0.0, 0.15, 0.85, 1.0);
            let open = hump(u, 0.02, 0.12, 0.18, 0.22);
            let shake = hump(u, 0.2, 0.3, 0.75, 0.85) * (TAU * u * 5.0).sin();
            let mut q = Pose::default();
            swim(&mut q, u * 5.0, 0.35 * shake.abs());
            q.turn("pelvis", [0.0, 0.35 * shake, 0.3 * shake])
                .turn("head", [-0.25 * bite, -0.2 * shake, 0.0])
                .turn("jaw", [0.7 * open + 0.1 * bite, 0.0, 0.0]);
            scull(&mut q, u * 5.0, 0.2 * bite, 0.0);
            q.lift([0.0, 0.0, 1.2 * bite]);
            q
        }));
    }
    clips.extend([
        // Jaws gaping, the body bent hard one way and the other, rolling half onto its side.
        Posed::new("Frenzy", 2.0, 0.0, |t| {
            let u = t / 2.0;
            let up = hump(u, 0.0, 0.15, 0.8, 1.0);
            let lash = (TAU * u * 4.0).sin() * up;
            let mut q = Pose::default();
            swim(&mut q, u * 4.0, 0.4 * up);
            q.turn("pelvis", [0.0, 0.2 * lash, 0.6 * up])
                .turn("head", [-0.3 * up, -0.3 * lash, 0.0])
                .turn("jaw", [0.6 * up + 0.2 * lash * lash, 0.0, 0.0]);
            scull(&mut q, u * 4.0, 0.3 * up, 0.3 * up);
            q.lift([0.0, 0.3 * up, 0.0]);
            q
        }),
        Posed::new("Hit", 0.5, 0.0, |t| {
            let k = hump(t / 0.5, 0.0, 0.2, 0.35, 1.0);
            let mut q = Pose::default();
            q.turn("pelvis", [0.0, 0.3 * k, 0.3 * k])
                .turn("head", [0.0, 0.2 * k, 0.0])
                .turn("tail_01", [0.0, -0.3 * k, 0.0])
                .turn("tail_02", [0.0, -0.2 * k, 0.0])
                .turn("jaw", [0.3 * k, 0.0, 0.0])
                .lift([0.0, 0.0, -0.6 * k]);
            q
        }),
        // Over onto its back, the tail and fins going still, and sinking to the ground.
        Posed::new("Death", 2.6, 0.0, |t| {
            let u = t / 2.6;
            let roll = ease(u / 0.5);
            let sink = ease((u - 0.3) / 0.7);
            let twitch = hump(u, 0.0, 0.1, 0.25, 0.4) * (TAU * u * 6.0).sin();
            let mut q = Pose::default();
            swim(&mut q, u * 6.0, 0.3 * twitch);
            q.turn("pelvis", [0.1 * sink, 0.2 * twitch, PI * roll])
                .turn("jaw", [0.35 * roll, 0.0, 0.0]);
            scull(&mut q, 0.0, 0.0, -0.4 * roll);
            q.lift([0.0, -(SWIM - 0.75) * sink, 0.0]);
            q
        }),
    ]);
    clips
}

fn ray_poses(turtle: bool) -> Vec<Posed> {
    let mut clips = vec![
        Posed::new("Idle_Loop", 3.0, 0.0, |t| {
            let u = t / 3.0;
            let mut q = Pose::default();
            beat(&mut q, u * 2.0, 0.08, 0.8);
            tail_sway(&mut q, u, 0.1, 0.0);
            q.lift([0.0, 0.06 * (TAU * u).sin(), 0.0]);
            q
        }),
        Posed::new("Swim_Loop", 1.4, 6.0, |t| {
            let u = t / 1.4;
            let mut q = Pose::default();
            beat(&mut q, u, 0.35, 0.8);
            tail_sway(&mut q, u, 0.12, 0.0);
            q.lift([0.0, -0.12 * (TAU * u).sin(), 0.0]);
            q
        }),
        Posed::new("Swim_Fast_Loop", 0.8, 14.0, |t| {
            let u = t / 0.8;
            let mut q = Pose::default();
            beat(&mut q, u, 0.5, 0.8);
            tail_sway(&mut q, u, 0.08, 0.0);
            q.turn("pelvis", [0.08, 0.0, 0.0])
                .lift([0.0, -0.18 * (TAU * u).sin(), 0.0]);
            q
        }),
        // The tail brought up over the back and stabbed down ahead, the front tipped down to it.
        Posed::new("Sting", 1.2, 0.0, |t| {
            let u = t / 1.2;
            let raise = hump(u, 0.0, 0.35, 0.45, 0.6);
            let stab = hump(u, 0.4, 0.55, 0.65, 1.0);
            let mut q = Pose::default();
            for (i, n) in RAY_TAIL.iter().enumerate() {
                q.turn(
                    n,
                    [
                        (0.5 * raise + 0.9 * stab) * if i != 0 { 1.0 } else { 0.6 },
                        0.0,
                        0.0,
                    ],
                );
            }
            beat(&mut q, u, 0.1 + 0.15 * raise, 0.8);
            q.turn("pelvis", [0.25 * stab, 0.0, 0.0])
                .lift([0.0, 0.2 * raise, 0.6 * stab]);
            q
        }),
        // Up high, the wings raised, then down on top of what's ahead, wings wrapping round it.
        Posed::new("Smother", 1.6, 0.0, |t| {
            let u = t / 1.6;
            let rise = hump(u, 0.0, 0.35, 0.4, 0.55);
            let slam = hump(u, 0.4, 0.55, 0.75, 1.0);
            let mut q = Pose::default();
            both(&mut q, "wing_01", [0.0, 0.0, 0.45 * rise - 0.5 * slam]);
            both(&mut q, "wing_02", [0.0, 0.0, 0.35 * rise - 0.6 * slam]);
            tail_sway(&mut q, u, 0.15, 0.0);
            q.turn("pelvis", [-0.25 * rise + 0.2 * slam, 0.0, 0.0]).lift([
                0.0,
                1.6 * rise - 0.6 * slam,
                1.5 * slam,
            ]);
            q
        }),
        // The front up, the wings beating hard and wide, the tail lashing.
        Posed::new("Flare", 2.0, 0.0, |t| {
            let u = t / 2.0;
            let up = hump(u, 0.0, 0.2, 0.8, 1.0);
            let mut q = Pose::default();
            beat(&mut q, u * 3.0, 0.5 * up, 1.2);
            tail_sway(&mut q, u * 3.0, 0.4 * up, 0.3 * up);
            q.turn("pelvis", [-0.5 * up, 0.0, 0.0]).lift([0.0, 0.6 * up, 0.0]);
            q
        }),
        Posed::new("Hit", 0.5, 0.0, |t| {
            let k = hump(t / 0.5, 0.0, 0.2, 0.35, 1.0);
            let mut q = Pose::default();
            q.turn("pelvis", [-0.2 * k, 0.0, 0.3 * k]);
            beat(&mut q, 0.25, 0.3 * k, 0.8);
            tail_sway(&mut q, 0.25, 0.3 * k, 0.0);
            q.lift([0.0, 0.1 * k, -0.4 * k]);
            q
        }),
        // Over onto its back, the wings curling, sinking to the ground.
        Posed::new("Death", 2.6, 0.0, |t| {
            let u = t / 2.6;
            let roll = ease(u / 0.5);
            let sink = ease((u - 0.3) / 0.7);
            let mut q = Pose::default();
            q.turn("pelvis", [0.0, 0.0, PI * roll]);
            both(&mut q, "wing_01", [0.0, 0.0, 0.25 * roll]);
            both(&mut q, "wing_02", [0.0, 0.0, 0.3 * roll]);
            tail_sway(&mut q, 0.3, 0.3 * roll, 0.0);
            q.lift([0.0, -(RAY_SWIM - 0.35) * sink, 0.0]);
            q
        }),
    ];
    if turtle {
        // The head drawn in, then thrust out to snap at what's ahead.
        clips.push(Posed::new("Bite", 0.9, 0.0, |t| {
            let u = t / 0.9;
            let draw = hump(u, 0.0, 0.3, 0.35, 0.45);
            let snap = hump(u, 0.35, 0.5, 0.6, 1.0);
            let mut q = Pose::default();
            q.turn("head", [0.2 * snap, 0.0, 0.0]);
            beat(&mut q, u, 0.1, 0.8);
            q.stretch("head", [1.0, 1.0, 1.0 - 0.35 * draw + 0.25 * snap])
                .lift([0.0, 0.0, 0.4 * snap]);
            q
        }));
    }
    clips
}

/// A look's clips.
pub fn clips(look: &Look, bodies: &Bodies) -> Vec<Posed> {
    let Some(sp) = fish_of(look, bodies) else {
        return Vec::new();
    };
    if sp.family == "ray" {
        ray_poses(sp.truthy("turtle"))
    } else {
        fish_poses(is_barracuda(look, bodies))
    }
}

/// The clip for each creature role.
pub fn roles(look: &Look, bodies: &Bodies) -> Roles {
    let Some(sp) = fish_of(look, bodies) else {
        return Vec::new();
    };
    let (attack, big, cry) = if sp.truthy("turtle") {
        ("Bite", "Smother", "Flare")
    } else if sp.family == "ray" {
        ("Sting", "Smother", "Flare")
    } else {
        (
            "Bite",
            if is_barracuda(look, bodies) {
                "Dart"
            } else {
                "Thrash"
            },
            "Frenzy",
        )
    };
    vec![
        ("idle", Some("Idle_Loop")),
        ("walk", Some("Swim_Loop")),
        ("run", Some("Swim_Fast_Loop")),
        ("fly", None),
        ("cast", None),
        ("shoot", None),
        ("breath", None),
        ("hit", Some("Hit")),
        ("death", Some("Death")),
        ("attack", Some(attack)),
        ("bigAttack", Some(big)),
        ("battleCry", Some(cry)),
    ]
}

#[cfg(test)]
#[test]
fn fish_and_rays_are_built_and_posed_as_the_old_client_did() {
    super::tests::check(&["fish", "ray"]);
}
