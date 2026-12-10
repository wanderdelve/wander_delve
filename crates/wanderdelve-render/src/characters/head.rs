//! The head, as the old client's `character/body.js` builds it: rings round the head bone, chin to
//! crown, with hair and beard colored onto its faces and built out from it where they stand
//! proud, a nose or snout, eyes, ears, horns, and any markings, earrings, crown and necklace.
//! Sizes are feet for a 6ft body, from the head's joint.

use std::f64::consts::PI;
use std::rc::Rc;

use super::body::{Colors, HornRoot, Part};
use super::look::Look;
use super::math::{V3, add, cross, hash_at, js_max, js_min, mul, norm, sub};
use super::mesh::{Bones, MeshOut, Paint, PathOpts, Ring, TubeOpts, bone};

/// The jaw's ring, the chin's, over the head's joint.
const JAW_Y: f64 = -0.07;

/// A snout: rings of [forward, up, across, deep] for the upper jaw and nose and for the lower
/// jaw, and what it has besides.
struct Muzzle {
    upper: &'static [[f64; 4]],
    lower: &'static [[f64; 4]],
    teeth: bool,
    nose: &'static str,
    bulging: bool,
    compound: bool,
    mandibles: bool,
    snout_tusks: bool,
}

/// A plain snout of upper and lower rings.
const fn muzzle(upper: &'static [[f64; 4]], lower: &'static [[f64; 4]]) -> Muzzle {
    Muzzle {
        upper,
        lower,
        teeth: false,
        nose: "",
        bulging: false,
        compound: false,
        mandibles: false,
        snout_tusks: false,
    }
}

/// Snouts out from the middle of the face.
fn muzzle_of(kind: &str) -> Option<Muzzle> {
    Some(match kind {
        "canine" => Muzzle {
            teeth: true,
            nose: "dark",
            ..muzzle(
                &[
                    [0.25, 0.23, 0.25, 0.21],
                    [0.5, 0.2, 0.2, 0.16],
                    [0.74, 0.17, 0.14, 0.11],
                    [0.88, 0.17, 0.09, 0.08],
                ],
                &[[0.25, 0.05, 0.2, 0.08], [0.75, 0.06, 0.1, 0.05]],
            )
        },
        // A dragon's: long and flat, a ridge down the nose, nostrils at its end and brows over the
        // eyes.
        "dragon" => Muzzle {
            teeth: true,
            ..muzzle(
                &[
                    [0.32, 0.27, 0.25, 0.15],
                    [0.52, 0.23, 0.2, 0.11],
                    [0.7, 0.2, 0.15, 0.08],
                    [0.82, 0.19, 0.1, 0.05],
                ],
                &[
                    [-0.12, 0.16, 0.26, 0.09],
                    [0.32, 0.13, 0.17, 0.07],
                    [0.74, 0.12, 0.08, 0.04],
                ],
            )
        },
        "reptile" => Muzzle {
            teeth: true,
            ..muzzle(
                &[
                    [0.25, 0.21, 0.24, 0.15],
                    [0.52, 0.17, 0.19, 0.11],
                    [0.8, 0.14, 0.14, 0.08],
                    [0.95, 0.13, 0.09, 0.05],
                ],
                &[[0.25, 0.06, 0.2, 0.08], [0.88, 0.07, 0.09, 0.04]],
            )
        },
        "bovine" => Muzzle {
            nose: "pad",
            ..muzzle(
                &[
                    [0.25, 0.18, 0.27, 0.24],
                    [0.42, 0.14, 0.26, 0.2],
                    [0.58, 0.11, 0.22, 0.16],
                ],
                &[[0.25, 0.0, 0.18, 0.08], [0.48, 0.0, 0.14, 0.06]],
            )
        },
        // Wide and flat, with eyes bulging up from the top of the head.
        "frog" => Muzzle {
            bulging: true,
            ..muzzle(
                &[
                    [0.2, 0.16, 0.38, 0.15],
                    [0.4, 0.14, 0.33, 0.11],
                    [0.54, 0.13, 0.22, 0.07],
                ],
                &[[0.2, 0.04, 0.36, 0.08], [0.5, 0.06, 0.24, 0.05]],
            )
        },
        // A boar's: short and thick, ending in a flat pad, tusks up from its sides.
        "boar" => Muzzle {
            nose: "pad",
            snout_tusks: true,
            ..muzzle(
                &[
                    [0.25, 0.2, 0.27, 0.22],
                    [0.45, 0.16, 0.22, 0.18],
                    [0.62, 0.14, 0.17, 0.15],
                    [0.7, 0.14, 0.15, 0.14],
                ],
                &[[0.25, 0.02, 0.18, 0.08], [0.55, 0.04, 0.12, 0.05]],
            )
        },
        // A bear's: broad at the face, short, a dark nose.
        "bear" => Muzzle {
            teeth: true,
            nose: "dark",
            ..muzzle(
                &[
                    [0.25, 0.22, 0.28, 0.23],
                    [0.45, 0.19, 0.21, 0.17],
                    [0.6, 0.17, 0.14, 0.12],
                    [0.68, 0.17, 0.1, 0.09],
                ],
                &[[0.25, 0.04, 0.2, 0.08], [0.6, 0.06, 0.11, 0.05]],
            )
        },
        // An insect's: a short mouth between mandibles, and great compound eyes at the sides.
        "insect" => Muzzle {
            mandibles: true,
            compound: true,
            ..muzzle(
                &[[0.2, 0.2, 0.2, 0.16], [0.34, 0.16, 0.13, 0.1]],
                &[[0.2, 0.04, 0.14, 0.06], [0.3, 0.05, 0.1, 0.04]],
            )
        },
        _ => return None,
    })
}

/// Heads drawn whole, back to snout, for muzzles that take the place of the round head: rings of
/// [forward, up, across, deep] from the head's joint. A dragon's steps in sharply where the snout
/// meets it, a plate facing nearly forward that its eyes are set in, so they look ahead as a
/// person's do.
fn skull_of(kind: &str) -> Option<&'static [[f64; 4]]> {
    match kind {
        "dragon" => Some(&[
            [-0.34, 0.22, 0.22, 0.24],
            [-0.14, 0.3, 0.37, 0.27],
            [0.08, 0.33, 0.35, 0.25],
            [0.2, 0.33, 0.33, 0.24],
            [0.25, 0.29, 0.22, 0.16],
            [0.42, 0.25, 0.2, 0.13],
            [0.62, 0.21, 0.15, 0.08],
            [0.78, 0.19, 0.1, 0.05],
        ]),
        _ => None,
    }
}

/// Horns, root to tip: rows of [across, up, forward, thickness] from the head's joint; antlers
/// are a beam and tines, each a path of its own.
fn horns_of(kind: &str) -> Vec<&'static [[f64; 4]]> {
    match kind {
        "small" => vec![&[
            [0.18, 0.68, 0.12, 0.05],
            [0.22, 0.82, 0.08, 0.035],
            [0.25, 0.93, 0.02, 0.005],
        ]],
        "bull" => vec![&[
            [0.3, 0.6, 0.05, 0.085],
            [0.52, 0.66, 0.08, 0.07],
            [0.7, 0.8, 0.12, 0.05],
            [0.76, 0.98, 0.16, 0.008],
        ]],
        "ram" => vec![&[
            [0.26, 0.66, -0.02, 0.085],
            [0.42, 0.78, -0.22, 0.075],
            [0.55, 0.6, -0.36, 0.06],
            [0.54, 0.38, -0.18, 0.045],
            [0.48, 0.32, 0.06, 0.008],
        ]],
        "swept" => vec![&[
            [0.2, 0.68, 0.06, 0.07],
            [0.28, 0.85, -0.2, 0.055],
            [0.33, 0.93, -0.55, 0.035],
            [0.34, 0.88, -0.85, 0.005],
        ]],
        // Thin feelers from the brow, up and forward.
        "antennae" => vec![&[
            [0.1, 0.6, 0.28, 0.025],
            [0.2, 0.95, 0.45, 0.018],
            [0.3, 1.25, 0.6, 0.014],
            [0.38, 1.45, 0.82, 0.008],
        ]],
        // A stag's: a beam back and up with tines forward from it.
        "antlers" => vec![
            &[
                [0.15, 0.68, 0.0, 0.05],
                [0.36, 0.95, -0.06, 0.04],
                [0.56, 1.25, -0.12, 0.03],
                [0.66, 1.58, -0.06, 0.008],
            ],
            &[[0.3, 0.88, -0.04, 0.03], [0.36, 1.08, 0.22, 0.006]],
            &[[0.5, 1.17, -0.1, 0.025], [0.45, 1.45, 0.1, 0.005]],
            &[[0.6, 1.38, -0.1, 0.02], [0.8, 1.6, -0.15, 0.004]],
        ],
        _ => Vec::new(),
    }
}

/// Crests down the middle of the head, which a helmet leaves a slot for.
const CREST_KINDS: [&str; 2] = ["spines", "webbed"];

/// Ears that lie along the head, as points [across, up, forward] and radii: a person's round ones;
/// peaked, rising to a slight point; and those that sweep back, smallest to longest.
fn back_ear(kind: &str) -> Option<(&'static [V3], &'static [f64])> {
    Some(match kind {
        "round" => (
            &[[0.375, 0.25, -0.05], [0.39, 0.33, -0.08], [0.385, 0.41, -0.08]],
            &[0.05, 0.075, 0.055],
        ),
        "peaked" => (
            &[
                [0.375, 0.25, -0.05],
                [0.395, 0.34, -0.09],
                [0.41, 0.45, -0.12],
                [0.42, 0.51, -0.14],
            ],
            &[0.05, 0.075, 0.04, 0.01],
        ),
        "tipped" => (
            &[[0.36, 0.34, -0.03], [0.42, 0.42, -0.1], [0.46, 0.5, -0.17]],
            &[0.1, 0.07, 0.01],
        ),
        "swept" => (
            &[
                [0.35, 0.34, -0.04],
                [0.46, 0.41, -0.22],
                [0.54, 0.49, -0.43],
                [0.58, 0.57, -0.62],
            ],
            &[0.12, 0.1, 0.06, 0.01],
        ),
        "leaf" => (
            &[
                [0.35, 0.33, -0.04],
                [0.45, 0.42, -0.18],
                [0.52, 0.5, -0.34],
                [0.56, 0.56, -0.5],
            ],
            &[0.13, 0.16, 0.1, 0.01],
        ),
        "lofty" => (
            &[
                [0.35, 0.34, -0.04],
                [0.45, 0.48, -0.18],
                [0.53, 0.66, -0.34],
                [0.58, 0.84, -0.5],
            ],
            &[0.12, 0.1, 0.06, 0.01],
        ),
        "trailing" => (
            &[
                [0.35, 0.34, -0.04],
                [0.47, 0.37, -0.3],
                [0.57, 0.36, -0.6],
                [0.63, 0.32, -0.9],
                [0.66, 0.26, -1.15],
            ],
            &[0.12, 0.11, 0.08, 0.05, 0.01],
        ),
        _ => return None,
    })
}

/// Ears that stick out to the side, and a bear's round ones on top.
fn side_ear(kind: &str) -> Option<(&'static [V3], &'static [f64])> {
    Some(match kind {
        "pointed" => (
            &[[0.36, 0.34, -0.02], [0.5, 0.45, -0.07], [0.62, 0.58, -0.12]],
            &[0.11, 0.07, 0.01],
        ),
        "long" => (
            &[
                [0.36, 0.34, -0.02],
                [0.6, 0.42, -0.06],
                [0.82, 0.48, -0.1],
                [1.0, 0.52, -0.13],
            ],
            &[0.13, 0.11, 0.07, 0.01],
        ),
        "bear" => (
            &[[0.27, 0.58, -0.06], [0.33, 0.7, -0.08], [0.36, 0.78, -0.09]],
            &[0.08, 0.11, 0.05],
        ),
        _ => return None,
    })
}

/// A color that's always the same.
fn fixed(c: &Paint) -> impl Fn(usize, f64) -> Paint + use<> {
    let c = c.clone();
    move |_, _| c.clone()
}

/// The head, its round rings returned as a part for armor to fit over, everything else on `out`.
/// `chest_front(x, y)` is how far forward the chest reaches there, for braids to lie over.
pub(super) fn head(
    out: &mut MeshOut,
    look: &Look,
    [hx, hy, hz]: V3,
    s: f64,
    c: &Colors,
    chest_front: &dyn Fn(f64, f64) -> Option<f64>,
) -> Part {
    let before = out.label("head");
    let jaw = 1.0 + 0.32 * (look.jaw - 0.5);
    // A long face drops the chin and narrows, a squat one lifts it and widens; a pointed chin
    // narrows the jaw to a point, under high cheekbones.
    let length = look.face_length - 0.5;
    let point = look.chin;
    let wide = 1.0 - 0.5 * length;
    // A squat face has a heavy brow, standing out over the eyes.
    let brow = (-length).max(0.0) * 0.16;
    let bearded = look.beard == "full" || look.beard == "long";
    let ring = |dy: f64, rx: f64, rz: f64, dz: f64| {
        Ring::new(
            [hx, hy + dy * s, hz + dz * s],
            [0.0, 1.0, 0.0],
            rx * s,
            rz * s,
            bone("head"),
        )
    };
    let pos = |v: f64| v.max(0.0);
    let neg = |v: f64| v.min(0.0);
    // The eyes (at 0.34) sit about halfway between the chin and the crown's top, as a head's do.
    let mut rings = vec![
        // A long face grows up as much as down, and its chin stops short of the neck's ring, so it
        // always keeps a neck; a squat one lifts its chin and neck both.
        Ring {
            bones: Some(vec![("neck_01".into(), 0.5), ("head".into(), 0.5)]),
            ..ring(-0.17 - 0.22 * neg(length), 0.17, 0.18, 0.0)
        },
        // A pointed chin narrows the jaw, never in past the neck under it, and tilts it up at the
        // back, so the jawline runs up from the chin toward the ears.
        {
            let mut r = ring(
                js_max(&[-0.12, JAW_Y - 0.22 * length]) + 0.09 * point,
                js_max(&[0.2, 0.28 * jaw * wide * (1.0 - 0.45 * point)]),
                0.34 * (1.0 - 0.12 * point),
                0.05 + 0.04 * point,
            );
            // A full beard pushes the chin forward and down.
            if bearded {
                r.push = Some(Rc::new(move |angle: f64| 0.05 * s * angle.cos().max(0.0)));
            }
            r.dir = norm([0.0, 1.0, 0.55 * point]);
            r
        },
        ring(0.25, 0.37 * wide * (1.0 + 0.05 * point), 0.4, 0.03),
    ];
    // A heavy brow stands on a ring of its own, a flat one between it and the eyes, so the face
    // the eyes lie on stays flat.
    // The ring the face's facet reaches up to from the cheek's, where the eyes lie.
    let mut brow_ring = 3;
    if brow != 0.0 {
        rings.push(ring(0.41, 0.385 * wide.sqrt(), 0.418, 0.005));
        let mut r = ring(0.47, 0.39 * wide.sqrt(), 0.42, 0.0);
        r.push = Some(Rc::new(move |angle: f64| brow * s * (angle * 1.4).cos().max(0.0)));
        rings.push(r);
    } else {
        // Built steady, a flat face keeps the heavy brow's two rings: the first lies on the
        // face between the cheek's ring and the brow's, so the face looks the same.
        if look.steady {
            let k = 0.8;
            let lerp = |a: f64, b: f64| a + (b - a) * k;
            rings.push(ring(
                lerp(0.25, 0.45),
                lerp(0.37 * wide * (1.0 + 0.05 * point), 0.39 * wide.sqrt()),
                lerp(0.4, 0.42),
                lerp(0.03, 0.0),
            ));
            brow_ring = 4;
        }
        rings.push(ring(0.45, 0.39 * wide.sqrt(), 0.42, 0.0));
    }
    // The crown rounds over, closed by a shallow dome that carries the curve on, rather than
    // narrowing to a point.
    rings.push(ring(0.58 + 0.12 * pos(length), 0.37, 0.4, -0.01));
    rings.push(ring(0.67 + 0.14 * pos(length), 0.32, 0.35, -0.02));
    rings.push(ring(0.74 + 0.16 * pos(length), 0.24, 0.27, -0.03));
    // A lizard's head is a wedge, flat on top, widest at the back, tapering to the snout, with
    // the eyes high on its sides. Its skull is drawn whole from the back of the head to the
    // snout's tip, and the round head is shrunk inside it, where only a helmet would find it.
    // Its jaw sets how broad the skull and snout are, its brow how heavy the ridges over its eyes,
    // and its snout how long the snout reaches past the plate its eyes are in.
    let heavy = 0.6 + 0.8 * look.brow;
    let snout_reach = |z: f64| {
        if z > 0.25 {
            0.25 + (z - 0.25) * (0.75 + 0.5 * look.snout)
        } else {
            z
        }
    };
    let skull: Option<Vec<[f64; 4]>> = skull_of(&look.muzzle).map(|rows| {
        rows.iter()
            .map(|&[z, dy, rx, rz]| [snout_reach(z), dy, rx * (0.88 + 0.24 * look.jaw), rz])
            .collect()
    });
    if skull.is_some() {
        for r in &mut rings {
            r.rx *= 0.5;
            r.rz *= 0.5;
            r.center = [
                r.center[0],
                hy + 0.25 * s + (r.center[1] - hy - 0.25 * s) * 0.45,
                r.center[2],
            ];
        }
    }
    let hair = look.hair.as_str();
    let long = [
        "long",
        "ponytail",
        "braids",
        "afro",
        "bob",
        "mullet",
        "dreadlocks",
    ]
    .contains(&hair);
    // Angles from the front: a mohawk keeps only a strip down the middle, front to back, and a
    // receding hairline only the sides and back.
    let bare = ["bald", "cap", "branches"].contains(&hair);
    let head_color = {
        let (hair_c, skin_c) = (c.hair.clone(), c.skin.clone());
        let hair_name = hair.to_string();
        let scalp = move |a: f64| match hair_name.as_str() {
            "mohawk" => a < 0.35 || a > PI - 0.35,
            "receding" => a > 1.4,
            _ => !bare,
        };
        move |band: usize, angle: f64| {
            let a = angle.abs();
            if bearded && ((band == 1 && a < 2.1) || (band == 0 && a < 1.6)) {
                return hair_c.clone();
            }
            if scalp(a)
                && (band >= 4
                    || (band == 3 && a > 0.9)
                    || (band == 2 && a > 1.9)
                    || (long && band == 1 && a > 2.1))
            {
                return hair_c.clone();
            }
            skin_c.clone()
        }
    };
    let mut part = Part::new(
        rings.clone(),
        10,
        Rc::new(head_color),
        TubeOpts {
            cap_depth: 0.3,
            end_color: Some(if bare || hair == "receding" {
                c.skin.clone()
            } else {
                c.hair.clone()
            }),
            ..TubeOpts::default()
        },
    );
    // Hair that would stand through a helmet or hood goes.
    let covered = look.armor_in("head").is_some();

    // The face's surface at height dy, x across, between the cheek and brow rings (and a little
    // beyond them).
    let front = |dy: f64, x: f64| -> V3 {
        let t = (dy - 0.25) / 0.2;
        let rx = (0.37 + 0.02 * t) * wide;
        let rz = 0.4 + 0.02 * t;
        let dz = 0.03 - 0.03 * t;
        let q = x / rx;
        [
            hx + x * s,
            hy + dy * s,
            hz + (dz + rz * (1.0 - q * q).max(0.0).sqrt()) * s,
        ]
    };
    let bones = bone("head");
    let solid = |b: &Bones| {
        let b = b.clone();
        move |_: usize| b.clone()
    };
    out.label("nose");
    // Nose, between the eyes and the mouth: tip height, how far out, half its width at the base,
    // top.
    let (tip_y, out_ft, base_x, top_y) = match look.nose.as_str() {
        "long" => (0.15, 0.32, 0.07, 0.36),
        "broad" => (0.2, 0.065, 0.13, 0.32),
        "bulbous" => (0.22, 0.05, 0.11, 0.36),
        "large" => (0.2, 0.17, 0.1, 0.38),
        _ => (0.24, 0.1, 0.06, 0.36),
    };
    let tip = add(front(tip_y, 0.0), [0.0, 0.0, out_ft * s]);
    let (top, left, right) = (front(top_y, 0.0), front(0.22, -base_x), front(0.22, base_x));
    let inside = [hx, hy + 0.3 * s, hz];
    let bony = look.flesh == "bone";
    let muzzle = muzzle_of(&look.muzzle);
    if muzzle.is_none() {
        // A skull has a dark hole for a nose.
        let nose = if bony {
            Paint::Rgb([0.12, 0.1, 0.1])
        } else {
            c.skin.clone()
        };
        if look.nose == "bulbous" && !bony {
            // A bulb: one shape from a narrow bridge, sunk into the face between the eyes,
            // swelling down and out to a round end whose back sinks into the face over the mouth.
            let at = |dy: f64, outward: f64| add(front(dy, 0.0), [0.0, 0.0, outward * s]);
            let ridge = [
                at(0.38, -0.02),
                at(0.32, 0.02),
                at(0.27, 0.06),
                at(0.22, 0.08),
                at(0.185, 0.06),
            ];
            let radii = [0.03, 0.045, 0.08, 0.09, 0.05].map(|r| r * s);
            out.path(
                &ridge,
                &radii,
                8,
                &fixed(&nose),
                &solid(&bones),
                &PathOpts::deep(radii.map(|r| r * 0.9).to_vec()),
            );
        } else {
            out.face([top, left, tip], &nose, &bones, inside, None, false);
            out.face([top, tip, right], &nose, &bones, inside, None, false);
            out.face([left, right, tip], &nose.shade(0.85), &bones, inside, None, false);
        }
    }
    out.label("eyes");
    // Eyes lie on the face's own flat facet, just proud of it: an almond-shaped white, pointed at
    // either side, then a round iris as tall as the white and a pupil, each a little further out.
    // `pointed` pinches the outline to points at the sides, and `frame` gives the directions
    // across and up the facet.
    let disc = |out: &mut MeshOut,
                center: V3,
                rx: f64,
                ry: f64,
                sides: usize,
                color: &Paint,
                pointed: bool,
                frame: (V3, V3)| {
        let (u, v) = frame;
        let rim: Vec<V3> = (0..sides)
            .map(|k| {
                let angle = (k as f64 / sides as f64) * PI * 2.0;
                let y = if pointed {
                    angle.sin() * angle.sin().abs()
                } else {
                    angle.sin()
                };
                add(center, add(mul(u, angle.cos() * rx), mul(v, y * ry)))
            })
            .collect();
        for k in 0..sides {
            out.face(
                [center, rim[k], rim[(k + 1) % sides]],
                color,
                &bones,
                inside,
                None,
                false,
            );
        }
    };
    let flat_frame = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    // A ring's corner k is where the tube puts it.
    let corner = |r: &Ring, k: i64| -> V3 {
        let angle = (k.rem_euclid(10) as f64 / 10.0) * PI * 2.0;
        let push = r.push_at(if angle > PI { angle - PI * 2.0 } else { angle });
        add(r.center, [angle.sin() * r.rx, 0.0, angle.cos() * (r.rz + push)])
    };
    // The face's facet at x across and dy up, between the cheek and brow rings: the point on it,
    // and the directions across it, up it and out of it.
    let facet = |x: f64, dy: f64| -> (V3, V3, V3, V3) {
        let (a, b) = (&rings[2], &rings[brow_ring]);
        let w = (dy - 0.25) / ((b.center[1] - a.center[1]) / s);
        let k = if x >= 0.0 { 0 } else { -1 };
        let (a0, a1) = (corner(a, k), corner(a, k + 1));
        let (b0, b1) = (corner(b, k), corner(b, k + 1));
        let edge = |p0: V3, p1: V3| {
            let t = (hx + x * s - p0[0]) / (p1[0] - p0[0]);
            add(p0, mul(sub(p1, p0), t))
        };
        let (low, high) = (edge(a0, a1), edge(b0, b1));
        let at = add(low, mul(sub(high, low), w));
        let u = norm(sub(add(a1, b1), add(a0, b0)).map(|v| if x >= 0.0 { v } else { -v }));
        let v = norm(sub(high, low));
        let mut n = norm(cross(u, v));
        if n[2] < 0.0 {
            n = mul(n, -1.0);
        }
        (at, if x >= 0.0 { u } else { mul(u, -1.0) }, v, n)
    };
    // A frog's eyes bulge from the top of its head instead, and an insect's are at its sides.
    let face_eyes = !(muzzle.as_ref().is_some_and(|m| m.bulging || m.compound) || skull.is_some());
    for x in if face_eyes { vec![-0.14, 0.14] } else { vec![] } {
        let (at, u, v, n) = facet(x, 0.34);
        let out1 = |d: f64| add(at, mul(n, d * s));
        if bony {
            // Dark sockets with a glow deep in each.
            disc(
                out,
                out1(0.006),
                0.115 * s,
                0.1 * s,
                10,
                &Paint::Rgb([0.06, 0.05, 0.05]),
                false,
                (u, v),
            );
            disc(out, out1(0.011), 0.025 * s, 0.025 * s, 6, &c.eyes, false, (u, v));
            continue;
        }
        // Big eyes are bigger every way.
        let e = (0.6 + 0.8 * look.eye_size) * s;
        disc(
            out,
            out1(0.006),
            0.08 * e,
            0.037 * e,
            12,
            &Paint::Rgb([0.93, 0.92, 0.88]),
            true,
            (u, v),
        );
        disc(out, out1(0.011), 0.032 * e, 0.032 * e, 8, &c.eyes, false, (u, v));
        disc(
            out,
            out1(0.015),
            0.014 * e,
            0.014 * e,
            6,
            &Paint::Rgb([0.05, 0.05, 0.06]),
            false,
            (u, v),
        );
    }

    // Head-relative points, in the head's own feet, to scene points.
    let p = |x: f64, dy: f64, z: f64| [hx + x * s, hy + dy * s, hz + z * s];
    out.label("ears");
    // Ears, flat blades from the sides of the head. A skull, and a creature with a snout, has no
    // round ones.
    let ear = back_ear(&look.ears).or_else(|| side_ear(&look.ears));
    if let Some((points, radii)) = ear
        && !(look.ears == "round" && (bony || muzzle.is_some() || skull.is_some()))
    {
        // A blade's flat faces the way its tube's side does (out from the head, for these), so a
        // back-swept ear's breadth goes in its depth: it lies along the skull, flat to it, where
        // pointed and long ones stand edge-on to it.
        let flat = back_ear(&look.ears).is_some();
        let breadth: Vec<f64> = radii.iter().map(|r| r * s).collect();
        let thin: Vec<f64> = radii.iter().map(|_| 0.035 * s).collect();
        // Ears stay on the side of the head as a squat face widens it or a long one narrows it.
        let reach = 0.5 + 0.5 * wide;
        for side in [-1.0, 1.0] {
            let pts: Vec<V3> = points
                .iter()
                .map(|&[x, dy, z]| p(side * x * reach, dy, z))
                .collect();
            let (r, d) = if flat {
                (&thin, &breadth)
            } else {
                (&breadth, &thin)
            };
            out.path(
                &pts,
                r,
                6,
                &fixed(&c.skin),
                &solid(&bones),
                &PathOpts::deep(d.clone()),
            );
        }
    }
    let neck: Bones = vec![("neck_01".into(), 0.5), ("spine_03".into(), 0.5)];
    let hair_c = c.hair.clone();
    let down = [0.0, -1.0, 0.0];
    out.label("hair");
    if hair == "long" {
        // A sheet of hair down the back to the shoulder blades.
        let sheet = [
            Ring::new(p(0.0, 0.5, -0.18), down, 0.4 * s, 0.3 * s, bones.clone()),
            Ring::new(p(0.0, 0.05, -0.28), down, 0.4 * s, 0.17 * s, bones.clone()),
            Ring::new(p(0.0, -0.35, -0.33), down, 0.38 * s, 0.1 * s, neck.clone()),
            Ring::new(p(0.0, -0.85, -0.36), down, 0.32 * s, 0.07 * s, bone("spine_03")),
        ];
        out.tube(&sheet, 8, &fixed(&hair_c), &TubeOpts::default());
    }
    if hair == "mullet" {
        // Short on top, with a shorter sheet behind, down to the top of the back.
        let sheet = [
            Ring::new(p(0.0, 0.45, -0.22), down, 0.36 * s, 0.24 * s, bones.clone()),
            Ring::new(p(0.0, 0.1, -0.3), down, 0.32 * s, 0.12 * s, bones.clone()),
            Ring::new(p(0.0, -0.25, -0.34), down, 0.26 * s, 0.06 * s, neck.clone()),
        ];
        out.tube(&sheet, 8, &fixed(&hair_c), &TubeOpts::default());
    }
    if hair == "bob" && !covered {
        // A shell of hair to the jaw, open for the face below a fringe across the forehead.
        let shell = [
            ring(0.04, 0.38, 0.42, -0.02),
            ring(0.25, 0.43, 0.46, 0.02),
            ring(0.45, 0.44, 0.47, 0.0),
            ring(0.64, 0.4, 0.44, -0.02),
            ring(0.74, 0.3, 0.34, -0.03),
        ];
        let skip: Rc<dyn Fn(usize, f64) -> bool> =
            Rc::new(|band, angle: f64| (band == 0 && angle.abs() < 1.3) || (band == 1 && angle.abs() < 1.1));
        out.tube(
            &shell,
            10,
            &fixed(&hair_c),
            &TubeOpts {
                cap_start: false,
                cap_depth: 0.35,
                skip: Some(skip),
                ..TubeOpts::default()
            },
        );
    }
    if hair == "topknot" && !covered {
        let knot = [
            ring(0.7, 0.1, 0.1, -0.06),
            ring(0.8, 0.14, 0.14, -0.06),
            ring(0.93, 0.12, 0.12, -0.06),
            ring(1.0, 0.05, 0.05, -0.06),
        ];
        out.tube(&knot, 8, &fixed(&hair_c), &TubeOpts::default());
    }
    if hair == "bun" {
        // A bun low on the back of the head.
        let bun = [
            p(0.0, 0.3, -0.36),
            p(0.0, 0.3, -0.47),
            p(0.0, 0.3, -0.57),
            p(0.0, 0.3, -0.63),
        ];
        out.path(
            &bun,
            &[0.1, 0.15, 0.13, 0.05].map(|r| r * s),
            8,
            &fixed(&hair_c),
            &solid(&bones),
            &PathOpts::capped(),
        );
    }
    if hair == "pigtails" {
        // Two short tails, tied high on either side.
        for side in [-1.0, 1.0] {
            let tail = [
                p(side * 0.34, 0.52, -0.14),
                p(side * 0.47, 0.45, -0.18),
                p(side * 0.54, 0.22, -0.2),
                p(side * 0.53, -0.05, -0.17),
            ];
            out.path(
                &tail,
                &[0.07, 0.085, 0.065, 0.03].map(|r| r * s),
                6,
                &fixed(&hair_c),
                &solid(&bones),
                &PathOpts::capped(),
            );
        }
    }
    if hair == "spiky" && !covered {
        // Spikes standing out from the crown, each a cone along the way out from the head's middle.
        let middle = p(0.0, 0.35, -0.02);
        let mut spots: Vec<(f64, f64)> = vec![(0.0, 1.35)];
        spots.extend([0.0, 1.25, 2.5, -1.25, -2.5].map(|turn| (turn, 0.85)));
        spots.extend([0.6, -0.6, PI].map(|turn| (turn, 0.45)));
        for (turn, rise) in spots {
            let way: V3 = [turn.sin() * rise.cos(), rise.sin(), turn.cos() * rise.cos()];
            let base = p(way[0] * 0.33, 0.35 + way[1] * 0.38, -0.02 + way[2] * 0.36);
            let tip = add(base, mul(norm(sub(base, middle)), 0.24 * s));
            out.path(
                &[base, tip],
                &[0.08 * s, 0.004 * s],
                5,
                &fixed(&hair_c),
                &solid(&bones),
                &PathOpts::capped(),
            );
        }
    }
    if hair == "dreadlocks" {
        // Ropes hanging from the hairline round the sides and back, longest behind.
        for k in 0..11 {
            let turn = 1.15 + ((PI * 2.0 - 2.3) * k as f64) / 10.0;
            let (x, z) = (turn.sin(), turn.cos());
            let reach = 0.25 + 0.45 * z.abs();
            let rope = [
                p(x * 0.36, 0.5, z * 0.38),
                p(x * 0.43, 0.3, z * 0.45),
                p(x * 0.45, 0.05, z * 0.47),
                p(x * 0.44, 0.1 - reach, z * 0.47 - 0.03),
            ];
            let (b, n) = (bones.clone(), neck.clone());
            out.path(
                &rope,
                &[0.05, 0.045, 0.04, 0.03].map(|r| r * s),
                5,
                &fixed(&hair_c),
                &move |i| if i < 2 { b.clone() } else { n.clone() },
                &PathOpts::capped(),
            );
        }
    }
    if hair == "cap" {
        // A mushroom's cap for a crown: wide, domed, in the hair color with pale spots, gills
        // beneath.
        let dome = [
            ring(0.5, 0.3, 0.3, -0.02),
            ring(0.48, 0.78, 0.78, -0.02),
            ring(0.6, 0.86, 0.86, -0.02),
            ring(0.82, 0.7, 0.7, -0.02),
            ring(1.02, 0.42, 0.42, -0.02),
            ring(1.1, 0.08, 0.08, -0.02),
        ];
        let h = hair_c.clone();
        let spotted = move |band: usize, angle: f64| {
            if band == 0 {
                h.shade(0.5)
            } else if band >= 2 && hash_at(&[band as f64, super::math::js_round(angle * 3.0)], 7) > 0.7 {
                Paint::Rgb([0.93, 0.9, 0.82])
            } else {
                h.clone()
            }
        };
        out.tube(&dome, 14, &spotted, &TubeOpts::default());
    }
    if hair == "branches" {
        // Branches up and out from the crown, each forking once, with tufts of leaves.
        let leaf = c.leaf.clone();
        for (turn, lean) in [(0.0f64, 0.5), (1.4, 0.75), (-1.4, 0.75), (2.6, 0.6), (-2.6, 0.6)] {
            let way: V3 = [turn.sin() * lean, 1.0, turn.cos() * lean * 0.6];
            let base = p(way[0] * 0.2, 0.62, -0.04 + way[2] * 0.2);
            let mid = add(base, mul(way, 0.45 * s));
            let tip = add(mid, mul([way[0] * 1.4, 0.9, way[2]], 0.4 * s));
            let sign = if way[0] == 0.0 { 1.0 } else { way[0].signum() };
            let fork = add(mid, mul([-way[0] * 0.3 + 0.2 * sign, 0.8, -0.3], 0.35 * s));
            out.path(
                &[base, mid, tip],
                &[0.07, 0.045, 0.01].map(|r| r * s),
                5,
                &fixed(&hair_c),
                &solid(&bones),
                &PathOpts::carried(),
            );
            out.path(
                &[mid, fork],
                &[0.035 * s, 0.006 * s],
                4,
                &fixed(&hair_c),
                &solid(&bones),
                &PathOpts::capped(),
            );
            for (end, r) in [(tip, 0.16), (fork, 0.12)] {
                let color = if hash_at(&end, 3) > 0.5 {
                    leaf.clone()
                } else {
                    leaf.shade(0.8)
                };
                out.gem(end, r * s, &color, &bones);
            }
        }
    }
    if hair == "leaves" {
        // Leaves over the crown and spilling down the back, in tufts of two greens.
        let leaf = |out: &mut MeshOut, point: V3, r: f64| {
            let color = if hash_at(&point, 5) > 0.5 {
                hair_c.clone()
            } else {
                hair_c.shade(0.75)
            };
            out.gem(point, r * s, &color, &bones);
        };
        for k in 0..14 {
            let (turn, rise) = ((k as f64 * 2.4) % (PI * 2.0), 0.25 + (k % 4) as f64 * 0.3);
            leaf(
                out,
                p(
                    turn.sin() * rise.cos() * 0.4,
                    0.35 + rise.sin() * 0.42,
                    -0.04 + turn.cos() * rise.cos() * 0.42,
                ),
                0.12,
            );
        }
        for k in 0..6 {
            let kf = k as f64;
            leaf(
                out,
                add(
                    p(
                        if k % 2 == 1 { 0.16 } else { -0.16 },
                        0.2 - kf * 0.15,
                        -0.42 - kf * 0.02,
                    ),
                    [0.0, 0.0, 0.0],
                ),
                0.1 - kf * 0.008,
            );
        }
    }
    if hair == "ponytail" {
        let tail = [
            p(0.0, 0.55, -0.36),
            p(0.0, 0.35, -0.55),
            p(0.0, -0.05, -0.6),
            p(0.0, -0.45, -0.52),
        ];
        let b = bones.clone();
        out.path(
            &tail,
            &[0.1, 0.11, 0.08, 0.04].map(|r| r * s),
            6,
            &fixed(&hair_c),
            &move |i| if i < 3 { b.clone() } else { bone("neck_01") },
            &PathOpts::capped(),
        );
    }
    if hair == "afro" && !covered {
        let afro = [
            ring(0.4, 0.45, 0.38, -0.14),
            ring(0.58, 0.56, 0.52, -0.09),
            ring(0.84, 0.52, 0.5, -0.07),
            ring(1.02, 0.3, 0.3, -0.06),
        ];
        out.tube(&afro, 12, &fixed(&hair_c), &TubeOpts::default());
    }
    if hair == "mohawk" && !covered {
        // A crest standing up from the forehead to the nape.
        let crest: Vec<V3> = [
            [0.5, 0.4],
            [0.62, 0.32],
            [0.7, 0.12],
            [0.72, -0.08],
            [0.67, -0.3],
            [0.53, -0.42],
            [0.35, -0.44],
        ]
        .iter()
        .map(|&[dy, z]| {
            let o = norm([0.0, dy - 0.35, z]);
            p(0.0, dy + o[1] * 0.08, z + o[2] * 0.08)
        })
        .collect();
        let tall = [0.1, 0.18, 0.24, 0.25, 0.22, 0.15, 0.06];
        out.path(
            &crest,
            &tall.map(|_| 0.05 * s),
            4,
            &fixed(&hair_c),
            &solid(&bones),
            &PathOpts::deep(tall.map(|t| t * s).to_vec()),
        );
    }
    if hair == "braids" {
        // Two braids from behind the ears down over the shoulders, swelling and pinching like
        // plaits.
        for side in [-1.0, 1.0] {
            // An even arc from behind the ear forward over the shoulder, then straight down the
            // chest.
            let knots: [V3; 6] = [
                [0.33, 0.22, -0.2],
                [0.37, 0.0, -0.13],
                [0.38, -0.25, 0.0],
                [0.37, -0.5, 0.2],
                [0.34, -0.8, 0.4],
                [0.31, -1.05, 0.48],
            ];
            let mut points: Vec<V3> = Vec::new();
            for i in 0..knots.len() - 1 {
                let mut t = 0.0;
                while t < 1.0 {
                    points.push([0, 1, 2].map(|k| knots[i][k] + (knots[i + 1][k] - knots[i][k]) * t));
                    t += 0.5;
                }
            }
            points.push(knots[knots.len() - 1]);
            let count = points.len();
            let radii: Vec<f64> = (0..count)
                .map(|i| (if i % 2 == 1 { 0.045 } else { 0.07 }) * s * if i == count - 1 { 0.6 } else { 1.0 })
                .collect();
            // Each point hands over from the head to the neck to the chest a little at a time, so
            // the braid bends smoothly when the head turns or tips instead of kinking below the
            // ear.
            let handover = |i: usize| -> Bones {
                let w = |list: &[(&str, f64)]| list.iter().map(|(n, w)| (n.to_string(), *w)).collect();
                match i {
                    0 | 1 => w(&[("head", 1.0)]),
                    2 => w(&[("head", 0.75), ("neck_01", 0.25)]),
                    3 => w(&[("head", 0.45), ("neck_01", 0.3), ("spine_03", 0.25)]),
                    4 => w(&[("head", 0.2), ("neck_01", 0.4), ("spine_03", 0.4)]),
                    5 => w(&[("head", 0.05), ("neck_01", 0.35), ("spine_03", 0.6)]),
                    _ => w(&[("spine_03", 1.0)]),
                }
            };
            // Over the chest, each knot lies on the outside of it, however full the bust.
            let laid: Vec<V3> = points
                .iter()
                .enumerate()
                .map(|(i, &[x, dy, z])| {
                    let mut point = p(side * x, dy, z);
                    if let Some(front) = chest_front(point[0], point[1]) {
                        point[2] = js_max(&[point[2], front + radii[i] + 0.015 * s]);
                    }
                    point
                })
                .collect();
            out.path(&laid, &radii, 6, &fixed(&hair_c), &handover, &PathOpts::capped());
        }
    }

    out.label("beard");
    if look.beard == "goatee" {
        // A small tuft from under the lower lip, down over the point of the chin.
        let tuft = [p(0.0, 0.065, 0.41), p(0.0, -0.03, 0.41), p(0.0, -0.13, 0.37)];
        out.path(
            &tuft,
            &[0.032, 0.038, 0.014].map(|r| r * s),
            6,
            &fixed(&hair_c),
            &solid(&bones),
            &PathOpts::deep([0.018, 0.026, 0.014].map(|r| r * s).to_vec()),
        );
    }
    if look.beard == "long" {
        // A beard hanging to the chest.
        let beard = [
            ring(0.06, 0.28 * jaw, 0.16, 0.26),
            ring(-0.2, 0.22 * jaw, 0.12, 0.35),
            ring(-0.45, 0.14 * jaw, 0.08, 0.41),
            ring(-0.7, 0.05, 0.04, 0.45),
        ];
        out.tube(&beard, 8, &fixed(&hair_c), &TubeOpts::default());
    }
    if look.beard == "handlebar" {
        // A mustache across the upper lip, its ends curled up.
        let curve = [
            [-0.28, 0.29],
            [-0.26, 0.2],
            [-0.18, 0.15],
            [-0.07, 0.17],
            [0.0, 0.18],
            [0.07, 0.17],
            [0.18, 0.15],
            [0.26, 0.2],
            [0.28, 0.29],
        ];
        let points: Vec<V3> = curve
            .iter()
            .map(|&[x, dy]| add(front(dy, x), [0.0, 0.0, (0.03 - x.abs() * 0.15) * s]))
            .collect();
        let radii: Vec<f64> = curve.iter().map(|&[x, _]| (0.04 - x.abs() * 0.09) * s).collect();
        // Each ring carries on from the one before, so the curl doesn't turn the rings over.
        out.path(
            &points,
            &radii,
            6,
            &fixed(&hair_c),
            &solid(&bones),
            &PathOpts::carried(),
        );
    }

    out.label("mouth");
    // The mouth, lying on the face between the chin and cheek rings: strips along `x`, each point
    // [x, dy, height].
    let lower = |dy: f64, x: f64| -> V3 {
        let t = (dy - JAW_Y) / (0.25 - JAW_Y);
        let rx = 0.28 * jaw + (0.37 - 0.28 * jaw) * t;
        let (rz, dz) = (0.34 + 0.06 * t, 0.05 - 0.02 * t);
        let q = x / rx;
        let across = (1.0 - q * q).max(0.0).sqrt();
        // Out over a full beard as far as it pushes the chin out here.
        let beard = if bearded { 0.05 * (1.0 - t) * across } else { 0.0 };
        [hx + x * s, hy + dy * s, hz + (dz + (rz + beard) * across) * s]
    };
    let lip_strip = |out: &mut MeshOut, points: &[V3], color: &Paint, proud: f64| {
        let edges: Vec<(V3, V3)> = points
            .iter()
            .map(|&[x, dy, h]| {
                (
                    add(lower(dy + h / 2.0, x), [0.0, 0.0, proud * s]),
                    add(lower(dy - h / 2.0, x), [0.0, 0.0, proud * s]),
                )
            })
            .collect();
        for i in 0..edges.len() - 1 {
            out.face(
                [edges[i].0, edges[i].1, edges[i + 1].1],
                color,
                &bones,
                inside,
                None,
                false,
            );
            out.face(
                [edges[i].0, edges[i + 1].1, edges[i + 1].0],
                color,
                &bones,
                inside,
                None,
                false,
            );
        }
    };
    const MOUTH_Y: f64 = 0.12;
    let across = |half: f64, dy: &dyn Fn(f64) -> f64, h: f64| -> Vec<V3> {
        let n = 7;
        (0..n)
            .map(|i| {
                let x = -half + (2.0 * half * i as f64) / (n - 1) as f64;
                let q = x / half;
                let end = 1.0 - q * q;
                [x, MOUTH_Y + dy(x), h * (0.35 + 0.65 * end)]
            })
            .collect()
    };
    // The lips' colors: the skin's, darkened. The old client meant these but read the skin's
    // area name for its color, so it drew them with no color at all.
    let skin_area = |shares: V3| match &c.skin {
        Paint::Area(a, _) | Paint::Tinted(a, _) => Paint::Tinted(a.clone(), shares),
        Paint::Rgb(rgb) => Paint::Rgb([0, 1, 2].map(|i| js_min(rgb[i] * shares[i], 1.0))),
    };
    let line = skin_area([0.45, 0.28, 0.28]);
    let lip = skin_area([0.95, 0.68, 0.66]);
    // The mouth: its expression's line on its lips' shape. Each expression is how wide its line
    // is and how it curves; a grin shows teeth. Thin lips are a narrower, finer line; full ones
    // add a lip above and below that follow the curve.
    let mouth = |out: &mut MeshOut, expression: &str, lips: &str| {
        let (half, curve): (f64, &dyn Fn(f64) -> f64) = match expression {
            "smile" => (0.11, &|x| 1.6 * x * x),
            "frown" => (0.1, &|x| -1.4 * x * x),
            "smirk" => (0.1, &|x: f64| x.max(0.0) * 0.2 - 0.004),
            "grin" => (0.12, &|x| 1.4 * x * x - 0.006),
            _ => (0.1, &|_| 0.0),
        };
        if lips == "full" {
            lip_strip(
                out,
                &across(half, &|x| curve(x) + 0.016 - 0.3 * x * x, 0.03),
                &lip,
                0.012,
            );
            lip_strip(
                out,
                &across(half * 0.9, &|x| curve(x) - 0.022 + 0.6 * x * x, 0.04),
                &lip,
                0.012,
            );
        }
        if expression == "grin" {
            lip_strip(out, &across(half, curve, 0.055), &line, 0.01);
            lip_strip(
                out,
                &across(half * 0.83, &|x| curve(x) + 0.002, 0.032),
                &Paint::Rgb([0.92, 0.9, 0.84]),
                0.016,
            );
            return;
        }
        let thin = lips == "thin";
        lip_strip(
            out,
            &across(
                half * if thin { 0.82 } else { 1.0 },
                curve,
                if thin || lips == "full" { 0.012 } else { 0.022 },
            ),
            &line,
            if lips == "full" { 0.018 } else { 0.012 },
        );
    };
    if muzzle.is_none() {
        if bony {
            mouth(out, "grin", "default");
        } else {
            mouth(out, &look.expression, &look.lips);
        }
    }
    out.label("muzzle");
    if let Some(m) = &muzzle {
        let jk = 0.88 + 0.24 * look.jaw;
        // A snout out from the middle of the face, its lower jaw beneath it, teeth along its sides.
        let rows: Vec<[f64; 4]> = skull.clone().unwrap_or_else(|| m.upper.to_vec());
        let snout: Vec<Ring> = rows
            .iter()
            .map(|&[z, dy, rx, rz]| Ring::new(p(0.0, dy, z), [0.0, 0.0, 1.0], rx * s, rz * s, bones.clone()))
            .collect();
        // A helmet fits the skull from the back of the head to just behind the brows, so the brows
        // and eyes stay clear of it: the first two rings and one between the next two.
        if skull.is_some() {
            let (a, b) = (&snout[1], &snout[2]);
            let t = (hz + 0.0 * s - a.center[2]) / (b.center[2] - a.center[2]);
            let lerp_ring = Ring {
                center: [0, 1, 2].map(|i| a.center[i] + (b.center[i] - a.center[i]) * t),
                rx: a.rx + (b.rx - a.rx) * t,
                rz: a.rz + (b.rz - a.rz) * t,
                ..a.clone()
            };
            part.skull = Some(vec![snout[0].clone(), a.clone(), lerp_ring]);
            part.crested = CREST_KINDS.contains(&look.crest.as_str());
        }
        let skin_c = c.skin.clone();
        out.tube(
            &snout,
            if skull.is_some() { 8 } else { 10 },
            &move |_, angle: f64| {
                if angle.abs() < 0.9 {
                    skin_c.shade(1.15)
                } else {
                    skin_c.clone()
                }
            },
            &TubeOpts {
                end_color: Some(if m.nose == "pad" {
                    c.skin.shade(0.45)
                } else {
                    c.skin.clone()
                }),
                cap_start: skull.is_some(),
                ..TubeOpts::default()
            },
        );
        let jaw_rings: Vec<Ring> = m
            .lower
            .iter()
            .map(|&[z, dy, rx, rz]| {
                let z = if skull.is_some() { snout_reach(z) } else { z };
                let k = if skull.is_some() { jk } else { 1.0 };
                Ring::new(p(0.0, dy, z), [0.0, 0.0, 1.0], rx * s * k, rz * s, bones.clone())
            })
            .collect();
        out.tube(&jaw_rings, 8, &fixed(&c.skin.shade(1.1)), &TubeOpts::default());
        let z0 = m.upper[1][0];
        let [z1, dy1, rx1, rz1] = m.upper[m.upper.len() - 2];
        let ivory = Paint::Rgb([0.93, 0.9, 0.82]);
        if let (true, Some(sk)) = (m.teeth, &skull) {
            // A whole head's teeth hang from under the upper jaw's lip, over a narrower lower jaw,
            // so they show along its sides as an overbite rather than standing out past it.
            let edge = |z: f64| -> [f64; 4] {
                let i = sk.iter().position(|r| r[0] >= z).map_or(1, |i| i.max(1));
                let (a, b) = (sk[i - 1], sk[i]);
                let t = (z - a[0]) / (b[0] - a[0]);
                [0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * t)
            };
            for side in [-1.0, 1.0] {
                for z in [0.3, 0.45, 0.6, 0.72].map(snout_reach) {
                    // Rooted inside the upper jaw, so only the point shows, out from under the lip.
                    let [_, dy, rx, rz] = edge(z);
                    let root = p(side * rx * 0.6, dy - rz * 0.3, z);
                    let tip = p(side * rx * 0.62, dy - rz - 0.08, z);
                    out.path(
                        &[root, tip],
                        &[0.022 * s, 0.003 * s],
                        4,
                        &fixed(&ivory),
                        &solid(&bones),
                        &PathOpts::capped(),
                    );
                }
            }
        } else if m.teeth {
            for side in [-1.0, 1.0] {
                let mut t = 0.0;
                while t <= 1.0 {
                    let z = z0 + (z1 - z0) * t;
                    let base = p(side * rx1 * (1.2 - 0.3 * t), dy1 - rz1 * 0.6, z);
                    out.path(
                        &[base, add(base, [0.0, -0.07 * s, 0.0])],
                        &[0.02 * s, 0.003 * s],
                        4,
                        &fixed(&ivory),
                        &solid(&bones),
                        &PathOpts::capped(),
                    );
                    t += 0.5;
                }
            }
        }
        if m.bulging {
            for side in [-1.0, 1.0] {
                out.gem(p(side * 0.24, 0.52, 0.2), 0.11 * s, &c.skin, &bones);
                out.gem(p(side * 0.26, 0.56, 0.27), 0.065 * s, &c.eyes, &bones);
                out.gem(
                    p(side * 0.27, 0.57, 0.31),
                    0.03 * s,
                    &Paint::Rgb([0.05, 0.05, 0.06]),
                    &bones,
                );
            }
        }
        if m.compound {
            for side in [-1.0, 1.0] {
                out.gem(p(side * 0.3, 0.38, 0.2), 0.17 * s, &c.eyes.shade(0.7), &bones);
                out.gem(p(side * 0.33, 0.4, 0.26), 0.11 * s, &c.eyes, &bones);
            }
        }
        if m.mandibles {
            // Curved blades either side of the mouth, closing in toward their tips.
            for side in [-1.0, 1.0] {
                let points = [
                    p(side * 0.16, 0.06, 0.3),
                    p(side * 0.2, 0.03, 0.48),
                    p(side * 0.13, 0.01, 0.62),
                    p(side * 0.03, 0.0, 0.66),
                ];
                out.path(
                    &points,
                    &[0.05, 0.045, 0.03, 0.005].map(|r| r * s),
                    5,
                    &fixed(&c.horn.shade(0.6)),
                    &solid(&bones),
                    &PathOpts::carried(),
                );
            }
        }
        if let Some(sk) = &skull {
            // A ridge down the middle of the top, from between the brows to the nostrils; the eyes
            // in the plate where the snout steps in, facing nearly forward and a little out, under
            // a heavy brow, a slit pupil in each; nostrils either side of the tip.
            let top: Vec<V3> = sk[2..sk.len() - 1]
                .iter()
                .map(|&[z, dy, _, rz]| p(0.0, dy + rz * 0.92, z))
                .collect();
            let radii: Vec<f64> = (0..top.len())
                .map(|i| (0.045 - (0.03 * i as f64) / top.len() as f64) * s)
                .collect();
            out.path(
                &top,
                &radii,
                5,
                &fixed(&c.skin.shade(0.8)),
                &solid(&bones),
                &PathOpts::capped(),
            );
            let [zt, dyt, rxt, rzt] = sk[sk.len() - 2];
            for side in [-1.0, 1.0] {
                out.gem(
                    p(side * rxt * 0.55, dyt + rzt * 0.7, zt + 0.02),
                    0.028 * s,
                    &c.skin.shade(0.4),
                    &bones,
                );
                let n = norm([side * 0.4, 0.1, 1.0]);
                let u = norm(cross([0.0, 1.0, 0.0], n));
                let frame = (u, cross(n, u));
                let eye = add(p(side * 0.265 * jk, 0.39, 0.215), mul(n, 0.01 * s));
                let e = (0.6 + 0.8 * look.eye_size) * s;
                disc(out, eye, 0.075 * e, 0.045 * e, 12, &c.eyes, true, frame);
                // The slit, upright across the eye.
                disc(
                    out,
                    add(eye, mul(n, 0.006 * s)),
                    0.011 * e,
                    0.04 * e,
                    6,
                    &Paint::Rgb([0.05, 0.05, 0.06]),
                    false,
                    frame,
                );
                let brow = [
                    p(side * 0.1 * jk, 0.5, 0.25),
                    p(side * 0.24 * jk, 0.5, 0.23),
                    p(side * 0.36 * jk, 0.46, 0.14),
                    p(side * 0.36 * jk, 0.42, -0.02),
                ];
                // Carried round its bend, as the mustache's is, so it doesn't twist where it turns
                // back.
                out.path(
                    &brow,
                    &[0.04, 0.055, 0.05, 0.02].map(|r| r * s * heavy),
                    5,
                    &fixed(&c.skin.shade(0.8)),
                    &solid(&bones),
                    &PathOpts::carried(),
                );
            }
        }
        if m.nose == "dark" {
            let last = m.upper[m.upper.len() - 1];
            out.gem(
                p(0.0, last[1] + 0.03, last[0] + 0.02),
                0.045 * s,
                &Paint::Rgb([0.08, 0.07, 0.07]),
                &bones,
            );
        }
    }
    out.label("crest");
    // A crest of spines down the middle of the head, from the brow over the crown and down the
    // back of the neck, in the horn color. A webbed crest is a smaller one, its spines joined by
    // skin into a fin. A helmet has a slot down its middle for either.
    if look.crest == "spines" || look.crest == "webbed" {
        let webbed = look.crest == "webbed";
        let spines: &[V3] = if skull.is_some() {
            &[
                [0.56, 0.1, 0.1],
                [0.58, -0.06, 0.13],
                [0.55, -0.2, 0.15],
                [0.46, -0.32, 0.13],
                [0.3, -0.42, 0.11],
                [0.08, -0.42, 0.09],
            ]
        } else {
            &[
                [0.62, 0.3, 0.09],
                [0.75, 0.13, 0.13],
                [0.79, -0.06, 0.15],
                [0.72, -0.24, 0.14],
                [0.55, -0.37, 0.12],
                [0.3, -0.42, 0.1],
                [0.05, -0.4, 0.08],
            ]
        };
        let ends: Vec<(V3, V3, Bones)> = spines
            .iter()
            .enumerate()
            .map(|(i, &[dy, z, len])| {
                let out1 = norm([0.0, dy - 0.32, z]);
                let base = p(0.0, dy, z);
                let tip = add(
                    base,
                    mul(
                        add(out1, [0.0, 0.0, -0.5]),
                        len * s * if webbed { 0.75 } else { 1.0 },
                    ),
                );
                let on = if i >= 5 { neck.clone() } else { bones.clone() };
                out.path(
                    &[base, tip],
                    &[(if webbed { 0.03 } else { 0.045 }) * s, 0.004 * s],
                    4,
                    &fixed(&c.horn),
                    &solid(&on),
                    &PathOpts::capped(),
                );
                (base, tip, on)
            })
            .collect();
        if webbed {
            let skin = c.skin.shade(0.75);
            for i in 0..ends.len() - 1 {
                let ((b0, t0, w0), (b1, t1, w1)) = (&ends[i], &ends[i + 1]);
                for toward in [false, true] {
                    let side = [hx + 0.2 * s, hy, hz];
                    out.face([*b0, *t0, *t1], &skin, w0, side, Some([w0, w0, w1]), toward);
                    out.face([*b0, *t1, *b1], &skin, w0, side, Some([w0, w1, w1]), toward);
                }
            }
        }
    }
    out.label("horns");
    // Horns from the top of the head: rows of [across, up, forward] and thickness.
    for horn in horns_of(&look.horns) {
        let color = if look.horns == "antennae" {
            c.skin.shade(0.7)
        } else {
            c.horn.clone()
        };
        // On a dragon's low skull, horns come down with the crown, keeping their shape.
        let drop = if skull.is_some() && horn[0][1] > 0.5 {
            horn[0][1] - 0.5
        } else {
            0.0
        };
        // Horn thickness: 0 slender, 1 heavy, 0.5 as drawn.
        let thick = 0.6 + 0.8 * look.horn_thickness;
        // Where each horn leaves the skull, for a helmet's holes.
        if skull.is_some() {
            for side in [-1.0, 1.0] {
                let [a, b] = [horn[0], horn[1]].map(|[x, dy, z, _]| p(side * x, dy - drop, z - drop * 1.2));
                part.horn_roots.push(HornRoot {
                    at: a,
                    dir: norm(sub(b, a)),
                    r: horn[0][3] * s * thick,
                });
            }
        }
        let count = horn.len();
        for side in [-1.0, 1.0] {
            let points: Vec<V3> = horn
                .iter()
                .map(|&[x, dy, z, _]| p(side * x, dy - drop, z - drop * 1.2))
                .collect();
            let radii: Vec<f64> = horn.iter().map(|r| r[3] * s * thick).collect();
            let col = color.clone();
            out.path(
                &points,
                &radii,
                6,
                &move |band, _| {
                    if band + 2 >= count {
                        col.shade(0.8)
                    } else {
                        col.clone()
                    }
                },
                &solid(&bones),
                &PathOpts::carried(),
            );
        }
    }
    out.label("tusks");
    // Tusks up from the lower jaw either side of the mouth, curving out.
    let tusk = match look.tusks.as_str() {
        "small" => Some(0.035),
        "large" => Some(0.055),
        _ => None,
    };
    if let Some(tusk) = tusk {
        let ivory = Paint::Rgb([0.9, 0.86, 0.72]);
        let reach = tusk / 0.035;
        for side in [-1.0, 1.0] {
            // From the sides of a snout, or the lower jaw.
            let snout = muzzle.as_ref().filter(|m| m.snout_tusks).map(|m| m.upper[1]);
            let base = match snout {
                Some([z, dy, rx, rz]) => p(side * rx * 0.9, dy - rz * 0.6, z + 0.1),
                None => lower(0.07, side * 0.13),
            };
            let points = [
                base,
                add(base, [side * 0.02 * s, 0.07 * reach * s, 0.05 * s]),
                add(base, [side * 0.05 * s, 0.15 * reach * s, 0.06 * s]),
            ];
            out.path(
                &points,
                &[tusk, tusk * 0.7, tusk * 0.1].map(|r| r * s),
                6,
                &fixed(&ivory),
                &solid(&bones),
                &PathOpts::capped(),
            );
        }
    }

    // Face markings and wear, laid a little proud of the face.
    let on = |dy: f64, x: f64, proud: f64| add(front(dy, x), [0.0, 0.0, proud * s]);
    let marked = |name: &str| look.face.iter().any(|f| f == name);
    // A flat strip across the face through `points` ([dy, x]), `width` tall.
    let strip = |out: &mut MeshOut, points: &[[f64; 2]], width: f64, color: &Paint| {
        let edges: Vec<(V3, V3)> = points
            .iter()
            .map(|&[dy, x]| (on(dy + width / 2.0, x, 0.018), on(dy - width / 2.0, x, 0.018)))
            .collect();
        for i in 0..edges.len() - 1 {
            out.face(
                [edges[i].0, edges[i].1, edges[i + 1].1],
                color,
                &bones,
                inside,
                None,
                false,
            );
            out.face(
                [edges[i].0, edges[i + 1].1, edges[i + 1].0],
                color,
                &bones,
                inside,
                None,
                false,
            );
        }
    };
    if marked("warpaint") {
        out.label("face:warpaint");
        // Two slashes down each cheek, under the eyes.
        let paint = Paint::area("paint");
        for side in [-1.0, 1.0] {
            for dy in [0.27, 0.205] {
                let points = [0.09, 0.17, 0.25, 0.31].map(|x| [dy - (x - 0.09) * 0.25, side * x]);
                strip(out, &points, 0.035, &paint);
            }
        }
    }
    if marked("scar") {
        out.label("face:scar");
        // A pale welt down the left cheek, from under the eye toward the jaw. As the old client
        // has it, the skin is an area's name, so its color isn't a number.
        let scar = skin_area([1.1, 0.8, 0.8]);
        out.path(
            &[on(0.31, 0.2, 0.02), on(0.24, 0.24, 0.02), on(0.16, 0.27, 0.01)],
            &[0.014, 0.016, 0.01].map(|r| r * s),
            4,
            &fixed(&scar),
            &solid(&bones),
            &PathOpts::capped(),
        );
    }
    if marked("sideburns") {
        out.label("face:sideburns");
        // Strips of hair down in front of each ear, from the temples to the jaw.
        for side in [-1.0, 1.0] {
            let burn = [
                p(side * 0.37, 0.43, 0.08),
                p(side * 0.375, 0.28, 0.1),
                p(side * 0.36, 0.12, 0.11),
            ];
            out.path(
                &burn,
                &[0.025, 0.025, 0.02].map(|r| r * s),
                4,
                &fixed(&hair_c),
                &solid(&bones),
                &PathOpts::deep([0.05, 0.06, 0.05].map(|r| r * s).to_vec()),
            );
        }
    }
    if marked("eyepatch") {
        out.label("face:eyepatch");
        // A patch over the right eye, its strap running up across the forehead and round the head.
        let patch = Paint::Rgb([0.08, 0.07, 0.06]);
        let [cx, cy, cz] = front(0.34, -0.14);
        disc(
            out,
            [cx, cy, cz + 0.045 * s],
            0.1 * s,
            0.085 * s,
            8,
            &patch,
            false,
            flat_frame,
        );
        let across = norm(cross(
            sub(p(0.41, 0.56, 0.0), p(-0.14, 0.34, 0.42)),
            sub(p(0.0, 0.5, -0.43), p(-0.14, 0.34, 0.42)),
        ));
        let middle = p(0.02, 0.45, 0.01);
        let band = |shift: f64| {
            Ring::new(
                add(middle, mul(across, shift * s)),
                across,
                0.425 * s,
                0.445 * s,
                bones.clone(),
            )
        };
        out.tube(
            &[band(-0.022), band(0.022)],
            12,
            &fixed(&patch),
            &TubeOpts {
                open: true,
                ..TubeOpts::default()
            },
        );
    }
    if marked("glasses") {
        out.label("face:glasses");
        // Round wire rims before the eyes, a bridge over the nose and arms back to the ears.
        let metal = c.metal.clone();
        let rim = |x: f64| -> Vec<V3> {
            let [cx, cy, cz] = front(0.34, x);
            (0..11)
                .map(|k| {
                    let angle = (k as f64 / 10.0) * PI * 2.0;
                    [
                        cx + angle.cos() * 0.095 * s,
                        cy + angle.sin() * 0.08 * s,
                        cz + 0.06 * s,
                    ]
                })
                .collect()
        };
        for side in [-1.0, 1.0] {
            out.path(
                &rim(side * 0.14),
                &[0.012 * s; 11],
                4,
                &fixed(&metal),
                &solid(&bones),
                &PathOpts {
                    open: true,
                    ..PathOpts::capped()
                },
            );
            let [ex, ey, ez] = front(0.34, side * 0.235);
            out.path(
                &[
                    [ex, ey, ez + 0.06 * s],
                    p(side * 0.38, 0.36, 0.2),
                    p(side * 0.39, 0.33, -0.02),
                ],
                &[0.01 * s; 3],
                4,
                &fixed(&metal),
                &solid(&bones),
                &PathOpts::capped(),
            );
        }
        let [bx, by, bz] = front(0.36, 0.0);
        out.path(
            &[
                add(front(0.36, -0.045), [0.0, 0.0, 0.07 * s]),
                [bx, by, bz + 0.05 * s],
                add(front(0.36, 0.045), [0.0, 0.0, 0.07 * s]),
            ],
            &[0.012 * s; 3],
            4,
            &fixed(&metal),
            &solid(&bones),
            &PathOpts::capped(),
        );
    }

    let worn_jewelry = |name: &str| look.jewelry.iter().any(|j| j == name);
    if worn_jewelry("earrings") {
        out.label("jewelry:earrings");
        for x in [-0.385, 0.385] {
            out.gem(p(x, 0.14, 0.0), 0.045 * s, &c.metal, &bones);
        }
    }
    if worn_jewelry("crown") {
        out.label("jewelry:crown");
        // A band round the brow with points standing up from it.
        let band = |dy: f64, r: f64| {
            Ring::new(
                p(0.0, dy, -0.02),
                [0.0, 1.0, 0.0],
                r * s,
                (r + 0.03) * s,
                bones.clone(),
            )
        };
        out.tube(
            &[band(0.6, 0.37), band(0.7, 0.36)],
            12,
            &fixed(&c.metal),
            &TubeOpts {
                open: true,
                ..TubeOpts::default()
            },
        );
        for k in 0..7 {
            let turn = (k as f64 / 7.0) * PI * 2.0;
            let (x, z) = (turn.sin() * 0.37, turn.cos() * 0.4 - 0.02);
            out.path(
                &[p(x, 0.68, z), p(x * 1.05, 0.88, z * 1.05)],
                &[0.05 * s, 0.004 * s],
                4,
                &fixed(&c.metal),
                &solid(&bones),
                &PathOpts::capped(),
            );
        }
        out.gem(p(0.0, 0.65, 0.4), 0.04 * s, &Paint::area("paint"), &bones);
    }
    if worn_jewelry("necklace") {
        out.label("jewelry:necklace");
        let ring_at =
            |dy: f64, r: f64| Ring::new(p(0.0, dy, 0.02), [0.0, 1.0, 0.0], r * s, r * s, neck.clone());
        out.tube(
            &[ring_at(-0.31, 0.25), ring_at(-0.25, 0.22)],
            10,
            &fixed(&c.metal),
            &TubeOpts {
                open: true,
                ..TubeOpts::default()
            },
        );
        out.gem(
            [hx, hy - 0.52 * s, hz + 0.34 * s * (0.85 + 0.4 * look.build)],
            0.07 * s,
            &c.metal,
            &bone("spine_03"),
        );
    }
    out.label(&before);
    part
}
