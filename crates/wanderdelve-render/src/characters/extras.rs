//! What some humanoid bodies carry besides arms and legs, as the old client's
//! `character/extras.js` builds them: in place of legs a horse's or a drake's body, a serpent's
//! tail or a whirl to a point; a second pair of arms; a tail; and wings, each on bones of their
//! own. Positions are a 6ft body's feet, as body.rs's joints.

use super::body::{Colors, Frame};
use super::look::Look;
use super::math::{V3, add, hypot, lerp, mul, sub};
use super::mesh::{Bones, MeshOut, Paint, PathOpts, Ring, TubeOpts, bone};

/// A tail: its points from the base of the back down to the tip and its thickness at each, a
/// bone from each point but the last. Scaled ones are a lizard's, as thick as the body.
struct Tail {
    points: &'static [V3],
    radii: &'static [f64],
    scaled: bool,
    spines: bool,
    fin: bool,
    barb: bool,
    tuft: bool,
    hairy: bool,
}

/// A plain tail along points, `radii` thick.
const fn tail(points: &'static [V3], radii: &'static [f64]) -> Tail {
    Tail {
        points,
        radii,
        scaled: false,
        spines: false,
        fin: false,
        barb: false,
        tuft: false,
        hairy: false,
    }
}

const LIZARD: [V3; 6] = [
    [0.0, 3.05, -0.32],
    [0.0, 2.55, -0.75],
    [0.0, 1.85, -1.2],
    [0.0, 1.0, -1.65],
    [0.0, 0.35, -2.1],
    [0.0, 0.12, -2.55],
];
const LIZARD_RADII: [f64; 6] = [0.24, 0.2, 0.15, 0.1, 0.05, 0.01];

/// Tails by kind.
fn tail_of(kind: &str) -> Option<Tail> {
    Some(match kind {
        // Thick at the base and down to the ground, as a lizard's.
        "reptile" => Tail {
            scaled: true,
            ..tail(&LIZARD, &LIZARD_RADII)
        },
        // A lizard's with spines down its top, as a crest runs on down the back.
        "spined" => Tail {
            scaled: true,
            spines: true,
            ..tail(&LIZARD, &LIZARD_RADII)
        },
        // A lizard's ending in a flat upright fin, a spade.
        "finned" => Tail {
            scaled: true,
            fin: true,
            ..tail(
                &[
                    [0.0, 3.05, -0.32],
                    [0.0, 2.55, -0.75],
                    [0.0, 1.85, -1.2],
                    [0.0, 1.05, -1.6],
                    [0.0, 0.45, -2.0],
                    [0.0, 0.25, -2.35],
                ],
                &[0.24, 0.2, 0.15, 0.1, 0.06, 0.03],
            )
        },
        // A lizard's, longer and thinner, a whip to a point along the ground.
        "whip" => Tail {
            scaled: true,
            ..tail(
                &[
                    [0.0, 3.05, -0.32],
                    [0.0, 2.5, -0.75],
                    [0.0, 1.75, -1.25],
                    [0.0, 0.9, -1.8],
                    [0.0, 0.3, -2.4],
                    [0.0, 0.1, -3.1],
                    [0.0, 0.06, -3.7],
                ],
                &[0.2, 0.15, 0.1, 0.07, 0.045, 0.025, 0.005],
            )
        },
        // A lizard's, thick and short, half the length.
        "short" => Tail {
            scaled: true,
            ..tail(
                &[
                    [0.0, 3.05, -0.32],
                    [0.0, 2.6, -0.72],
                    [0.0, 2.1, -1.0],
                    [0.0, 1.7, -1.15],
                ],
                &[0.25, 0.2, 0.12, 0.02],
            )
        },
        // A long thin whip, ending in a barb.
        "thin" => Tail {
            barb: true,
            ..tail(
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
        // A cord with a tuft of hair at the end, as a bull's.
        "tuft" => Tail {
            tuft: true,
            ..tail(
                &[
                    [0.0, 3.15, -0.35],
                    [0.0, 2.75, -0.55],
                    [0.0, 2.1, -0.6],
                    [0.0, 1.45, -0.55],
                ],
                &[0.08, 0.05, 0.04, 0.035],
            )
        },
        // Short and bushy, as a hyena's.
        "bushy" => Tail {
            hairy: true,
            ..tail(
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

/// The second pair of arms' joints, mirrored to _r.
const LOWER_ARMS: [(&str, &str, V3); 4] = [
    ("clavicle2_l", "spine_02", [0.15, 4.12, 0.06]),
    ("upperarm2_l", "clavicle2_l", [0.62, 4.04, 0.2]),
    ("lowerarm2_l", "upperarm2_l", [0.92, 3.25, 0.32]),
    ("hand2_l", "lowerarm2_l", [1.05, 2.55, 0.75]),
];

/// A serpent's tail from the hips down to the ground and back along it, and a whirl to the
/// ground: points and thickness, a bone from each but the last.
const SERPENT_POINTS: [V3; 9] = [
    [0.0, 3.0, 0.0],
    [0.0, 2.15, -0.1],
    [0.0, 1.15, -0.45],
    [0.0, 0.42, -1.2],
    [0.0, 0.32, -2.3],
    [0.3, 0.27, -3.3],
    [0.1, 0.22, -4.3],
    [-0.25, 0.18, -5.1],
    [0.0, 0.14, -5.8],
];
const SERPENT_RADII: [f64; 9] = [0.5, 0.48, 0.44, 0.38, 0.32, 0.25, 0.18, 0.1, 0.02];
const VORTEX_POINTS: [V3; 5] = [
    [0.0, 3.0, 0.0],
    [0.12, 2.3, -0.05],
    [-0.1, 1.6, 0.02],
    [0.08, 0.95, -0.03],
    [0.0, 0.35, 0.0],
];
const VORTEX_RADII: [f64; 5] = [0.5, 0.36, 0.24, 0.12, 0.02];

/// A beast's body behind and below the waist: its barrel, front to back, as [forward, up, across,
/// deep], each leg's joints from the body down to the hoof, and its tail.
struct Beast {
    barrel: [[f64; 4]; 7],
    fore: [V3; 4],
    hind: [V3; 4],
    tail: &'static [V3],
    tail_radii: Option<&'static [f64]>,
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
    tail_radii: None,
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
        [0.55, 2.25, -0.1],
        [0.85, 1.35, 0.12],
        [0.8, 0.35, 0.02],
        [0.82, 0.0, 0.35],
    ],
    hind: [
        [0.6, 2.3, -2.6],
        [0.8, 1.45, -2.25],
        [0.75, 0.45, -2.75],
        [0.76, 0.0, -2.45],
    ],
    tail: &[
        [0.0, 2.45, -3.15],
        [0.0, 2.2, -3.9],
        [0.0, 1.6, -4.7],
        [0.0, 0.85, -5.4],
        [0.0, 0.35, -6.0],
        [0.0, 0.15, -6.6],
    ],
    tail_radii: Some(&[0.3, 0.26, 0.2, 0.13, 0.07, 0.01]),
};

/// The beast body that stands below the waist for `lower`, if any.
fn beast_of(lower: &str) -> Option<&'static Beast> {
    match lower {
        "horse" => Some(&HORSE),
        "drake" => Some(&DRAKE),
        _ => None,
    }
}

/// Each wing: the shoulder on the upper back, the elbow up and out, the wrist out past it, the
/// wing resting half open behind.
const WING_SHOULDER: V3 = [0.3, 4.55, -0.32];
const WING_ELBOW: V3 = [1.35, 5.45, -0.85];
const WING_WRIST: V3 = [2.45, 5.0, -0.75];
/// Small wings, a drake's, are this big, and rest folded as a bat's do: the arm down from the
/// shoulder and the fingers closed along it, the skin between collapsed flat down the back like a
/// cloak. The fingers are from the wrist.
const SMALL_WING: f64 = 0.6;
const FOLDED_ELBOW: V3 = [0.55, 4.85, -0.5];
const FOLDED_WRIST: V3 = [0.48, 3.7, -0.56];
const FOLDED_FINGERS: [V3; 3] = [[0.12, -0.55, 0.0], [0.02, -0.85, 0.0], [-0.12, -0.95, 0.02]];
const FINGERS: [V3; 3] = [[1.5, -0.35, -0.6], [0.9, -1.3, -0.85], [-0.2, -1.8, -0.75]];

/// The extra joints a look's lower body, second arms, tail and wings need: name, parent, place,
/// bones ending in _l mirrored by the caller.
pub(super) fn extra_joints(look: &Look) -> Vec<(String, Option<String>, V3)> {
    let mut joints: Vec<(String, Option<String>, V3)> = Vec::new();
    let chain = |joints: &mut Vec<_>, prefix: &str, points: &[V3], side: &str| {
        for (i, at) in points[..points.len() - 1].iter().enumerate() {
            let parent = if i == 0 {
                "pelvis".to_string()
            } else {
                format!("{prefix}_0{i}{side}")
            };
            joints.push((format!("{prefix}_0{}{side}", i + 1), Some(parent), *at));
        }
    };
    if look.lower == "serpent" {
        chain(&mut joints, "lower", &SERPENT_POINTS, "");
    }
    if look.lower == "vortex" {
        chain(&mut joints, "lower", &VORTEX_POINTS, "");
    }
    if let Some(beast) = beast_of(&look.lower) {
        chain(&mut joints, "fore", &beast.fore, "_l");
        chain(&mut joints, "hind", &beast.hind, "_l");
        chain(&mut joints, "horsetail", beast.tail, "");
    }
    if look.lower_arms == "pair" {
        joints.extend(
            LOWER_ARMS
                .iter()
                .map(|(n, p, at)| (n.to_string(), Some(p.to_string()), *at)),
        );
    }
    if let Some(t) = tail_of(&look.tail) {
        chain(&mut joints, "tail", t.points, "");
    }
    if look.wings != "none" && ["bat", "small", "feather"].contains(&look.wings.as_str()) {
        let (elbow, wrist) = if look.wings == "small" {
            (FOLDED_ELBOW, FOLDED_WRIST)
        } else {
            (WING_ELBOW, WING_WRIST)
        };
        joints.push(("wing_01_l".into(), Some("spine_03".into()), WING_SHOULDER));
        joints.push(("wing_02_l".into(), Some("wing_01_l".into()), elbow));
        joints.push(("wing_03_l".into(), Some("wing_02_l".into()), wrist));
        // Small wings' fingers each turn on a bone of their own from the wrist, to fan open.
        if look.wings == "small" {
            for n in [4, 5, 6] {
                joints.push((format!("wing_0{n}_l"), Some("wing_03_l".into()), wrist));
            }
        }
    }
    joints
}

/// A wing's bone `n` on a side, carrying all.
fn ww(side: &str, n: usize) -> Bones {
    bone(&format!("wing_0{n}_{side}"))
}

/// The bones named `{prefix}_01` on for a shape of `points`.
fn chain_names(prefix: &str, points: usize) -> Vec<String> {
    (1..points).map(|i| format!("{prefix}_0{i}")).collect()
}

/// Builds the lower body, tail and wings onto `out`.
pub(super) fn build_extras(out: &mut MeshOut, look: &Look, frame: &Frame, s: f64, c: &Colors, trunk: f64) {
    let before = out.label("lower");
    build_lower(out, look, frame, s, c, trunk);
    out.label("tail");
    if let Some(tail) = tail_of(&look.tail) {
        let names = chain_names("tail", tail.points.len());
        let mut points: Vec<V3> = names.iter().map(|n| frame.at(n)).collect();
        points.push(mul(tail.points[tail.points.len() - 1], s));
        let bones = |i: usize| bone(&names[i.min(names.len() - 1)]);
        // A lizard's tails are as thick as the body, darker toward the tip.
        let thick = if tail.scaled { trunk } else { s };
        let color = |band: usize, _| {
            if tail.hairy {
                c.hair.clone()
            } else if tail.scaled && band > 3 {
                c.skin.shade_clamped(0.85)
            } else {
                c.skin.clone()
            }
        };
        let radii: Vec<f64> = tail.radii.iter().map(|r| r * thick).collect();
        out.path(&points, &radii, 8, &color, &bones, &PathOpts::carried());
        let end = points[points.len() - 1];
        let hair = |_, _| c.hair.clone();
        let skin = |_, _| c.skin.clone();
        if tail.tuft {
            out.path(
                &[
                    end,
                    add(end, [0.0, -0.12 * s, 0.0]),
                    add(end, [0.0, -0.35 * s, 0.02 * s]),
                ],
                &[0.06, 0.09, 0.01].map(|r| r * s),
                6,
                &hair,
                &|_| bones(names.len()),
                &PathOpts::capped(),
            );
        }
        // Spines down the top, in the horn color, smaller toward the tip: two to a bone, each
        // standing from the tail's top (up, square to the tail), leaning toward the tip.
        if tail.spines {
            for i in 0..points.len() - 2 {
                for t in [0.25, 0.75] {
                    let way = sub(points[i + 1], points[i]);
                    let along = mul(way, 1.0 / hypot(&way));
                    let up = sub([0.0, 1.0, 0.0], mul(along, along[1]));
                    let top = mul(up, 1.0 / hypot(&up));
                    let r = (tail.radii[i] + (tail.radii[i + 1] - tail.radii[i]) * t) * thick;
                    let base = add(lerp(points[i], points[i + 1], t), mul(top, r * 0.85));
                    let length = (0.24 - 0.035 * (i as f64 + t)) * s;
                    let tip = add(base, add(mul(top, length), mul(along, length * 0.6)));
                    out.path(
                        &[base, tip],
                        &[0.055 * s, 0.004 * s],
                        4,
                        &|_, _| c.horn.clone(),
                        &|_| bones(i),
                        &PathOpts::capped(),
                    );
                }
            }
        }
        // A flat upright fin at the tip: thin across, broad up and down.
        if tail.fin {
            let way = lerp(points[points.len() - 2], end, 2.4);
            let blade = [end, lerp(end, way, 0.45), way];
            let broad = [0.08, 0.34, 0.01].map(|r| r * s);
            out.path(
                &blade,
                &[0.015, 0.015, 0.005].map(|r| r * s),
                4,
                &skin,
                &|_| bones(names.len()),
                &PathOpts::deep(broad.to_vec()),
            );
        }
        if tail.barb {
            let way = lerp(points[points.len() - 2], end, 1.6);
            out.path(
                &[end, lerp(end, way, 0.4), way],
                &[0.03, 0.09, 0.005].map(|r| r * s),
                4,
                &skin,
                &|_| bones(names.len()),
                &PathOpts::deep([0.02, 0.02, 0.005].map(|r| r * s).to_vec()),
            );
        }
    }
    out.label("wings");
    match look.wings.as_str() {
        "bat" => bat_wings(out, frame, s, c, 1.0),
        "small" => bat_wings(out, frame, s, c, SMALL_WING),
        "feather" => feather_wings(out, frame, s, c),
        _ => {}
    }
    out.label(&before);
}

/// Below the waist: a chain of bones and its tube, or a beast's body and legs.
fn build_lower(out: &mut MeshOut, look: &Look, frame: &Frame, s: f64, c: &Colors, trunk: f64) {
    let along = |out: &mut MeshOut,
                 prefix: &str,
                 shape: &[V3],
                 radii: &[f64],
                 color: &dyn Fn(usize, f64) -> Paint| {
        let names = chain_names(prefix, shape.len());
        let mut points: Vec<V3> = names.iter().map(|n| frame.at(n)).collect();
        points.push(mul(shape[shape.len() - 1], s));
        let radii: Vec<f64> = radii.iter().map(|r| r * trunk).collect();
        let n = names.len();
        out.path(
            &points,
            &radii,
            10,
            color,
            &|i| bone(&names[i.min(n - 1)]),
            &PathOpts::carried(),
        );
    };
    if look.lower == "serpent" {
        let color = |band: usize, angle: f64| {
            if angle.abs() < 0.9 {
                c.skin.shade_clamped(1.25)
            } else if band % 2 == 1 {
                c.skin.clone()
            } else {
                c.skin.shade_clamped(0.85)
            }
        };
        along(out, "lower", &SERPENT_POINTS, &SERPENT_RADII, &color);
    }
    if look.lower == "vortex" {
        along(out, "lower", &VORTEX_POINTS, &VORTEX_RADII, &|band, _| {
            c.secondary.shade_clamped(1.0 - 0.08 * band as f64)
        });
    }
    let Some(beast) = beast_of(&look.lower) else {
        return;
    };
    let drake = look.lower == "drake";
    // A horse's coat is the secondary color, a drake's scales its skin, paler beneath.
    let coat = if drake {
        c.skin.clone()
    } else {
        c.secondary.clone()
    };
    let barrel: Vec<Ring> = beast
        .barrel
        .iter()
        .map(|&[z, y, rx, rz]| {
            Ring::new(
                [0.0, y * s, z * s],
                [0.0, 0.0, -1.0],
                rx * trunk,
                rz * trunk,
                bone("pelvis"),
            )
        })
        .collect();
    out.tube(
        &barrel,
        12,
        &|_, angle: f64| {
            if drake && angle.abs() > 2.2 {
                c.skin.shade_clamped(1.25)
            } else {
                coat.clone()
            }
        },
        &TubeOpts::default(),
    );
    let claws = if drake {
        c.horn.shade_clamped(0.8)
    } else {
        Paint::Rgb([0.12, 0.1, 0.09])
    };
    for side in ["l", "r"] {
        for (leg, shape) in [("fore", &beast.fore), ("hind", &beast.hind)] {
            let names: Vec<String> = [1, 2, 3].map(|i| format!("{leg}_0{i}_{side}")).to_vec();
            let x = if side == "l" { 1.0 } else { -1.0 };
            let foot = mul(shape[3], s);
            let mut points: Vec<V3> = names.iter().map(|n| frame.at(n)).collect();
            points.push([x * foot[0], foot[1], foot[2]]);
            let k = trunk * if drake { 1.25 } else { 1.0 };
            let radii = (if leg == "fore" {
                [0.24, 0.12, 0.09, 0.1]
            } else {
                [0.3, 0.12, 0.09, 0.1]
            })
            .map(|r| r * k);
            let mut path = vec![add(points[0], [0.0, 0.35 * s, 0.0])];
            path.extend(&points);
            let mut path_radii = vec![radii[0] * 1.2];
            path_radii.extend(radii);
            out.path(
                &path,
                &path_radii,
                8,
                &|band, _| if band >= 3 { claws.clone() } else { coat.clone() },
                &|i| bone(&names[i.saturating_sub(1).min(2)]),
                &PathOpts::carried(),
            );
        }
    }
    let tail_names = chain_names("horsetail", beast.tail.len());
    let n = tail_names.len();
    let tail_bones = |i: usize| bone(&tail_names[i.min(n - 1)]);
    let mut tail_points: Vec<V3> = tail_names.iter().map(|n| frame.at(n)).collect();
    tail_points.push(mul(beast.tail[beast.tail.len() - 1], s));
    match beast.tail_radii {
        Some(radii) if drake => {
            let radii: Vec<f64> = radii.iter().map(|r| r * trunk).collect();
            out.path(
                &tail_points,
                &radii,
                8,
                &|_, angle: f64| {
                    if angle.abs() > 2.2 {
                        c.skin.shade_clamped(1.25)
                    } else {
                        c.skin.clone()
                    }
                },
                &tail_bones,
                &PathOpts::carried(),
            );
        }
        _ => {
            out.path(
                &tail_points,
                &[0.12, 0.16, 0.14, 0.03].map(|r| r * s),
                6,
                &|_, _| c.hair.clone(),
                &tail_bones,
                &PathOpts::carried(),
            );
        }
    }
}

/// Bat wings: the arm, three fingers and skin between them, both faces drawn, `k` times their
/// size, and folded down the back for small ones.
fn bat_wings(out: &mut MeshOut, frame: &Frame, s: f64, c: &Colors, k: f64) {
    let folded = k != 1.0;
    let membrane = c.skin.shade_clamped(0.7);
    let spine = bone("spine_01");
    for side in ["l", "r"] {
        let x = if side == "l" { 1.0 } else { -1.0 };
        let [sh, el, wr] = [1, 2, 3].map(|n| frame.at(&format!("wing_0{n}_{side}")));
        let fingers = if folded { FOLDED_FINGERS } else { FINGERS };
        let tips: Vec<V3> = fingers
            .iter()
            .map(|&[fx, fy, fz]| add(wr, mul([x * fx, fy, fz], s * if folded { 1.0 } else { k })))
            .collect();
        let waist = if folded {
            [x * 0.2 * s, 3.25 * s, -0.5 * s]
        } else {
            [x * 0.35 * s, (4.55 - 1.0 * k) * s, -0.25 * s]
        };
        out.path(
            &[sh, el, wr],
            &[0.09, 0.07, 0.045].map(|r| r * s * k.sqrt()),
            6,
            &|_, _| c.skin.clone(),
            &|i| ww(side, i + 1),
            &PathOpts::carried(),
        );
        // A folded wing's fingers are on bones of their own (wing_04 to 06), so they fan open as
        // it spreads, and the skin's corners go with them.
        let finger = |i: usize| if folded { ww(side, 4 + i) } else { ww(side, 3) };
        for (i, f) in tips.iter().enumerate() {
            out.path(
                &[wr, *f],
                &[0.03 * s, 0.005 * s],
                4,
                &|_, _| c.skin.shade_clamped(0.8),
                &|ring| if ring > 0 { finger(i) } else { ww(side, 3) },
                &PathOpts::capped(),
            );
        }
        // Each edge between tips sags in toward the wrist.
        let mut edge = tips.clone();
        edge.push(waist);
        let mut corners: Vec<(V3, Bones)> = vec![(wr, ww(side, 3))];
        for (i, &p) in edge.iter().enumerate() {
            corners.push((p, if i < 3 { finger(i) } else { spine.clone() }));
            let between = if folded && i < 2 {
                vec![
                    (format!("wing_0{}_{side}", 4 + i), 0.5),
                    (format!("wing_0{}_{side}", 5 + i), 0.5),
                ]
            } else {
                ww(side, 3)
            };
            if let Some(&next) = edge.get(i + 1) {
                corners.push((
                    lerp(lerp(p, next, 0.5), if i < 2 { wr } else { el }, 0.25),
                    if i < 2 { between } else { ww(side, 2) },
                ));
            }
        }
        let inside = add(wr, [0.0, 0.0, 5.0 * s]);
        let mut panel = |a: &(V3, Bones), b: &(V3, Bones), d: &(V3, Bones)| {
            for toward in [false, true] {
                out.face(
                    [a.0, b.0, d.0],
                    &membrane,
                    &a.1,
                    inside,
                    Some([&a.1, &b.1, &d.1]),
                    toward,
                );
            }
        };
        for i in 1..corners.len() - 1 {
            panel(&corners[0], &corners[i], &corners[i + 1]);
        }
        panel(&(wr, ww(side, 3)), &(waist, spine.clone()), &(el, ww(side, 2)));
        panel(&(el, ww(side, 2)), &(waist, spine.clone()), &(sh, ww(side, 1)));
    }
}

/// Feathered wings: the arm, with long flight feathers fanning back from the wrist and forearm
/// and shorter coverts along the arm, each a flat blade, both faces drawn.
fn feather_wings(out: &mut MeshOut, frame: &Frame, s: f64, c: &Colors) {
    let (light, dark) = (c.hair.clone(), c.hair.shade_clamped(0.65));
    for side in ["l", "r"] {
        let x = if side == "l" { 1.0 } else { -1.0 };
        let [sh, el, wr] = [1, 2, 3].map(|n| frame.at(&format!("wing_0{n}_{side}")));
        out.path(
            &[sh, el, wr],
            &[0.12, 0.09, 0.06].map(|r| r * s),
            6,
            &|_, _| light.clone(),
            &|i| ww(side, i + 1),
            &PathOpts::carried(),
        );
        let mut feather = |root: V3, tip: V3, width: f64, color: &Paint, bones: &Bones| {
            let mid = lerp(root, tip, 0.45);
            // Across the feather, in the wing's plane (which faces back).
            let (dx, dy) = (tip[0] - root[0], tip[1] - root[1]);
            let length = match hypot(&[dx, dy]) {
                l if l == 0.0 || l.is_nan() => 1.0,
                l => l,
            };
            let across = mul([-dy / length, dx / length, 0.0], width * s);
            let (a, b) = (add(mid, across), add(mid, mul(across, -1.0)));
            for toward in [false, true] {
                out.face(
                    [root, a, tip],
                    color,
                    bones,
                    add(mid, [0.0, 5.0 * s, 0.0]),
                    None,
                    toward,
                );
                out.face(
                    [root, tip, b],
                    color,
                    bones,
                    add(mid, [0.0, 5.0 * s, 0.0]),
                    None,
                    toward,
                );
            }
        };
        // Flight feathers: from the wrist out and back, then along the forearm, ever more down.
        for i in 0..10 {
            let t = i as f64 / 9.0;
            let root = if i < 4 {
                wr
            } else {
                lerp(wr, el, (i as f64 - 3.0) / 6.0)
            };
            let way = [x * (1.35 - 1.25 * t), -0.35 - 1.2 * t, -0.35 - 0.25 * t];
            feather(
                root,
                add(root, mul(way, s)),
                0.2,
                if i % 2 == 1 { &dark } else { &light },
                &if i < 4 { ww(side, 3) } else { ww(side, 2) },
            );
        }
        // Coverts along the upper arm, shorter.
        for i in 0..5 {
            let root = lerp(el, sh, i as f64 / 5.0);
            feather(
                root,
                add(root, mul([x * 0.1, -0.85 + 0.12 * i as f64, -0.3], s)),
                0.18,
                &light,
                &if i > 0 { ww(side, 1) } else { ww(side, 2) },
            );
        }
    }
}
