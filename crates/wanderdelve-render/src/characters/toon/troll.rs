//! What trolls carry and grow on a person's body, so they play the people clips: moss and ferns,
//! a tree on each shoulder, a face of rock, reeds, shag fur, icicles, glowing worms, a hollow
//! trunk of a back, and what they lug about (a cauldron, a sack of sheep, a pot for a helmet) or
//! hold (a plank, a ladle, a crook, a rock). The look's `trappings` lists them; its `hands`
//! makes them webbed or great, and its `young` makes it a whelp.

use glam::Vec3;

use super::super::look::Look;
use super::{BODY, BODY_PART, Build, Colors, Joints, LEATHER, Shape, bone, chain, cone, glow_of, shade};

/// Whether a look has something of a troll's that a person's model hasn't, so it's built rather
/// than put together from the model. Trappings are a model's options, where it has them.
pub fn built_apart(look: &Look) -> bool {
    look.young
        || look.ears == "bat"
        || look.nose == "troll"
        || ["webbed", "great"].contains(&look.hands.as_str())
        || look.nose == "flat"
        || look.nose == "snake"
        || ["reptile", "dragon", "snub"].contains(&look.muzzle.as_str())
        || ["serpent", "horse", "drake"].contains(&look.lower.as_str())
        || look.tusks == "cheek"
}

/// Whether a look's hands are its own bare skin rather than wrapped, when it wears no gloves.
pub(super) fn bare_handed(look: &Look) -> bool {
    ["webbed", "great", "bare"].contains(&look.hands.as_str()) || look.young || super::scaled::is_scaled(look)
}

/// How long a person's bones are against a man's.
pub(super) fn unit(shape: &Shape) -> f32 {
    shape.thigh / 1.42
}

const MOSS: [f32; 3] = [0.29, 0.4, 0.17];
const FERN: [f32; 3] = [0.24, 0.46, 0.18];
const BARK: [f32; 3] = [0.36, 0.27, 0.18];
const STONE: [f32; 3] = [0.5, 0.49, 0.46];
const WOOD: [f32; 3] = [0.55, 0.4, 0.24];
const IRON: [f32; 3] = [0.16, 0.16, 0.17];
const ICE: [f32; 3] = [0.78, 0.9, 0.98];
const REED: [f32; 3] = [0.48, 0.52, 0.27];
const WOOL: [f32; 3] = [0.9, 0.88, 0.82];
const SHEEP_FACE: [f32; 3] = [0.17, 0.14, 0.13];
const SACKING: [f32; 3] = [0.62, 0.52, 0.36];
const DARK: [f32; 3] = [0.04, 0.03, 0.03];

/// What a body's trappings put on it, and its webbed hands.
pub(super) fn dress(b: &mut Build, shape: &Shape, look: &Look, j: &Joints, c: &Colors) {
    let has = |t: &str| look.trappings.iter().any(|w| w == t);
    b.region = BODY;
    b.part = BODY_PART;
    let t = Troll::of(shape, j);
    if has("moss") {
        b.part = b.own("moss");
        t.moss(b);
    }
    if has("trees") {
        b.part = b.own("trees");
        t.trees(b);
    }
    if has("rockface") {
        b.part = b.own("rockface");
        t.rockface(b, c);
    }
    if has("reeds") {
        b.part = b.own("reeds");
        t.reeds(b);
    }
    if has("shag") {
        b.part = b.own("shag");
        t.shag(b, c);
    }
    if has("icicles") {
        b.part = b.own("icicles");
        t.icicles(b);
    }
    if has("worms") {
        b.part = b.own("worms");
        t.worms(b);
    }
    if has("hollow") {
        b.part = b.own("hollow");
        t.hollow(b);
    }
    if has("cauldron") {
        b.part = b.own("cauldron");
        t.cauldron(b);
    }
    if has("sack") {
        b.part = b.own("sack");
        t.sack(b);
    }
    if has("pot") {
        b.part = b.own("pot");
        t.pot(b);
    }
    for place in ["shoulder", "back", "arm", "hip", "crown", "knee", "leg"] {
        if has(&format!("stone-{place}")) {
            b.part = b.own(&format!("stone-{place}"));
            t.stone(b, place);
        }
    }
    if has("pouch") {
        b.part = b.own("pouch");
        t.pouch(b);
    }
    // What's held: the right hand's first, then the left's.
    if has("plank") {
        b.part = b.own("plank");
        t.plank(b);
    } else if has("ladle") {
        b.part = b.own("ladle");
        t.ladle(b);
    } else if has("crook") {
        b.part = b.own("crook");
        t.crook(b);
    }
    if has("rock") {
        b.part = b.own("rock");
        t.rock(b);
    }
    b.part = BODY_PART;
    if look.hands == "webbed" {
        t.webbed(b, c);
    }
    b.region = BODY;
    b.part = BODY_PART;
}

/// A body's measures, for putting things on it (goblin.rs's too).
pub(super) struct Troll<'a> {
    pub(super) j: &'a Joints,
    pub(super) shape: &'a Shape,
    pub(super) u: f32,
    pub(super) h: f32,
    /// The middle of the head.
    pub(super) hc: Vec3,
    /// The chest's half-width and half-depth.
    pub(super) chest: [f32; 2],
}

const X: Vec3 = Vec3::X;
const UP: Vec3 = Vec3::Y;
const FWD: Vec3 = Vec3::Z;

impl<'a> Troll<'a> {
    pub(super) fn of(shape: &'a Shape, j: &'a Joints) -> Self {
        Self {
            j,
            shape,
            u: unit(shape),
            h: shape.head,
            hc: j.head + UP * (shape.head * 0.52),
            chest: shape.torso[2],
        }
    }

    /// The bone of the back nearest a height.
    pub(super) fn back_bone(&self, y: f32) -> u16 {
        let j = self.j;
        match y {
            y if y < j.spine_01.y => bone("pelvis"),
            y if y < j.spine_02.y => bone("spine_01"),
            y if y < j.spine_03.y => bone("spine_02"),
            _ => bone("spine_03"),
        }
    }

    /// Where a hand holds things, on side `s` (1 the left, -1 the right).
    pub(super) fn grip(&self, s: f32) -> Vec3 {
        let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
        m(self.j.wrist) + m(self.j.fore) * (self.shape.hand * 0.55)
    }

    /// The way a held thing points with the arm hanging: forward and down.
    pub(super) fn ahead() -> Vec3 {
        (FWD * 0.92 - UP * 0.38).normalize()
    }

    /// Mats of moss over the shoulders and down the back, and ferns standing up from it.
    fn moss(&self, b: &mut Build) {
        let (j, u, chest) = (self.j, self.u, self.chest);
        let rows = 5;
        for r in 0..rows {
            let f = r as f32 / (rows - 1) as f32;
            let y = j.spine_01.y + (j.shoulder.y + 0.1 * u - j.spine_01.y) * f;
            let n = 3 + (r % 2);
            for k in 0..n {
                let across = (k as f32 / (n - 1) as f32 - 0.5) * chest[0] * 1.3;
                let at = Vec3::new(across, y, -chest[1] * (0.9 + 0.12 * f));
                let r0 = (0.22 + 0.04 * ((k + r) % 3) as f32) * u;
                b.ball(
                    at,
                    Vec3::new(r0, r0 * 0.8, r0 * 0.5),
                    0.0,
                    MOSS,
                    self.back_bone(y),
                    8,
                );
            }
        }
        // Caps over each shoulder.
        for s in [1.0f32, -1.0] {
            let at = Vec3::new(s * j.shoulder.x * 0.75, j.shoulder.y + 0.12 * u, -chest[1] * 0.15);
            b.ball(
                at,
                Vec3::new(0.38 * u, 0.18 * u, 0.42 * u),
                0.0,
                MOSS,
                bone("spine_03"),
                8,
            );
        }
        // Ferns, each a frond curling up and out from the upper back.
        for k in 0..6 {
            let a = (k as f32 / 5.0 - 0.5) * 2.2;
            let base = Vec3::new(a * chest[0] * 0.4, j.spine_03.y + 0.05 * u, -chest[1] * 1.0);
            let way = (UP * 1.0 - FWD * 0.55 + X * (a * 0.45)).normalize();
            let side = way.cross(FWD).normalize_or(X);
            let len = (0.75 + 0.12 * (k % 3) as f32) * u;
            b.egg(
                base + way * (len * 0.5),
                Vec3::new(0.13 * u, len * 0.5, 0.015 * u),
                side,
                way,
                0.5,
                FERN,
                bone("spine_03"),
                8,
            );
        }
    }

    /// A small tree on each shoulder: a crooked trunk, two boughs and a crown of leaves.
    fn trees(&self, b: &mut Build) {
        let (j, u) = (self.j, self.u);
        let s3 = bone("spine_03");
        for (s, tall) in [(1.0f32, 1.0f32), (-1.0, 0.8)] {
            let base = Vec3::new(
                s * j.shoulder.x * 0.7,
                j.shoulder.y + 0.1 * u,
                -self.chest[1] * 0.2,
            );
            let top = base + Vec3::new(s * 0.25 * u, 1.3 * u * tall, -0.15 * u);
            let mid = (base + top) / 2.0 + X * (-s * 0.1 * u);
            chain(b, &[base, mid, top], 0.09 * u, 0.04 * u, BARK, s3);
            let bough = mid + Vec3::new(s * 0.4 * u, 0.3 * u, 0.05 * u);
            chain(b, &[mid, bough], 0.04 * u, 0.025 * u, BARK, s3);
            for (at, r) in [
                (top + UP * (0.15 * u), 0.38),
                (top + Vec3::new(-s * 0.25, -0.05, 0.12) * u, 0.28),
                (bough + UP * (0.1 * u), 0.26),
            ] {
                b.ball(at, Vec3::new(r, r * 0.85, r) * u, 0.0, FERN, s3, 8);
            }
        }
    }

    /// A face of rock over the face, lumpy, with dark hollows for eyes and a pinpoint of the eyes'
    /// color in each, and moss on its brow.
    fn rockface(&self, b: &mut Build, c: &Colors) {
        let (hc, h) = (self.hc, self.h);
        let head = bone("head");
        b.ball(
            hc + FWD * (h * 0.2) - UP * (h * 0.05),
            Vec3::new(h * 0.5, h * 0.55, h * 0.36),
            0.1,
            STONE,
            head,
            10,
        );
        for (off, r) in [
            (Vec3::new(0.25, 0.25, 0.3), 0.2),
            (Vec3::new(-0.3, 0.1, 0.32), 0.18),
            (Vec3::new(0.05, -0.3, 0.38), 0.22),
            (Vec3::new(-0.15, 0.35, 0.22), 0.17),
        ] {
            b.ball(hc + off * h, Vec3::splat(r * h), 0.0, shade(STONE, 0.9), head, 8);
        }
        for s in [1.0f32, -1.0] {
            let at = hc + Vec3::new(s * h * 0.17, h * 0.05, h * 0.52);
            b.ball(at, Vec3::new(h * 0.1, h * 0.07, h * 0.05), 0.0, DARK, head, 8);
            b.ball(
                at + FWD * (h * 0.03),
                Vec3::splat(h * 0.03),
                0.0,
                glow_of(c.eyes),
                head,
                6,
            );
        }
        b.ball(
            hc + UP * (h * 0.38) + FWD * (h * 0.1),
            Vec3::new(h * 0.45, h * 0.12, h * 0.38),
            0.0,
            MOSS,
            head,
            10,
        );
        // Stone breaking through the skin of the shoulders.
        let u = self.u;
        for s in [1.0f32, -1.0] {
            for (off, r) in [
                (Vec3::new(0.7, 0.15, 0.0), 0.32),
                (Vec3::new(0.45, 0.2, -0.25), 0.26),
                (Vec3::new(0.9, -0.15, 0.1), 0.22),
            ] {
                let at = Vec3::new(
                    s * self.j.shoulder.x * off.x,
                    self.j.shoulder.y + off.y * u,
                    off.z * u,
                );
                b.ball(
                    at,
                    Vec3::new(r, r * 0.8, r) * u,
                    0.2,
                    shade(STONE, 0.85 + 0.1 * r),
                    bone("spine_03"),
                    7,
                );
            }
        }
    }

    /// Stone grown out through the skin, changing the body's outline: a crag over the left
    /// shoulder, a hump between the shoulder blades, the right forearm and fist turned to rock,
    /// a slab on the left hip, a lump on the crown, or the right knee.
    fn stone(&self, b: &mut Build, place: &str) {
        let (j, u, h, chest) = (self.j, self.u, self.h, self.chest);
        let r = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
        let (at, size, rise, on) = match place {
            "shoulder" => (
                Vec3::new(j.shoulder.x * 0.85, j.shoulder.y + 0.35 * u, -chest[1] * 0.2),
                0.85 * u,
                Vec3::new(0.3, 1.0, -0.2),
                bone("spine_03"),
            ),
            "back" => (
                Vec3::new(0.0, j.spine_03.y + 0.25 * u, -chest[1] - 0.75 * u),
                0.85 * u,
                Vec3::new(0.0, 0.7, -0.7),
                bone("spine_03"),
            ),
            "arm" => {
                let (elb, wri) = (r(j.elbow), r(j.wrist));
                // A rocky forearm, then a fist of stone round the hand.
                for k in 0..3 {
                    let f = 0.15 + 0.35 * k as f32;
                    self.outcrop(
                        b,
                        elb + (wri - elb) * f,
                        (0.42 + 0.06 * k as f32) * u,
                        Vec3::new(-0.5, 0.2, 0.3),
                        bone("lowerarm_r"),
                        k,
                    );
                }
                (
                    self.grip(-1.0),
                    0.55 * u,
                    Vec3::new(-0.3, -0.6, 0.4),
                    bone("hand_r"),
                )
            }
            "hip" => (
                Vec3::new(self.shape.hip_width * 1.4, j.pelvis.y - 0.1 * u, 0.05 * u),
                0.7 * u,
                Vec3::new(1.0, 0.3, 0.0),
                bone("pelvis"),
            ),
            "crown" => (
                self.hc + Vec3::new(h * 0.18, h * 0.45, -h * 0.1),
                h * 0.48,
                Vec3::new(0.3, 1.0, -0.3),
                bone("head"),
            ),
            "leg" => {
                // The left leg swollen into a column of rock, from the hip to a stone foot.
                let (hip, knee, ankle) = (j.hip, j.knee, j.ankle);
                for (a, z, n, on) in [(hip, knee, 3, "thigh_l"), (knee, ankle, 3, "calf_l")] {
                    for k in 0..n {
                        let f = (k as f32 + 0.5) / n as f32;
                        let at = a + (z - a) * f + X * (0.12 * u);
                        let size = (0.46 - 0.04 * (k as f32) + if on == "thigh_l" { 0.05 } else { 0.0 }) * u;
                        let out = Vec3::new(
                            0.6 * (k as f32 * 2.0).cos(),
                            0.0,
                            0.6 * (k as f32 * 2.0).sin() + 0.2,
                        );
                        self.outcrop(b, at, size, out + UP * 0.3, bone(on), k * 5 + on.len());
                    }
                }
                (
                    Vec3::new(ankle.x, 0.25 * u, ankle.z + 0.2 * u),
                    0.45 * u,
                    Vec3::new(0.2, 0.4, 1.0),
                    bone("foot_l"),
                )
            }
            _ => (
                r(j.knee) + FWD * (0.15 * u),
                0.45 * u,
                Vec3::new(-0.3, 0.1, 1.0),
                bone("calf_r"),
            ),
        };
        self.outcrop(b, at, size, rise, on, place.len());
    }

    /// A cluster of rough rocks round `at`, the biggest `size` across, leaning out along `rise`,
    /// with moss in a crack; `seed` varies how they lie.
    pub(super) fn outcrop(&self, b: &mut Build, at: Vec3, size: f32, rise: Vec3, on: u16, seed: usize) {
        let rise = rise.normalize();
        let size = size * 1.35;
        let side = rise.cross(FWD).normalize_or(X);
        let other = rise.cross(side).normalize();
        b.egg(
            at,
            Vec3::new(size, size * 0.8, size * 0.9),
            side,
            rise,
            0.1,
            STONE,
            on,
            8,
        );
        for k in 0..5 {
            let a = (seed * 3 + k) as f32 * 2.399;
            let off = side * a.cos() + other * a.sin();
            let r = size * (0.45 + 0.12 * ((seed + k) % 3) as f32);
            let c = at + off * (size * 0.7) + rise * (size * (0.2 * (k % 2) as f32 - 0.1));
            let lean = (rise + off * 0.6).normalize();
            b.egg(
                c,
                Vec3::new(r, r * 0.85, r * 0.9),
                off.cross(lean).normalize_or(X),
                lean,
                0.1,
                shade(STONE, 0.82 + 0.06 * (k % 3) as f32),
                on,
                7,
            );
        }
        b.ball(
            at + rise * (size * 0.7) - side * (size * 0.3),
            Vec3::new(size * 0.45, size * 0.15, size * 0.4),
            0.0,
            MOSS,
            on,
            6,
        );
    }

    /// Reeds standing out of the hair, two with bulrush heads, and weed hanging over the brow.
    fn reeds(&self, b: &mut Build) {
        let (hc, h) = (self.hc, self.h);
        let head = bone("head");
        for k in 0..7 {
            let a = (k as f32 / 6.0 - 0.5) * 2.0;
            let base = hc + UP * (h * 0.4) + X * (a * h * 0.25) - FWD * (h * 0.1);
            let tip = base
                + (UP * 1.0 + X * (a * 0.5) - FWD * 0.2).normalize() * (h * (0.9 + 0.2 * (k % 2) as f32));
            chain(
                b,
                &[base, (base + tip) / 2.0 + X * (a * h * 0.05), tip],
                h * 0.025,
                h * 0.012,
                REED,
                head,
            );
            if k == 2 || k == 5 {
                let at = base + (tip - base) * 0.75;
                b.egg(
                    at,
                    Vec3::new(h * 0.05, h * 0.14, h * 0.05),
                    X,
                    (tip - base).normalize(),
                    0.0,
                    BARK,
                    head,
                    6,
                );
            }
        }
        for k in 0..4 {
            let a = (k as f32 / 3.0 - 0.5) * 1.4;
            let base = hc + UP * (h * 0.42) + FWD * (h * 0.25) + X * (a * h * 0.3);
            let points = [
                base,
                base + FWD * (h * 0.15) - UP * (h * 0.2),
                base + FWD * (h * 0.2) - UP * (h * 0.5),
            ];
            chain(b, &points, h * 0.03, h * 0.015, MOSS, head);
        }
    }

    /// Shag fur in the hair's color: a mantle of locks over the shoulders and down the back, and
    /// a fringe round each forearm.
    fn shag(&self, b: &mut Build, c: &Colors) {
        let (j, u, chest) = (self.j, self.u, self.chest);
        let fur = c.hair;
        for row in 0..3 {
            let y = j.shoulder.y + 0.15 * u - row as f32 * 0.35 * u;
            let w = chest[0] * (1.15 + 0.1 * row as f32);
            let d = chest[1] * (1.2 + 0.05 * row as f32);
            for k in 0..14 {
                let a = std::f32::consts::TAU * (k as f32 + 0.5 * row as f32) / 14.0;
                let out = Vec3::new(a.sin(), 0.0, a.cos());
                // The mantle leaves the chest bare below its first row.
                if row > 0 && out.z > 0.3 {
                    continue;
                }
                let base = Vec3::new(out.x * w, y, out.z * d);
                let tip = base - UP * (0.5 * u) + out * (0.08 * u);
                let lock = shade(fur, 1.0 - 0.07 * ((k + row) % 3) as f32);
                b.egg(
                    (base + tip) / 2.0,
                    Vec3::new(0.2 * u, 0.3 * u, 0.12 * u),
                    out.cross(UP).normalize(),
                    (base - tip).normalize(),
                    0.6,
                    lock,
                    self.back_bone(y),
                    8,
                );
            }
        }
        for s in [1.0f32, -1.0] {
            let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
            let side = if s > 0.0 { "l" } else { "r" };
            let (sho, elb, wri) = (m(j.shoulder), m(j.elbow), m(j.wrist));
            for (a, z, on, r) in [
                (sho, elb, bone(&format!("upperarm_{side}")), self.shape.limbs[0]),
                (elb, wri, bone(&format!("lowerarm_{side}")), self.shape.limbs[1]),
            ] {
                let dir = (z - a).normalize();
                let x = dir.cross(FWD).normalize_or(X);
                let y = dir.cross(x);
                for k in 0..7 {
                    let ang = std::f32::consts::TAU * k as f32 / 7.0;
                    let out = x * ang.cos() + y * ang.sin();
                    let base = a + (z - a) * 0.45 + out * (r * 1.05);
                    let tip = base + dir * (0.4 * u) + out * (0.06 * u);
                    b.egg(
                        (base + tip) / 2.0,
                        Vec3::new(0.12 * u, 0.22 * u, 0.08 * u),
                        out.cross(dir).normalize(),
                        (base - tip).normalize(),
                        0.6,
                        fur,
                        on,
                        8,
                    );
                }
            }
        }
    }

    /// A beard of icicles hanging from the jaw.
    fn icicles(&self, b: &mut Build) {
        let (hc, h) = (self.hc, self.h);
        let head = bone("head");
        for k in 0..9 {
            let a = (k as f32 / 8.0 - 0.5) * 2.2;
            let base = hc + Vec3::new(a.sin() * h * 0.3, -h * 0.38, a.cos() * h * 0.3);
            let len = h * (0.35 + 0.35 * (1.0 - (a / 1.1).abs()) + 0.08 * (k % 2) as f32);
            cone(
                b,
                base,
                base - UP * len + FWD * (h * 0.05),
                h * 0.06,
                h * 0.05,
                ICE,
                head,
            );
        }
    }

    /// Glowing worms dangling in the hair, each a strand with a bright bead at its end.
    fn worms(&self, b: &mut Build) {
        let (hc, h) = (self.hc, self.h);
        let head = bone("head");
        let glow = [0.55, 0.95, 0.8];
        b.glowing = true;
        for k in 0..10 {
            let a = std::f32::consts::TAU * k as f32 / 10.0;
            let out = Vec3::new(a.sin(), 0.0, a.cos());
            let base = hc + UP * (h * 0.3) + out * (h * 0.4);
            let len = h * (0.35 + 0.15 * (k % 3) as f32);
            let end = base + out * (h * 0.12) - UP * len;
            chain(
                b,
                &[base, (base + end) / 2.0 + out * (h * 0.06), end],
                h * 0.018,
                h * 0.012,
                shade(glow, 0.7),
                head,
            );
            b.ball(end, Vec3::splat(h * 0.045), 0.0, glow, head, 6);
        }
        b.glowing = false;
    }

    /// A hollow trunk for a back: bark over the back from the hips to the shoulders, a dark hole
    /// in it rimmed in paler bark, and two birds perched on the rim.
    fn hollow(&self, b: &mut Build) {
        let (j, u, chest) = (self.j, self.u, self.chest);
        let back = -FWD;
        let low = j.pelvis.y - 0.1 * u;
        let top = j.shoulder.y + 0.1 * u;
        let mid = (low + top) / 2.0;
        // The bark, a half shell over the back.
        b.ball(
            Vec3::new(0.0, mid, -chest[1] * 0.55),
            Vec3::new(chest[0] * 1.1, (top - low) * 0.55, chest[1] * 0.75),
            0.0,
            BARK,
            bone("spine_02"),
            12,
        );
        let face = -chest[1] * 1.3;
        let hole = Vec3::new(0.0, mid + 0.1 * u, face);
        b.egg(
            hole,
            Vec3::new(chest[0] * 0.55, (top - low) * 0.32, 0.06 * u),
            X,
            UP,
            0.2,
            DARK,
            bone("spine_02"),
            12,
        );
        let ring: Vec<Vec3> = (0..=14)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 14.0;
                hole + Vec3::new(a.sin() * chest[0] * 0.6, a.cos() * (top - low) * 0.36, -0.02 * u)
            })
            .collect();
        chain(b, &ring, 0.08 * u, 0.08 * u, shade(BARK, 1.4), bone("spine_02"));
        // Bark ridges up the shell.
        for k in 0..5 {
            let a = (k as f32 / 4.0 - 0.5) * 2.4;
            let x = a.sin() * chest[0] * 1.05;
            let z = -chest[1] * 0.55 - a.cos() * chest[1] * 0.72;
            chain(
                b,
                &[
                    Vec3::new(x, low + 0.1 * u, z),
                    Vec3::new(x * 1.02, top - 0.1 * u, z),
                ],
                0.04 * u,
                0.04 * u,
                shade(BARK, 0.8),
                bone("spine_02"),
            );
        }
        // Birds on the rim, one on its sill and one on its top, looking out.
        for (at, turn) in [
            (hole - UP * ((top - low) * 0.36) + back * (0.12 * u), 0.4f32),
            (
                hole + UP * ((top - low) * 0.36) + back * (0.12 * u) + X * (0.15 * u),
                -0.6,
            ),
        ] {
            let look = (back + X * turn).normalize();
            let body = at + UP * (0.13 * u);
            b.egg(
                body,
                Vec3::new(0.1, 0.13, 0.16) * u,
                X,
                (UP + look * 0.3).normalize(),
                0.3,
                [0.32, 0.3, 0.34],
                bone("spine_02"),
                8,
            );
            let head_at = body + UP * (0.15 * u) + look * (0.08 * u);
            b.ball(
                head_at,
                Vec3::splat(0.08 * u),
                0.0,
                [0.3, 0.28, 0.32],
                bone("spine_02"),
                6,
            );
            cone(
                b,
                head_at + look * (0.06 * u),
                head_at + look * (0.17 * u),
                0.025 * u,
                0.02 * u,
                [0.85, 0.6, 0.2],
                bone("spine_02"),
            );
        }
    }

    /// An iron cauldron slung on the back by two straps, its mouth up.
    fn cauldron(&self, b: &mut Build) {
        let (j, u, chest) = (self.j, self.u, self.chest);
        let s3 = bone("spine_03");
        let at = Vec3::new(0.0, j.spine_02.y + 0.1 * u, -chest[1] - 0.55 * u);
        b.egg(at, Vec3::new(0.6, 0.5, 0.6) * u, X, -UP, 0.25, IRON, s3, 12);
        let rim: Vec<Vec3> = (0..=14)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 14.0;
                at + Vec3::new(a.sin() * 0.5 * u, 0.42 * u, a.cos() * 0.5 * u)
            })
            .collect();
        chain(b, &rim, 0.06 * u, 0.06 * u, shade(IRON, 1.4), s3);
        b.ball(
            at + UP * (0.42 * u),
            Vec3::new(0.45, 0.03, 0.45) * u,
            0.0,
            DARK,
            s3,
            10,
        );
        for s in [1.0f32, -1.0] {
            let front = Vec3::new(s * chest[0] * 0.55, j.shoulder.y + 0.05 * u, chest[1] * 0.95);
            let over = Vec3::new(s * chest[0] * 0.6, j.shoulder.y + 0.18 * u, -chest[1] * 0.3);
            let under = Vec3::new(s * chest[0] * 1.0, j.spine_03.y - 0.15 * u, 0.0);
            chain(
                b,
                &[under, front, over, at + Vec3::new(s * 0.4 * u, 0.3 * u, 0.2 * u)],
                0.04 * u,
                0.04 * u,
                LEATHER,
                s3,
            );
        }
    }

    /// A bulging sack over the back, its neck gathered over the left shoulder, two sheep's heads
    /// poking out of its mouth.
    fn sack(&self, b: &mut Build) {
        let (j, u, chest) = (self.j, self.u, self.chest);
        let s3 = bone("spine_03");
        let at = Vec3::new(chest[0] * 0.35, j.spine_02.y, -chest[1] - 0.6 * u);
        b.egg(
            at,
            Vec3::new(0.75, 0.85, 0.65) * u,
            X,
            (UP + X * 0.2).normalize(),
            0.3,
            SACKING,
            s3,
            12,
        );
        let neck = Vec3::new(j.shoulder.x * 0.75, j.shoulder.y + 0.25 * u, -chest[1] * 0.6);
        chain(b, &[at + UP * (0.7 * u), neck], 0.22 * u, 0.12 * u, SACKING, s3);
        b.ball(neck, Vec3::splat(0.12 * u), 0.0, shade(SACKING, 0.7), s3, 8);
        for (off, turn) in [
            (Vec3::new(-0.4, 0.7, -0.1), -0.7f32),
            (Vec3::new(0.15, 0.82, -0.3), 0.5),
        ] {
            let poll = at + off * u;
            let look = (X * turn - FWD * 0.7 - UP * 0.25).normalize();
            let side = look.cross(UP).normalize();
            // A long dark face out of a woolly poll, ears out to the sides.
            b.egg(
                poll + look * (0.2 * u),
                Vec3::new(0.11, 0.24, 0.12) * u,
                side,
                look,
                0.45,
                SHEEP_FACE,
                s3,
                8,
            );
            b.ball(poll, Vec3::new(0.2, 0.17, 0.2) * u, 0.0, WOOL, s3, 8);
            for k in [1.0f32, -1.0] {
                let ear = poll + side * (k * 0.17 * u) + look * (0.06 * u);
                b.egg(
                    ear + side * (k * 0.07 * u),
                    Vec3::new(0.04, 0.1, 0.05) * u,
                    look,
                    side * k,
                    0.3,
                    SHEEP_FACE,
                    s3,
                    6,
                );
            }
        }
    }

    /// An iron pot worn upside down for a helmet, its handle sticking out.
    fn pot(&self, b: &mut Build) {
        let (hc, h) = (self.hc, self.h);
        let head = bone("head");
        let at = hc + UP * (h * 0.3);
        b.egg(
            at,
            Vec3::new(h * 0.52, h * 0.35, h * 0.52),
            X,
            UP,
            -0.3,
            IRON,
            head,
            12,
        );
        let rim: Vec<Vec3> = (0..=14)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 14.0;
                at + Vec3::new(a.sin() * h * 0.54, -h * 0.05, a.cos() * h * 0.54)
            })
            .collect();
        chain(b, &rim, h * 0.04, h * 0.04, shade(IRON, 1.5), head);
        let handle = at + X * (h * 0.52) - UP * (h * 0.05);
        chain(
            b,
            &[handle, handle + X * (h * 0.45) + UP * (h * 0.05)],
            h * 0.05,
            h * 0.04,
            shade(IRON, 1.3),
            head,
        );
    }

    /// A pouch hung at the belt, tied at the neck, fat with tolls.
    fn pouch(&self, b: &mut Build) {
        let (j, u) = (self.j, self.u);
        let hips = self.shape.torso[0];
        let at = Vec3::new(hips[0] * 0.55, j.pelvis.y - 0.2 * u, hips[1] * 1.05);
        let pelvis = bone("pelvis");
        b.ball(at, Vec3::new(0.2, 0.25, 0.15) * u, 0.3, LEATHER, pelvis, 8);
        b.ball(
            at + UP * (0.25 * u),
            Vec3::new(0.08, 0.05, 0.06) * u,
            0.0,
            shade(LEATHER, 0.6),
            pelvis,
            6,
        );
        b.ball(
            at + UP * (0.3 * u),
            Vec3::new(0.1, 0.04, 0.08) * u,
            0.0,
            [0.8, 0.65, 0.25],
            pelvis,
            6,
        );
    }

    /// A plank of a club in the right hand, grain and a nail through its end.
    fn plank(&self, b: &mut Build) {
        let u = self.u;
        let grip = self.grip(-1.0);
        let way = (FWD * 0.5 - UP * 0.87).normalize();
        let hand = bone("hand_r");
        let start = grip - way * (0.3 * u);
        let end = grip + way * (grip.y / 0.87 - 0.1 * u).min(4.0 * u);
        b.tube(
            start,
            end,
            X,
            4,
            &[0.0, 0.3, 1.0],
            move |f| (0.08 * u, (0.14 + 0.16 * f) * u),
            |_| WOOD,
            move |_| super::one(hand),
            true,
        );
        let nail = end - way * (0.3 * u);
        cone(
            b,
            nail + X * (0.05 * u),
            nail + X * (0.3 * u),
            0.03 * u,
            0.03 * u,
            shade(IRON, 2.5),
            hand,
        );
    }

    /// A long ladle in the right hand, its bowl at the end.
    fn ladle(&self, b: &mut Build) {
        let u = self.u;
        let grip = self.grip(-1.0);
        let way = Self::ahead();
        let hand = bone("hand_r");
        let end = grip + way * (1.8 * u);
        chain(b, &[grip - way * (0.3 * u), end], 0.04 * u, 0.035 * u, WOOD, hand);
        b.egg(
            end + way * (0.15 * u) - UP * (0.05 * u),
            Vec3::new(0.22, 0.12, 0.22) * u,
            X,
            UP,
            -0.4,
            shade(WOOD, 0.8),
            hand,
            10,
        );
    }

    /// A shepherd's crook in the right hand, standing taller than the head, curled at the top.
    fn crook(&self, b: &mut Build) {
        let (u, h) = (self.u, self.h);
        let grip = self.grip(-1.0);
        let hand = bone("hand_r");
        let way = (UP * 0.97 + FWD * 0.25).normalize();
        let foot = grip - way * (grip.y / way.y - 0.05);
        let top = grip + way * (self.hc.y - grip.y + h * 1.2);
        chain(b, &[foot, grip, top], 0.05 * u, 0.045 * u, WOOD, hand);
        let curl: Vec<Vec3> = (0..=8)
            .map(|k| {
                let a = std::f32::consts::PI * 1.4 * k as f32 / 8.0;
                top + FWD * (0.3 * u * (1.0 - a.cos())) + UP * (0.3 * u * a.sin())
            })
            .collect();
        chain(b, &curl, 0.045 * u, 0.04 * u, WOOD, hand);
    }

    /// A rock in the left hand, for chewing.
    fn rock(&self, b: &mut Build) {
        let u = self.u;
        let at = self.grip(1.0) + FWD * (0.12 * u);
        b.ball(at, Vec3::new(0.24, 0.2, 0.22) * u, 0.2, STONE, bone("hand_l"), 8);
    }

    /// Webbing fanned out past each hand, a shade darker than the skin, ribbed by three long
    /// fingers.
    fn webbed(&self, b: &mut Build, c: &Colors) {
        let j = self.j;
        let hr = self.shape.hand;
        let web = shade(c.skin, 0.8);
        for s in [1.0f32, -1.0] {
            let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
            let hand = bone(if s > 0.0 { "hand_l" } else { "hand_r" });
            let dir = m(j.fore);
            let flat = FWD.cross(dir).normalize();
            let palm = m(j.wrist) + dir * (hr * 0.8);
            b.egg(
                palm,
                Vec3::new(hr * 0.6, hr * 0.55, hr * 0.06),
                flat,
                dir,
                -0.5,
                web,
                hand,
                10,
            );
            for k in [-1.0f32, 0.0, 1.0] {
                let way = (dir + flat * (k * 0.45)).normalize();
                cone(
                    b,
                    palm,
                    palm + way * (hr * 0.75),
                    hr * 0.08,
                    hr * 0.06,
                    c.skin,
                    hand,
                );
            }
        }
    }
}
