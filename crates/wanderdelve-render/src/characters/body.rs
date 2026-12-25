//! A humanoid character's body as mesh data, as the old client's `character/body.js` builds it:
//! a skeleton and a low-poly skin over it, built from a look. Each limb and the trunk are tubes of
//! rings around their bones, each ring following one bone or blending two at a joint. Faces are
//! flat colored by region (skin, shirt, trousers, hair and so on), with no textures.
//!
//! Bones are named like the Unreal mannequin's, which most free animation sets follow. The bind
//! pose stands with the arms down and a little out. Positions are feet: feet on y = 0, facing +z,
//! the character's left toward +x.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

use super::armor::dress_armor;
use super::bodies::Bodies;
use super::extras::{build_extras, extra_joints};
use super::head::head;
use super::look::{Look, held, held_by};
use super::math::{V3, add, cross, dot, hypot, js_max, mul, norm, sub};
use super::mesh::{Bones, MeshOut, Paint, PathOpts, Ring, TubeOpts, Wear, bone, path_rings};
use super::paint::Painter;

/// A 6ft body's joints, before the look shapes it: name, parent, position. Bones ending in _l are
/// mirrored to _r.
const JOINTS: [(&str, Option<&str>, V3); 15] = [
    ("root", None, [0.0, 0.0, 0.0]),
    ("pelvis", Some("root"), [0.0, 3.15, 0.0]),
    ("spine_01", Some("pelvis"), [0.0, 3.5, 0.0]),
    ("spine_02", Some("spine_01"), [0.0, 3.95, 0.0]),
    ("spine_03", Some("spine_02"), [0.0, 4.4, 0.0]),
    ("neck_01", Some("spine_03"), [0.0, 4.95, 0.0]),
    ("head", Some("neck_01"), [0.0, 5.22, 0.0]),
    ("clavicle_l", Some("spine_03"), [0.15, 4.75, 0.05]),
    ("upperarm_l", Some("clavicle_l"), [0.74, 4.72, 0.12]),
    ("lowerarm_l", Some("upperarm_l"), [0.86, 3.68, 0.1]),
    ("hand_l", Some("lowerarm_l"), [0.94, 2.76, 0.15]),
    ("thigh_l", Some("pelvis"), [0.32, 3.05, 0.0]),
    ("calf_l", Some("thigh_l"), [0.34, 1.68, 0.04]),
    ("foot_l", Some("calf_l"), [0.35, 0.32, 0.0]),
    ("ball_l", Some("foot_l"), [0.36, 0.08, 0.48]),
];

/// Where bones with no child end, for their direction.
fn end_point(name: &str) -> Option<V3> {
    Some(match name {
        "head" => [0.0, 6.0, 0.0],
        "hand_l" => [0.97, 2.18, 0.17],
        "hand2_l" => [1.1, 2.2, 1.2],
        "ball_l" => [0.36, 0.06, 0.75],
        _ => return None,
    })
}

/// Goat's legs (lower "hocked"): the knee forward, the hock back above the ground, and a long
/// pastern down to the hoof.
fn hocked_joint(name: &str) -> Option<V3> {
    Some(match name {
        "calf_l" => [0.34, 1.95, 0.3],
        "foot_l" => [0.35, 0.78, -0.32],
        "ball_l" => [0.36, 0.1, 0.06],
        _ => return None,
    })
}
const HOOF_END: V3 = [0.36, 0.02, 0.22];
/// Sides round the trunk.
pub(super) const TRUNK_SIDES: usize = 32;

/// The bust's middle on each side (height in feet for a 6ft body, angle from the front), how far
/// it spreads toward the middle of the chest and out toward the arm, above and below its middle,
/// and how far it stands out at most. Proportions from plastic surgery's measures of the breast:
/// the notch at the top of the breastbone and the two nipples make a triangle with equal sides
/// (Penn 1955), each side's inner edge stops short of the middle of the chest and its outer edge
/// reaches the front of the armpit (Westreich 1997), and the nipple is 45% of the way down
/// (Mallucci and Branford 2012). The fullest point drops by `drop` and the upper slope grows
/// `longer` as it gets larger, the shirt across the middle is pulled up to `tight` of the way to
/// flat, and below a full bust it hangs as far as `hang` past the bust's underside before meeting
/// the stomach.
mod bust {
    pub const Y: f64 = 4.27;
    pub const ANGLE: f64 = 0.62;
    pub const INNER: f64 = 0.5;
    pub const OUTER: f64 = 0.62;
    pub const ABOVE: f64 = 0.36;
    pub const BELOW: f64 = 0.29;
    pub const DEPTH: f64 = 0.32;
    pub const DROP: f64 = 0.1;
    pub const LONGER: f64 = 0.1;
    pub const TIGHT: f64 = 0.6;
    pub const HANG: f64 = 0.35;
}

/// The rear's middle on each side (height in feet for a 6ft body, angle from straight back), how
/// far it spreads toward the middle of the back and out toward the hips, above and below its
/// middle, and how far it stands out at most.
mod rear {
    pub const Y: f64 = 3.1;
    pub const ANGLE: f64 = 0.42;
    pub const INNER: f64 = 0.42;
    pub const OUTER: f64 = 0.7;
    pub const ABOVE: f64 = 0.4;
    pub const BELOW: f64 = 0.36;
    pub const DEPTH: f64 = 0.13;
}

/// The arm's and second arm's and leg's bones, for moving them with the shoulders and hips.
const ARM: [&str; 4] = ["clavicle_l", "upperarm_l", "lowerarm_l", "hand_l"];
const ARM2: [&str; 4] = ["clavicle2_l", "upperarm2_l", "lowerarm2_l", "hand2_l"];
const LEG: [&str; 4] = ["thigh_l", "calf_l", "foot_l", "ball_l"];

/// A bone of the skeleton: its name, its parent's, and its place in the bind pose.
#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<String>,
    pub at: V3,
}

/// A body's mesh: one entry per corner of each triangle, so each face keeps its own flat color.
/// `skin_index` and `skin_weight` give each corner four bones (indices into `bones`) and how much
/// each carries; `mail` is 1 on chain mail. `scale` is how big the body is against a 6ft one, for
/// moving its clips; `glow` is whether it shines by itself, its colors the
/// same in any light (never, for these).
#[derive(Debug, Clone, PartialEq)]
pub struct BodyMesh {
    pub bones: Vec<Bone>,
    pub positions: Vec<f32>,
    pub colors: Vec<f32>,
    pub skin_index: Vec<u16>,
    pub skin_weight: Vec<f32>,
    pub mail: Vec<f32>,
    /// Up to two marks the shader draws over a corner's faces, by its place, each packed as
    /// `ShaderMark::packed` gives it; none where it's empty.
    pub patterns: Vec<[[u32; 4]; 2]>,
    /// Where each corner sits for the shader's marks, three numbers a corner, when that isn't
    /// where it rests: a serpent's body laid out straight along its spine, so bands ring it.
    pub pattern_at: Vec<f32>,
    pub scale: f64,
    pub glow: bool,
    /// The corners that shine by themselves, as a monster's eyes do, by their place; none where
    /// it's empty.
    pub glows: Vec<bool>,
    /// The corners on a flowing surface, as flames are, by their place; none where it's empty.
    /// Each is its surface (0 none, 1 flame, 2 lava), how far round its tube (0 to 1), how far
    /// along in feet, the share of the way to its tip, how far its tip sways in feet, and a seed.
    pub flows: Vec<[f32; 6]>,
    /// The corners colored from the skin, darkened, for lips and scars, that the old client left
    /// with no color, by their place.
    pub tinted: Vec<usize>,
    /// Each corner's part (hair, ears, armor:chest, a limb's tube), as its place in `part_names`.
    pub parts: Vec<u16>,
    pub part_names: Vec<String>,
    /// Each corner's paint before any wear, as its place in `paint_list`, and the wear on it as
    /// it was made, one more than its place in `wear_list` (0 for none): what painting it again
    /// needs.
    pub paints: Vec<u16>,
    pub paint_list: Vec<super::mesh::Paint>,
    /// What a paint in `paint_list` carries besides its area and tone, by place: the marks a body
    /// draws of its own, as a fish's bars, and an area to paint plain where the coloration
    /// patches it. Null for none, and empty where no paint carries anything.
    pub paint_notes: Vec<serde_json::Value>,
    pub wears: Vec<u16>,
    pub wear_list: Vec<super::mesh::Wear>,
    /// For a creature on a frame, what its painter was made from besides the look.
    pub frame_painting: Option<super::paint::FramePainting>,
}

impl BodyMesh {
    /// Its corners' colors painted again by `painter` from each corner's paint, at its face's
    /// middle as it stands now, as the builder painted them: what a mesh read from a file is
    /// painted by. Wear isn't put on.
    pub fn painted_by(&self, painter: &Painter) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.colors.len());
        for face in 0..self.positions.len() / 9 {
            let corner = |k: usize| {
                let i = (face * 3 + k) * 3;
                [0, 1, 2].map(|j| f64::from(self.positions[i + j]))
            };
            let mid = super::math::middle(&[corner(0), corner(1), corner(2)]);
            for k in 0..3 {
                let rgb = match &self.paint_list[self.paints[face * 3 + k] as usize] {
                    Paint::Rgb(c) => *c,
                    Paint::Area(area, tone) => painter.paint(area, *tone, mid),
                    Paint::Tinted(area, shares) => {
                        let c = painter.paint(area, 1.0, mid);
                        [0, 1, 2].map(|i| super::math::js_min(c[i] * shares[i], 1.0))
                    }
                };
                out.extend(rgb.map(|v| v as f32));
            }
        }
        out
    }
}

/// A name with its left side's ending, `_l`, swapped for `side`'s.
pub(super) fn sided(name: &str, side: &str) -> String {
    match name.strip_suffix("_l") {
        Some(base) => format!("{base}_{side}"),
        None => name.to_string(),
    }
}

/// How much wider than usual a look's shoulders, waist and hips are, each about 0.8 to 1.2.
pub(super) struct Widths {
    pub shoulders: f64,
    pub waist: f64,
    pub hips: f64,
}

/// How much wider than usual a look's shoulders, waist and hips are.
fn widths(look: &Look) -> Widths {
    Widths {
        shoulders: 1.0 + 0.36 * (look.shoulders - 0.5) + 0.12 * (look.build - 0.5),
        waist: 1.0 + 0.3 * (look.waist - 0.5),
        hips: 1.0 + 0.4 * (look.hips - 0.5),
    }
}

/// The skeleton for a look, parents first, each bone at its bind position.
pub fn skeleton(look: &Look) -> Vec<Bone> {
    let s = look.height / 6.0;
    let Widths { shoulders, hips, .. } = widths(look);
    let mut joints: Vec<Bone> = Vec::new();
    let put = |joints: &mut Vec<Bone>, b: Bone| match joints.iter_mut().find(|j| j.name == b.name) {
        Some(j) => *j = b,
        None => joints.push(b),
    };
    let base = JOINTS
        .iter()
        .map(|(n, p, at)| (n.to_string(), p.map(str::to_string), *at));
    for (name, parent, joint) in base.chain(extra_joints(look)) {
        let at = if look.lower == "hocked" {
            hocked_joint(&name).unwrap_or(joint)
        } else {
            joint
        };
        put(
            &mut joints,
            Bone {
                name: name.clone(),
                parent: parent.clone(),
                at,
            },
        );
        if name.ends_with("_l") {
            put(
                &mut joints,
                Bone {
                    name: sided(&name, "r"),
                    parent: parent.as_deref().map(|p| sided(p, "r")),
                    at: [-at[0], at[1], at[2]],
                },
            );
        }
    }
    let find = |joints: &mut Vec<Bone>, name: &str| joints.iter().position(|j| j.name == name);
    // Shoulders and hips move their whole limb out or in; wings go out with the shoulders.
    for side in ["l", "r"] {
        for n in 1..=3 {
            if let Some(i) = find(&mut joints, &format!("wing_0{n}_{side}")) {
                let at = joints[i].at;
                joints[i].at = [at[0] * shoulders, at[1], at[2]];
            }
        }
    }
    for (chain, width) in [(ARM, shoulders), (ARM2, shoulders), (LEG, hips)] {
        if find(&mut joints, chain[0]).is_none() {
            continue;
        }
        for side in ["l", "r"] {
            let moved: Vec<&str> = chain
                .iter()
                .copied()
                .filter(|n| !n.starts_with("clavicle"))
                .collect();
            let first = find(&mut joints, &sided(moved[0], side)).unwrap();
            let dx = joints[first].at[0] * (width - 1.0);
            for name in &moved {
                let i = find(&mut joints, &sided(name, side)).unwrap();
                let at = joints[i].at;
                joints[i].at = [at[0] + dx, at[1], at[2]];
            }
        }
    }
    joints
        .into_iter()
        .map(|j| Bone {
            at: mul(j.at, s),
            ..j
        })
        .collect()
}

/// The skeleton's bones, their places and ends, for building rings along them.
pub(super) struct Frame {
    pub bones: Vec<Bone>,
    index: HashMap<String, usize>,
    pub s: f64,
}

impl Frame {
    fn new(bones: Vec<Bone>, s: f64) -> Self {
        let index = bones
            .iter()
            .enumerate()
            .map(|(i, b)| (b.name.clone(), i))
            .collect();
        Self { bones, index, s }
    }

    /// A bone's place.
    pub fn at(&self, name: &str) -> V3 {
        self.bones[self.index[name]].at
    }

    /// The end of a bone: its child's joint, or its own end point.
    pub fn end_of(&self, name: &str) -> V3 {
        let child = self.bones.iter().find(|b| {
            b.parent.as_deref() == Some(name)
                && !b.name.starts_with("clavicle")
                && !b.name.starts_with("thigh")
        });
        if let Some(child) = child {
            return child.at;
        }
        let left = match name.strip_suffix("_r") {
            Some(base) => format!("{base}_l"),
            None => name.to_string(),
        };
        let base = end_point(&left).unwrap_or([0.0; 3]);
        mul(
            if name.ends_with("_r") {
                [-base[0], base[1], base[2]]
            } else {
                base
            },
            self.s,
        )
    }

    /// A ring t of the way along a bone (past 1 or below 0 reaches beyond it), on the bone alone
    /// unless `bones` says.
    pub fn along(&self, name: &str, t: f64, rx: f64, rz: f64, bones: Option<Bones>) -> Ring {
        let from = self.at(name);
        let to = self.end_of(name);
        Ring::new(
            add(from, mul(sub(to, from), t)),
            norm(sub(to, from)),
            rx,
            rz,
            bones.unwrap_or_else(|| bone(name)),
        )
    }

    /// A level ring round the trunk's line at `y` feet for a 6ft body.
    pub fn level(&self, y: f64, rx: f64, rz: f64, bones: Bones) -> Ring {
        Ring::new([0.0, y * self.s, 0.0], [0.0, 1.0, 0.0], rx, rz, bones)
    }
}

/// A part's colors by band and angle round it.
pub(super) type ColorFn = Rc<dyn Fn(usize, f64) -> Paint>;

/// Where a horn leaves a whole head's skull, for a helmet's holes.
#[derive(Clone)]
pub(super) struct HornRoot {
    pub at: V3,
    pub dir: V3,
    pub r: f64,
}

/// A part of the body, kept as rings and colors until armor has been put over it.
#[derive(Clone)]
pub(super) struct Part {
    pub rings: Vec<Ring>,
    pub sides: usize,
    pub color: ColorFn,
    pub opts: TubeOpts,
    /// A whole head's skull rings, back to the plate its eyes are in, for a helmet.
    pub skull: Option<Vec<Ring>>,
    pub crested: bool,
    pub horn_roots: Vec<HornRoot>,
}

impl Part {
    /// A part with no skull or horns of its own.
    pub fn new(rings: Vec<Ring>, sides: usize, color: ColorFn, opts: TubeOpts) -> Self {
        Self {
            rings,
            sides,
            color,
            opts,
            skull: None,
            crested: false,
            horn_roots: Vec::new(),
        }
    }
}

/// The body's parts by name, in the order they're made.
#[derive(Default)]
pub(super) struct Parts(pub Vec<(String, Part)>);

impl Parts {
    /// The part of a name.
    pub fn get(&self, name: &str) -> Option<&Part> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, p)| p)
    }

    /// The part of a name, to change.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Part> {
        self.0.iter_mut().find(|(n, _)| n == name).map(|(_, p)| p)
    }

    /// Puts a part in, in the place of one of the same name.
    pub fn set(&mut self, name: &str, part: Part) {
        match self.get_mut(name) {
            Some(p) => *p = part,
            None => self.0.push((name.to_string(), part)),
        }
    }

    /// Takes the part of a name away.
    pub fn remove(&mut self, name: &str) {
        self.0.retain(|(n, _)| n != name);
    }
}

/// The look's color slots as areas to paint, with fur and the like wearing no clothes.
#[derive(Clone)]
pub(super) struct Colors {
    pub skin: Paint,
    pub hair: Paint,
    pub eyes: Paint,
    pub primary: Paint,
    pub secondary: Paint,
    pub metal: Paint,
    pub horn: Paint,
    pub leaf: Paint,
}

/// How each flesh but living and bone wears every face: its style, how far it jitters corners
/// in feet for a 6ft body, and the areas it keeps to.
fn flesh_wear(flesh: &str) -> Option<(&'static str, f64, Option<[&'static str; 2]>)> {
    Some(match flesh {
        "rotting" => ("rot", 0.008, None),
        "stitched" => ("stitched", 0.008, None),
        "stone" => ("stone", 0.03, None),
        "fire" => ("fire", 0.035, None),
        "water" => ("water", 0.012, None),
        "air" => ("air", 0.02, None),
        "fur" => ("fur", 0.025, None),
        "shell" => ("shell", 0.006, None),
        // Scaled skin, a drake's: shell's scales on the skin and horns only, so it still wears
        // clothes.
        "scaled" => ("shell", 0.0, Some(["skin", "horn"])),
        "chitin" => ("chitin", 0.004, None),
        "wrapped" => ("wrapped", 0.012, None),
        "spirit" => ("spirit", 0.015, None),
        "shadow" => ("shadow", 0.03, None),
        "bark" => ("bark", 0.03, None),
        "fungal" => ("fungal", 0.01, None),
        "molten" => ("molten", 0.03, None),
        "flame" => ("flame", 0.035, None),
        "liquid" => ("liquid", 0.012, None),
        "vapor" => ("vapor", 0.02, None),
        _ => return None,
    })
}

/// How a flesh wears every face, jittering corners by its jitter times `s`; None for living
/// flesh and bone.
pub fn flesh_wear_of(flesh: &str, s: f64) -> Option<Wear> {
    let (style, jitter, only) = flesh_wear(flesh)?;
    Some(Wear {
        style: style.into(),
        seed: 31,
        jitter: jitter * s,
        holes: 0.0,
        spikes: 0.0,
        only: only.map(|o| o.iter().map(|a| a.to_string()).collect()),
    })
}

/// Fleshes that wear no clothes: shirt, trousers and boots are all the flesh.
pub(super) const UNCLOTHED: [&str; 9] = [
    "fur", "shell", "chitin", "bark", "fungal", "wrapped", "molten", "spirit", "shadow",
];

/// Crude stitches across the trunk and where the arms join it, each a dark cord with short
/// cross-stitches over it.
fn stitches(out: &mut MeshOut, trunk_rings: &[Ring], parts: &Parts, s: f64) {
    let thread = Paint::Rgb([0.12, 0.08, 0.07]);
    let around = |ring: &Ring, angle: f64, proud: f64| {
        add(
            ring.center,
            [
                angle.sin() * (ring.rx + proud),
                0.0,
                angle.cos() * (ring.rz + proud),
            ],
        )
    };
    let seam = |out: &mut MeshOut, points: Vec<V3>, bones: Bones| {
        let color = |_: usize, _: f64| thread.clone();
        out.path(
            &points,
            &vec![0.018 * s; points.len()],
            4,
            &color,
            &|_| bones.clone(),
            &PathOpts::capped(),
        );
        for i in 0..points.len() - 1 {
            let mid = [0, 1, 2].map(|k| (points[i][k] + points[i + 1][k]) / 2.0);
            let across = norm(cross(sub(points[i + 1], points[i]), [0.0, 0.0, 1.0]));
            out.path(
                &[add(mid, mul(across, -0.06 * s)), add(mid, mul(across, 0.06 * s))],
                &[0.012 * s, 0.012 * s],
                4,
                &color,
                &|_| bones.clone(),
                &PathOpts::capped(),
            );
        }
    };
    // Down the chest from the neck to the belly, a little off the middle, and across the belly.
    let chest: Vec<&Ring> = trunk_rings
        .iter()
        .filter(|r| r.center[1] > 3.5 * s && r.center[1] < 4.8 * s)
        .collect();
    let mut points: Vec<V3> = chest
        .iter()
        .enumerate()
        .map(|(i, r)| around(r, 0.25 + 0.06 * (i as f64).sin(), 0.03 * s))
        .collect();
    points.reverse();
    seam(out, points, chest[0].bones.clone().unwrap_or_default());
    let belly = trunk_rings.iter().find(|r| r.center[1] > 3.6 * s).unwrap();
    seam(
        out,
        [-1.1, -0.6, -0.1, 0.4, 0.9]
            .map(|a| around(belly, a, 0.03 * s))
            .to_vec(),
        belly.bones.clone().unwrap_or_default(),
    );
    // Round the top of each arm.
    for side in ["l", "r"] {
        let Some(ring) = parts.get(&format!("arm_{side}")).and_then(|p| p.rings.get(2)) else {
            continue;
        };
        let (u, w) = (norm(cross(ring.dir, [0.0, 0.0, 1.0])), [0.0, 0.0, 1.0]);
        let points = (0..7)
            .map(|k| {
                let a = (k as f64 / 6.0) * PI * 1.2 - 0.6;
                add(
                    ring.center,
                    add(
                        mul(u, a.cos() * (ring.rx + 0.03 * s)),
                        mul(w, a.sin() * (ring.rz + 0.03 * s)),
                    ),
                )
            })
            .collect();
        seam(out, points, ring.bones.clone().unwrap_or_default());
    }
}

/// Mesh data for a look, painted by its body's coloration where it has one.
pub fn body_mesh(look: &Look, bodies: &Bodies) -> BodyMesh {
    let bones = skeleton(look);
    let s = look.height / 6.0;
    let frame = Rc::new(Frame::new(bones.clone(), s));
    let at = |name: &str| frame.at(name);
    let trunk = s * (0.85 + 0.4 * look.build);
    // Bare bones: thin limbs, a spine for a waist, ribs.
    let bony = look.flesh == "bone";
    let limb = trunk * (0.8 + 0.4 * look.limbs) * if bony { 0.45 } else { 1.0 };
    // How the flesh wears every face: rotting, or an element's (rough stone, licking fire,
    // rippling water, wisps of air).
    let rot = flesh_wear_of(&look.flesh, s);
    // Without legs, there's no leg armor.
    let legged = look.lower == "legs" || look.lower == "hocked" || look.lower.is_empty();
    let hocked = look.lower == "hocked";
    let mut look = look.clone();
    if hocked {
        look.armor.retain(|(slot, _)| slot != "feet");
    }
    if !legged {
        look.armor.retain(|(slot, _)| slot != "legs" && slot != "feet");
    }
    let look = &look;
    // Faces are tagged with the look's color slots as areas, painted by its colors, or for a
    // creature body with colorations, by its coloration.
    let bare = UNCLOTHED.contains(&look.flesh.as_str());
    let skin = Paint::area("skin");
    let c = Colors {
        skin: skin.clone(),
        hair: Paint::area("hair"),
        eyes: Paint::area("eyes"),
        primary: if bare {
            skin.clone()
        } else {
            Paint::area("primary")
        },
        secondary: if bare {
            skin.clone()
        } else {
            Paint::area("secondary")
        },
        metal: Paint::area("metal"),
        horn: Paint::area("horn"),
        leaf: Paint::area("leaf"),
    };
    let boots = if bare {
        c.skin.clone()
    } else {
        c.secondary.shade(0.55)
    };
    let belt = if bare {
        c.skin.clone()
    } else {
        c.primary.shade(0.45)
    };
    let mut out = MeshOut::painted(frame.index.clone(), Painter::for_look(look, bodies));

    // The trunk, crotch to neck. The chest has extra rings, and the trunk extra sides, so the bust
    // rounds off rather than coming to a point. The bust follows the chest's bone alone, and the
    // stomach bends from the bones below it a little at a time under the bust, so the spine
    // bending doesn't fold the bust under, pull it to a point or leave a ledge below it. The
    // shoulder ring reaches out over the top of the arms.
    let Widths {
        shoulders,
        waist,
        hips,
    } = widths(look);
    let two = |a: &str, wa: f64, b: &str, wb: f64| vec![(a.to_string(), wa), (b.to_string(), wb)];
    let level = |y: f64, rx: f64, rz: f64, bones: Bones| frame.level(y, rx, rz, bones);
    let mut trunk_rings = vec![
        level(2.92, 0.5 * hips * trunk, 0.36 * trunk, bone("pelvis")),
        level(3.05, 0.57 * hips * trunk, 0.4 * trunk, bone("pelvis")),
        level(3.18, 0.62 * hips * trunk, 0.42 * trunk, bone("pelvis")),
        level(
            3.32,
            0.6 * hips * trunk,
            0.41 * trunk,
            two("pelvis", 0.6, "spine_01", 0.4),
        ),
        level(3.44, 0.56 * waist * trunk, 0.39 * trunk, bone("spine_01")),
        level(
            3.65,
            0.52 * waist * trunk,
            0.37 * trunk,
            two("spine_01", 0.6, "spine_02", 0.4),
        ),
        level(
            3.92,
            0.57 * shoulders * trunk,
            0.4 * trunk,
            two("spine_02", 0.7, "spine_03", 0.3),
        ),
        level(
            3.99,
            0.585 * shoulders * trunk,
            0.41 * trunk,
            two("spine_02", 0.45, "spine_03", 0.55),
        ),
        level(
            4.06,
            0.6 * shoulders * trunk,
            0.42 * trunk,
            two("spine_02", 0.2, "spine_03", 0.8),
        ),
        level(4.12, 0.61 * shoulders * trunk, 0.425 * trunk, bone("spine_03")),
        level(4.18, 0.62 * shoulders * trunk, 0.43 * trunk, bone("spine_03")),
        level(4.24, 0.63 * shoulders * trunk, 0.43 * trunk, bone("spine_03")),
        level(4.3, 0.64 * shoulders * trunk, 0.43 * trunk, bone("spine_03")),
        level(4.36, 0.655 * shoulders * trunk, 0.425 * trunk, bone("spine_03")),
        level(4.42, 0.67 * shoulders * trunk, 0.42 * trunk, bone("spine_03")),
        level(4.55, 0.7 * shoulders * trunk, 0.4 * trunk, bone("spine_03")),
        level(4.68, 0.72 * shoulders * trunk, 0.36 * trunk, bone("spine_03")),
        level(4.8, 0.6 * shoulders * trunk, 0.3 * trunk, bone("spine_03")),
        level(
            4.9,
            0.36 * trunk,
            0.24 * trunk,
            two("spine_03", 0.7, "neck_01", 0.3),
        ),
        level(
            4.97,
            0.2 * trunk,
            0.2 * trunk,
            two("spine_03", 0.5, "neck_01", 0.5),
        ),
        level(5.25, 0.18 * trunk, 0.18 * trunk, bone("neck_01")),
    ];
    if bony {
        for ring in &mut trunk_rings {
            let y = ring.center[1] / s;
            if y > 3.3 && y < 3.9 {
                (ring.rx, ring.rz) = (0.16 * s, 0.14 * s);
            }
        }
    }
    for ring in &mut trunk_rings {
        let pushes: Vec<Rc<dyn Fn(f64) -> f64>> = [bust_push(look, ring, s), rear_push(look, ring, s)]
            .into_iter()
            .flatten()
            .collect();
        if !pushes.is_empty() {
            ring.push = Some(Rc::new(move |angle| {
                pushes.iter().fold(0.0, |sum, push| sum + push(angle))
            }));
        }
    }
    let trunk_rings = Rc::new(trunk_rings);
    // Trousers to the belt, then the shirt to the neck.
    let trunk_color: ColorFn = {
        let rings = trunk_rings.clone();
        let c = c.clone();
        Rc::new(move |band, _| {
            let y = rings[band].center[1] / s;
            if bony && y > 3.9 && y < 4.7 {
                return if band % 2 == 1 {
                    c.primary.shade(0.35)
                } else {
                    c.primary.clone()
                };
            }
            if y < 3.3 {
                c.secondary.clone()
            } else if y < 3.4 {
                belt.clone()
            } else if y < 4.95 {
                c.primary.clone()
            } else {
                c.skin.clone()
            }
        })
    };
    let mut parts = Parts::default();
    parts.set(
        "trunk",
        Part::new(
            trunk_rings.as_ref().clone(),
            TRUNK_SIDES,
            trunk_color,
            TubeOpts::default(),
        ),
    );

    for side in ["l", "r"] {
        let n = |name: &str| sided(name, side);
        // Arm, sleeved to the wrist, starting under the trunk's shoulder; a second pair below the
        // first holds nothing.
        let pairs: &[&str] = if look.lower_arms == "pair" {
            &["", "2"]
        } else {
            &[""]
        };
        for &pair in pairs {
            let n = |name: &str| {
                let name = match (name.strip_suffix("arm_l"), name.strip_suffix("hand_l")) {
                    (Some(base), _) => format!("{base}arm{pair}_l"),
                    (_, Some(base)) => format!("{base}hand{pair}_l"),
                    _ => name.to_string(),
                };
                sided(&name, side)
            };
            let grip = if pair.is_empty() {
                gripping(look, side)
            } else {
                None
            };
            let (upper, lower, hand_bone) = (n("upperarm_l"), n("lowerarm_l"), n("hand_l"));
            let spine = if pair.is_empty() { "spine_03" } else { "spine_02" };
            let along = |name: &str, t: f64, rx: f64, rz: f64, bones: Option<Bones>| {
                frame.along(name, t, rx, rz, bones)
            };
            let arm = vec![
                along(
                    &upper,
                    0.0,
                    0.15 * limb,
                    0.17 * limb,
                    Some(two(&upper, 0.6, spine, 0.4)),
                ),
                along(
                    &upper,
                    0.04,
                    0.2 * limb,
                    0.21 * limb,
                    Some(two(&upper, 0.7, spine, 0.3)),
                ),
                along(&upper, 0.15, 0.19 * limb, 0.19 * limb, None),
                // The elbow bends across three rings, the middle one fuller since blending between
                // two bones draws it in.
                along(
                    &upper,
                    0.8,
                    0.15 * limb,
                    0.15 * limb,
                    Some(two(&upper, 0.85, &lower, 0.15)),
                ),
                along(
                    &upper,
                    1.0,
                    0.16 * limb,
                    0.16 * limb,
                    Some(two(&upper, 0.5, &lower, 0.5)),
                ),
                along(
                    &lower,
                    0.2,
                    0.145 * limb,
                    0.145 * limb,
                    Some(two(&lower, 0.85, &upper, 0.15)),
                ),
                along(&lower, 0.85, 0.1 * limb, 0.1 * limb, None),
                along(
                    &lower,
                    1.0,
                    0.09 * limb,
                    0.09 * limb,
                    Some(two(&lower, 0.5, &hand_bone, 0.5)),
                ),
                // The palm, wrist to knuckles, shorter in a fist so the grip runs below it.
                along(&hand_bone, 0.15, 0.05 * s, 0.095 * s, None),
                along(&hand_bone, 0.33, 0.055 * s, 0.115 * s, None),
                along(
                    &hand_bone,
                    if grip.is_some() { 0.44 } else { 0.53 },
                    0.045 * s,
                    0.11 * s,
                    None,
                ),
            ];
            let sleeve: ColorFn = {
                let (skin, primary) = (c.skin.clone(), c.primary.clone());
                let paired = !pair.is_empty();
                Rc::new(move |band, _| {
                    if band < 7 && !paired {
                        primary.clone()
                    } else {
                        skin.clone()
                    }
                })
            };
            parts.set(
                &format!("arm{pair}_{side}"),
                Part::new(arm, 10, sleeve, TubeOpts::default()),
            );
            hand(
                &mut parts,
                side,
                at(&hand_bone),
                frame.end_of(&hand_bone),
                s,
                grip,
                &c,
                &look.hands,
                &hand_bone,
            );
        }

        // Leg, booted from mid-calf.
        let (thigh, calf, foot) = (n("thigh_l"), n("calf_l"), n("foot_l"));
        let along =
            |name: &str, t: f64, rx: f64, rz: f64, bones: Option<Bones>| frame.along(name, t, rx, rz, bones);
        let mut leg = vec![
            along(
                &thigh,
                -0.06,
                0.3 * limb * hips,
                0.32 * limb,
                Some(two(&thigh, 0.7, "pelvis", 0.3)),
            ),
            along(&thigh, 0.3, 0.26 * limb, 0.27 * limb, None),
            along(&thigh, 0.7, 0.2 * limb, 0.21 * limb, None),
            along(
                &thigh,
                1.0,
                0.17 * limb,
                0.18 * limb,
                Some(two(&thigh, 0.5, &calf, 0.5)),
            ),
            along(&calf, 0.25, 0.18 * limb, 0.21 * limb, None),
            along(&calf, 0.5, 0.17 * limb, 0.19 * limb, None),
            along(&calf, 0.56, 0.18 * limb, 0.2 * limb, None),
            along(
                &calf,
                0.97,
                0.13 * limb,
                0.14 * limb,
                Some(two(&calf, 0.5, &foot, 0.5)),
            ),
        ];
        // The top of the thigh carries the rear's underside down into the leg (angle 0 is its
        // back).
        if let Some((depth, down)) = rear_at(look, leg[0].center[1] / s, s) {
            let depth = depth * 0.5 * (1.0 + (PI * down).cos());
            leg[0].push = Some(Rc::new(move |angle: f64| {
                if angle.abs() < 1.4 {
                    depth * 0.5 * (1.0 + ((PI * angle) / 1.4).cos())
                } else {
                    0.0
                }
            }));
        }
        let leg_color: ColorFn = {
            let (secondary, boots) = (c.secondary.clone(), boots.clone());
            Rc::new(move |band, _| {
                if band < 5 || hocked {
                    secondary.clone()
                } else {
                    boots.clone()
                }
            })
        };
        parts.set(
            &format!("leg_{side}"),
            Part::new(leg, 8, leg_color, TubeOpts::default()),
        );
        // Foot, heel to toe, its rings standing upright.
        let [fx, _, fz] = at(&foot);
        let fwd = [0.0, 0.0, 1.0];
        // Big feet are longer, and a little wider.
        let (long, wide) = (1.0 + 1.2 * (look.feet - 0.5), 1.0 + 0.9 * (look.feet - 0.5));
        let ball = n("ball_l");
        let foot_rings = vec![
            Ring::new(
                [fx, 0.16 * s, fz - 0.14 * s * long],
                fwd,
                0.12 * s * wide,
                0.13 * s,
                bone(&foot),
            ),
            Ring::new(
                [fx, 0.17 * s, fz + 0.12 * s * long],
                fwd,
                0.14 * s * wide,
                0.15 * s,
                bone(&foot),
            ),
            Ring::new(
                [fx, 0.1 * s, fz + 0.48 * s * long],
                fwd,
                0.14 * s * wide,
                0.09 * s,
                two(&foot, 0.5, &ball, 0.5),
            ),
            Ring::new(
                [fx, 0.07 * s, fz + 0.7 * s * long],
                fwd,
                0.1 * s * wide,
                0.06 * s,
                bone(&ball),
            ),
        ];
        let boots_color: ColorFn = {
            let boots = boots.clone();
            Rc::new(move |_, _| boots.clone())
        };
        parts.set(
            &format!("foot_{side}"),
            Part::new(foot_rings, 8, boots_color, TubeOpts::default()),
        );
        if hocked {
            // A long pastern from the hock down to a hoof.
            let x = if side == "l" { 1.0 } else { -1.0 };
            let hoof = mul([x * HOOF_END[0], HOOF_END[1], HOOF_END[2]], s);
            let (hock, ball_at) = (at(&foot), at(&ball));
            let points = [hock, add(hock, mul(sub(ball_at, hock), 0.5)), ball_at, hoof];
            let radii = [0.12, 0.085, 0.1, 0.12].map(|r| r * limb);
            let hoof_color = c.horn.shade(0.45);
            let secondary = c.secondary.clone();
            let (foot, ball) = (foot.clone(), ball.clone());
            let rings = path_rings(
                &points,
                &radii,
                &|i| bone(if i < 2 { &foot } else { &ball }),
                None,
            );
            let color: ColorFn = Rc::new(move |band, _| {
                if band >= 2 {
                    hoof_color.clone()
                } else {
                    secondary.clone()
                }
            });
            parts.set(
                &format!("foot_{side}"),
                Part::new(rings, 8, color, TubeOpts::default()),
            );
        }
    }

    // How far forward the trunk's front reaches at a point's x and height, where it's in front of
    // the trunk: between the rings above and below it, bust and all. Armor over the chest or
    // shoulders stands this far proud of the trunk.
    let armored = if look.armor_in("chest").is_some() || look.armor_in("shoulders").is_some() {
        0.065 * s
    } else {
        0.0
    };
    let chest_front = {
        let rings = trunk_rings.clone();
        move |x: f64, y: f64| -> Option<f64> {
            let above = rings.iter().position(|r| r.center[1] >= y)?;
            if above < 1 {
                return None;
            }
            let (lower, upper) = (&rings[above - 1], &rings[above]);
            let t = (y - lower.center[1]) / (upper.center[1] - lower.center[1]);
            let mix = |a: f64, b: f64| a + (b - a) * t;
            // The trunk's width here, between the rings: past it, as beside the neck, there's no
            // front.
            let rx = mix(lower.rx, upper.rx);
            if x.abs() >= rx {
                return None;
            }
            let angle = (x / rx).asin();
            let reach = |ring: &Ring| ring.center[2] + angle.cos() * (ring.rz + ring.push_at(angle));
            Some(mix(reach(lower), reach(upper)) + armored)
        }
    };
    out.wear = rot.clone();
    let head_part = head(&mut out, look, at("head"), s, &c, &chest_front);
    parts.set("head", head_part);
    build_extras(&mut out, look, &frame, s, &c, trunk);
    // How far the trunk reaches from its middle at a height and angle round it, or 0 off its ends.
    let trunk_reach: Rc<dyn Fn(f64, f64) -> f64> = {
        let rings = trunk_rings.clone();
        Rc::new(move |y, angle| {
            let Some(above) = rings.iter().position(|r| r.center[1] >= y) else {
                return 0.0;
            };
            if above < 1 {
                return 0.0;
            }
            let reach = |ring: &Ring| ring.rz + ring.push_at(angle);
            let (lower, upper) = (&rings[above - 1], &rings[above]);
            let t = (y - lower.center[1]) / (upper.center[1] - lower.center[1]);
            reach(lower) + (reach(upper) - reach(lower)) * t
        })
    };
    let ctx = super::armor::Ctx {
        s,
        trunk,
        limb,
        shoulders,
        hips,
        frame: frame.clone(),
        trunk_reach,
    };
    dress_armor(&mut out, &mut parts, look, &ctx);
    if !legged {
        for name in ["leg_l", "leg_r", "foot_l", "foot_r"] {
            parts.remove(name);
        }
    }
    out.wear = None;
    if look.flesh == "stitched" {
        out.label("stitches");
        stitches(&mut out, &trunk_rings, &parts, s);
        out.label("body");
    }
    out.wear = rot;
    for (name, part) in &parts.0 {
        let color = part.color.clone();
        out.label(name);
        out.tube(
            &part.rings,
            part.sides,
            &move |band, angle| color(band, angle),
            &part.opts,
        );
    }
    out.wear = None;
    let mut positions: Vec<f32> = out.positions.iter().map(|&v| v as f32).collect();
    let skin_weight: Vec<f32> = out.skin_weight.iter().map(|&v| v as f32).collect();
    let bones = proportion(&bones, &mut positions, &out.skin_index, &skin_weight, look);
    let scale = bones
        .iter()
        .find(|b| b.name == "pelvis")
        .map_or(1.0, |b| b.at[1] / 3.15);
    BodyMesh {
        bones,
        positions,
        colors: out.colors.iter().map(|&v| v as f32).collect(),
        skin_index: out.skin_index,
        skin_weight,
        mail: out.marks.iter().map(|&v| v as f32).collect(),
        patterns: Vec::new(),
        pattern_at: Vec::new(),
        scale,
        glow: false,
        glows: Vec::new(),
        flows: Vec::new(),
        tinted: out.tinted,
        parts: out.parts,
        part_names: out.part_names,
        paints: out.paints,
        paint_list: out.paint_list,
        paint_notes: Vec::new(),
        wears: out.wears,
        wear_list: out.wear_list,
        frame_painting: None,
    }
}

/// Long or short arms and legs, and a large or small head: each bone's joint moves with its
/// parent's, and what each bone carries moves and stretches with it, the arms and legs along
/// their length, the hands and head every way. Then the whole is scaled back to the look's
/// height. Changes `positions` in place, and gives the bones' new places.
fn proportion(
    bones: &[Bone],
    positions: &mut [f32],
    skin_index: &[u16],
    skin_weight: &[f32],
    look: &Look,
) -> Vec<Bone> {
    let (arms, legs, head) = (
        0.7 + 0.6 * look.arms,
        0.7 + 0.6 * look.legs,
        0.6 + 0.8 * look.head,
    );
    if arms == 1.0 && legs == 1.0 && head == 1.0 {
        return bones.to_vec();
    }
    let by_name: HashMap<&str, &Bone> = bones.iter().map(|b| (b.name.as_str(), b)).collect();
    let at = |name: &str| by_name[name].at;
    let child = |part: &str| match part {
        "upperarm" => Some("lowerarm"),
        "lowerarm" => Some("hand"),
        "upperarm2" => Some("lowerarm2"),
        "lowerarm2" => Some("hand2"),
        "thigh" => Some("calf"),
        "calf" => Some("foot"),
        _ => None,
    };
    // Each bone's stretch: how much, and along what, or every way where there's no direction.
    let stretch_of = |name: &str| -> (f64, Option<V3>) {
        let mut split = name.split('_');
        let part = split.next().unwrap_or("");
        let side = split.next().unwrap_or("undefined");
        if let Some(c) = child(part) {
            let k = if part.ends_with("arm") { arms } else { legs };
            return (k, Some(norm(sub(at(&format!("{c}_{side}")), at(name)))));
        }
        if part == "hand" || part == "hand2" {
            return (arms, None);
        }
        if name == "head" {
            return (head, None);
        }
        (1.0, None)
    };
    let stretches: HashMap<&str, (f64, Option<V3>)> = bones
        .iter()
        .map(|b| (b.name.as_str(), stretch_of(&b.name)))
        .collect();
    let stretch = |name: &str, v: V3| -> V3 {
        let (k, dir) = stretches[name];
        if k == 1.0 {
            return v;
        }
        match dir {
            Some(dir) => add(v, mul(dir, dot(v, dir) * (k - 1.0))),
            None => mul(v, k),
        }
    };
    // Shorter legs lower everything above them, so the feet stay on the ground.
    let drop = (at("thigh_l")[1] - at("foot_l")[1]) * (1.0 - legs);
    let mut moved: HashMap<&str, V3> = HashMap::new();
    for b in bones {
        let p = b.at;
        let place = match &b.parent {
            None => p,
            Some(_) if b.name == "pelvis" => add(p, [0.0, -drop, 0.0]),
            Some(parent) => add(moved[parent.as_str()], stretch(parent, sub(p, at(parent)))),
        };
        moved.insert(&b.name, place);
    }
    let place = |name: &str, v: V3| add(moved[name], stretch(name, sub(v, at(name))));
    for i in 0..positions.len() / 3 {
        let v = [
            positions[i * 3] as f64,
            positions[i * 3 + 1] as f64,
            positions[i * 3 + 2] as f64,
        ];
        let mut out = [0.0; 3];
        for n in 0..4 {
            let w = skin_weight[i * 4 + n] as f64;
            if w != 0.0 {
                out = add(out, mul(place(&bones[skin_index[i * 4 + n] as usize].name, v), w));
            }
        }
        for k in 0..3 {
            positions[i * 3 + k] = out[k] as f32;
        }
    }
    // Back to the look's height, to the top of the head.
    let top = place("head", [at("head")[0], look.height, at("head")[2]])[1];
    let f = look.height / top;
    for v in positions.iter_mut() {
        *v = (*v as f64 * f) as f32;
    }
    bones
        .iter()
        .map(|b| Bone {
            at: mul(moved[b.name.as_str()], f),
            ..b.clone()
        })
        .collect()
}

/// How far the bust pushes a trunk ring out at each angle round it (0 the front), as the shirt
/// over it lies: a rounded swell either side of the middle that eases into the chest at its
/// edges, fullest a little below its middle. A larger bust hangs lower and heavier, its upper
/// slope longer and flatter and its underside rounder. Toward the middle the shirt clings a
/// little to a small bust, and stretches flatter across a larger one. Below, the shirt hangs from
/// the fullest point a little way before it meets the stomach.
fn bust_push(look: &Look, ring: &Ring, s: f64) -> Option<Rc<dyn Fn(f64) -> f64>> {
    if look.bust == 0.0 || look.bust.is_nan() {
        return None;
    }
    let size = look.bust;
    let droop = size.powf(1.5);
    let middle = bust::Y - bust::DROP * droop;
    let depth = size * bust::DEPTH * s;
    let tight = bust::TIGHT * size;
    let rz = ring.rz;
    // The push at height y and angle, before the shirt hangs.
    let lying = move |y: f64, angle: f64| -> f64 {
        let down = if y > middle {
            (y - middle) / (bust::ABOVE + bust::LONGER * droop)
        } else {
            (y - middle) / bust::BELOW
        };
        let swell = |off: f64| {
            let across = off / if off < 0.0 { bust::INNER } else { bust::OUTER };
            let r = across * across + down * down;
            if r >= 1.0 {
                return 0.0;
            }
            let bell = 0.5 * (1.0 + (PI * r.sqrt()).cos());
            depth
                * if y > middle {
                    bell
                } else {
                    bell.powf(1.0 - 0.5 * droop)
                }
        };
        let off = angle.abs() - bust::ANGLE;
        let push = swell(off);
        if off >= 0.0 {
            return push;
        }
        // Laid flat across the front from the fullest point at this height.
        let flat = (bust::ANGLE.cos() * (rz + swell(0.0))) / angle.cos() - rz;
        js_max(&[push, push + (flat - push) * tight])
    };
    let y = ring.center[1] / s;
    // How much of the fullest point's push the shirt keeps this far below it, easing to none.
    let below = (middle - y) / (bust::BELOW + bust::HANG * size);
    let hang = if y < middle && below < 1.0 {
        0.5 * (1.0 + (PI * below).cos()) * size
    } else {
        0.0
    };
    Some(Rc::new(move |angle| {
        js_max(&[lying(y, angle), lying(middle, angle) * hang])
    }))
}

/// How far the rear stands out at its fullest at a height (in feet for a 6ft body), and how far
/// that height is above or below its middle, from -1 to 1, or None outside it.
fn rear_at(look: &Look, y: f64, s: f64) -> Option<(f64, f64)> {
    if look.rear == 0.0 || look.rear.is_nan() {
        return None;
    }
    let down = (y - rear::Y) / if y > rear::Y { rear::ABOVE } else { rear::BELOW };
    if down.abs() >= 1.0 {
        return None;
    }
    Some((look.rear * rear::DEPTH * s, down))
}

/// How far the rear pushes a trunk ring out at each angle round it (0 the front): a rounded swell
/// either side of the middle of the back, or None for none.
fn rear_push(look: &Look, ring: &Ring, s: f64) -> Option<Rc<dyn Fn(f64) -> f64>> {
    let (depth, down) = rear_at(look, ring.center[1] / s, s)?;
    Some(Rc::new(move |angle: f64| {
        let off = PI - angle.abs() - rear::ANGLE;
        let across = off / if off < 0.0 { rear::INNER } else { rear::OUTER };
        let r = across * across + down * down;
        if r < 1.0 {
            depth * 0.5 * (1.0 + (PI * r.sqrt()).cos())
        } else {
            0.0
        }
    }))
}

/// How a hand grips: the grip runs through the fist tipped by `slope` (how far down the hand it
/// goes for each foot forward).
#[derive(Debug, Clone, Copy)]
pub(super) struct Grip {
    pub slope: f64,
}

/// How a hand grips, or None when it hangs open. The hand holding a weapon or off-hand item makes
/// a fist round its grip. The left hand makes a level fist for a shield's strap or a two-handed
/// weapon's haft, which it only reaches in some clips. Put away, both hands hang open.
fn gripping(look: &Look, side: &str) -> Option<Grip> {
    if look.sheathed {
        return None;
    }
    for (kind, offhand) in [(&look.weapon, false), (&look.offhand, true)] {
        let Some(held) = held_by(kind, offhand) else {
            continue;
        };
        if held.bone != format!("hand_{side}") {
            continue;
        }
        let [_, y, z] = held.toward;
        return Some(Grip {
            slope: (-y / z).clamp(-0.75, 0.75),
        });
    }
    if side == "l" && (look.offhand != "none" || held(&look.weapon).is_some_and(|h| h.two_handed)) {
        return Some(Grip { slope: 0.0 });
    }
    None
}

/// Fingers' places across the hand and sizes, in feet for a 6ft body: u down the hand from the
/// wrist, v toward the palm, w forward toward the thumb.
const FINGERS: [(f64, f64, f64); 4] = [
    (0.07, 0.25, 0.027),
    (0.024, 0.27, 0.028),
    (-0.022, 0.25, 0.026),
    (-0.066, 0.2, 0.023),
];
const KNUCKLES: f64 = 0.3;
const PHALANGES: [f64; 3] = [0.45, 0.32, 0.23];
const OPEN_CURL: [f64; 3] = [0.3, 0.45, 0.25];
const OPEN_THUMB: [V3; 3] = [[0.1, 0.03, 0.075], [0.18, 0.06, 0.12], [0.27, 0.08, 0.13]];
/// The grip's middle, and how far round it the fingers wrap: the grip's radius and a finger's.
const GRIP_U: f64 = 0.3;
const GRIP_W: f64 = 0.02;
const GRIP_WRAP: f64 = 0.085;

/// Fingers and a thumb from the palm (in the arm's last rings), each a part of its own, hand_l_0
/// to hand_l_4, so gloves can cover them. Open, each finger bends a little toward the palm at its
/// three joints. In a fist each wraps round the grip, from the back of the hand under it and up
/// the palm side, the thumb closing over them. Pincers are a claw of two blades instead.
#[allow(clippy::too_many_arguments)]
fn hand(
    parts: &mut Parts,
    side: &str,
    wrist: V3,
    end: V3,
    s: f64,
    grip: Option<Grip>,
    c: &Colors,
    kind: &str,
    bone_name: &str,
) {
    let down = norm(sub(end, wrist));
    // The palm faces the body, and the thumb is forward.
    let left = side == "l";
    let toward = norm(sub(
        [if left { -1.0 } else { 1.0 }, 0.0, 0.0],
        mul(down, if left { -down[0] } else { down[0] }),
    ));
    let ahead = if left {
        cross(toward, down)
    } else {
        cross(down, toward)
    };
    let p = |u: f64, v: f64, w: f64| {
        add(
            wrist,
            add(mul(down, u * s), add(mul(toward, v * s), mul(ahead, w * s))),
        )
    };
    let skin = c.skin.clone();
    let part = |points: &[V3], radii: &[f64]| {
        let skin = skin.clone();
        Part::new(
            path_rings(points, radii, &|_| bone(bone_name), None),
            5,
            Rc::new(move |_, _| skin.clone()),
            TubeOpts::default(),
        )
    };
    if kind == "pincers" {
        // A claw of two blades, the upper heavier, open a little, a thumb's place lost.
        let shell = c.skin.shade(0.9);
        for (k, (v, length, r)) in [(0, (0.14, 0.95, 0.17)), (1, (-0.12, 0.7, 0.11))] {
            let points = [
                p(0.2, 0.0, 0.02),
                p(0.38, v * 0.6, 0.04),
                p(0.2 + length, v, 0.06),
            ];
            let radii = [r, r * 0.8, r * 0.1].map(|q| q * s);
            let shell = shell.clone();
            parts.set(
                &format!("{bone_name}_{k}"),
                Part::new(
                    path_rings(&points, &radii, &|_| bone(bone_name), None),
                    6,
                    Rc::new(move |_, _| shell.clone()),
                    TubeOpts::default(),
                ),
            );
        }
        return;
    }
    // Where the grip runs through a finger's plane: lower for fingers further along it.
    let middle = |w: f64| GRIP_U + grip.map_or(0.0, |g| g.slope) * (w - GRIP_W);
    for (i, (w, length, r)) in FINGERS.iter().copied().enumerate() {
        let mut points = Vec::new();
        if let Some(g) = grip {
            // Round the grip from behind it, each joint `share` of the finger further on. A tipped
            // grip cuts the finger's plane long, so the way round is longer down the hand.
            let (mu, stretch) = (middle(w), hypot(&[1.0, g.slope]));
            let at = |angle: f64| {
                p(
                    mu + angle.sin() * GRIP_WRAP * stretch,
                    -angle.cos() * GRIP_WRAP,
                    w,
                )
            };
            let mut angle = -0.75;
            points.push(p(mu - 0.11, -0.01, w));
            points.push(at(angle));
            for share in PHALANGES {
                angle += (share * length) / GRIP_WRAP;
                points.push(at(angle));
            }
        } else {
            let (mut u, mut v, mut turn) = (KNUCKLES, 0.0, 0.0);
            points.push(p(u - 0.03, 0.0, w));
            points.push(p(u, 0.0, w));
            for (joint, share) in PHALANGES.iter().enumerate() {
                turn += OPEN_CURL[joint];
                u += turn.cos() * share * length;
                v += turn.sin() * share * length;
                points.push(p(u, v, w));
            }
        }
        let radii = [r, r, r * 0.95, r * 0.85, r * 0.75].map(|x| x * s);
        parts.set(&format!("{bone_name}_{i}"), part(&points, &radii));
    }
    // The thumb closes over the grip on the palm side, across the first two fingers.
    let thumb = if grip.is_some() {
        [
            [0.1, 0.03, 0.075],
            [0.19, 0.09, 0.1],
            [middle(0.05) - 0.01, GRIP_WRAP + 0.025, 0.04],
        ]
    } else {
        OPEN_THUMB
    };
    let points = thumb.map(|[u, v, w]| p(u, v, w));
    parts.set(
        &format!("{bone_name}_4"),
        part(&points, &[0.032, 0.028, 0.022].map(|x| x * s)),
    );
}
