//! A person's body: about four heads tall, lofted tubes and eggs on the person skeleton with its
//! bones moved to the body's proportions, so the people clips play on it as they are. Its body
//! type gives a man's shape, a woman's, or one halfway between with no chest swell, and the look's
//! sliders move it from there. A woman's chest is one smooth swell of padding or plate over it,
//! pushed out of the torso itself; her waist, hips, shoulders and arms carry the rest.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use super::body::{BodyMesh, Bone};
use super::look::{Look, armor_colors};
use super::math::{hash_at, hex};
use super::mesh::{Paint, Wear, dent, worn};

pub mod beast;
pub mod cult;
mod extras;
pub mod goblin;
pub mod ogre;
pub mod orc;
pub mod scaled;
mod taur;
pub mod troll;
pub mod undead;

/// A body's proportions, in feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// The head's height.
    pub head: f32,
    /// How high the ankles are.
    pub ankle: f32,
    pub thigh: f32,
    pub shin: f32,
    /// How far out from the middle each hip joint is.
    pub hip_width: f32,
    /// From the pelvis to the lower spine, and from there to the chest.
    pub spine: f32,
    pub chest: f32,
    /// How far out from the middle each shoulder joint is.
    pub shoulder_width: f32,
    pub upper_arm: f32,
    pub forearm: f32,
    pub hand: f32,
    pub foot: f32,
    /// Limb radii: upper arm, forearm, thigh, shin.
    pub limbs: [f32; 4],
    /// The torso's half-widths and half-depths: at the hips, the waist and the chest.
    pub torso: [[f32; 2]; 3],
    /// How tall, to the crown.
    pub crown: f32,
    /// How far the torso hangs below the pelvis.
    pub low: f32,
    /// How far the chest swells, 0 for none.
    pub swell: f32,
    /// How far the arms hang in toward the body, degrees.
    pub arms_in: f32,
}

/// A man's shape.
pub const MAN: Shape = Shape {
    head: 1.5,
    ankle: 0.3,
    thigh: 1.42,
    shin: 1.28,
    hip_width: 0.3,
    spine: 0.3,
    chest: 0.45,
    shoulder_width: 0.72,
    upper_arm: 0.95,
    forearm: 0.84,
    hand: 0.42,
    foot: 0.9,
    limbs: [0.22, 0.2, 0.3, 0.23],
    torso: [[0.52, 0.36], [0.48, 0.34], [0.62, 0.4]],
    crown: 6.0,
    low: 0.22,
    swell: 0.0,
    arms_in: 0.0,
};

/// A woman's shape.
pub const WOMAN: Shape = Shape {
    head: 1.4,
    ankle: 0.28,
    thigh: 1.34,
    shin: 1.2,
    hip_width: 0.32,
    spine: 0.28,
    chest: 0.4,
    shoulder_width: 0.54,
    upper_arm: 0.86,
    forearm: 0.76,
    hand: 0.34,
    foot: 0.74,
    limbs: [0.17, 0.15, 0.27, 0.19],
    torso: [[0.6, 0.38], [0.36, 0.27], [0.48, 0.33]],
    crown: 5.6,
    low: 0.22,
    swell: 0.35,
    arms_in: 5.0,
};

impl Shape {
    /// Every measure `share` of the way from this shape's to `other`'s.
    pub fn mix(&self, other: &Shape, share: f32) -> Shape {
        let m = |a: f32, b: f32| a + (b - a) * share;
        let m2 = |a: [f32; 2], b: [f32; 2]| [m(a[0], b[0]), m(a[1], b[1])];
        Shape {
            head: m(self.head, other.head),
            ankle: m(self.ankle, other.ankle),
            thigh: m(self.thigh, other.thigh),
            shin: m(self.shin, other.shin),
            hip_width: m(self.hip_width, other.hip_width),
            spine: m(self.spine, other.spine),
            chest: m(self.chest, other.chest),
            shoulder_width: m(self.shoulder_width, other.shoulder_width),
            upper_arm: m(self.upper_arm, other.upper_arm),
            forearm: m(self.forearm, other.forearm),
            hand: m(self.hand, other.hand),
            foot: m(self.foot, other.foot),
            limbs: [0, 1, 2, 3].map(|i| m(self.limbs[i], other.limbs[i])),
            torso: [0, 1, 2].map(|i| m2(self.torso[i], other.torso[i])),
            crown: m(self.crown, other.crown),
            low: m(self.low, other.low),
            swell: m(self.swell, other.swell),
            arms_in: m(self.arms_in, other.arms_in),
        }
    }

    /// Every length `k` times as long.
    fn scaled(mut self, k: f32) -> Shape {
        for f in [
            &mut self.head,
            &mut self.ankle,
            &mut self.thigh,
            &mut self.shin,
            &mut self.hip_width,
            &mut self.spine,
            &mut self.chest,
            &mut self.shoulder_width,
            &mut self.upper_arm,
            &mut self.forearm,
            &mut self.hand,
            &mut self.foot,
            &mut self.crown,
            &mut self.low,
            &mut self.swell,
        ] {
            *f *= k;
        }
        self.limbs = self.limbs.map(|r| r * k);
        self.torso = self.torso.map(|t| t.map(|r| r * k));
        self
    }
}

/// How much a slider at `v`, 0 to 1, scales a measure: `low` times at 0, unchanged at 0.5 and
/// `high` times at 1.
fn slide(v: f64, low: f32, high: f32) -> f32 {
    let v = v.clamp(0.0, 1.0) as f32;
    if v < 0.5 {
        1.0 - (1.0 - low) * (0.5 - v) * 2.0
    } else {
        1.0 + (high - 1.0) * (v - 0.5) * 2.0
    }
}

/// How much smaller a head the head slider gives at its low end, and how much bigger at its high.
const HEAD_SIZES: (f32, f32) = (0.88, 1.12);
/// How much bigger a young head is than a grown one.
const YOUNG_HEAD: f32 = 2.0;
/// How much smaller a creature's head is than a person's of the same look.
const CREATURE_HEAD: f32 = 0.84;

/// Where a look's head slider would have to be to give its head's size on a person's model, past
/// its ends where it's a creature's, whose head is smaller, or a young one's.
pub fn head_slider(look: &Look) -> f64 {
    let v = look.head.clamp(0.0, 1.0);
    let creature = if is_person(look) { 1.0 } else { CREATURE_HEAD };
    let size = slide(v, HEAD_SIZES.0, HEAD_SIZES.1) * creature;
    // The slider moves a head by a share of a plain head's size, so a young one, bigger, needs
    // pulling as much further.
    let grown = if look.young { YOUNG_HEAD } else { 1.0 };
    let d = (size - 1.0) * grown;
    if d < 0.0 {
        f64::from(0.5 + d / (1.0 - HEAD_SIZES.0) * 0.5)
    } else {
        f64::from(0.5 + d / (HEAD_SIZES.1 - 1.0) * 0.5)
    }
}

/// The body type a look's built on: its own, but a creature with a bust, from before body types,
/// is a woman.
pub fn body_type_of(look: &Look) -> &str {
    if !is_person(look) && look.bust > 0.0 {
        "female"
    } else {
        &look.body_type
    }
}

/// How a look's eyes are drawn: its own style, or where it leaves them plain on a creature, a
/// glare, so a creature doesn't read cute.
pub fn eye_style_of(look: &Look) -> &str {
    match look.eye_style.as_str() {
        "ring" | "" if !is_person(look) => "glare",
        "" => "ring",
        style => style,
    }
}

/// Whether a look is a person's, built here, rather than a creature's.
pub fn is_person(look: &Look) -> bool {
    let body = look.body.strip_prefix("core:").unwrap_or(&look.body);
    body.is_empty() || body == "humanoid"
}

/// A look with its body's coloration put into its colors: each of the coloration's colors on
/// the slot its pattern paints with it, then the look's own paints over them.
pub fn colored(look: &Look, bodies: &super::bodies::Bodies) -> Look {
    let mut out = look.clone();
    let name = look.body.strip_prefix("core:").unwrap_or(&look.body);
    let mut put = |slot: &str, hex: &str| match out.colors.iter_mut().find(|(k, _)| k == slot) {
        Some((_, v)) => *v = hex.to_string(),
        None => out.colors.push((slot.to_string(), hex.to_string())),
    };
    if let Some(body) = bodies.get(name) {
        let picked = body
            .colorations
            .iter()
            .find(|c| c["name"].as_str() == look.coloration.as_deref())
            .or(body.colorations.first());
        if let Some(picked) = picked {
            let pattern = picked["pattern"].as_str().and_then(|p| body.patterns.get(p));
            for slot in ["skin", "hair", "eyes", "horn", "leaf"] {
                // The color a pattern paints a slot's area with, by name, or the slot's own name.
                let by = pattern
                    .and_then(|p| p["areas"].get(slot))
                    .map_or(slot, |a| a.as_str().or(a["color"].as_str()).unwrap_or(slot));
                if let Some(hex) = picked["colors"][by].as_str() {
                    put(slot, hex);
                }
            }
        }
    }
    for (slot, hex) in &look.paints {
        put(slot, hex);
    }
    out
}

/// A look's shape: its body type's, moved by its sliders, then grown to its height.
pub fn shape_of(look: &Look) -> Shape {
    let mut s = match body_type_of(look) {
        "female" => WOMAN,
        "andro" => Shape {
            swell: 0.0,
            ..MAN.mix(&WOMAN, 0.5)
        },
        _ => MAN,
    };
    let build = slide(look.build, 0.78, 1.25);
    let limbs = slide(look.limbs, 0.85, 1.15);
    s.limbs = s.limbs.map(|r| r * build * limbs);
    s.torso = s.torso.map(|t| t.map(|r| r * build));
    s.hand *= slide(look.build, 0.9, 1.12);
    let shoulders = slide(look.shoulders, 0.82, 1.18);
    s.shoulder_width *= shoulders;
    s.torso[2][0] *= shoulders;
    s.torso[1] = s.torso[1].map(|r| r * slide(look.waist, 0.8, 1.25));
    let hips = slide(look.hips, 0.85, 1.18);
    s.hip_width *= hips;
    s.torso[0][0] *= hips;
    let legs = slide(look.legs, 0.86, 1.14);
    s.thigh *= legs;
    s.shin *= legs;
    let arms = slide(look.arms, 0.9, 1.1);
    s.upper_arm *= arms;
    s.forearm *= arms;
    s.head *= slide(look.head, HEAD_SIZES.0, HEAD_SIZES.1);
    // A creature's head is smaller, so it doesn't read cute.
    if !is_person(look) {
        s.head *= CREATURE_HEAD;
    }
    s.foot *= slide(look.feet, 0.85, 1.15);
    // A troll's great hands, and a young one's big head on a round, short body.
    if look.hands == "great" {
        s.hand *= 1.7;
    }
    if look.young {
        s.head *= YOUNG_HEAD;
        s.thigh *= 0.6;
        s.shin *= 0.6;
        s.upper_arm *= 0.8;
        s.forearm *= 0.8;
        s.spine *= 0.8;
        s.chest *= 0.85;
        s.torso = s.torso.map(|t| t.map(|r| r * 1.12));
        s.torso[1] = s.torso[1].map(|r| r * 1.15);
    }
    // An orc's arms hang long and thick, its hands near its knees, as far as it's muscled.
    let m = look.muscle.clamp(0.0, 1.0) as f32;
    let by = |k: f32| 1.0 + (k - 1.0) * m;
    s.upper_arm *= by(1.2);
    s.forearm *= by(1.3);
    s.hand *= by(1.2);
    s.limbs[0] *= by(1.45);
    s.limbs[1] *= by(1.5);
    // And its torso is bulked out, broadest at the chest.
    s.torso[2] = s.torso[2].map(|r| r * by(1.25));
    s.torso[1] = s.torso[1].map(|r| r * by(1.15));
    s.torso[0][1] *= by(1.1);
    // An ogre's fat: thick everywhere, widest at the waist and hips.
    let f = look.fat.clamp(0.0, 1.0) as f32;
    let by = |k: f32| 1.0 + (k - 1.0) * f;
    s.limbs = [
        s.limbs[0] * by(1.35),
        s.limbs[1] * by(1.3),
        s.limbs[2] * by(1.4),
        s.limbs[3] * by(1.3),
    ];
    s.torso[0] = s.torso[0].map(|r| r * by(1.3));
    s.torso[1] = s.torso[1].map(|r| r * by(1.5));
    // Shoulders out wide, and the arms hang clear of the gut.
    s.shoulder_width *= by(1.3);
    s.arms_in -= 14.0 * f;
    s.torso[2] = s.torso[2].map(|r| r * by(1.15));
    s.hand *= by(1.15);
    let crown = s.crown;
    s.scaled(look.height as f32 / crown)
}

/// The way an upper arm and a forearm hang at rest, the left one, before they turn in.
const UPPER_ARM: Vec3 = Vec3::new(0.12, -1.04, -0.02);
const FOREARM: Vec3 = Vec3::new(0.08, -0.92, 0.05);

/// Where each of a shape's joints rests, for the left side, mirrored for the right: the person
/// skeleton's bones, with their parents.
struct Joints {
    pelvis: Vec3,
    spine_01: Vec3,
    spine_02: Vec3,
    spine_03: Vec3,
    neck: Vec3,
    head: Vec3,
    clavicle: Vec3,
    shoulder: Vec3,
    elbow: Vec3,
    wrist: Vec3,
    hip: Vec3,
    knee: Vec3,
    ankle: Vec3,
    ball: Vec3,
    /// The forearm's way down at rest.
    fore: Vec3,
}

impl Joints {
    fn of(s: &Shape) -> Joints {
        let up = Vec3::Y;
        let ankle_y = s.ankle;
        let knee_y = ankle_y + s.shin;
        let hip_y = knee_y + s.thigh;
        // The hip joints sit a little above the pelvis's pivot, and the shoulders above the chest,
        // each in proportion to how far out they are.
        let pelvis = up * (hip_y - 0.665 * s.hip_width);
        let spine_01 = pelvis + up * s.spine;
        let spine_03 = spine_01 + up * s.chest;
        let spine_02 = (spine_01 + spine_03) / 2.0;
        let head = up * (s.crown - s.head * 1.03);
        let neck = head - up * ((head.y - spine_03.y) * 0.5).min(0.25);
        let shoulder = Vec3::new(s.shoulder_width, spine_03.y + 0.6325 * s.shoulder_width, 0.0);
        let clavicle = Vec3::new(0.12, shoulder.y - 0.02, 0.03);
        let inward = Quat::from_rotation_z(-s.arms_in.to_radians());
        let (upper, fore) = (inward * UPPER_ARM.normalize(), inward * FOREARM.normalize());
        let elbow = shoulder + upper * s.upper_arm;
        let wrist = elbow + fore * s.forearm;
        let hip = Vec3::new(s.hip_width, hip_y, 0.0);
        let knee = Vec3::new(s.hip_width, knee_y, 0.03);
        let ankle = Vec3::new(s.hip_width, ankle_y, 0.0);
        let ball = Vec3::new(s.hip_width, 0.08, s.foot * 0.35);
        Joints {
            pelvis,
            spine_01,
            spine_02,
            spine_03,
            neck,
            head,
            clavicle,
            shoulder,
            elbow,
            wrist,
            hip,
            knee,
            ankle,
            ball,
            fore,
        }
    }
}

/// The bones, parents first: the trunk, then each arm and each leg, left before right.
const BONES: [(&str, Option<&str>); 23] = [
    ("root", None),
    ("pelvis", Some("root")),
    ("spine_01", Some("pelvis")),
    ("spine_02", Some("spine_01")),
    ("spine_03", Some("spine_02")),
    ("neck_01", Some("spine_03")),
    ("head", Some("neck_01")),
    ("clavicle_l", Some("spine_03")),
    ("upperarm_l", Some("clavicle_l")),
    ("lowerarm_l", Some("upperarm_l")),
    ("hand_l", Some("lowerarm_l")),
    ("clavicle_r", Some("spine_03")),
    ("upperarm_r", Some("clavicle_r")),
    ("lowerarm_r", Some("upperarm_r")),
    ("hand_r", Some("lowerarm_r")),
    ("thigh_l", Some("pelvis")),
    ("calf_l", Some("thigh_l")),
    ("foot_l", Some("calf_l")),
    ("ball_l", Some("foot_l")),
    ("thigh_r", Some("pelvis")),
    ("calf_r", Some("thigh_r")),
    ("foot_r", Some("calf_r")),
    ("ball_r", Some("foot_r")),
];

/// The skeleton of a shape, each bone at its bind position, parents first.
pub fn skeleton_of(s: &Shape) -> Vec<Bone> {
    let j = Joints::of(s);
    let mirror = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
    BONES
        .iter()
        .map(|(name, parent)| {
            let left = match name.trim_end_matches("_l").trim_end_matches("_r") {
                "root" => Vec3::ZERO,
                "pelvis" => j.pelvis,
                "spine_01" => j.spine_01,
                "spine_02" => j.spine_02,
                "spine_03" => j.spine_03,
                "neck_01" => j.neck,
                "head" => j.head,
                "clavicle" => j.clavicle,
                "upperarm" => j.shoulder,
                "lowerarm" => j.elbow,
                "hand" => j.wrist,
                "thigh" => j.hip,
                "calf" => j.knee,
                "foot" => j.ankle,
                _ => j.ball,
            };
            let at = if name.ends_with("_r") { mirror(left) } else { left };
            Bone {
                name: name.to_string(),
                parent: parent.map(str::to_string),
                at: at.to_array().map(f64::from),
            }
        })
        .collect()
}

/// A corner's bones and how much each carries.
pub(super) type Skin = ([u16; 4], [f32; 4]);

fn one(b: u16) -> Skin {
    ([b, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
}

fn two(a: u16, b: u16, wa: f32) -> Skin {
    ([a, b, 0, 0], [wa, 1.0 - wa, 0.0, 0.0])
}

/// How far a tube's ring is pushed out at a fraction along it, in a direction round it.
type Push = Box<dyn Fn(f32, Vec3) -> f32>;
/// Whether a tube is chain mail at a fraction along it.
type MailAt = Box<dyn Fn(f32) -> bool>;
/// The bones a tube's corner follows, at a fraction along it and a direction round it.
type SkinAt = Box<dyn Fn(f32, Vec3) -> Skin>;

/// A mesh being built: each triangle's corners, its color, part and whether it's mail, and each
/// corner's bones.
#[derive(Default)]
struct Build {
    corners: Vec<Vec3>,
    colors: Vec<[f32; 3]>,
    skins: Vec<Skin>,
    parts: Vec<u16>,
    mails: Vec<bool>,
    /// Each corner's region, as its place in REGIONS.
    regions: Vec<u8>,
    /// The region the next faces belong to.
    region: u8,
    /// The part the next faces belong to.
    part: u16,
    /// Whether the next faces are mail.
    mail: bool,
    /// A push for the next tube's rings.
    push: Option<Push>,
    /// Where the next tube is mail.
    mail_at: Option<MailAt>,
    /// The bones each of the next tube's corners follows, in place of its ring's.
    skin_at: Option<SkinAt>,
    /// How each part is worn, by its place in PARTS; a part not listed is fine.
    styles: Vec<Style>,
    /// The skin's color, left as it is whatever the part's wear.
    bare: [f32; 3],
    /// Whether the next faces are left unworn, as a savage piece's bone spikes are.
    plain: bool,
    /// Whether each corner shines by itself.
    glows: Vec<bool>,
    /// Whether the next faces shine by themselves, as a monster's eyes do.
    glowing: bool,
    /// Whether wear is noted for each corner, to be put on as the body is read, rather than put
    /// on here: so a body has the same corners at every slider setting.
    steady: bool,
    /// Each corner's wear, one more than its place in `wear_list`, 0 for none, when steady.
    wears: Vec<u16>,
    wear_list: Vec<Wear>,
    /// Each corner's flow (`BodyMesh::flows`), kept only once a flowing face is made.
    flows: Vec<[f32; 6]>,
    /// The parts it has besides PARTS, such as each trapping's own, in the order they came.
    own_parts: Vec<String>,
}

/// How a piece of armor is worn: fine, tattered (faded, patched, holed, its hems torn) or savage
/// (dented, grimy and spiked with bone).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Style {
    #[default]
    Fine,
    Tattered,
    Savage,
}

/// The color of bone spikes.
const BONE: [f32; 3] = [0.86, 0.82, 0.7];

impl Style {
    /// The wear a style puts on a piece's faces, the part's seed picking where: tattered pieces
    /// faded, patched and holed, savage ones dented and grimy.
    fn wear(self, seed: i64) -> Option<Wear> {
        let (style, jitter, holes) = match self {
            Style::Fine => return None,
            Style::Tattered => ("tattered", 0.005, 0.08),
            Style::Savage => ("savage", 0.015, 0.0),
        };
        Some(Wear {
            style: style.into(),
            seed,
            jitter,
            holes,
            spikes: 0.0,
            only: None,
        })
    }
}

impl Build {
    /// How the next faces are worn. A part of its own is worn as the body is.
    fn style(&self) -> Style {
        if self.plain {
            return Style::Fine;
        }
        let part = if usize::from(self.part) < PARTS.len() {
            self.part
        } else {
            BODY_PART
        };
        self.styles.get(part as usize).copied().unwrap_or_default()
    }

    /// The part named `name`, one of its own besides PARTS: what a trapping puts on is a part of
    /// its own, so a model shows it as an option without changing the parts under it.
    fn own(&mut self, name: &str) -> u16 {
        let at = match self.own_parts.iter().position(|n| n == name) {
            Some(i) => i,
            None => {
                self.own_parts.push(name.to_string());
                self.own_parts.len() - 1
            }
        };
        (PARTS.len() + at) as u16
    }

    fn tri(&mut self, p: [Vec3; 3], c: [f32; 3], b: [Skin; 3]) {
        let (mut p, mut c) = (p, c);
        // Wear as a body read from a file has it put on: holes, faded and grimy faces, and dents,
        // each picked by where the face is.
        let wear = (c != self.bare)
            .then(|| self.style().wear(7919 * i64::from(self.part) + 17))
            .flatten();
        let mut noted = 0;
        if let Some(wear) = wear {
            if self.steady {
                noted = match self.wear_list.iter().position(|w| *w == wear) {
                    Some(i) => i + 1,
                    None => {
                        self.wear_list.push(wear);
                        self.wear_list.len()
                    }
                } as u16;
            } else {
                let at = |v: Vec3| [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
                let corners = p.map(at);
                let mid = [0, 1, 2].map(|k| (corners[0][k] + corners[1][k] + corners[2][k]) / 3.0);
                if wear.holes != 0.0 && hash_at(&mid, wear.seed) < wear.holes {
                    return;
                }
                let rgb = worn(c.map(f64::from), &wear.style, hash_at(&mid, wear.seed + 1));
                c = rgb.map(|v| v as f32);
                p = dent(corners, &wear).map(|q| Vec3::new(q[0] as f32, q[1] as f32, q[2] as f32));
            }
        }
        for k in 0..3 {
            self.corners.push(p[k]);
            self.colors.push(c);
            self.skins.push(b[k]);
            self.parts.push(self.part);
            self.regions.push(self.region);
            self.wears.push(noted);
            self.mails.push(self.mail);
            self.glows.push(self.glowing);
            if !self.flows.is_empty() {
                self.flows.push([0.0; 6]);
            }
        }
    }

    /// A face of a flowing surface, glowing, each corner's flow given.
    fn flow_tri(&mut self, p: [Vec3; 3], b: [Skin; 3], flows: [[f32; 6]; 3]) {
        if self.flows.is_empty() {
            self.flows = vec![[0.0; 6]; self.corners.len()];
        }
        for k in 0..3 {
            self.corners.push(p[k]);
            self.colors.push([0.5; 3]);
            self.skins.push(b[k]);
            self.parts.push(self.part);
            self.regions.push(self.region);
            self.wears.push(0);
            self.mails.push(false);
            self.glows.push(true);
            self.flows.push(flows[k]);
        }
    }

    /// A bone spike from `base` out along `dir`, `len` long and `r` round at its root.
    fn spike(&mut self, base: Vec3, dir: Vec3, len: f32, r: f32, bone: u16) {
        let dir = dir.normalize();
        let side = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        self.plain = true;
        self.tube(
            base - dir * (r * 0.5),
            base + dir * len,
            side,
            6,
            &[0.0, 0.5, 1.0],
            move |f| {
                let w = r * (1.0 - f) + 0.004;
                (w, w)
            },
            |_| BONE,
            move |_| one(bone),
            true,
        );
        self.plain = false;
    }

    /// A face wound the other way round.
    fn flipped(&mut self, p: [Vec3; 3], c: [f32; 3], b: [Skin; 3]) {
        self.tri([p[0], p[2], p[1]], c, [b[0], b[2], b[1]]);
    }

    /// A tube from `a` to `b`, `sides` round, with rings at the fractions `rings` along it, its
    /// radius at each by `radius` (a half-width along `side` and a half-depth across it), each
    /// ring following `bones(f)`.
    #[allow(clippy::too_many_arguments)]
    fn tube(
        &mut self,
        a: Vec3,
        b: Vec3,
        side: Vec3,
        sides: usize,
        rings: &[f32],
        radius: impl Fn(f32) -> (f32, f32),
        color: impl Fn(f32) -> [f32; 3],
        bones: impl Fn(f32) -> Skin,
        caps: bool,
    ) {
        let axis = (b - a).normalize();
        let x = (side - axis * side.dot(axis)).normalize();
        let z = axis.cross(x);
        let push = self.push.take();
        let mail_at = self.mail_at.take();
        let skin_at = self.skin_at.take();
        let was = self.mail;
        let dir = |k: usize| {
            let ang = TAU * k as f32 / sides as f32;
            x * ang.cos() + z * ang.sin()
        };
        let ring = |f: f32| -> Vec<Vec3> {
            let (rx, rz) = radius(f);
            let c = a + (b - a) * f;
            (0..sides)
                .map(|k| {
                    let ang = TAU * k as f32 / sides as f32;
                    let p = x * (ang.cos() * rx) + z * (ang.sin() * rz);
                    let out = push.as_ref().map_or(0.0, |push| push(f, p.normalize_or_zero()));
                    c + p + p.normalize_or_zero() * out
                })
                .collect()
        };
        let skin = |f: f32, k: usize| match &skin_at {
            Some(at) => at(f, dir(k)),
            None => bones(f),
        };
        let mail = |f: f32| was || mail_at.as_ref().is_some_and(|m| m(f));
        // A tattered piece's open hem is torn into teeth.
        let torn = !caps && self.style() == Style::Tattered;
        let last = rings.len().saturating_sub(2);
        for (i, w) in rings.windows(2).enumerate() {
            let (f0, f1) = (w[0], w[1]);
            let (r0, r1) = (ring(f0), ring(f1));
            let c = color((f0 + f1) / 2.0);
            self.mail = mail((f0 + f1) / 2.0);
            for k in 0..sides {
                if torn && i == last && k % 2 == 1 {
                    continue;
                }
                let n = (k + 1) % sides;
                let (b0k, b1k, b0n, b1n) = (skin(f0, k), skin(f1, k), skin(f0, n), skin(f1, n));
                self.flipped([r0[k], r1[k], r1[n]], c, [b0k, b1k, b1n]);
                self.flipped([r0[k], r1[n], r0[n]], c, [b0k, b1n, b0n]);
            }
        }
        if caps {
            for (f, first) in [(rings[0], true), (rings[rings.len() - 1], false)] {
                let r = ring(f);
                let mid = a + (b - a) * f;
                let bb = bones(f);
                let c = color(f);
                self.mail = mail(f);
                for k in 0..sides {
                    let n = (k + 1) % sides;
                    if first {
                        self.tri([mid, r[n], r[k]], c, [bb, skin(f, n), skin(f, k)]);
                    } else {
                        self.tri([mid, r[k], r[n]], c, [bb, skin(f, k), skin(f, n)]);
                    }
                }
            }
        }
        self.mail = was;
    }

    /// A cord through `points`, `sides` round and `r(f)` thick at `f` of the way along, its rings
    /// shared where it bends, so it costs a ring a point; capped at its ends unless it closes on
    /// itself, its last point its first.
    fn cord(&mut self, points: &[Vec3], sides: usize, r: impl Fn(f32) -> f32, color: [f32; 3], bone: u16) {
        let n = points.len();
        if n < 2 {
            return;
        }
        let closed = points[0].distance(points[n - 1]) < 1e-5;
        let way = |i: usize| -> Vec3 {
            let (a, z) = match i {
                0 if closed => (points[n - 2], points[1]),
                0 => (points[0], points[1]),
                i if i == n - 1 && closed => (points[n - 2], points[1]),
                i if i == n - 1 => (points[n - 2], points[n - 1]),
                i => (points[i - 1], points[i + 1]),
            };
            (z - a).normalize_or_zero()
        };
        let first = way(0);
        let mut x = if first.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let skin = one(bone);
        let mut rings: Vec<Vec<Vec3>> = Vec::with_capacity(n);
        for (i, p) in points.iter().enumerate() {
            let axis = way(i);
            x = (x - axis * x.dot(axis)).normalize();
            let z = axis.cross(x);
            let rr = r(i as f32 / (n - 1) as f32);
            rings.push(
                (0..sides)
                    .map(|k| {
                        let ang = TAU * k as f32 / sides as f32;
                        *p + (x * ang.cos() + z * ang.sin()) * rr
                    })
                    .collect(),
            );
        }
        if closed {
            // Its frame turns a little going round, so the last ring is the first.
            rings[n - 1] = rings[0].clone();
        }
        for w in rings.windows(2) {
            for k in 0..sides {
                let m = (k + 1) % sides;
                self.flipped([w[0][k], w[1][k], w[1][m]], color, [skin; 3]);
                self.flipped([w[0][k], w[1][m], w[0][m]], color, [skin; 3]);
            }
        }
        if !closed {
            for (i, start) in [(0, true), (n - 1, false)] {
                for k in 0..sides {
                    let m = (k + 1) % sides;
                    let r = &rings[i];
                    if start {
                        self.tri([points[i], r[m], r[k]], color, [skin; 3]);
                    } else {
                        self.tri([points[i], r[k], r[m]], color, [skin; 3]);
                    }
                }
            }
        }
    }

    /// The span `from` to `to` of the tube `tube` would build from `a` to `b`, the same rings in the
    /// same places, as its own tube: so a tube can be split between regions at one of its rings.
    #[allow(clippy::too_many_arguments)]
    fn tube_span(
        &mut self,
        a: Vec3,
        b: Vec3,
        side: Vec3,
        sides: usize,
        rings: &[f32],
        (from, to): (f32, f32),
        radius: impl Fn(f32) -> (f32, f32),
        color: impl Fn(f32) -> [f32; 3],
        bones: impl Fn(f32) -> Skin,
        caps: bool,
    ) {
        let whole = move |t: f32| from + t * (to - from);
        let spanned: Vec<f32> = rings
            .iter()
            .filter(|&&f| f >= from - 1e-6 && f <= to + 1e-6)
            .map(|&f| (f - from) / (to - from))
            .collect();
        if let Some(push) = self.push.take() {
            self.push = Some(Box::new(move |t, dir| push(whole(t), dir)));
        }
        if let Some(mail_at) = self.mail_at.take() {
            self.mail_at = Some(Box::new(move |t| mail_at(whole(t))));
        }
        if let Some(skin_at) = self.skin_at.take() {
            self.skin_at = Some(Box::new(move |t, dir| skin_at(whole(t), dir)));
        }
        self.tube(
            a + (b - a) * from,
            a + (b - a) * to,
            side,
            sides,
            &spanned,
            move |t| radius(whole(t)),
            move |t| color(whole(t)),
            move |t| bones(whole(t)),
            caps,
        );
    }

    /// An egg round `c`, with half-sizes `r` along `x`, `up` and `x × up`, narrower toward the
    /// bottom by `taper`, all on `bone`.
    #[allow(clippy::too_many_arguments)]
    fn egg(
        &mut self,
        c: Vec3,
        r: Vec3,
        x: Vec3,
        up: Vec3,
        taper: f32,
        color: [f32; 3],
        bone: u16,
        sides: usize,
    ) {
        let z = x.cross(up);
        let rows = sides / 2 + 1;
        let at = |i: usize, k: usize| -> Vec3 {
            let v = PI * i as f32 / (rows - 1) as f32;
            let h = TAU * k as f32 / sides as f32;
            let y = v.cos();
            let s = v.sin() * (1.0 - taper * (1.0 - y) / 2.0);
            c + x * (h.cos() * s * r.x) + up * (y * r.y) + z * (h.sin() * s * r.z)
        };
        let b = one(bone);
        for i in 0..rows - 1 {
            for k in 0..sides {
                let n = (k + 1) % sides;
                self.tri([at(i, k), at(i + 1, n), at(i + 1, k)], color, [b; 3]);
                self.tri([at(i, k), at(i, n), at(i + 1, n)], color, [b; 3]);
            }
        }
    }

    /// An egg in the world's own directions, up and to the left.
    fn ball(&mut self, c: Vec3, r: Vec3, taper: f32, color: [f32; 3], bone: u16, sides: usize) {
        self.egg(c, r, Vec3::X, Vec3::Y, taper, color, bone, sides);
    }
}

/// The colors a body wears that neither the look nor its armor chooses.
const BOOTS: [f32; 3] = [0.22, 0.13, 0.08];
const LEATHER: [f32; 3] = [0.5, 0.33, 0.19];

fn shade(c: [f32; 3], f: f32) -> [f32; 3] {
    c.map(|v| (v * f).min(1.0))
}

/// The parts a body's corners belong to, by their places: its own, its hair, its armor by slot,
/// its beard, and each thing it can have on besides, so a model of it can put any of them on
/// together.
const PARTS: [&str; 27] = [
    "body",
    "hair",
    "armor:head",
    "armor:shoulders",
    "armor:chest",
    "armor:hands",
    "armor:legs",
    "armor:feet",
    "beard",
    "ears",
    "horns",
    "nose",
    "tusks",
    "tail",
    "wings",
    "glasses",
    "sideburns",
    "scar",
    "eyepatch",
    "warpaint",
    "earrings",
    "necklace",
    "crown",
    "head",
    "mouth",
    "muzzle",
    "eyes",
];
/// The regions a body is built in: what it always has, then a region for each armor slot. A
/// region's shape comes from its own slot's piece alone, whatever the others wear: chest, hands,
/// legs and feet are plain clothes or the piece in their place; head and shoulders are only a
/// piece, worn over the body. The body's own region loses its hair and crown under a helm.
pub const REGIONS: [&str; 7] = ["body", "chest", "hands", "legs", "feet", "head", "shoulders"];
const BODY: u8 = 0;
const CHEST: u8 = 1;
const HANDS: u8 = 2;
const LEGS: u8 = 3;
const FEET: u8 = 4;
const HEAD: u8 = 5;
const SHOULDERS: u8 = 6;
const BODY_PART: u16 = 0;
const HAIR_PART: u16 = 1;
const BEARD_PART: u16 = 8;
const EARS_PART: u16 = 9;
const HORNS_PART: u16 = 10;
const NOSE_PART: u16 = 11;
const TUSKS_PART: u16 = 12;
const TAIL_PART: u16 = 13;
const WINGS_PART: u16 = 14;
const GLASSES_PART: u16 = 15;
const SIDEBURNS_PART: u16 = 16;
const SCAR_PART: u16 = 17;
const EYEPATCH_PART: u16 = 18;
const WARPAINT_PART: u16 = 19;
const EARRINGS_PART: u16 = 20;
const NECKLACE_PART: u16 = 21;
const CROWN_PART: u16 = 22;
/// The head and face, apart from the body so what reshapes the face changes only the head.
const HEAD_PART: u16 = 23;
const MOUTH_PART: u16 = 24;
const MUZZLE_PART: u16 = 25;
/// The eyes, apart from the head so what changes them changes only the eyes.
const EYES_PART: u16 = 26;

/// Armor's types, as a body builds them.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Soft cloth: a robe, a mantle, wraps and a soft hat.
    Cloth,
    /// Hide: a jerkin, pads, gloves, boots and a brimmed hat.
    Leather,
    /// Chain mail, marked for the mail texture: a hauberk, a coif, mittens.
    Chain,
    /// Steel plate: a breastplate and fauld, pauldrons, gauntlets, greaves and an open helm.
    Plate,
}

/// A piece of armor a body wears: its type, its main and trim colors, and the part it builds.
#[derive(Debug, Clone, Copy)]
struct Piece {
    kind: Kind,
    style: Style,
    main: [f32; 3],
    trim: [f32; 3],
    part: u16,
}

/// The armor a body wears, by slot.
#[derive(Debug, Default, Clone, Copy)]
struct Armor {
    head: Option<Piece>,
    shoulders: Option<Piece>,
    chest: Option<Piece>,
    hands: Option<Piece>,
    legs: Option<Piece>,
    feet: Option<Piece>,
}

impl Armor {
    /// The armor a look wears, each piece in its own colors or else its type's.
    fn of(look: &Look) -> Armor {
        let piece = |slot: &str| -> Option<Piece> {
            let p = look.armor_in(slot)?;
            let kind = match p.kind.as_str() {
                "cloth" => Kind::Cloth,
                "leather" => Kind::Leather,
                "chain" => Kind::Chain,
                "plate" => Kind::Plate,
                _ => return None,
            };
            let usual = armor_colors(&p.kind);
            let color = |i: usize| {
                let c = hex(&p.colors[i]).map(|v| v as f32);
                if c.iter().all(|v| v.is_finite()) {
                    c
                } else {
                    hex(usual[i]).map(|v| v as f32)
                }
            };
            let part = PARTS.iter().position(|n| *n == format!("armor:{slot}"))? as u16;
            let style = match p.style.as_str() {
                "tattered" => Style::Tattered,
                "savage" => Style::Savage,
                _ => Style::Fine,
            };
            Some(Piece {
                kind,
                style,
                main: color(0),
                trim: color(1),
                part,
            })
        };
        Armor {
            head: piece("head"),
            shoulders: piece("shoulders"),
            chest: piece("chest"),
            hands: piece("hands"),
            legs: piece("legs"),
            feet: piece("feet"),
        }
    }

    /// Every slot's piece, worn or not.
    fn all(&self) -> [Option<Piece>; 6] {
        [
            self.head,
            self.shoulders,
            self.chest,
            self.hands,
            self.legs,
            self.feet,
        ]
    }
}

/// How much bigger than the body under it a piece of each type stands.
fn bulk(piece: Option<Piece>) -> f32 {
    match piece.map(|p| p.kind) {
        None => 1.0,
        Some(Kind::Cloth) => 1.03,
        Some(Kind::Leather) => 1.05,
        Some(Kind::Chain) => 1.06,
        Some(Kind::Plate) => 1.1,
    }
}

fn is(piece: Option<Piece>, kind: Kind) -> bool {
    piece.is_some_and(|p| p.kind == kind)
}

/// A person's body for a look.
pub fn person_mesh(look: &Look) -> BodyMesh {
    person_regions(look).0
}

/// A person's body for a look, its skin carrying the marks its body's coloration has the shader
/// draw over skin, such as an orc's mottling and tattoos. `look` is colored, as cast colors it.
pub fn marked_person_mesh(look: &Look, bodies: &super::bodies::Bodies) -> BodyMesh {
    let mut mesh = person_mesh(look);
    let painter = super::paint::Painter::for_look(look, bodies);
    let marks = painter.shader_marks_of("skin");
    if marks.is_empty() {
        return mesh;
    }
    let skin = look
        .colors
        .iter()
        .find(|(k, _)| k == "skin")
        .map(|(_, h)| hex(h).map(|v| v as f32))
        .unwrap_or([0.92, 0.74, 0.6]);
    let packed = [0, 1].map(|k| marks.get(k).map_or([0; 4], |m| m.packed(mesh.scale)));
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // Skin is the skin color shaded: a share of it, a little either way.
    let is_skin = |c: [f32; 3]| {
        let k = dot(c, skin) / dot(skin, skin).max(1e-6);
        (0.25..=1.25).contains(&k) && (0..3).all(|i| (c[i] - (skin[i] * k).min(1.0)).abs() < 0.004)
    };
    let n = mesh.colors.len() / 3;
    mesh.patterns = (0..n)
        .map(|i| {
            let c = [mesh.colors[i * 3], mesh.colors[i * 3 + 1], mesh.colors[i * 3 + 2]];
            let glows = mesh.glows.get(i).copied().unwrap_or(false);
            if !glows && is_skin(c) { packed } else { [[0; 4]; 2] }
        })
        .collect();
    mesh
}

/// A person's body for a look, with each corner's region, as its place in REGIONS.
pub fn person_regions(look: &Look) -> (BodyMesh, Vec<u8>) {
    let shape = shape_of(look);
    let mut bones = skeleton_of(&shape);
    let k = look.height as f32 / 6.0;
    let extra = extras::bones(look, &Joints::of(&shape), k);
    bones.extend(extra.iter().cloned());
    let color = |slot: &str, or: [f32; 3]| -> [f32; 3] {
        look.colors
            .iter()
            .find(|(k, _)| k == slot)
            .map(|(_, h)| hex(h).map(|v| v as f32))
            .filter(|c| c.iter().all(|v| v.is_finite()))
            .unwrap_or(or)
    };
    let colors = Colors {
        skin: color("skin", [0.92, 0.74, 0.6]),
        hair: color("hair", [0.42, 0.25, 0.12]),
        eyes: shade(color("eyes", [0.2, 0.15, 0.1]), 0.75),
        // Heterochromia: the left eye another color, where the look gives one.
        other_eye: shade(color("otherEye", color("eyes", [0.2, 0.15, 0.1])), 0.75),
        shirt: color("primary", [0.16, 0.3, 0.58]),
        trousers: color("secondary", [0.36, 0.25, 0.16]),
        metal: color("metal", [0.83, 0.69, 0.31]),
        paint: color("paint", [0.16, 0.29, 0.6]),
        horn: color("horn", [0.85, 0.8, 0.69]),
        bare_feet: false,
        long_robe: false,
        reptile: false,
    };
    // A wraith shows no flesh: what would be bare is the dark of its robe.
    let colors = if undead::hooded(look) {
        Colors {
            skin: shade(colors.shirt, 0.45),
            ..colors
        }
    } else {
        colors
    };
    // A bare body shows its skin where a shirt would be.
    let colors = if look.trappings.iter().any(|t| t == "bare") {
        Colors {
            shirt: colors.skin,
            ..colors
        }
    } else {
        colors
    };
    // A cultist's habit goes over bare arms, legs bound in dark rags and bare feet.
    let colors = if look.trappings.iter().any(|t| t == "habit") {
        Colors {
            shirt: colors.skin,
            trousers: [0.13, 0.11, 0.1],
            long_robe: true,
            bare_feet: true,
            ..colors
        }
    } else {
        colors
    };
    // The scaled folk go barefoot on a reptile's clawed feet, their legs bare and scaled.
    let colors = if scaled::is_scaled(look) {
        Colors {
            trousers: colors.skin,
            bare_feet: true,
            reptile: true,
            ..colors
        }
    } else {
        colors
    };
    // One in a loincloth shows it on its legs and feet too.
    let colors = if look.trappings.iter().any(|t| t == "loincloth") {
        Colors {
            trousers: colors.skin,
            bare_feet: true,
            ..colors
        }
    } else {
        colors
    };
    let mut b = parts(&shape, look, &Armor::of(look), &colors);
    extras::build(&mut b, look, &Joints::of(&shape), k, &colors, &extra);
    let n = b.corners.len();
    let regions = std::mem::take(&mut b.regions);
    let mut paint_list: Vec<Paint> = Vec::new();
    let mut paints = Vec::with_capacity(n);
    for c in &b.colors {
        let rgb = c.map(f64::from);
        let i = paint_list
            .iter()
            .position(|p| *p == Paint::Rgb(rgb))
            .unwrap_or_else(|| {
                paint_list.push(Paint::Rgb(rgb));
                paint_list.len() - 1
            });
        paints.push(i as u16);
    }
    let mesh = BodyMesh {
        bones,
        positions: b.corners.iter().flat_map(|v| v.to_array()).collect(),
        colors: b.colors.iter().flatten().copied().collect(),
        skin_index: b.skins.iter().flat_map(|s| s.0).collect(),
        skin_weight: b.skins.iter().flat_map(|s| s.1).collect(),
        mail: b.mails.iter().map(|&m| f32::from(u8::from(m))).collect(),
        patterns: Vec::new(),
        pattern_at: Vec::new(),
        scale: look.height / 6.0,
        glow: false,
        glows: b.glows,
        flows: Vec::new(),
        tinted: Vec::new(),
        parts: b.parts,
        part_names: PARTS.iter().map(|p| p.to_string()).chain(b.own_parts).collect(),
        paints,
        paint_list,
        paint_notes: Vec::new(),
        wears: if b.steady { b.wears } else { vec![0; n] },
        wear_list: b.wear_list,
        frame_painting: None,
    };
    (mesh, regions)
}

/// The bones a look's trappings take away, each with every bone below it: a limb given up.
pub fn cut_bones(look: &Look) -> Vec<String> {
    let mut out = Vec::new();
    for side in ["l", "r"] {
        if cult::lost_arm(look, side) {
            out.push(format!("upperarm_{side}"));
        }
        if cult::lost_leg(look, side) {
            out.push(format!("thigh_{side}"));
        }
    }
    out
}

/// The areas a person's colors come from: the look's own, then each worn piece's main and trim
/// as `armor:<slot>:main` and `armor:<slot>:trim`, as the painter names them.
pub const AREAS: [&str; 9] = [
    "skin",
    "hair",
    "eyes",
    "otherEye",
    "primary",
    "secondary",
    "metal",
    "paint",
    "horn",
];

/// Each corner's paint for a look: the area its color comes from and its tone, or its own color
/// where it comes from none. Worked out by building the look again with one area's color
/// changed at a time, so the builder needn't say. A corner whose color follows two areas, or
/// follows one but not in proportion, is in `mixed`, painted as it's built. It's built steady.
pub fn person_paints(look: &Look) -> (Vec<Paint>, Vec<usize>) {
    let mut look = look.clone();
    look.steady = true;
    let look = &look;
    let mut areas: Vec<String> = AREAS.iter().map(|a| (*a).to_string()).collect();
    // A leg piece's main color is the trousers', wherever it's worn: the hips are in its color
    // too, whatever the chest wears. The trousers are `trousers`, the look's `secondary` but for
    // that.
    for (slot, _) in &look.armor {
        if slot != "legs" {
            areas.push(format!("armor:{slot}:main"));
        }
        areas.push(format!("armor:{slot}:trim"));
    }
    let gray = |v: u8| format!("#{v:02x}{v:02x}{v:02x}");
    // The look's colors all black but area `lit`'s, at `v` of 255.
    let built = |lit: Option<&str>, v: u8| -> Vec<f32> {
        let mut l = look.clone();
        let color = |a: &str| gray(if Some(a) == lit { v } else { 0 });
        l.colors = AREAS.iter().map(|a| ((*a).to_string(), color(a))).collect();
        for (slot, piece) in &mut l.armor {
            let main = if slot == "legs" {
                "secondary".to_string()
            } else {
                format!("armor:{slot}:main")
            };
            piece.colors = [color(&main), color(&format!("armor:{slot}:trim"))];
        }
        person_mesh(&l).colors
    };
    let own = person_mesh(look).colors;
    let dark = built(None, 0);
    let n = own.len() / 3;
    let mut found: Vec<Option<(usize, [f32; 3])>> = vec![None; n];
    let mut mixed = Vec::new();
    for (i, area) in areas.iter().enumerate() {
        let (full, half) = (built(Some(area), 128), built(Some(area), 64));
        for c in 0..n {
            let at = |m: &[f32]| [m[c * 3], m[c * 3 + 1], m[c * 3 + 2]];
            let (f, h, d) = (at(&full), at(&half), at(&dark));
            if f == d {
                continue;
            }
            let share = f.map(|v| v / (128.0 / 255.0));
            let in_proportion = d.iter().all(|v| v.abs() < 1e-6)
                && (0..3).all(|k| (h[k] - share[k] * 64.0 / 255.0).abs() < 1e-4);
            if found[c].is_some() || !in_proportion {
                mixed.push(c);
            }
            found[c] = Some((i, share));
        }
    }
    mixed.sort_unstable();
    mixed.dedup();
    let paints = (0..n)
        .map(|c| {
            let rgb = [0, 1, 2].map(|k| f64::from(own[c * 3 + k]));
            match found[c] {
                Some(_) if mixed.binary_search(&c).is_ok() => Paint::Rgb(rgb),
                None => Paint::Rgb(rgb),
                Some((i, share)) => {
                    let share = share.map(f64::from);
                    let area = if areas[i] == "secondary" {
                        "trousers".to_string()
                    } else {
                        areas[i].clone()
                    };
                    // A share past 1 is tinted, which holds each channel to 1 as the builder does.
                    let even = (share[0] - share[1]).abs() < 1e-5 && (share[1] - share[2]).abs() < 1e-5;
                    if even && share[0] <= 1.0 + 1e-5 {
                        Paint::Area(area, share[0])
                    } else {
                        Paint::Tinted(area, share)
                    }
                }
            }
        })
        .collect();
    (paints, mixed)
}

/// The look's colors a body is built in.
struct Colors {
    skin: [f32; 3],
    hair: [f32; 3],
    eyes: [f32; 3],
    other_eye: [f32; 3],
    shirt: [f32; 3],
    trousers: [f32; 3],
    metal: [f32; 3],
    paint: [f32; 3],
    horn: [f32; 3],
    /// Bare feet, their skin where boots would be.
    bare_feet: bool,
    /// A cultist's habit: a straight sack of a robe to mid-shin, grimed toward its hem and torn
    /// to strips there, over bare arms and legs bound in rags.
    long_robe: bool,
    /// A reptile's legs: heavy thighs, slim shins and clawed feet, never in boots.
    reptile: bool,
}

/// A bone's place in BONES.
fn bone(name: &str) -> u16 {
    BONES
        .iter()
        .position(|(n, _)| *n == name)
        .expect("a person's bone") as u16
}

/// The body's tubes and eggs, on its bones as they rest, in its armor.
fn parts(shape: &Shape, look: &Look, armor: &Armor, c: &Colors) -> Build {
    let j = Joints::of(shape);
    let up = Vec3::Y;
    let mut b = Build {
        styles: vec![Style::Fine; PARTS.len()],
        bare: c.skin,
        steady: look.steady,
        ..Build::default()
    };
    for p in armor.all().into_iter().flatten() {
        b.styles[p.part as usize] = p.style;
    }
    if undead::is_skeleton(look) {
        undead::skeleton(&mut b, shape, &j, armor, c);
        return b;
    }
    // The dead wear their clothes torn.
    if undead::is_dead(look) {
        b.styles[BODY_PART as usize] = Style::Tattered;
    }
    b.region = CHEST;
    torso(
        &mut b,
        shape,
        &j,
        armor,
        c,
        look.jewelry.iter().any(|w| w == "necklace"),
    );
    b.region = BODY;
    // The neck.
    let (neck, head) = (bone("neck_01"), bone("head"));
    let skin = c.skin;
    if scaled::is_scaled(look) {
        // A reptile's: thick, swelling up into its jaw, its throat pale as its belly.
        let h = shape.head;
        let (a, z) = (j.head - up * 0.3, j.head + up * (h * 0.32) + Vec3::Z * (h * 0.06));
        b.tube(
            a,
            z,
            Vec3::X,
            10,
            &[0.0, 0.4, 0.75, 1.0],
            move |f: f32| (0.22 + (h * 0.3 - 0.22) * f * f, 0.21 + (h * 0.3 - 0.21) * f * f),
            move |_| skin,
            move |f: f32| two(neck, head, (1.0 - f).clamp(0.0, 1.0)),
            false,
        );
        let pale = belly(skin);
        b.egg(
            (a + z) * 0.5 + up * (h * 0.08) + Vec3::Z * (0.19 + h * 0.08),
            Vec3::new(h * 0.11, h * 0.26, 0.05),
            Vec3::X,
            (up * 0.95 + Vec3::Z * 0.3).normalize(),
            0.0,
            pale,
            head,
            10,
        );
    } else {
        b.tube(
            j.head - up * 0.15,
            j.head + up * 0.25,
            Vec3::X,
            8,
            &[0.0, 1.0],
            |_| (0.17, 0.16),
            |_| skin,
            move |f| if f < 0.5 { one(neck) } else { one(head) },
            false,
        );
    }
    b.part = HEAD_PART;
    if undead::hooded(look) {
        undead::hood(&mut b, shape, &j, c);
    } else if look.headless {
        let mut head = Build {
            styles: b.styles.clone(),
            bare: b.bare,
            ..Build::default()
        };
        head.part = HEAD_PART;
        head_parts(&mut head, shape, look, &j, armor.head, c);
        undead::carried(&mut b, head, &j, shape);
    } else if look.trappings.iter().any(|t| t == "ettin") {
        // Two heads side by side on the shoulders, the right one smaller.
        for (s, k) in [(1.0f32, 1.0f32), (-1.0, 0.82)] {
            let mut shape = *shape;
            shape.head *= k;
            let mut j = Joints::of(&shape);
            j.head += Vec3::X * (s * shape.head * 0.48) - up * (shape.head * 0.3);
            let (base, skin, r) = (j.head, c.skin, shape.head * 0.3);
            b.tube(
                base - up * (shape.head * 0.4) - Vec3::X * (s * shape.head * 0.25),
                base + up * (shape.head * 0.3),
                Vec3::X,
                8,
                &[0.0, 1.0],
                move |_| (r, r * 0.9),
                move |_| skin,
                move |f| if f < 0.5 { one(neck) } else { one(head) },
                false,
            );
            head_parts(&mut b, &shape, look, &j, armor.head, c);
        }
    } else {
        head_parts(&mut b, shape, look, &j, armor.head, c);
    }
    b.part = BODY_PART;
    for side in ["l", "r"] {
        if !cult::lost_arm(look, side) {
            arm(&mut b, shape, &j, armor, c, side, troll::bare_handed(look));
        }
        if !undead::trails(look)
            && !scaled::slithers(look)
            && !taur::four_legged(look)
            && !cult::lost_leg(look, side)
        {
            leg(&mut b, shape, &j, armor, c, side);
        }
    }
    if undead::trails(look) {
        let robe = is(armor.chest, Kind::Cloth) || undead::hooded(look);
        undead::trail(&mut b, shape, &j, c, robe);
    }
    if scaled::slithers(look) {
        scaled::serpent(&mut b, shape, &j, c);
    }
    undead::dress(&mut b, shape, look, &j, c);
    troll::dress(&mut b, shape, look, &j, c);
    goblin::dress(&mut b, shape, look, &j, c);
    orc::dress(&mut b, shape, look, &j, c);
    ogre::dress(&mut b, shape, look, &j, c);
    cult::dress(&mut b, shape, look, &j, c);
    scaled::dress(&mut b, shape, look, &j, c);
    b
}

/// The torso, from below the pelvis to the neck, narrowing to the waist and swelling to the
/// chest, belted at the waist, and what the chest's armor hangs below the belt.
fn torso(b: &mut Build, shape: &Shape, j: &Joints, armor: &Armor, c: &Colors, necklace: bool) {
    let (x, up) = (Vec3::X, Vec3::Y);
    let chest = armor.chest;
    let robe = is(chest, Kind::Cloth);
    let low = j.pelvis - up * shape.low;
    let top = j.head + up * 0.05;
    let len = top.y - low.y;
    let f_of = |y: f32| (y - low.y) / len;
    let (fs, fm, fc) = (f_of(j.spine_01.y), f_of(j.spine_02.y), f_of(j.spine_03.y));
    let [hp, wa, ch] = shape.torso;
    // A chest piece stands out from the belt up, and a robe all the way down.
    let k = bulk(chest);
    let torso_plain = move |f: f32| -> [f32; 2] {
        let lerp = |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        if f < fs {
            lerp([hp[0] * 0.85, hp[1] * 0.9], hp, (f / fs).min(1.0).sqrt())
        } else if f < fc {
            lerp(hp, wa, (f - fs) / (fc - fs))
        } else if f < 0.9 {
            lerp(wa, ch, ((f - fc) / (0.9 - fc)).sqrt())
        } else {
            lerp(ch, [ch[0] * 0.35, ch[1] * 0.45], (f - 0.9) / 0.1)
        }
    };
    let torso_r = move |f: f32| -> (f32, f32) {
        let r = torso_plain(f);
        let k = if f >= fs || robe { k } else { 1.0 };
        (r[0] * k, r[1] * k)
    };
    let (pelvis, s1, s2, s3) = (
        bone("pelvis"),
        bone("spine_01"),
        bone("spine_02"),
        bone("spine_03"),
    );
    let torso_bones = move |f: f32| {
        let near = |at: f32| (f - at).abs() < 0.04;
        if f < fs * 0.8 {
            one(pelvis)
        } else if f < fs * 1.2 {
            two(pelvis, s1, 0.5)
        } else if near(fm) {
            two(s1, s2, 0.5)
        } else if f < fm {
            one(s1)
        } else if near(fc) {
            two(s2, s3, 0.5)
        } else if f < fc {
            one(s2)
        } else {
            one(s3)
        }
    };
    let mut rings: Vec<f32> = vec![
        0.0,
        fs * 0.5,
        fs,
        fs + 0.06,
        fm,
        fc,
        (fc + 0.9) / 2.0,
        0.82,
        0.9,
        0.93,
        0.96,
        1.0,
    ];
    // The chest swell, as padding or a breastplate stands out over a woman's chest: the whole
    // front of the upper chest, with no dip in the middle, full from its middle right up to the
    // collarbone, rounding over into the neck above the shoulders and easing into the waist
    // below. It wraps a little way round the sides, so it's the torso's shape, not a piece on it.
    let mut sides = 10;
    if shape.swell > 0.0 {
        sides = 20;
        let spread = 1.45f32;
        let depth = shape.swell * 0.26;
        let middle = j.spine_03.y - low.y + 0.3;
        let collar = j.shoulder.y - low.y + 0.02;
        let (below, over) = (0.5f32, 0.18f32);
        // Between the hem's trim and the collar's, so the same faces are trim whatever the shape.
        let within = |f: f32| f.clamp(fs + 0.06 + 1e-3, 0.93 - 1e-3);
        for d in [-0.45f32, -0.3, -0.15, 0.0] {
            rings.push(within((middle + d) / len));
        }
        for d in [0.0f32, 0.09, 0.18] {
            rings.push(within((collar + d) / len));
        }
        let bell = |t: f32| 0.5 * (1.0 + (PI * t.clamp(0.0, 1.0)).cos());
        b.push = Some(Box::new(move |f: f32, dir: Vec3| -> f32 {
            let y = f * len;
            let high = if y < middle {
                bell((middle - y) / below)
            } else if y < collar {
                1.0
            } else {
                bell((y - collar) / over)
            };
            let across = bell((dir.x.atan2(dir.z) / spread).abs());
            depth * high * across
        }));
    }
    // Every ring kept, even where two meet, so the torso has the same corners whatever its
    // shape.
    rings.sort_by(f32::total_cmp);
    let below = if robe {
        chest.map_or(c.trousers, |p| p.main)
    } else {
        armor.legs.map_or(c.trousers, |p| p.main)
    };
    let shirt = c.shirt;
    // A jerkin's hem and collar are its trim, as are a breastplate's top and bottom edges and a
    // robe's collar.
    let upper = move |f: f32| match chest {
        None => shirt,
        Some(p) => match p.kind {
            Kind::Leather | Kind::Plate if f < fs + 0.06 || f > 0.93 => p.trim,
            Kind::Cloth if f > 0.93 => p.trim,
            _ => p.main,
        },
    };
    if let Some(p) = chest {
        b.part = p.part;
        if p.kind == Kind::Chain {
            b.mail_at = Some(Box::new(move |f| f >= fs));
        }
    }
    b.tube(
        low,
        top,
        x,
        sides,
        &rings,
        torso_r,
        move |f| if f < fs { below } else { upper(f) },
        torso_bones,
        true,
    );
    // A habit worn to rags.
    if robe && c.long_robe {
        let (lx, lz) = (low.x, low.z);
        let s = shape.swell * 0.26;
        cult::ragged_torso(
            b,
            move |a: f32, y: f32| {
                let (rx, rz) = torso_r(f_of(y));
                let rz = rz + s * a.cos().max(0.0);
                let out = Vec3::new(a.sin() * rz, 0.0, a.cos() * rx).normalize();
                (Vec3::new(lx + a.sin() * rx, y, lz + a.cos() * rz), out)
            },
            move |y: f32| torso_bones(f_of(y)).0[0],
            (low.y + len * (fs + 0.04), j.shoulder.y - 0.08),
            troll::unit(shape),
            chest.map_or(c.shirt, |p| p.main),
        );
    }
    // The belt, or a robe's sash.
    let belt_f = fs + 0.02;
    let belt = low + up * (len * belt_f);
    let belt_color = match chest {
        Some(p) if p.kind == Kind::Cloth || p.kind == Kind::Plate => p.trim,
        _ => LEATHER,
    };
    let sash = match () {
        _ if c.long_robe => 0.45,
        _ if robe => 1.4,
        _ => 1.0,
    };
    b.tube(
        belt - up * (0.09 * sash),
        belt + up * (0.09 * sash),
        x,
        10,
        &[0.0, 1.0],
        move |_| {
            let (rx, rz) = torso_r(belt_f);
            (rx * 1.08, rz * 1.1)
        },
        move |_| belt_color,
        move |_| one(s1),
        true,
    );
    // Below the belt: a robe's skirt to the shins, a hauberk's mail to mid-thigh, a fauld of
    // plate over the hips, or a jerkin's short skirt.
    if let Some(p) = chest {
        let (to, flare, hem) = match p.kind {
            Kind::Cloth if c.long_robe => (j.knee.y - shape.shin * 0.45, 0.15, 0.0),
            Kind::Cloth => (j.knee.y - shape.shin * 0.5, 0.5, 0.08),
            Kind::Chain => (j.hip.y - shape.thigh * 0.45, 0.18, 0.0),
            Kind::Plate => (j.hip.y - shape.thigh * 0.25, 0.25, 0.3),
            Kind::Leather => (j.hip.y - shape.thigh * 0.15, 0.12, 0.3),
        };
        let (rx, rz) = torso_r(belt_f);
        // A habit hangs loose as a sack, wide of the legs.
        let loose = if c.long_robe { 1.1 } else { 1.0 };
        let (rx, rz) = (rx * 1.12 * loose, rz * 1.15 * loose);
        let start = belt - up * 0.05;
        b.mail = p.kind == Kind::Chain;
        // Each side follows its leg more toward the hem, as a skirt is weighted to the thighs, so
        // a stride or a lunge carries it along rather than coming out through it.
        let (tl, tr) = (bone("thigh_l"), bone("thigh_r"));
        let reach = if p.kind == Kind::Plate { 0.5 } else { 0.7 };
        b.skin_at = Some(Box::new(move |f: f32, dir: Vec3| {
            let leg = reach * f.clamp(0.0, 1.0);
            let left = ((dir.x + 0.7) / 1.4).clamp(0.0, 1.0);
            (
                [pelvis, tl, tr, 0],
                [1.0 - leg, leg * left, leg * (1.0 - left), 0.0],
            )
        }));
        let ragged = p.kind == Kind::Cloth && c.long_robe;
        let mut rings: Vec<f32> = vec![0.0, 0.25, 0.5, 0.75, 1.0 - hem, 1.0];
        rings.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        b.tube(
            start,
            Vec3::new(start.x, to, start.z),
            x,
            16,
            &rings,
            move |f| (rx * (1.0 + flare * f), rz * (1.0 + flare * f)),
            move |f| match () {
                _ if f > 1.0 - hem => p.trim,
                _ if ragged => shade(p.main, 1.0 - 0.4 * f * f),
                _ => p.main,
            },
            move |_| one(pelvis),
            false,
        );
        b.mail = false;
        if ragged {
            let low = Vec3::new(start.x, to, start.z);
            cult::ragged_skirt(b, start, low, (rx, rz), flare, p.main, [pelvis, tl, tr]);
        }
    }
    b.part = BODY_PART;
    // A necklace: beads lying on the torso round the collar, dipping to its pendant on the chest.
    b.part = NECKLACE_PART;
    if necklace {
        let metal = c.metal;
        let top = j.shoulder.y + 0.1;
        let on = move |a: f32, y: f32| {
            let (w, d) = torso_r(f_of(y));
            let d = d + shape.swell * 0.26 * a.cos().max(0.0);
            Vec3::new((w + 0.015) * a.sin(), y, (d + 0.015) * a.cos())
        };
        let beads = 22;
        for k in 0..=beads {
            let a = PI * (k as f32 / beads as f32 - 0.5) * 1.5;
            let y = top - 0.18 * a.cos().max(0.0).powf(1.5);
            b.ball(on(a, y), Vec3::splat(0.022), 0.0, metal, s3, 6);
        }
        let low = on(0.0, top - 0.18);
        b.ball(
            low + Vec3::new(0.0, -0.06, 0.02),
            Vec3::new(0.04, 0.055, 0.025),
            0.0,
            metal,
            s3,
            6,
        );
    }
    b.part = BODY_PART;
    // Shoulder armor: a cloth mantle over both shoulders, cut as a circle round the neck: it lies
    // on the chest and back just outside the torso, slopes straight from the neck along the
    // shoulders, then falls over the tops of the arms to a trimmed hem. Otherwise a piece rides on
    // each shoulder, with the arms.
    if let Some(p) = armor.shoulders
        && p.kind == Kind::Cloth
    {
        let (sw, ua) = (shape.shoulder_width, shape.limbs[0]);
        let width = sw + ua * 1.2;
        let swell = shape.swell * 0.24;
        let hem = j.shoulder.y - 0.3;
        let tip = j.shoulder.y + ua * 0.9;
        let neck_y = j.head.y - 0.04;
        let tip_f = (tip - hem) / (neck_y - hem);
        let (neck_w, neck_d) = (0.24, 0.22);
        let span = neck_y - hem;
        // Just outside the torso, chest swell and all, at each height, in the bulkiest chest
        // piece, so it lies the same whatever the chest wears.
        let plate = bulk(Some(Piece {
            kind: Kind::Plate,
            ..p
        }));
        let lie = move |f: f32| {
            let d = torso_plain(f_of(hem + span * f).min(0.9))[1];
            d * plate + swell + 0.03 + 0.03 * (f / tip_f).min(1.0)
        };
        // Below the shoulders it comes back in to just outside the upper arms.
        let snug = sw + ua + 0.04;
        b.part = p.part;
        b.region = SHOULDERS;
        b.tube(
            Vec3::new(0.0, hem, 0.0),
            Vec3::new(0.0, neck_y, 0.0),
            x,
            18,
            &[0.0, 0.08, tip_f * 0.5, tip_f, tip_f + (1.0 - tip_f) * 0.5, 1.0],
            move |f| {
                if f <= tip_f {
                    // Over the arms, curving back in toward the body to the hem.
                    let t = 1.0 - f / tip_f;
                    (width + (snug - width) * t * t, lie(f))
                } else {
                    let t = (f - tip_f) / (1.0 - tip_f);
                    (
                        width + (neck_w - width) * t,
                        lie(f).max(neck_d) + (neck_d - lie(f).max(neck_d)) * t * t,
                    )
                }
            },
            move |f| if f < 0.08 { p.trim } else { p.main },
            move |_| one(s3),
            false,
        );
        b.part = BODY_PART;
        b.region = CHEST;
    }
}

/// An arm: its sleeve and shoulder armor, a bare forearm, its glove's cuff and its hand.
fn arm(b: &mut Build, shape: &Shape, j: &Joints, armor: &Armor, c: &Colors, side: &str, bare: bool) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let s = if side == "l" { 1.0 } else { -1.0 };
    let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
    let n = |p: &str| bone(&format!("{p}_{side}"));
    let [ua, fa, _, _] = shape.limbs;
    let (sho, elb, wri) = (m(j.shoulder), m(j.elbow), m(j.wrist));
    let (ju, jl, jh) = (n("upperarm"), n("lowerarm"), n("hand"));
    let (chest, hands) = (armor.chest, armor.hands);
    let sleeve = chest.map_or(c.shirt, |p| p.main);
    let k = bulk(chest);
    let skin = c.skin;
    if let Some(p) = chest {
        b.part = p.part;
        if p.kind == Kind::Chain {
            b.mail_at = Some(Box::new(|f| f < 0.55));
        }
    }
    // The sleeve is the chest's, the bare arm below it the body's.
    let upper = (sho - (elb - sho).normalize() * 0.1, elb);
    let rings = [0.0, 0.2, 0.5, 0.55, 0.8, 1.0];
    let radius = move |f: f32| {
        let r = ua * (1.0 - 0.1 * f) * if f < 0.55 { k } else { 1.0 };
        (r, r)
    };
    let color = move |f: f32| if f < 0.55 { sleeve } else { skin };
    let bones = move |f: f32| if f > 0.85 { two(ju, jl, 0.5) } else { one(ju) };
    b.region = CHEST;
    b.tube_span(
        upper.0,
        upper.1,
        up,
        8,
        &rings,
        (0.0, 0.55),
        radius,
        color,
        bones,
        true,
    );
    b.part = BODY_PART;
    b.region = BODY;
    b.tube_span(
        upper.0,
        upper.1,
        up,
        8,
        &rings,
        (0.55, 1.0),
        radius,
        color,
        bones,
        true,
    );
    b.region = HANDS;
    // The glove: wraps, a leather glove, mail, or a gauntlet flaring to the forearm.
    let (glove, cuff) = match hands {
        None if bare => (c.skin, c.skin),
        None => (LEATHER, LEATHER),
        Some(p) => match p.kind {
            Kind::Chain => (p.main, p.main),
            _ => (p.main, p.trim),
        },
    };
    let flare = match hands.map(|p| p.kind) {
        Some(Kind::Plate) => 0.7,
        Some(Kind::Cloth) => -0.1,
        _ => 0.0,
    };
    if let Some(p) = hands {
        b.part = p.part;
        if p.kind == Kind::Chain {
            b.mail_at = Some(Box::new(|f| f > 0.57));
        }
    }
    b.tube(
        elb,
        wri,
        up,
        8,
        &[0.0, 0.15, 0.55, 0.6, 1.0],
        move |f| {
            let r = if f < 0.55 {
                fa * (1.0 - 0.15 * f)
            } else {
                fa * (1.25 + flare * ((1.0 - f) / 0.4).clamp(0.0, 1.0))
            };
            (r, r)
        },
        move |f| if f < 0.57 { skin } else { cuff },
        move |f| if f < 0.1 { two(ju, jl, 0.5) } else { one(jl) },
        true,
    );
    let dir = m(j.fore);
    let hr = shape.hand * if is(hands, Kind::Plate) { 1.12 } else { 1.0 };
    b.mail = is(hands, Kind::Chain);
    b.egg(
        wri + dir * (hr * 0.55),
        Vec3::new(hr * 0.42, hr * 0.55, hr * 0.32),
        fwd.cross(dir).normalize(),
        dir,
        0.0,
        glove,
        jh,
        10,
    );
    b.mail = false;
    // Savage gloves have bone spikes out of the back of the hand.
    if hands.is_some_and(|p| p.style == Style::Savage) {
        for k in [0.2f32, 0.6] {
            let base = wri + dir * (hr * k) + x * (s * hr * 0.35);
            b.spike(base, x * s + dir * 0.3, hr * 0.8, hr * 0.17, jh);
        }
    }
    b.part = BODY_PART;
    b.region = BODY;
    // Shoulder armor: small leather pads, a mail caplet, or a pauldron of two plates.
    let Some(p) = armor.shoulders else {
        return;
    };
    b.part = p.part;
    b.region = SHOULDERS;
    let out = x * (s * ua * 0.2);
    match p.kind {
        Kind::Cloth => {}
        Kind::Leather => {
            b.ball(
                sho + up * (ua * 0.5) + out,
                Vec3::new(ua * 1.6, ua * 0.95, ua * 1.55),
                0.4,
                p.main,
                ju,
                10,
            );
            // A trim strap over the top.
            b.ball(
                sho + up * (ua * 0.62) + out,
                Vec3::new(ua * 1.62, ua * 0.86, ua * 0.35),
                0.4,
                p.trim,
                ju,
                10,
            );
        }
        Kind::Chain => {
            b.mail = true;
            b.ball(
                sho + up * (ua * 0.3) + out,
                Vec3::new(ua * 1.5, ua * 1.2, ua * 1.5),
                0.4,
                p.main,
                ju,
                10,
            );
            b.mail = false;
        }
        Kind::Plate => {
            b.ball(
                sho + up * (ua * 0.55) + out,
                Vec3::new(ua * 1.85, ua * 1.15, ua * 1.75),
                0.45,
                p.main,
                ju,
                12,
            );
            b.ball(
                sho - up * (ua * 0.45) + x * (s * ua * 0.45),
                Vec3::new(ua * 1.45, ua * 0.75, ua * 1.45),
                0.3,
                p.trim,
                ju,
                10,
            );
        }
    }
    // Savage shoulders bristle with bone spikes, up and out.
    if p.style == Style::Savage {
        for k in [-0.5f32, 0.25, 1.0] {
            let base = sho + up * (ua * 1.25) + x * (s * ua * k);
            b.spike(base, up + x * (s * (0.4 + 0.3 * k)), ua * 2.7, ua * 0.4, ju);
        }
    }
    b.part = BODY_PART;
    b.region = BODY;
}

/// A leg: trousers or leg armor to a boot top at mid-shin, then the boot and its foot.
fn leg(b: &mut Build, shape: &Shape, j: &Joints, armor: &Armor, c: &Colors, side: &str) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let s = if side == "l" { 1.0 } else { -1.0 };
    let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
    let n = |p: &str| bone(&format!("{p}_{side}"));
    let [_, _, th, sh] = shape.limbs;
    let (hip, kne, ank, ball) = (m(j.hip), m(j.knee), m(j.ankle), m(j.ball));
    let (jt, jc, jf, jb) = (n("thigh"), n("calf"), n("foot"), n("ball"));
    let (legs, feet) = (armor.legs, armor.feet);
    let trousers = legs.map_or(c.trousers, |p| p.main);
    if c.reptile && legs.is_none() {
        scaled::leg(b, shape, j, c, side);
        return;
    }
    let feet = if c.reptile { None } else { feet };
    let k = bulk(legs);
    if let Some(p) = legs {
        b.part = p.part;
        b.mail = p.kind == Kind::Chain;
    }
    b.region = LEGS;
    b.tube(
        hip + up * 0.1,
        kne,
        x,
        8,
        &[0.0, 0.2, 0.5, 0.8, 1.0],
        move |f| {
            let r = th * (1.0 - 0.2 * f) * k;
            (r, r)
        },
        move |_| trousers,
        move |f| if f > 0.85 { two(jt, jc, 0.5) } else { one(jt) },
        true,
    );
    b.mail = false;
    // A plate's knee cop.
    if let Some(p) = legs
        && p.kind == Kind::Plate
    {
        b.ball(
            kne + fwd * (sh * 0.75),
            Vec3::new(sh * 1.05, sh * 1.0, sh * 0.7),
            0.0,
            p.trim,
            jc,
            10,
        );
    }
    b.part = BODY_PART;
    // The boot: soft shoes, leather boots, mail over boots, or greaves and sabatons.
    let (boot, cuff) = match feet {
        None if c.bare_feet => (c.skin, c.skin),
        None => (BOOTS, BOOTS),
        Some(p) => match p.kind {
            Kind::Chain => (p.main, p.main),
            _ => (p.main, p.trim),
        },
    };
    let (shaft, top) = match feet.map(|p| p.kind) {
        Some(Kind::Plate) => (1.35, 1.5),
        Some(Kind::Cloth) => (1.12, 1.22),
        None if c.bare_feet => (0.95, 0.95),
        _ => (1.2, 1.4),
    };
    let feet_part = feet.map_or(BODY_PART, |p| p.part);
    let legs_mail = is(legs, Kind::Chain);
    let feet_mail = is(feet, Kind::Chain);
    // The shin: the legs' trousers or armor down to the boot top, then the feet's boot, whose
    // top stands out round the trousers' end.
    let rings = [0.0, 0.15, 0.4, 0.45, 0.5, 1.0];
    let bones = move |f: f32| if f < 0.1 { two(jt, jc, 0.5) } else { one(jc) };
    b.mail = legs_mail;
    b.part = legs.map_or(BODY_PART, |p| p.part);
    b.tube_span(
        kne,
        ank,
        x,
        8,
        &rings,
        (0.0, 0.4),
        move |f| {
            let r = sh * (1.0 - 0.1 * f) * k;
            (r, r)
        },
        move |_| trousers,
        bones,
        true,
    );
    b.mail = feet_mail;
    b.part = feet_part;
    b.region = FEET;
    b.tube_span(
        kne,
        ank,
        x,
        8,
        &rings,
        (0.4, 1.0),
        move |f| {
            let r = if f < 0.5 { sh * top } else { sh * shaft };
            (r, r)
        },
        move |f| if f < 0.5 { cuff } else { boot },
        bones,
        true,
    );
    if c.reptile {
        b.mail = false;
        b.region = BODY;
        b.part = BODY_PART;
        scaled::foot(b, shape, j, c, side);
        return;
    }
    // The foot, heel to toe, on the ground.
    let ahead = Vec3::new(ball.x - ank.x, 0.0, ball.z - ank.z).normalize_or(fwd);
    let fl = shape.foot;
    let big = if is(feet, Kind::Plate) { 1.12 } else { 1.0 };
    let heel = Vec3::new(ank.x, 0.17, ank.z) - ahead * (fl * 0.25);
    let tip = heel + ahead * (fl * big);
    b.mail = feet_mail;
    b.tube(
        heel,
        tip,
        x,
        8,
        &[0.0, 0.1, 0.35, 0.6, 0.85, 1.0],
        move |f| {
            let w = sh * big * (1.05 + 0.25 * (f * 1.6).min(1.0)) * if f > 0.85 { 0.8 } else { 1.0 };
            let d = 0.17 * if f > 0.6 { 1.0 - (f - 0.6) * 0.8 } else { 1.0 };
            (w, d)
        },
        move |_| boot,
        move |f| if f < 0.6 { one(jf) } else { one(jb) },
        true,
    );
    b.mail = false;
    b.part = BODY_PART;
    b.region = BODY;
}

/// A small dark eye with a glint, deep in its socket under a heavy brow, `s` its side and `size`
/// its scale. `slanted` sets an egg into the face, as head_parts does.
#[allow(clippy::too_many_arguments)]
fn beady(
    b: &mut Build,
    slanted: &impl Fn(&mut Build, f32, f32, f32, Vec3, f32, f32, [f32; 3]),
    s: f32,
    ex: f32,
    ey: f32,
    h: f32,
    size: f32,
    iris: [f32; 3],
    skin: [f32; 3],
) {
    let r = h * 0.032 * size;
    slanted(
        b,
        s,
        ex,
        ey,
        Vec3::new(r * 1.7, r * 1.4, r),
        0.0,
        0.6,
        shade(skin, 0.3),
    );
    slanted(b, s, ex, ey, Vec3::splat(r), 0.0, 0.35, shade(iris, 0.35));
    slanted(
        b,
        s,
        ex + r * 0.3,
        ey + r * 0.35,
        Vec3::splat(r * 0.3),
        0.0,
        -1.6,
        [0.95, 0.95, 0.9],
    );
    // The brow, a ridge jutting over it.
    slanted(
        b,
        s,
        ex,
        ey + r * 1.7,
        Vec3::new(r * 2.6, r * 0.9, r * 1.3),
        0.1,
        0.1,
        shade(skin, 0.9),
    );
}

/// The head: an egg on the neck, wider at the cheeks, with its eyes, brows, nose and ears set into
/// its surface, then its hair and what it wears on it.
fn head_parts(b: &mut Build, shape: &Shape, look: &Look, j: &Joints, helm: Option<Piece>, c: &Colors) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let jh = bone("head");
    let (skin, hair, eyes) = (c.skin, c.hair, c.eyes);
    let h = shape.head;
    let hc = j.head + up * (h * 0.52);
    // A longer face is a taller egg; a broad jaw keeps the egg wide to its bottom, a narrow one
    // and a pointed chin taper it in.
    let long = slide(look.face_length, 0.9, 1.1);
    let taper = (0.25 + 0.3 * (0.5 - look.jaw as f32) + 0.15 * look.chin as f32).clamp(0.0, 0.6);
    // A reptile's head runs out into its snout, its eyes on the sides of it, under a low flat
    // skull.
    let lizard = reptile_snout(&look.muzzle);
    let (hr, crown) = if lizard.is_some() {
        (Vec3::new(h * 0.42, h * 0.42 * long, h * 0.46), h * 0.4)
    } else {
        (Vec3::new(h * 0.44, h * 0.5 * long, h * 0.46), h * 0.5)
    };
    // It grows down from the crown, so the top of the head stays under the hair.
    let drop = hr.y - crown;
    b.egg(hc - up * drop, hr, x, up, taper, skin, jh, 14);
    // How far forward the head's surface is at `across` and `high` from its middle.
    let front = |across: f32, high: f32| -> f32 {
        let y = ((high + drop) / hr.y).clamp(-1.0, 1.0);
        let sv = (1.0 - y * y).sqrt() * (1.0 - taper * (1.0 - y) / 2.0);
        let c = (across / (sv * hr.x).max(1e-6)).clamp(-1.0, 1.0);
        hr.z * sv * (1.0 - c * c).sqrt()
    };
    // How far out its side is at `high`.
    let side = |high: f32| -> f32 {
        let y = ((high + drop) / hr.y).clamp(-1.0, 1.0);
        hr.x * (1.0 - y * y).sqrt() * (1.0 - taper * (1.0 - y) / 2.0)
    };
    // A feature sunk `sink` of its depth into the face.
    let feature = |b: &mut Build, across: f32, high: f32, r: Vec3, sink: f32, color: [f32; 3]| {
        let z = front(across, high);
        b.ball(
            hc + x * across + up * high + fwd * (z - r.z * sink),
            r,
            0.0,
            color,
            jh,
            8,
        );
    };
    let eye = slide(look.eye_size, 0.8, 1.25);
    let style = eye_style_of(look);
    let snout = muzzle_of(&look.muzzle);
    let compound = snout.as_ref().is_some_and(|m| m.compound);
    let bulging = snout.as_ref().is_some_and(|m| m.bulging);
    // Something egg-shaped on the face, its long way turned `tilt` up toward its outer end.
    let slanted =
        |b: &mut Build, s: f32, across: f32, high: f32, r: Vec3, tilt: f32, sink: f32, color: [f32; 3]| {
            let along = (x * tilt.cos() + up * (s * tilt.sin())).normalize();
            let z = front(across, high);
            b.egg(
                hc + x * across + up * high + fwd * (z - r.z * sink),
                r,
                along,
                fwd.cross(along).normalize() * -1.0,
                0.0,
                color,
                jh,
                8,
            );
        };
    for s in [-1.0f32, 1.0] {
        let iris = if s > 0.0 { c.other_eye } else { eyes };
        b.part = EYES_PART;
        let (ex, ey) = if lizard.is_some() {
            (s * h * 0.3, h * 0.12)
        } else {
            (s * h * 0.16, h * 0.02)
        };
        if compound {
            // Great glowing compound eyes on the sides of the head.
            b.glowing = true;
            let at = hc + x * (s * h * 0.36) + up * (h * 0.06) + fwd * (h * 0.2);
            b.ball(
                at,
                Vec3::new(h * 0.13, h * 0.17, h * 0.15),
                0.0,
                glow_of(iris),
                jh,
                10,
            );
            b.glowing = false;
        } else if bulging {
            // Eyes bulging up from the top of the head, each a slit glowing on its front.
            let at = hc + x * (s * h * 0.2) + up * (h * 0.4) + fwd * (h * 0.18);
            b.ball(at, Vec3::splat(h * 0.13), 0.0, skin, jh, 10);
            b.glowing = true;
            b.egg(
                at + fwd * (h * 0.11),
                Vec3::new(h * 0.07, h * 0.025, h * 0.03),
                x,
                up,
                0.0,
                glow_of(iris),
                jh,
                8,
            );
            b.glowing = false;
        } else if s > 0.0 && look.trappings.iter().any(|t| t == "void-eye") {
            // Given up: an empty socket, the starless dark in it ringed with dark red light.
            let r = h * 0.065 * eye;
            feature(b, ex, ey, Vec3::new(r * 1.2, r, r * 0.5), 0.55, shade(skin, 0.5));
            feature(
                b,
                ex,
                ey,
                Vec3::new(r, r * 0.85, r * 0.5),
                0.4,
                [0.01, 0.01, 0.015],
            );
            b.glowing = true;
            for k in 0..10 {
                let a = TAU * k as f32 / 10.0;
                feature(
                    b,
                    ex + a.cos() * r * 0.95,
                    ey + a.sin() * r * 0.8,
                    Vec3::splat(r * 0.14),
                    0.0,
                    cult::GLOW,
                );
            }
            b.glowing = false;
        } else if look.trappings.iter().any(|t| t == "lidless") {
            // Given up: the lids cut away, the eye staring round and wide, rimmed raw dark red.
            let r = h * 0.06 * eye;
            feature(
                b,
                ex,
                ey,
                Vec3::new(r * 1.25, r * 1.2, r * 0.6),
                0.5,
                cult::THREAD,
            );
            feature(
                b,
                ex,
                ey,
                Vec3::new(r * 1.05, r, r * 0.6),
                0.35,
                [0.93, 0.9, 0.86],
            );
            feature(
                b,
                ex,
                ey,
                Vec3::new(r * 0.3, r * 0.3, r * 0.5),
                -0.1,
                [0.02, 0.02, 0.02],
            );
        } else if look.trappings.iter().any(|t| t == "sewn-eyes") {
            // Given up: the lids sunk shut and sewn across with dark red thread.
            let r = h * 0.05 * eye;
            slanted(
                b,
                s,
                ex,
                ey,
                Vec3::new(r * 1.3, r * 0.7, r * 0.5),
                0.0,
                0.5,
                shade(skin, 0.6),
            );
            slanted(
                b,
                s,
                ex,
                ey,
                Vec3::new(r * 1.2, r * 0.12, r * 0.3),
                0.0,
                -0.2,
                shade(skin, 0.3),
            );
            for k in 0..3 {
                let across = ex + s * (k as f32 - 1.0) * r * 0.75;
                slanted(
                    b,
                    s,
                    across,
                    ey,
                    Vec3::new(r * 0.08, r * 0.5, r * 0.12),
                    0.0,
                    -0.9,
                    cult::THREAD,
                );
            }
        } else if style == "one" {
            // One eye only, in the middle of the brow, drawn after both sides.
        } else if style == "beady" {
            beady(b, &slanted, s, ex, ey + h * 0.01, h, eye, iris, skin);
        } else if style == "solid" {
            // One solid color glowing almost the whole eye, no white and no pupil, in a dark
            // socket under a heavy brow.
            let er = Vec3::new(h * 0.07, h * 0.042, h * 0.03) * eye;
            slanted(
                b,
                s,
                ex,
                ey,
                er * Vec3::new(1.25, 1.45, 1.0),
                0.22,
                0.55,
                shade(skin, 0.3),
            );
            // Its own color, glowing: brightened, a red would wash to pink.
            b.glowing = true;
            slanted(b, s, ex, ey, er, 0.22, 0.3, iris);
            b.glowing = false;
            slanted(
                b,
                s,
                s * h * 0.15,
                h * 0.1,
                Vec3::new(h * 0.13, h * 0.045, h * 0.06),
                0.3,
                0.3,
                shade(skin, 0.88),
            );
        } else if style == "slit" {
            // A reptile's: a round iris in a dark lid, a tall slit pupil and a glint, under a
            // ridge of brow.
            let er = Vec3::new(h * 0.07, h * 0.055, h * 0.035) * eye;
            slanted(
                b,
                s,
                ex,
                ey,
                er * Vec3::new(1.25, 1.3, 1.0),
                0.15,
                0.55,
                shade(skin, 0.45),
            );
            slanted(b, s, ex, ey, er, 0.15, 0.4, iris);
            feature(
                b,
                ex,
                ey,
                Vec3::new(er.x * 0.17, er.y * 0.85, er.z),
                0.25,
                [0.03, 0.02, 0.02],
            );
            feature(
                b,
                ex + s * er.x * 0.35,
                ey + er.y * 0.4,
                Vec3::splat(er.y * 0.22),
                -1.9,
                [0.97, 0.97, 0.95],
            );
            slanted(
                b,
                s,
                ex - s * h * 0.01,
                ey + er.y * 1.25,
                Vec3::new(h * 0.1, h * 0.035, h * 0.05),
                0.25,
                0.3,
                shade(skin, 0.88),
            );
        } else if style == "glare" {
            // A narrow slit glowing in a dark socket, slanting up and out under a heavy brow.
            let er = Vec3::new(h * 0.075, h * 0.024, h * 0.03) * eye;
            slanted(
                b,
                s,
                ex,
                ey,
                er * Vec3::new(1.35, 2.2, 1.0),
                0.3,
                0.55,
                shade(skin, 0.3),
            );
            b.glowing = true;
            slanted(b, s, ex, ey, er, 0.3, 0.25, glow_of(iris));
            b.glowing = false;
            slanted(
                b,
                s,
                s * h * 0.15,
                h * 0.1,
                Vec3::new(h * 0.13, h * 0.045, h * 0.06),
                0.35,
                0.3,
                shade(skin, 0.88),
            );
        } else {
            let er = Vec3::new(h * 0.05, h * 0.075, h * 0.035) * eye;
            // A dark rim round a colored iris, a dark pupil in it, and a white catchlight up and out.
            let dark = [0.05, 0.04, 0.04];
            feature(b, ex, ey, er * Vec3::new(1.18, 1.14, 1.0), 0.55, dark);
            feature(b, ex, ey, er, 0.4, iris);
            feature(b, ex, ey, er * Vec3::new(0.6, 0.6, 1.0), 0.15, dark);
            feature(
                b,
                ex + s * er.x * 0.3,
                ey + er.y * 0.4,
                er * 0.3,
                -1.9,
                [0.97, 0.97, 0.95],
            );
            feature(
                b,
                s * h * 0.16,
                h * 0.13,
                Vec3::new(h * 0.08, h * 0.022, h * 0.03),
                0.5,
                hair,
            );
        }
        b.part = EARS_PART;
        let cut = look.trappings.iter().any(|t| t == "no-ears")
            || (s > 0.0 && look.trappings.iter().any(|t| t == "one-ear"));
        if lizard.is_some() {
            // No ear, only its hole behind the eye.
            b.egg(
                hc + x * (s * side(h * 0.04) * 0.99) + up * (h * 0.04) - fwd * (h * 0.08),
                Vec3::new(h * 0.045, h * 0.035, h * 0.02),
                fwd,
                up,
                0.0,
                shade(skin, 0.35),
                jh,
                8,
            );
        } else if cut {
            // Cut away: a stump, healed over and sewn round in dark red.
            let at = hc + x * (s * side(-h * 0.02)) - up * (h * 0.02);
            b.ball(
                at,
                Vec3::new(h * 0.03, h * 0.08, h * 0.06),
                0.0,
                shade(skin, 0.8),
                jh,
                8,
            );
            for k in 0..4 {
                let y = (k as f32 / 3.0 - 0.5) * h * 0.14;
                b.ball(
                    at + x * (s * h * 0.03) + up * y,
                    Vec3::new(h * 0.012, h * 0.008, h * 0.03),
                    0.0,
                    cult::THREAD,
                    jh,
                    4,
                );
            }
        } else {
            ear(b, look, hc, h, s, side(-h * 0.02), shade(skin, 0.92));
        }
        b.part = HEAD_PART;
    }
    if style == "one" {
        beady(b, &slanted, 1.0, 0.0, h * 0.05, h, eye * 1.6, eyes, skin);
    }
    // A wrong eye opened in the face at `across` and `high`, `r` big, its dark red glowing.
    let wrong_eye = |b: &mut Build, across: f32, high: f32, r: f32| {
        feature(
            b,
            across,
            high,
            Vec3::new(r * 0.75, r * 1.25, r * 0.5),
            0.4,
            shade(skin, 0.4),
        );
        feature(
            b,
            across,
            high,
            Vec3::new(r * 0.6, r * 1.05, r * 0.5),
            0.2,
            [0.92, 0.9, 0.86],
        );
        b.glowing = true;
        feature(
            b,
            across,
            high,
            Vec3::new(r * 0.4, r * 0.45, r * 0.5),
            0.05,
            cult::GLOW,
        );
        b.glowing = false;
        feature(
            b,
            across,
            high,
            Vec3::new(r * 0.12, r * 0.35, r * 0.5),
            -0.15,
            [0.02, 0.02, 0.02],
        );
    };
    // A line of dots across the face from `a` to `b`, `r` thick.
    // A thin cord laid over the face from `a` to `z`, bent to it every few widths.
    let line = |b: &mut Build, a: (f32, f32), z: (f32, f32), r: f32, color: [f32; 3], glow: bool| {
        b.glowing = glow;
        let n = ((z.0 - a.0).hypot(z.1 - a.1) / (r * 6.0)).ceil().max(1.0) as usize;
        let points: Vec<Vec3> = (0..=n)
            .map(|k| {
                let f = k as f32 / n as f32;
                let (across, high) = (a.0 + (z.0 - a.0) * f, a.1 + (z.1 - a.1) * f);
                hc + x * across + up * high + fwd * (front(across, high) + r * 0.2)
            })
            .collect();
        b.cord(&points, 5, |_| r, color, jh);
        b.glowing = false;
    };
    // Each mark of what was given up is a part of its own.
    let marked = |b: &mut Build, t: &str| {
        let has = look.trappings.iter().any(|w| w == t);
        if has {
            b.part = b.own(t);
        }
        has
    };
    if marked(b, "brow-eye") {
        wrong_eye(b, 0.0, h * 0.2, h * 0.07);
    }
    if marked(b, "face-eyes") {
        for (a, y, r) in [
            (0.0f32, 0.24f32, 0.06f32),
            (-0.24, -0.1, 0.045),
            (0.22, -0.14, 0.04),
            (0.12, 0.3, 0.035),
        ] {
            wrong_eye(b, a * h, y * h, r * h);
        }
    }
    if marked(b, "carved-eye") {
        // An open eye cut into the brow, glowing in the cuts.
        let (cy, r) = (h * 0.27, h * 0.12);
        for e in [1.0f32, -1.0] {
            let pts: Vec<(f32, f32)> = (0..=6)
                .map(|k| {
                    let a = PI * k as f32 / 6.0;
                    (a.cos() * r, cy + e * a.sin() * r * 0.45)
                })
                .collect();
            for w in pts.windows(2) {
                line(b, w[0], w[1], h * 0.012, cult::GLOW, true);
            }
        }
        b.glowing = true;
        feature(b, 0.0, cy, Vec3::splat(h * 0.035), 0.0, cult::GLOW);
        b.glowing = false;
    }
    b.part = HORNS_PART;
    horns(b, look, hc, h, c.horn);
    b.part = HEAD_PART;
    if let Some(len) = lizard {
        b.part = MUZZLE_PART;
        reptile_head(b, hc, hr, h, len, skin);
        b.part = HEAD_PART;
    } else if let Some(m) = &snout {
        b.part = MUZZLE_PART;
        muzzle_parts(b, m, hc, hr.z, h, skin);
        b.part = HEAD_PART;
    } else {
        b.part = NOSE_PART;
        if look.trappings.iter().any(|t| t == "no-nose") {
            // Cut away: two slits where it was, healed flat.
            feature(
                b,
                0.0,
                -h * 0.08,
                Vec3::new(h * 0.06, h * 0.05, h * 0.02),
                0.3,
                shade(skin, 0.85),
            );
            for s in [-1.0f32, 1.0] {
                feature(
                    b,
                    s * h * 0.025,
                    -h * 0.09,
                    Vec3::new(h * 0.012, h * 0.03, h * 0.02),
                    -0.3,
                    [0.05, 0.03, 0.04],
                );
            }
        } else {
            nose(b, look, &feature, h, shade(skin, 0.95));
        }
        b.part = HEAD_PART;
    }
    b.part = MOUTH_PART;
    // A snout has its own mouth.
    let mouth_y = -h * 0.21;
    if snout.is_none() {
        // The mouth: a line of small sunk dots along its expression's curve, thicker and tinted for
        // full lips; a grin opens, with teeth.
        let (thick, lip) = match look.lips.as_str() {
            "thin" => (0.012, shade(skin, 0.35)),
            "full" => (0.026, [skin[0] * 0.75, skin[1] * 0.42, skin[2] * 0.42]),
            _ => (0.018, shade(skin, 0.35)),
        };
        let curve = |u: f32| -> f32 {
            h * match look.expression.as_str() {
                "smile" | "grin" => 0.035 * u * u,
                "frown" => -0.03 * u * u,
                "smirk" => 0.045 * u.max(0.0).powi(2) - 0.008 * u,
                _ => 0.0,
            }
        };
        let dots = 7;
        for i in 0..dots {
            let u = i as f32 / (dots - 1) as f32 * 2.0 - 1.0;
            feature(
                b,
                u * h * 0.1,
                mouth_y + curve(u),
                Vec3::new(h * 0.032, h * thick, h * 0.02),
                0.3,
                lip,
            );
        }
        if look.expression == "grin" {
            feature(
                b,
                0.0,
                mouth_y + h * 0.012,
                Vec3::new(h * 0.085, h * 0.03, h * 0.022),
                0.35,
                shade(skin, 0.3),
            );
            feature(
                b,
                0.0,
                mouth_y + h * 0.022,
                Vec3::new(h * 0.07, h * 0.016, h * 0.022),
                0.25,
                [0.95, 0.93, 0.88],
            );
        }
    }
    if look.trappings.iter().any(|t| t == "sewn-mouth") {
        // Given up: the mouth sewn shut with dark red thread.
        for k in 0..6 {
            let across = (k as f32 / 5.0 - 0.5) * h * 0.22;
            feature(
                b,
                across,
                mouth_y,
                Vec3::new(h * 0.008, h * 0.035, h * 0.012),
                -0.6,
                cult::THREAD,
            );
        }
    }
    // Tusks rise from the lower jaw past the corners of the mouth.
    let tusk = match look.tusks.as_str() {
        "small" => 0.11,
        "large" => 0.2,
        "cheek" => 0.12,
        _ => 0.0,
    };
    b.part = TUSKS_PART;
    if look.tusks == "cheek" && snout.is_none() {
        // Small tusks curving out from the cheekbones.
        for s in [-1.0f32, 1.0] {
            let (across, high) = (s * h * 0.29, -h * 0.07);
            let base = hc + x * across + up * high + fwd * (front(across, high) - h * 0.015);
            let pts = [
                base,
                base + (x * (s * 0.9) + fwd * 0.4 + up * 0.05) * (h * 0.06),
                base + (x * (s * 1.1) + fwd * 0.35 + up * 0.55) * (h * 0.11),
            ];
            chain(b, &pts, h * 0.024, h * 0.006, c.horn, jh);
        }
    } else if tusk > 0.0 {
        let ivory = c.horn;
        for s in [-1.0f32, 1.0] {
            let (across, high) = (s * h * 0.12, mouth_y - h * 0.03);
            // A snout's tusks come out of the sides of its jaw.
            let base = match &snout {
                Some(_) => hc + x * (s * h * 0.2) - up * (h * 0.24) + fwd * (hr.z * 1.6),
                None => hc + x * across + up * high + fwd * (front(across, high) - h * 0.02),
            };
            let tip = base + (up * 1.0 + fwd * 0.35 + x * (s * 0.25)).normalize() * (h * tusk);
            cone(b, base, tip, h * tusk * 0.28, h * tusk * 0.28, ivory, jh);
        }
    }
    // The beard, in the hair's color, round the jaw below the mouth.
    b.part = BEARD_PART;
    let mustache = |b: &mut Build, up_ends: f32| {
        for s in [-1.0f32, 1.0] {
            feature(
                b,
                s * h * 0.08,
                -h * 0.155,
                Vec3::new(h * 0.085, h * 0.032, h * 0.04),
                0.35,
                hair,
            );
            // Each end sweeps out along the cheek and turns up to a fine point.
            if up_ends > 0.0 {
                let ends = [
                    (0.15, -0.16, 0.04),
                    (0.2, -0.155, 0.034),
                    (0.235, -0.135, 0.028),
                    (0.25, -0.105, 0.022),
                ];
                for (across, high, r) in ends {
                    feature(
                        b,
                        s * h * across,
                        h * high,
                        Vec3::new(h * r, h * r * 0.9, h * r),
                        0.1,
                        hair,
                    );
                }
            }
        }
    };
    // A full beard round the jaw, rising in front of the ears to meet the hair.
    let bald = look.hair == "bald";
    let jaw = |b: &mut Build| {
        b.ball(
            hc + up * (-h * 0.3) + fwd * (h * 0.08),
            Vec3::new(h * 0.46, h * 0.24, h * 0.3),
            0.3,
            hair,
            jh,
            12,
        );
        let top = if bald { -h * 0.02 } else { h * 0.06 };
        for s in [-1.0f32, 1.0] {
            let low = -h * 0.2;
            let mid = (top + low) / 2.0;
            b.ball(
                hc + x * (s * side(mid) * 0.93) + up * mid + fwd * (h * 0.09),
                Vec3::new(h * 0.07, (top - low) / 2.0 + h * 0.04, h * 0.11),
                0.0,
                hair,
                jh,
                8,
            );
        }
    };
    match look.beard.as_str() {
        "goatee" => {
            mustache(b, 0.0);
            feature(
                b,
                0.0,
                -h * 0.33,
                Vec3::new(h * 0.1, h * 0.11, h * 0.07),
                0.3,
                hair,
            );
        }
        "handlebar" => mustache(b, 0.04),
        "full" => {
            mustache(b, 0.0);
            jaw(b);
        }
        // A full beard with three short braids hanging from the chin, each tied off.
        "braided" => {
            mustache(b, 0.0);
            jaw(b);
            for k in [-1.0f32, 0.0, 1.0] {
                let start = hc + x * (k * h * 0.13) + up * (-h * 0.46) + fwd * (h * (0.24 - 0.04 * k.abs()));
                for i in 0..3 {
                    let at = start - up * (h * 0.075 * i as f32) + fwd * (h * 0.012 * i as f32);
                    b.ball(
                        at,
                        Vec3::new(h * 0.055, h * 0.05, h * 0.05),
                        0.0,
                        shade(hair, 1.0 - 0.06 * (i % 2) as f32),
                        jh,
                        8,
                    );
                }
                let tie = start - up * (h * 0.21) + fwd * (h * 0.036);
                b.ball(
                    tie,
                    Vec3::new(h * 0.04, h * 0.025, h * 0.04),
                    0.0,
                    shade(hair, 0.55),
                    jh,
                    6,
                );
                b.ball(
                    tie - up * (h * 0.045),
                    Vec3::new(h * 0.035, h * 0.04, h * 0.035),
                    0.3,
                    hair,
                    jh,
                    6,
                );
            }
        }
        "long" => {
            mustache(b, 0.0);
            jaw(b);
            b.ball(
                hc + up * (-h * 0.56) + fwd * (h * 0.12),
                Vec3::new(h * 0.3, h * 0.34, h * 0.2),
                0.5,
                hair,
                jh,
                10,
            );
        }
        _ => {}
    }
    b.part = HEAD_PART;
    // Face markings and wear: glasses, sideburns, a scar, an eyepatch and war paint.
    let wears = |what: &str| look.face.iter().any(|f| f == what);
    let (eye_x, eye_y) = (h * 0.16, h * 0.02);
    b.part = GLASSES_PART;
    if wears("glasses") {
        let frame = [0.12, 0.1, 0.09];
        for s in [-1.0f32, 1.0] {
            let at = hc + x * (s * eye_x) + up * eye_y + fwd * (front(s * eye_x, eye_y) + h * 0.015);
            b.tube(
                at,
                at + fwd * (h * 0.02),
                up,
                10,
                &[0.0, 1.0],
                move |_| (h * 0.1, h * 0.085),
                move |_| frame,
                move |_| one(jh),
                false,
            );
        }
        let bridge = hc + up * (eye_y + h * 0.02) + fwd * (front(0.0, eye_y) + h * 0.02);
        b.ball(
            bridge,
            Vec3::new(h * 0.07, h * 0.012, h * 0.012),
            0.0,
            frame,
            jh,
            6,
        );
    }
    b.part = SIDEBURNS_PART;
    if wears("sideburns") && look.hair != "bald" {
        for s in [-1.0f32, 1.0] {
            let mid = -h * 0.06;
            b.ball(
                hc + x * (s * side(mid) * 0.95) + up * mid + fwd * (h * 0.09),
                Vec3::new(h * 0.06, h * 0.14, h * 0.09),
                0.0,
                hair,
                jh,
                8,
            );
        }
    }
    b.part = SCAR_PART;
    if wears("scar") {
        let scar = [skin[0] * 0.55, skin[1] * 0.3, skin[2] * 0.3];
        for i in 0..5 {
            let t = i as f32 / 4.0;
            feature(
                b,
                -h * (0.08 + 0.14 * t),
                h * (0.1 - 0.24 * t),
                Vec3::new(h * 0.032, h * 0.032, h * 0.02),
                0.3,
                scar,
            );
        }
    }
    b.part = EYEPATCH_PART;
    if wears("eyepatch") {
        let patch = [0.08, 0.07, 0.06];
        feature(
            b,
            -eye_x,
            eye_y,
            Vec3::new(h * 0.1, h * 0.09, h * 0.04),
            0.25,
            patch,
        );
        // Its strap runs round the head, rising over the brow toward the far side.
        b.tube(
            hc + up * (eye_y + h * 0.03) - up * (h * 0.015),
            hc + up * (eye_y + h * 0.03) + up * (h * 0.015),
            x,
            16,
            &[0.0, 1.0],
            move |_| (side(eye_y) * 1.03, h * 0.47),
            move |_| patch,
            move |_| one(jh),
            false,
        );
    }
    b.part = WARPAINT_PART;
    if wears("warpaint") {
        let paint = c.paint;
        for s in [-1.0f32, 1.0] {
            for k in 0..2 {
                let y = -h * (0.06 + 0.06 * k as f32);
                feature(
                    b,
                    s * h * 0.2,
                    y,
                    Vec3::new(h * 0.07, h * 0.016, h * 0.02),
                    0.4,
                    paint,
                );
            }
        }
    }
    // Jewelry: earrings, a necklace, and a crown over the hair unless something's worn there.
    let has = |what: &str| look.jewelry.iter().any(|j| j == what);
    let metal = c.metal;
    b.part = EARRINGS_PART;
    if has("earrings") {
        for s in [-1.0f32, 1.0] {
            let ear_high = -h * 0.02;
            b.ball(
                hc + x * (s * side(ear_high) * 1.02) + up * (ear_high - h * 0.13),
                Vec3::splat(h * 0.035),
                0.0,
                metal,
                jh,
                6,
            );
        }
    }
    b.part = CROWN_PART;
    if has("crown") && helm.is_none() {
        let base = hc + up * (h * 0.3);
        b.tube(
            base,
            base + up * (h * 0.12),
            x,
            14,
            &[0.0, 1.0],
            move |f| (h * (0.47 + 0.02 * f), h * (0.47 + 0.02 * f)),
            move |_| metal,
            move |_| one(jh),
            false,
        );
        b.ball(
            base + up * (h * 0.06) + fwd * (h * 0.49),
            Vec3::splat(h * 0.04),
            0.0,
            c.paint,
            jh,
            6,
        );
        // Its points round the rim.
        for k in 0..6 {
            let a = TAU * (k as f32 + 0.5) / 6.0;
            let out = Vec3::new(a.sin(), 0.0, a.cos()) * (h * 0.48);
            b.ball(
                base + up * (h * 0.15) + out,
                Vec3::new(h * 0.04, h * 0.06, h * 0.04),
                0.6,
                metal,
                jh,
                6,
            );
        }
    }
    b.part = HEAD_PART;
    // A coif or a helm covers the hair; a hat sits over it.
    let covered = is(helm, Kind::Chain) || is(helm, Kind::Plate);
    if !covered {
        hair_parts(b, look, hc, h, hair);
    }
    if let Some(p) = helm {
        b.part = p.part;
        b.region = HEAD;
        headwear(b, j, p, hc, h);
        // A savage helm or hat has a crest of bone spikes.
        if p.style == Style::Savage {
            for a in [-0.55f32, 0.0, 0.55] {
                let out = up * a.cos() - fwd * a.sin();
                b.spike(hc + out * (h * 0.52), out, h * 0.32, h * 0.08, jh);
            }
        }
        b.part = HEAD_PART;
        b.region = BODY;
    }
}

/// What's worn on a head `h` tall round its middle `hc`: a soft cloth hat, a brimmed leather
/// one, a mail coif or an open-faced helm.
fn headwear(b: &mut Build, j: &Joints, p: Piece, hc: Vec3, h: f32) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let (jh, s3) = (bone("head"), bone("spine_03"));
    match p.kind {
        Kind::Cloth => {
            b.ball(
                hc + up * (h * 0.3) - fwd * (h * 0.12),
                Vec3::new(h * 0.53, h * 0.36, h * 0.53),
                0.0,
                p.main,
                jh,
                12,
            );
            b.tube(
                hc + up * (h * 0.1),
                hc + up * (h * 0.2),
                x,
                14,
                &[0.0, 1.0],
                move |_| (h * 0.5, h * 0.5),
                move |_| p.trim,
                move |_| one(jh),
                false,
            );
        }
        Kind::Leather => {
            let brim = hc + up * (h * 0.16);
            b.tube(
                brim,
                brim + up * (h * 0.5),
                x,
                12,
                &[0.0, 0.2, 0.8, 1.0],
                move |f| {
                    let r = h * (0.5 - 0.1 * f);
                    (r, r)
                },
                move |f| if f < 0.2 { p.trim } else { p.main },
                move |_| one(jh),
                true,
            );
            b.tube(
                brim - up * (h * 0.025),
                brim + up * (h * 0.025),
                x,
                16,
                &[0.0, 1.0],
                move |_| (h * 0.82, h * 0.82),
                move |_| shade(p.main, 0.9),
                move |_| one(jh),
                true,
            );
        }
        Kind::Chain => {
            b.mail = true;
            b.ball(
                hc + up * (h * 0.06) - fwd * (h * 0.15),
                Vec3::new(h * 0.55, h * 0.6, h * 0.54),
                0.2,
                p.main,
                jh,
                14,
            );
            // It hangs to the shoulders round the neck.
            b.tube(
                j.head + up * (h * 0.15),
                j.head - up * 0.25,
                x,
                12,
                &[0.0, 0.5, 1.0],
                move |f| (h * (0.32 + 0.2 * f), h * (0.3 + 0.12 * f)),
                move |_| p.main,
                move |f| if f < 0.5 { one(jh) } else { two(jh, s3, 0.4) },
                false,
            );
            b.mail = false;
        }
        Kind::Plate => {
            b.ball(
                hc + up * (h * 0.24) - fwd * (h * 0.06),
                Vec3::new(h * 0.53, h * 0.42, h * 0.53),
                0.0,
                p.main,
                jh,
                14,
            );
            // A brow band, cheek guards and a guard over the back of the neck.
            b.tube(
                hc + up * (h * 0.12),
                hc + up * (h * 0.22),
                x,
                14,
                &[0.0, 1.0],
                move |_| (h * 0.51, h * 0.51),
                move |_| p.trim,
                move |_| one(jh),
                false,
            );
            for s in [-1.0f32, 1.0] {
                b.ball(
                    hc + x * (s * h * 0.4) - up * (h * 0.04) + fwd * (h * 0.04),
                    Vec3::new(h * 0.07, h * 0.3, h * 0.3),
                    0.55,
                    p.main,
                    jh,
                    10,
                );
            }
            b.ball(
                hc - up * (h * 0.14) - fwd * (h * 0.32),
                Vec3::new(h * 0.44, h * 0.32, h * 0.24),
                0.2,
                p.main,
                jh,
                12,
            );
        }
    }
}

/// A head's hair, by its style, round the head's middle `hc` for a head `h` tall.
/// Puts something on the face: across and up from the head's middle, its radii, how far it's
/// sunk into the face and its color.
type Feature<'a> = dyn Fn(&mut Build, f32, f32, Vec3, f32, [f32; 3]) + 'a;

/// A color as it glows: brightened, so it reads lit in the dark. It's a share of the color, no
/// channel past 1, so a model can paint it from any look's color.
fn glow_of(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| (v * 1.9).min(1.0))
}

/// A tapering shape from `base` to a point at `tip`, `w` wide and `d` deep at its root.
fn cone(b: &mut Build, base: Vec3, tip: Vec3, w: f32, d: f32, color: [f32; 3], bone: u16) {
    let dir = (tip - base).normalize();
    let side = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    b.tube(
        base,
        tip,
        side,
        6,
        &[0.0, 0.5, 1.0],
        move |f| (w * (1.0 - f) + 0.003, d * (1.0 - f) + 0.003),
        move |_| color,
        move |_| one(bone),
        true,
    );
}

/// An ear on side `s` of a head `h` tall round `hc`, its side `out` from the middle: round, a
/// point up and back (pointed, peaked, tipped), a long point out to the side and back (long,
/// swept, leaf, lofty, trailing), or a bear's round ear high on the head.
fn ear(b: &mut Build, look: &Look, hc: Vec3, h: f32, s: f32, out: f32, color: [f32; 3]) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let jh = bone("head");
    let root = hc + x * (s * out * 0.97) + up * (-h * 0.02);
    let point = |len: f32, way: Vec3| (root, root + way.normalize() * (h * len));
    let (base, tip) = match look.ears.as_str() {
        "pointed" | "peaked" | "tipped" => point(0.3, x * s * 0.6 + up * 1.0 - fwd * 0.5),
        "long" | "swept" | "leaf" | "lofty" | "trailing" => point(0.55, x * s * 1.0 + up * 0.35 - fwd * 0.45),
        // A bat's: broad, standing up and out, dark inside.
        "bat" => {
            let way = (x * s * 0.8 + up * 0.9 - fwd * 0.2).normalize();
            let at = root + way * (h * 0.32);
            let flat = way.cross(fwd).normalize();
            b.egg(
                at,
                Vec3::new(h * 0.24, h * 0.34, h * 0.035),
                flat,
                way,
                0.5,
                color,
                jh,
                10,
            );
            b.egg(
                at + fwd * (h * 0.02),
                Vec3::new(h * 0.15, h * 0.24, h * 0.03),
                flat,
                way,
                0.5,
                shade(color, 0.55),
                jh,
                8,
            );
            return;
        }
        "bear" => {
            let at = hc + x * (s * h * 0.3) + up * (h * 0.42) - fwd * (h * 0.05);
            b.ball(at, Vec3::new(h * 0.12, h * 0.12, h * 0.06), 0.0, color, jh, 8);
            return;
        }
        _ => {
            b.ball(root, Vec3::new(h * 0.05, h * 0.1, h * 0.07), 0.0, color, jh, 6);
            return;
        }
    };
    cone(b, base, tip, h * 0.09, h * 0.035, color, jh);
}

/// The nose, between the eyes and the mouth: a person's, a broad flat one, a long hooked one, a
/// bulbous one, a large one or a snake's.
fn nose(b: &mut Build, look: &Look, feature: &Feature, h: f32, color: [f32; 3]) {
    // A snake's: hardly a bump, two slits for nostrils.
    if look.nose == "snake" {
        feature(
            b,
            0.0,
            -h * 0.08,
            Vec3::new(h * 0.05, h * 0.045, h * 0.02),
            0.2,
            color,
        );
        for s in [-1.0f32, 1.0] {
            feature(
                b,
                s * h * 0.022,
                -h * 0.09,
                Vec3::new(h * 0.01, h * 0.025, h * 0.02),
                -0.4,
                shade(color, 0.25),
            );
        }
        return;
    }
    let r = match look.nose.as_str() {
        "broad" => Vec3::new(h * 0.1, h * 0.065, h * 0.045),
        "bulbous" => Vec3::new(h * 0.08, h * 0.08, h * 0.075),
        "large" => Vec3::new(h * 0.07, h * 0.1, h * 0.065),
        "long" => Vec3::new(h * 0.05, h * 0.07, h * 0.06),
        _ => Vec3::new(h * 0.055, h * 0.08, h * 0.05),
    };
    // A troll's hangs from between the eyes to past the mouth, a great lump at its end.
    if look.nose == "troll" {
        feature(
            b,
            0.0,
            -h * 0.04,
            Vec3::new(h * 0.09, h * 0.12, h * 0.1),
            0.1,
            color,
        );
        feature(
            b,
            0.0,
            -h * 0.17,
            Vec3::new(h * 0.11, h * 0.13, h * 0.16),
            -0.9,
            color,
        );
        feature(
            b,
            0.0,
            -h * 0.3,
            Vec3::new(h * 0.16, h * 0.15, h * 0.15),
            -1.8,
            color,
        );
        return;
    }
    // A flat one barely rises from the face, two slits for nostrils.
    if look.nose == "flat" {
        feature(
            b,
            0.0,
            -h * 0.08,
            Vec3::new(h * 0.075, h * 0.04, h * 0.02),
            0.55,
            color,
        );
        for s in [-1.0f32, 1.0] {
            feature(
                b,
                s * h * 0.028,
                -h * 0.1,
                Vec3::new(h * 0.011, h * 0.026, h * 0.012),
                0.2,
                [0.08, 0.04, 0.04],
            );
        }
        return;
    }
    feature(b, 0.0, -h * 0.09, r, 0.5, color);
    // A long nose reaches on out and down to a hooked tip.
    if look.nose == "long" {
        feature(
            b,
            0.0,
            -h * 0.13,
            Vec3::new(h * 0.045, h * 0.05, h * 0.06),
            -1.2,
            color,
        );
        feature(
            b,
            0.0,
            -h * 0.16,
            Vec3::new(h * 0.035, h * 0.035, h * 0.04),
            -2.0,
            color,
        );
    }
}

/// A snout out from the middle of the face, as the old client shapes them: rings of [forward,
/// up, across, deep] for its upper part and its lower jaw, in the old head's units (a quarter of
/// its depth from the middle to the face), whether it shows fangs, its nose (`dark` at the tip,
/// `pad` flat over the end), and whether it has mandibles, compound eyes at the sides, or eyes
/// bulging from the top of the head.
struct Muzzle {
    upper: &'static [[f32; 4]],
    lower: &'static [[f32; 4]],
    teeth: bool,
    nose: &'static str,
    mandibles: bool,
    compound: bool,
    bulging: bool,
}

const fn snout(upper: &'static [[f32; 4]], lower: &'static [[f32; 4]]) -> Muzzle {
    Muzzle {
        upper,
        lower,
        teeth: false,
        nose: "",
        mandibles: false,
        compound: false,
        bulging: false,
    }
}

fn muzzle_of(kind: &str) -> Option<Muzzle> {
    Some(match kind {
        "canine" => Muzzle {
            teeth: true,
            nose: "dark",
            ..snout(
                &[
                    [0.25, 0.23, 0.25, 0.21],
                    [0.5, 0.2, 0.2, 0.16],
                    [0.74, 0.17, 0.14, 0.11],
                    [0.88, 0.17, 0.09, 0.08],
                ],
                &[[0.25, 0.05, 0.2, 0.08], [0.75, 0.06, 0.1, 0.05]],
            )
        },
        "reptile" | "dragon" | "snub" => Muzzle {
            teeth: true,
            ..snout(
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
            ..snout(
                &[
                    [0.25, 0.18, 0.27, 0.24],
                    [0.42, 0.14, 0.26, 0.2],
                    [0.58, 0.11, 0.22, 0.16],
                ],
                &[[0.25, 0.0, 0.18, 0.08], [0.48, 0.0, 0.14, 0.06]],
            )
        },
        "frog" => Muzzle {
            bulging: true,
            ..snout(
                &[
                    [0.2, 0.16, 0.38, 0.15],
                    [0.4, 0.14, 0.33, 0.11],
                    [0.54, 0.13, 0.22, 0.07],
                ],
                &[[0.2, 0.04, 0.36, 0.08], [0.5, 0.06, 0.24, 0.05]],
            )
        },
        "boar" => Muzzle {
            nose: "pad",
            ..snout(
                &[
                    [0.25, 0.2, 0.27, 0.22],
                    [0.45, 0.16, 0.22, 0.18],
                    [0.62, 0.14, 0.17, 0.15],
                    [0.7, 0.14, 0.15, 0.14],
                ],
                &[[0.25, 0.02, 0.18, 0.08], [0.55, 0.04, 0.12, 0.05]],
            )
        },
        "bear" => Muzzle {
            teeth: true,
            nose: "dark",
            ..snout(
                &[
                    [0.25, 0.22, 0.28, 0.23],
                    [0.45, 0.19, 0.21, 0.17],
                    [0.6, 0.17, 0.14, 0.12],
                    [0.68, 0.17, 0.1, 0.09],
                ],
                &[[0.25, 0.04, 0.2, 0.08], [0.6, 0.06, 0.11, 0.05]],
            )
        },
        "insect" => Muzzle {
            mandibles: true,
            compound: true,
            ..snout(
                &[[0.2, 0.2, 0.2, 0.16], [0.34, 0.16, 0.13, 0.1]],
                &[[0.2, 0.04, 0.14, 0.06], [0.3, 0.05, 0.1, 0.04]],
            )
        },
        _ => return None,
    })
}

/// How far a reptile's snout runs out past its face, in its head's heights, for a muzzle that is a
/// reptile's whole head.
fn reptile_snout(kind: &str) -> Option<f32> {
    match kind {
        "reptile" | "dragon" => Some(0.5),
        "snub" => Some(0.3),
        _ => None,
    }
}

/// A reptile's belly and throat: its skin, paler and yellower.
fn belly(skin: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| skin[k] * 0.72 + [0.9, 0.85, 0.7][k] * 0.28)
}

/// A reptile's snout, run out of the front of a head `h` tall round `hc`, `hr` its egg's radii, `len`
/// heights past its face: one long wedge from the brow, flat on top and narrowing to the nostrils,
/// over a lower jaw paler as a belly is, the mouth a dark line along each side with small teeth
/// under it.
fn reptile_head(b: &mut Build, hc: Vec3, hr: Vec3, h: f32, len: f32, skin: [f32; 3]) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let jh = bone("head");
    let pale = belly(skin);
    let ease = |f: f32| 1.0 - (1.0 - f) * (1.0 - f);
    // The upper snout, from inside the head to its tip.
    let (a, z) = (
        hc + fwd * (h * 0.06),
        hc + fwd * (hr.z + len * h) - up * (h * 0.12),
    );
    let upper = move |f: f32| {
        let t = ease(f);
        (h * (0.37 - 0.22 * t), h * (0.3 - 0.19 * t))
    };
    // The brow between the eyes, running the skull's line down onto the snout.
    b.egg(
        hc + fwd * (h * 0.22) + up * (h * 0.17),
        Vec3::new(h * 0.26, h * 0.2, h * 0.3),
        x,
        (up * 0.8 + fwd * 0.6).normalize(),
        0.0,
        skin,
        jh,
        12,
    );
    let along = |f: f32| a + (z - a) * f;
    b.tube(
        a,
        z,
        x,
        12,
        &[0.0, 0.2, 0.4, 0.6, 0.8, 0.92, 1.0],
        upper,
        move |_| skin,
        move |_| one(jh),
        true,
    );
    // The lower jaw, under it from the throat.
    let (la, lz) = (
        hc - up * (h * 0.24) + fwd * (h * 0.02),
        z - up * (h * 0.07) - fwd * (h * 0.03),
    );
    b.tube(
        la,
        lz,
        x,
        12,
        &[0.0, 0.3, 0.6, 0.85, 1.0],
        move |f: f32| {
            let t = ease(f);
            (h * (0.31 - 0.18 * t), h * (0.16 - 0.09 * t))
        },
        move |_| pale,
        move |_| one(jh),
        true,
    );
    // Its tip rounded off, a little blunt above the nostrils.
    let (rx, ry) = upper(1.0);
    b.egg(
        z - fwd * (ry * 0.2),
        Vec3::new(rx * 1.02, ry * 1.05, ry * 1.1),
        x,
        up,
        0.0,
        skin,
        jh,
        10,
    );
    let dark = shade(skin, 0.3);
    for s in [-1.0f32, 1.0] {
        // The mouth's line along the side, from the hinge behind the eye nearly to the tip.
        let mouth: Vec<Vec3> = (0..=6)
            .map(|i| {
                let f = 0.15 + 0.8 * i as f32 / 6.0;
                let (rx, ry) = upper(f);
                along(f) + x * (s * rx * 0.86) - up * (ry * 0.55)
            })
            .collect();
        chain(b, &mouth, h * 0.016, h * 0.01, dark, jh);
        // Small teeth along it.
        for p in mouth.iter().skip(2).step_by(1).take(4) {
            cone(
                b,
                *p,
                *p - up * (h * 0.045) + fwd * (h * 0.005),
                h * 0.018,
                h * 0.018,
                [0.92, 0.9, 0.82],
                jh,
            );
        }
        // A nostril on top near the tip.
        let (rx, ry) = upper(0.93);
        b.ball(
            along(0.93) + x * (s * rx * 0.45) + up * (ry * 0.75),
            Vec3::new(h * 0.022, h * 0.014, h * 0.03),
            0.0,
            dark,
            jh,
            6,
        );
    }
}

/// A muzzle on a head `h` tall round `hc`, `depth` from its middle to the face: its snout and
/// jaw, fangs, nose and mandibles. Returns where its tip is.
fn muzzle_parts(b: &mut Build, m: &Muzzle, hc: Vec3, depth: f32, h: f32, skin: [f32; 3]) -> Vec3 {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let jh = bone("head");
    // The old head's units, and the height of its middle above its joint in them.
    // Our heads are bigger for their bodies than the old client's, so its snouts are scaled
    // down to suit them, and set lower, under the eyes.
    let k = 0.62 * depth / 0.25;
    let root = depth * 0.35;
    let at = |r: [f32; 4]| hc + fwd * (root + r[0] * k) + up * ((r[1] - 0.27) * k - h * 0.1);
    let part = |b: &mut Build, rings: &'static [[f32; 4]], color: [f32; 3]| {
        let (a, z) = (at(rings[0]), at(rings[rings.len() - 1]));
        let span = (rings[rings.len() - 1][0] - rings[0][0]).max(1e-3);
        let fs: Vec<f32> = rings.iter().map(|r| (r[0] - rings[0][0]) / span).collect();
        let radius = move |f: f32| {
            let i = fs.iter().rposition(|&g| g <= f).unwrap_or(0).min(rings.len() - 2);
            let (f0, f1) = (fs[i], fs[i + 1]);
            let t = ((f - f0) / (f1 - f0).max(1e-6)).clamp(0.0, 1.0);
            let lerp = |j: usize| (rings[i][j] + (rings[i + 1][j] - rings[i][j]) * t) * k;
            (lerp(2), lerp(3))
        };
        let fs2: Vec<f32> = rings.iter().map(|r| (r[0] - rings[0][0]) / span).collect();
        b.tube(a, z, x, 10, &fs2, radius, move |_| color, move |_| one(jh), true);
    };
    part(b, m.upper, shade(skin, 0.97));
    part(b, m.lower, shade(skin, 0.85));
    let last = m.upper[m.upper.len() - 1];
    let tip = at(last) + fwd * (last[3] * k * 0.6);
    // Fangs down from the upper jaw's edge, near its end.
    if m.teeth {
        for s in [-1.0f32, 1.0] {
            let r = m.upper[m.upper.len() - 2];
            let base = at(r) + x * (s * r[2] * k * 0.6) - up * (r[3] * k * 0.7);
            cone(
                b,
                base,
                base - up * (h * 0.09) + fwd * (h * 0.01),
                h * 0.025,
                h * 0.025,
                [0.94, 0.92, 0.85],
                jh,
            );
        }
    }
    match m.nose {
        "dark" => b.ball(
            at(last) + up * (last[3] * k * 0.6) + fwd * (last[3] * k * 0.4),
            Vec3::new(last[2] * k * 0.8, last[3] * k * 0.55, last[3] * k * 0.5),
            0.0,
            [0.08, 0.06, 0.06],
            jh,
            8,
        ),
        "pad" => {
            let pad = at(last) + fwd * (last[3] * k * 0.2);
            b.ball(
                pad,
                Vec3::new(last[2] * k * 0.95, last[3] * k * 0.85, last[3] * k * 0.45),
                0.0,
                shade(skin, 0.75),
                jh,
                10,
            );
            for s in [-1.0f32, 1.0] {
                b.ball(
                    pad + x * (s * last[2] * k * 0.4) + fwd * (last[3] * k * 0.35),
                    Vec3::splat(last[3] * k * 0.18),
                    0.0,
                    [0.1, 0.07, 0.07],
                    jh,
                    6,
                );
            }
        }
        _ => {}
    }
    // Mandibles: a pair of hooks from the sides of the mouth, curving forward and in.
    if m.mandibles {
        for s in [-1.0f32, 1.0] {
            let r = m.lower[0];
            let root = at(r) + x * (s * r[2] * k);
            let mid = root + fwd * (h * 0.15) + x * (s * h * 0.06);
            cone(b, root, mid, h * 0.05, h * 0.04, shade(skin, 0.6), jh);
            b.ball(mid, Vec3::splat(h * 0.035), 0.0, shade(skin, 0.6), jh, 6);
            cone(
                b,
                mid,
                mid + fwd * (h * 0.08) - x * (s * h * 0.1),
                h * 0.035,
                h * 0.03,
                shade(skin, 0.6),
                jh,
            );
        }
    }
    tip
}

/// A tapering chain through `points`, `r0` round at the first and `r1` at the last, a ball at
/// each joint so its bends don't open.
fn chain(b: &mut Build, points: &[Vec3], r0: f32, r1: f32, color: [f32; 3], bone: u16) {
    let n = points.len() - 1;
    let r = |i: usize| r0 + (r1 - r0) * i as f32 / n as f32;
    for i in 0..n {
        let (a, z) = (points[i], points[i + 1]);
        let dir = (z - a).normalize();
        let side = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let (ra, rz) = (r(i), r(i + 1));
        b.tube(
            a,
            z,
            side,
            6,
            &[0.0, 1.0],
            move |f| {
                let w = ra + (rz - ra) * f;
                (w, w)
            },
            move |_| color,
            move |_| one(bone),
            i + 1 == n,
        );
        if i > 0 {
            b.ball(a, Vec3::splat(ra), 0.0, color, bone, 6);
        }
    }
}

/// Horns on a head `h` tall round `hc`: short points, long ones swept back, a bull's out and up,
/// a ram's curled round beside the head, antennae, or branching antlers.
fn horns(b: &mut Build, look: &Look, hc: Vec3, h: f32, color: [f32; 3]) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let jh = bone("head");
    for s in [-1.0f32, 1.0] {
        let side = x * s;
        // Where each kind grows from, on the top of the head toward the front.
        let top = hc + side * (h * 0.2) + up * (h * 0.36) + fwd * (h * 0.12);
        let p = |v: Vec3| top + v * h;
        match look.horns.as_str() {
            "small" => chain(
                b,
                &[
                    top,
                    p(side * 0.06 + up * 0.12 - fwd * 0.04),
                    p(side * 0.08 + up * 0.2 - fwd * 0.1),
                ],
                h * 0.06,
                h * 0.01,
                color,
                jh,
            ),
            "swept" => chain(
                b,
                &[
                    top,
                    p(side * 0.06 + up * 0.16 - fwd * 0.1),
                    p(side * 0.12 + up * 0.26 - fwd * 0.3),
                    p(side * 0.16 + up * 0.28 - fwd * 0.52),
                ],
                h * 0.08,
                h * 0.012,
                color,
                jh,
            ),
            "bull" => {
                let root = hc + side * (h * 0.36) + up * (h * 0.26);
                let q = |v: Vec3| root + v * h;
                chain(
                    b,
                    &[
                        root,
                        q(side * 0.2 + up * 0.02),
                        q(side * 0.36 + up * 0.12 + fwd * 0.04),
                        q(side * 0.42 + up * 0.3 + fwd * 0.1),
                    ],
                    h * 0.09,
                    h * 0.012,
                    color,
                    jh,
                );
            }
            "ram" => {
                // From over the ear round behind it, down and forward again past the cheek.
                let root = hc + side * (h * 0.32) + up * (h * 0.3);
                let mid = hc + side * (h * 0.52) - up * (h * 0.02) - fwd * (h * 0.04);
                let r = h * 0.26;
                let points: Vec<Vec3> = (0..8)
                    .map(|i| {
                        let a = 1.2 - i as f32 * 0.78;
                        let rr = r * (1.0 - i as f32 * 0.07);
                        mid + up * (a.sin() * rr) - fwd * (a.cos() * rr) + side * (h * 0.02 * i as f32)
                    })
                    .collect();
                b.ball(root, Vec3::splat(h * 0.1), 0.0, color, jh, 8);
                chain(
                    b,
                    &[&[root][..], &points[..]].concat(),
                    h * 0.1,
                    h * 0.03,
                    color,
                    jh,
                );
            }
            "antennae" => {
                let root = hc + side * (h * 0.12) + up * (h * 0.38) + fwd * (h * 0.2);
                let q = |v: Vec3| root + v * h;
                let tip = q(side * 0.16 + up * 0.36 + fwd * 0.18);
                chain(
                    b,
                    &[root, q(side * 0.06 + up * 0.22 + fwd * 0.02), tip],
                    h * 0.025,
                    h * 0.012,
                    color,
                    jh,
                );
                b.ball(tip, Vec3::splat(h * 0.04), 0.0, color, jh, 6);
            }
            "antlers" => {
                let q = |v: Vec3| top + v * h;
                let beam = [
                    top,
                    q(side * 0.14 + up * 0.18 - fwd * 0.06),
                    q(side * 0.3 + up * 0.34 - fwd * 0.12),
                    q(side * 0.4 + up * 0.56 - fwd * 0.1),
                ];
                chain(b, &beam, h * 0.05, h * 0.015, color, jh);
                // Tines forward and up off the beam.
                for (i, len) in [(1usize, 0.2f32), (2, 0.22)] {
                    let at = beam[i];
                    chain(
                        b,
                        &[
                            at,
                            at + (up * 0.8 + fwd * 0.6 + side * 0.1).normalize() * (h * len),
                        ],
                        h * 0.03,
                        h * 0.01,
                        color,
                        jh,
                    );
                }
            }
            _ => return,
        }
    }
}

fn hair_parts(b: &mut Build, look: &Look, hc: Vec3, h: f32, hair: [f32; 3]) {
    let (x, up, fwd) = (Vec3::X, Vec3::Y, Vec3::Z);
    let jh = bone("head");
    if look.hair == "bald" {
        return;
    }
    b.part = HAIR_PART;
    // Every style starts from a cap over the top and back of the head, its hairline low enough
    // on the brow to cover the crown.
    b.ball(
        hc + up * (h * 0.16) - fwd * (h * 0.06),
        Vec3::new(h * 0.48, h * 0.42, h * 0.46),
        0.0,
        hair,
        jh,
        12,
    );
    match look.hair.as_str() {
        "long" => b.ball(
            hc - up * (h * 0.32) - fwd * (h * 0.22),
            Vec3::new(h * 0.44, h * 0.62, h * 0.3),
            0.2,
            hair,
            jh,
            12,
        ),
        // Hair to the jaw all round the sides and back.
        "bob" => b.ball(
            hc - up * (h * 0.1) - fwd * (h * 0.1),
            Vec3::new(h * 0.51, h * 0.4, h * 0.4),
            0.15,
            hair,
            jh,
            12,
        ),
        // A knot high on the back of the crown, showing over it from the front.
        "bun" => b.ball(
            hc + up * (h * 0.52) - fwd * (h * 0.28),
            Vec3::new(h * 0.25, h * 0.22, h * 0.25),
            0.0,
            hair,
            jh,
            10,
        ),
        // A tie at the back of the head and a tail hanging from it.
        "ponytail" => {
            let tie = hc + up * (h * 0.08) - fwd * (h * 0.5);
            b.ball(tie, Vec3::splat(h * 0.14), 0.0, hair, jh, 8);
            b.tube(
                tie,
                tie - up * (h * 0.75) - fwd * (h * 0.1),
                x,
                8,
                &[0.0, 0.3, 0.7, 1.0],
                move |f| {
                    let r = h * (0.17 - 0.09 * f);
                    (r, r)
                },
                move |_| hair,
                move |_| one(jh),
                true,
            );
        }
        _ => {}
    }
    b.part = HEAD_PART;
}
