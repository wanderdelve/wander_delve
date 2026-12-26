//! What cultists of the void wear and carry on a person's body, so they play the people clips.
//! Their robes are the chest's cloth armor; a habit makes one a sack of worn sackcloth to mid-shin,
//! torn to strips at its hem, sleeves and cape, hung with torn flaps and patched with rope, over
//! bare arms and rag-bound legs (toon.rs cuts its skirt). Over them go a deep cowl or a tall pointed hood, a
//! smooth mask with eye slits or one painted as a single staring eye, as many eyes, as the starless
//! dark or cracked and leaking light, an open eye stitched on the chest, scars cut all over with
//! dark red glowing in some, and bandages. What they gave up shows: an eye in the brow or the hand, a
//! mouth in the palm (toon.rs sews the old ones shut), a hand become a spray of long fingers, an arm
//! become a bundle of tongues or a long black limb of too many joints, a leg become a stilt, dark red
//! light in every crack. They carry ritual knives, scourges, staves crowned with an eye, saws and
//! jars of what was given, reliquaries, chains of fingers and little orbs of the dark. The look's
//! `trappings` lists them, as it does a troll's (toon/troll.rs).

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::super::look::Look;
use super::troll::Troll;
use super::{BODY, BODY_PART, Build, Colors, HEAD_PART, Joints, Shape, Skin, bone, chain, cone, one, shade};

const X: Vec3 = Vec3::X;
const UP: Vec3 = Vec3::Y;
const FWD: Vec3 = Vec3::Z;

const BLACK: [f32; 3] = [0.07, 0.06, 0.06];
/// Worn sackcloth, faded charcoal brown.
const CLOTH: [f32; 3] = [0.3, 0.27, 0.23];
/// Patches sewn over its holes, from whatever cloth came to hand.
const PATCHES: [[f32; 3]; 3] = [[0.34, 0.29, 0.22], [0.15, 0.13, 0.12], [0.28, 0.2, 0.17]];
const ROPE: [f32; 3] = [0.34, 0.28, 0.2];
/// Dull dark red, as it's stitched or dyed.
const CRIMSON: [f32; 3] = [0.32, 0.05, 0.05];
/// Dark red light, as it glows.
pub(super) const GLOW: [f32; 3] = [0.78, 0.1, 0.08];
/// The dark red thread that sews shut what was given.
pub(super) const THREAD: [f32; 3] = [0.42, 0.05, 0.05];
const MASK: [f32; 3] = [0.82, 0.8, 0.78];
const LINEN: [f32; 3] = [0.7, 0.66, 0.6];
const LEATHER: [f32; 3] = [0.22, 0.16, 0.13];
const STEEL: [f32; 3] = [0.6, 0.62, 0.66];
const WOOD: [f32; 3] = [0.2, 0.15, 0.12];
const BONE: [f32; 3] = [0.84, 0.8, 0.7];
const GLASS: [f32; 3] = [0.4, 0.38, 0.33];
const WRONG: [f32; 3] = [0.62, 0.58, 0.64];
const WHITE: [f32; 3] = [0.92, 0.9, 0.86];

/// What a body's cult trappings put on it.
pub(super) fn dress(b: &mut Build, shape: &Shape, look: &Look, j: &Joints, c: &Colors) {
    let has = |t: &str| look.trappings.iter().any(|w| w == t);
    b.region = BODY;
    b.part = BODY_PART;
    let t = Troll::of(shape, j);
    let k = Cult {
        t: &t,
        skin: c.skin,
        masked: ["slit-mask", "eye-mask", "eyes-mask", "void-mask", "cracked-mask"]
            .iter()
            .any(|m| has(m)),
        bare: has("bare"),
        shadowed: has("shadowed"),
    };
    for name in [
        "habit",
        "slit-mask",
        "eye-mask",
        "eyes-mask",
        "void-mask",
        "cracked-mask",
        "cowl",
        "tall-hood",
        "cut-scars",
        "eye-sigil",
        "bandage",
        "stained-hands",
        "stole",
        "finger-chain",
        "cutter-apron",
        "jars",
        "reliquary",
        "void-orb",
        "palm-eye",
        "palm-mouth",
        "finger-hand",
        "tongue-arm",
        "wrong-arm",
        "stilt-leg",
    ] {
        if has(name) {
            k.wear(b, name);
        }
    }
    // What the right hand holds: the first listed of these.
    if let Some(name) = ["eye-staff", "scourge", "bone-saw", "ritual-knife"]
        .into_iter()
        .find(|n| has(n))
    {
        k.wear(b, name);
    }
    b.glowing = false;
    b.region = BODY;
    b.part = BODY_PART;
}

/// Whether a look gave up its arm on `side` ("l" or "r") for something else.
pub(super) fn lost_arm(look: &Look, side: &str) -> bool {
    side == "l"
        && look
            .trappings
            .iter()
            .any(|t| t == "tongue-arm" || t == "wrong-arm")
}

/// Whether a look gave up its leg on `side` ("l" or "r") for a stilt.
pub(super) fn lost_leg(look: &Look, side: &str) -> bool {
    side == "r" && look.trappings.iter().any(|t| t == "stilt-leg")
}

struct Cult<'a> {
    t: &'a Troll<'a>,
    skin: [f32; 3],
    /// Whether a mask covers the face, which a hood then frames.
    masked: bool,
    /// Whether its chest is bare, so scars show on it.
    bare: bool,
    /// Whether a hood hides its face in shadow: not when what it gave up there should show.
    shadowed: bool,
}

/// A box from `a` to `z`, `w` wide along `side` and `d` deep across it.
#[allow(clippy::too_many_arguments)]
fn slab(b: &mut Build, a: Vec3, z: Vec3, side: Vec3, w: f32, d: f32, color: [f32; 3], on: u16) {
    b.tube(
        a,
        z,
        side,
        4,
        &[0.0, 1.0],
        move |_| (w, d),
        move |_| color,
        move |_| one(on),
        true,
    );
}

/// A steady scatter in 0..1 for `k` of a set marked `seed`, so rags tear the same way each build.
fn jit(seed: u32, k: u32) -> f32 {
    let v = (seed.wrapping_mul(2_654_435_761) ^ k.wrapping_mul(40_503).wrapping_add(0x9e37))
        .wrapping_mul(2_246_822_519);
    ((v >> 8) & 0xffff) as f32 / 65_535.0
}

/// Torn strips hanging round a ring about `c`, `r` out along `x` and `z`, falling about `len`
/// along `down`, each its own length and shade, so a hem or cuff reads as rags. `skin` binds a
/// strip by the way it faces out.
#[allow(clippy::too_many_arguments)]
pub(super) fn tatters(
    b: &mut Build,
    c: Vec3,
    (x, z): (Vec3, Vec3),
    down: Vec3,
    r: (f32, f32),
    n: u32,
    len: f32,
    color: [f32; 3],
    seed: u32,
    skin: impl Fn(Vec3) -> Skin,
) {
    let w = TAU * (r.0 + r.1) * 0.5 / n as f32 * 0.6;
    for k in 0..n {
        let a = TAU * (k as f32 + 0.35 * (jit(seed, k) - 0.5)) / n as f32;
        let out = x * (a.cos() * r.0) + z * (a.sin() * r.1);
        let dir = out.normalize_or_zero();
        let l = len * (0.3 + 0.9 * jit(seed, k + 100));
        let base = c + out - down * (len * 0.06);
        let tip = base + down * l + dir * (l * 0.15);
        let side = down.cross(dir).normalize_or_zero();
        let side = if side == Vec3::ZERO { X } else { side };
        let tint = shade(color, 0.75 + 0.35 * jit(seed, k + 200));
        let s = skin(dir);
        b.tube(
            base,
            tip,
            side,
            4,
            &[0.0, 1.0],
            move |f| (w * (1.0 - 0.6 * f), w * 0.18),
            move |_| tint,
            move |_| s,
            true,
        );
    }
}

/// A habit's skirt torn to strips round its hem, its holes patched and sewn with rope: the skirt
/// runs from `top` down to `low`, `r` out at the top and flaring by `flare` to the hem, bound to
/// the pelvis and more to each thigh toward the hem, as the skirt is.
pub(super) fn ragged_skirt(
    b: &mut Build,
    top: Vec3,
    low: Vec3,
    r: (f32, f32),
    flare: f32,
    cloth: [f32; 3],
    [pelvis, tl, tr]: [u16; 3],
) {
    let binds = move |dir: Vec3, leg: f32| -> Skin {
        let left = ((dir.x + 0.7) / 1.4).clamp(0.0, 1.0);
        (
            [pelvis, tl, tr, 0],
            [1.0 - leg, leg * left, leg * (1.0 - left), 0.0],
        )
    };
    let len = top.y - low.y;
    let hem = (r.0 * (1.0 + flare), r.1 * (1.0 + flare));
    tatters(
        b,
        low,
        (X, FWD),
        -UP,
        hem,
        18,
        len * 0.32,
        shade(cloth, 0.6),
        7,
        move |d| binds(d, 0.75),
    );
    // Patches: one high on a hip, one low in front, one behind.
    for (k, (a, f)) in [(0.9f32, 0.3f32), (-0.35, 0.68), (2.6, 0.5)]
        .into_iter()
        .enumerate()
    {
        let g = 1.0 + flare * f;
        let out = Vec3::new(a.sin() * r.0 * g, 0.0, a.cos() * r.1 * g);
        let dir = out.normalize();
        let at = top - UP * (len * f) + out + dir * 0.008;
        let (w, h) = (len * (0.1 + 0.04 * k as f32), len * (0.12 + 0.03 * k as f32));
        patch(
            b,
            at,
            dir,
            (w, h),
            0.25 * (k as f32 - 1.0),
            PATCHES[k],
            binds(dir, 0.7 * f),
        );
    }
}

/// A patch `w` by `h` lying on cloth at `at`, facing out along `dir` and leaning by `lean`, sewn
/// round its edge with rope.
fn patch(b: &mut Build, at: Vec3, dir: Vec3, (w, h): (f32, f32), lean: f32, color: [f32; 3], s: Skin) {
    let side = UP.cross(dir).normalize();
    let tilt = (UP + side * lean).normalize();
    b.tube(
        at - tilt * h,
        at + tilt * h,
        side,
        4,
        &[0.0, 1.0],
        move |_| (w, w * 0.08),
        move |_| color,
        move |_| s,
        true,
    );
    let r = (w + h) * 0.035;
    for (u, v) in [
        (-1.0f32, -1.0f32),
        (1.0, -1.0),
        (-1.0, 1.0),
        (1.0, 1.0),
        (0.0, 1.0),
        (-1.0, 0.0),
        (1.0, 0.0),
    ] {
        let p = at + side * (w * 0.85 * u) + tilt * (h * 0.9 * v) + dir * (w * 0.1);
        b.tube(
            p - tilt * (h * 0.08),
            p + tilt * (h * 0.08),
            side,
            4,
            &[0.0, 1.0],
            move |_| (r, r),
            move |_| ROPE,
            move |_| s,
            true,
        );
    }
}

/// A habit's body worn to rags: dark creases falling from the chest, torn flaps and strips
/// hanging loose from it, each still joined at its top, and a patch on the chest. `on` gives
/// the point on the cloth at an angle round from the front (the left positive) and a height,
/// and the way out of it there; `bind` the bone at a height. The cloth runs from `belt` to
/// `chest` high.
#[allow(clippy::too_many_arguments)]
pub(super) fn ragged_torso(
    b: &mut Build,
    on: impl Fn(f32, f32) -> (Vec3, Vec3),
    bind: impl Fn(f32) -> u16,
    (belt, chest): (f32, f32),
    u: f32,
    cloth: [f32; 3],
) {
    let crease = shade(cloth, 0.62);
    for (k, a) in [-0.95f32, -0.35, 0.3, 0.9, 2.3, -2.6, PI].into_iter().enumerate() {
        let top = chest - (0.05 + 0.15 * jit(41, k as u32)) * u;
        let pts: Vec<Vec3> = (0..=4)
            .map(|i| {
                let y = top + (belt - top) * i as f32 / 4.0;
                let a = a + 0.06 * (i as f32 - 2.0) * (jit(43, k as u32) - 0.5);
                let (p, out) = on(a, y);
                p + out * (0.004 * u)
            })
            .collect();
        chain(b, &pts, 0.012 * u, 0.02 * u, crease, bind((top + belt) * 0.5));
    }
    // Torn flaps hanging loose, each still joined at its top: some alone, some a tear split into
    // two or three strips side by side.
    let flaps: [(f32, f32, u32); 6] = [
        (-0.55, 0.85, 3),
        (0.7, 0.6, 2),
        (1.5, 0.4, 1),
        (-1.4, 0.35, 2),
        (2.4, 0.75, 3),
        (-2.5, 0.5, 1),
    ];
    for (k, (a, f, n)) in flaps.into_iter().enumerate() {
        let y = belt + (chest - belt) * f;
        for i in 0..n {
            let m = (k * 3) as u32 + i;
            let a = a + 0.13 * (i as f32 - (n - 1) as f32 * 0.5);
            let (p, out) = on(a, y + 0.03 * u * jit(57, m));
            let side = UP.cross(out).normalize();
            let l = (0.2 + 0.22 * jit(47, m)) * u;
            let w = (0.05 + 0.025 * jit(59, m)) * u;
            let tip = p - UP * l
                + out * (0.06 * u + 0.05 * u * jit(61, m))
                + side * (0.04 * u * (jit(63, m) - 0.5));
            let tint = shade(cloth, 0.7 + 0.25 * jit(67, m));
            let on_bone = one(bind(y));
            b.tube(
                p - out * (0.01 * u),
                tip,
                side,
                4,
                &[0.0, 1.0],
                move |t| (w * (1.0 - 0.55 * t), 0.01 * u),
                move |_| tint,
                move |_| on_bone,
                true,
            );
        }
    }
    let y = belt + (chest - belt) * 0.85;
    let (p, out) = on(-0.75, y);
    patch(
        b,
        p + out * (0.008 * u),
        out,
        (0.09 * u, 0.1 * u),
        -0.2,
        PATCHES[0],
        one(bind(y)),
    );
}

/// A ring of `n` points round `c`, `r` out along `x` and `y`.
fn ring(c: Vec3, x: Vec3, y: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    (0..=n)
        .map(|k| {
            let a = TAU * k as f32 / n as f32;
            c + x * (a.cos() * r) + y * (a.sin() * r)
        })
        .collect()
}

/// An open staring eye facing `fwd` at `at`, `r` wide: a white almond rimmed dark, a dark red iris
/// glowing and a black pupil.
fn staring_eye(b: &mut Build, at: Vec3, fwd: Vec3, r: f32, on: u16) {
    let side = UP.cross(fwd).normalize() * -1.0;
    b.egg(
        at,
        Vec3::new(r * 1.15, r * 0.62, r * 0.2),
        side,
        UP,
        0.0,
        BLACK,
        on,
        10,
    );
    b.egg(
        at + fwd * (r * 0.06),
        Vec3::new(r, r * 0.5, r * 0.2),
        side,
        UP,
        0.0,
        WHITE,
        on,
        10,
    );
    b.glowing = true;
    b.ball(
        at + fwd * (r * 0.14),
        Vec3::new(r * 0.36, r * 0.36, r * 0.16),
        0.0,
        GLOW,
        on,
        10,
    );
    b.glowing = false;
    b.ball(
        at + fwd * (r * 0.2),
        Vec3::new(r * 0.16, r * 0.2, r * 0.12),
        0.0,
        BLACK,
        on,
        8,
    );
}

/// A short seam of cut lines from `a` toward `z` across a surface facing `out`: a pale scar, or a
/// crack glowing dark red.
fn scar(b: &mut Build, (a, z): (Vec3, Vec3), out: Vec3, r: f32, color: [f32; 3], glow: bool, on: u16) {
    b.glowing = glow;
    chain(b, &[a, (a + z) * 0.5 + out * (r * 0.4), z], r, r * 0.6, color, on);
    b.glowing = false;
}

impl Cult<'_> {
    fn wear(&self, b: &mut Build, name: &str) {
        match name {
            "slit-mask" => self.mask(b, BLACK, false),
            "eye-mask" => self.eye_mask(b),
            "eyes-mask" => self.eyes_mask(b),
            "void-mask" => self.mask(b, [0.03, 0.03, 0.04], true),
            "cracked-mask" => self.cracked_mask(b),
            "habit" => self.habit(b),
            "cowl" => self.cowl(b),
            "tall-hood" => self.tall_hood(b),
            "cut-scars" => self.cut_scars(b),
            "eye-sigil" => self.eye_sigil(b),
            "bandage" => self.bandage(b),
            "stained-hands" => self.stained_hands(b),
            "stole" => self.stole(b),
            "finger-chain" => self.finger_chain(b),
            "cutter-apron" => self.cutter_apron(b),
            "jars" => self.jars(b),
            "reliquary" => self.reliquary(b),
            "void-orb" => self.void_orb(b),
            "palm-eye" => self.palm_eye(b),
            "palm-mouth" => self.palm_mouth(b),
            "finger-hand" => self.finger_hand(b),
            "tongue-arm" => self.tongue_arm(b),
            "wrong-arm" => self.wrong_arm(b),
            "stilt-leg" => self.stilt_leg(b),
            "eye-staff" => self.eye_staff(b),
            "scourge" => self.scourge(b),
            "bone-saw" => self.bone_saw(b),
            "ritual-knife" => self.ritual_knife(b),
            _ => {}
        }
    }

    fn hand(&self, s: f32) -> (Vec3, u16) {
        (self.t.grip(s), bone(if s > 0.0 { "hand_l" } else { "hand_r" }))
    }

    /// Where the face's front is, at `across` and `high` from the head's middle, to lay a mask on.
    fn face(&self, across: f32, high: f32) -> Vec3 {
        let (hc, h) = (self.t.hc, self.t.h);
        let (ax, ay) = (across / (h * 0.46), high / (h * 0.52));
        let z = h * 0.5 * (1.0 - ax * ax - ay * ay).max(0.05).sqrt();
        hc + X * across + UP * high + FWD * z
    }

    /// A smooth mask over the face with two eye slits, a void's starless black with dark red seeping
    /// from cracks in it.
    fn mask(&self, b: &mut Build, color: [f32; 3], cracked: bool) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        b.egg(
            hc + FWD * (h * 0.14) - UP * (h * 0.02),
            Vec3::new(h * 0.45, h * 0.53, h * 0.4),
            X,
            UP,
            0.2,
            color,
            head,
            14,
        );
        for s in [1.0f32, -1.0] {
            let at = self.face(s * h * 0.16, h * 0.03) + FWD * (h * 0.03);
            let slit = (X * s - UP * 0.25).normalize();
            b.egg(
                at,
                Vec3::new(h * 0.09, h * 0.02, h * 0.02),
                slit,
                UP,
                0.0,
                [0.0; 3],
                head,
                8,
            );
        }
        if cracked {
            for (a, z) in [
                ((0.12f32, 0.35f32), (0.03, -0.1)),
                ((-0.25, -0.15), (0.0, -0.4)),
                ((0.2, -0.05), (0.32, -0.3)),
            ] {
                let (p, q) = (self.face(a.0 * h, a.1 * h), self.face(z.0 * h, z.1 * h));
                scar(
                    b,
                    (p + FWD * (h * 0.03), q + FWD * (h * 0.03)),
                    FWD,
                    h * 0.018,
                    GLOW,
                    true,
                    head,
                );
            }
        }
        b.part = BODY_PART;
    }

    /// A smooth white mask painted as a single great staring eye, no slits.
    fn eye_mask(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        b.egg(
            hc + FWD * (h * 0.14) - UP * (h * 0.02),
            Vec3::new(h * 0.45, h * 0.53, h * 0.4),
            X,
            UP,
            0.2,
            MASK,
            head,
            14,
        );
        staring_eye(
            b,
            self.face(0.0, h * 0.02) + FWD * (h * 0.02),
            FWD,
            h * 0.32,
            head,
        );
        b.part = BODY_PART;
    }

    /// A black mask covered in staring eyes, all glowing.
    fn eyes_mask(&self, b: &mut Build) {
        let h = self.t.h;
        self.mask(b, BLACK, false);
        let head = bone("head");
        b.part = HEAD_PART;
        for (x, y, r) in [
            (0.0f32, 0.26f32, 0.1f32),
            (-0.22, 0.2, 0.07),
            (0.22, 0.2, 0.07),
            (0.0, -0.12, 0.08),
            (-0.18, -0.26, 0.06),
            (0.18, -0.26, 0.06),
            (0.3, -0.05, 0.05),
            (-0.3, -0.05, 0.05),
        ] {
            staring_eye(b, self.face(x * h, y * h) + FWD * (h * 0.04), FWD, r * h, head);
        }
        b.part = BODY_PART;
    }

    /// A pale mask split with cracks, dark red light pouring from them and the slits.
    fn cracked_mask(&self, b: &mut Build) {
        self.mask(b, MASK, true);
        let h = self.t.h;
        let head = bone("head");
        b.part = HEAD_PART;
        b.glowing = true;
        for s in [1.0f32, -1.0] {
            let at = self.face(s * h * 0.16, h * 0.03) + FWD * (h * 0.04);
            b.egg(
                at,
                Vec3::new(h * 0.07, h * 0.014, h * 0.02),
                X,
                UP,
                0.0,
                GLOW,
                head,
                8,
            );
        }
        b.glowing = false;
        b.part = BODY_PART;
    }

    /// A deep cowl of worn cloth over the head and spilling onto the shoulders, its edge folded
    /// back round the face, and the face lost in its shadow unless what was given there shows.
    fn cowl(&self, b: &mut Build) {
        let (j, u, hc, h) = (self.t.j, self.t.u, self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let hood = Vec3::new(h * 0.64, h * 0.68, h * 0.6);
        let at = hc - FWD * (h * 0.32) + UP * (h * 0.08);
        b.egg(at, hood, X, UP, 0.15, CLOTH, head, 14);
        // The folded edge lies on the hood's surface, where it's as wide as the face.
        let (rx, ry) = (h * 0.5, h * 0.56);
        let z = hood.z * (1.0 - (rx / hood.x).powi(2)).max(0.0).sqrt();
        let rim = ring(at + FWD * z - UP * (h * 0.06), X, UP, 1.0, 20)
            .into_iter()
            .enumerate()
            .map(|(k, p)| {
                let d = p - (at + FWD * z - UP * (h * 0.06));
                // Worn uneven, sagging here and there.
                let g = 0.92 + 0.14 * jit(5, k as u32 % 20);
                at + FWD * z - UP * (h * 0.06) + Vec3::new(d.x * rx * g, d.y * ry * g, 0.0)
            })
            .collect::<Vec<_>>();
        chain(b, &rim, h * 0.06, h * 0.06, shade(CLOTH, 0.8), head);
        // The cowl's point, falling back from the crown.
        let crown = at + UP * (hood.y * 0.55) - FWD * (hood.z * 0.45);
        cone(
            b,
            crown,
            crown + UP * (h * 0.35) - FWD * (h * 0.45),
            h * 0.38,
            0.0,
            CLOTH,
            head,
        );
        if self.shadowed && !self.masked {
            // The face lost in the hood's shadow.
            b.egg(
                hc + FWD * (h * 0.5) - UP * (h * 0.04),
                Vec3::new(rx * 0.95, ry * 0.95, h * 0.1),
                X,
                UP,
                0.1,
                [0.015, 0.012, 0.012],
                head,
                14,
            );
        }
        b.part = BODY_PART;
        // Its hem torn to strips over the chest, back and shoulders.
        let s3 = bone("spine_03");
        tatters(
            b,
            Vec3::new(0.0, j.neck.y - 0.12 * u, -self.t.chest[1] * 0.1),
            (X, FWD),
            -UP,
            (self.t.chest[0] * 0.95, self.t.chest[1] * 1.15),
            16,
            0.55 * u,
            CLOTH,
            19,
            move |_| one(s3),
        );
    }

    /// A habit's sleeves torn off just past the elbows, ragged where they end, and its rope belt
    /// knotted with its ends hanging.
    fn habit(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let [ua, fa, _, _] = self.t.shape.limbs;
        // A bare chest is bare-armed too.
        for (n, side) in if self.bare { &[][..] } else { &["l", "r"][..] }
            .iter()
            .enumerate()
        {
            let s = if *side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            let (sh, el, wr) = (j.shoulder * m, j.elbow * m, j.wrist * m);
            let (ju, jl) = (
                bone(&format!("upperarm_{side}")),
                bone(&format!("lowerarm_{side}")),
            );
            b.tube(
                sh + (el - sh) * 0.3,
                el,
                X,
                8,
                &[0.0, 1.0],
                move |_| (ua * 1.3, ua * 1.3),
                move |_| CLOTH,
                move |_| one(ju),
                false,
            );
            let d = (wr - el).normalize();
            let end = el + (wr - el) * (0.25 + 0.1 * n as f32);
            let r = fa * 1.55;
            b.tube(
                el - (el - sh).normalize() * (0.03 * u),
                end,
                X,
                8,
                &[0.0, 1.0],
                move |_| (r, r),
                move |_| CLOTH,
                move |_| one(jl),
                false,
            );
            let x = d.cross(FWD).normalize_or_zero();
            let x = if x == Vec3::ZERO { X } else { x };
            tatters(
                b,
                end,
                (x, x.cross(d)),
                d,
                (r, r),
                7,
                (wr - el).length() * 0.4,
                CLOTH,
                31 + n as u32,
                move |_| one(jl),
            );
        }
        // The rope belt's knot and two ends hanging, a knot in each.
        let front = self.t.shape.torso[1][1].max(self.t.shape.torso[0][1]) * 1.15;
        let knot = Vec3::new(self.t.chest[0] * 0.3, j.spine_01.y - 0.12 * u, front);
        let pelvis = bone("pelvis");
        b.ball(knot, Vec3::splat(0.07 * u), 0.0, ROPE, pelvis, 6);
        for (k, dx) in [0.0f32, 0.12].into_iter().enumerate() {
            let low = knot + Vec3::new(dx * u, -(0.9 + 0.2 * k as f32) * u, 0.05 * u);
            chain(
                b,
                &[knot, (knot + low) * 0.5 + FWD * (0.04 * u), low],
                0.03 * u,
                0.03 * u,
                ROPE,
                pelvis,
            );
            b.ball(low, Vec3::splat(0.05 * u), 0.0, ROPE, pelvis, 6);
        }
    }

    /// A tall pointed hood rising far above the head, black, its rim and a stripe up its front
    /// dark red.
    fn tall_hood(&self, b: &mut Build) {
        self.cowl(b);
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let base = hc + UP * (h * 0.5) - FWD * (h * 0.15);
        cone(
            b,
            base,
            base + UP * (h * 1.3) - FWD * (h * 0.25),
            h * 0.42,
            0.0,
            CLOTH,
            head,
        );
        let stripe = base + FWD * (h * 0.36);
        chain(
            b,
            &[
                stripe,
                stripe + UP * (h * 0.6) - FWD * (h * 0.15),
                base + UP * (h * 1.25) - FWD * (h * 0.24),
            ],
            h * 0.04,
            h * 0.02,
            CRIMSON,
            head,
        );
        b.part = BODY_PART;
    }

    /// Scars cut all over what skin shows: the face, the forearms, the hands and the chest, some
    /// healed pale and some glowing dark red in the cut.
    fn cut_scars(&self, b: &mut Build) {
        let (j, u, chest, h) = (self.t.j, self.t.u, self.t.chest, self.t.h);
        let pale = shade(self.skin, 1.3);
        let dark = shade(self.skin, 0.6);
        // Down the chest and belly, when they're bare.
        let s2 = bone("spine_02");
        for k in 0..if self.bare { 9 } else { 0 } {
            let f = k as f32;
            let x = ((f * 2.39).sin() * 0.7) * chest[0];
            let y = j.spine_01.y + (j.shoulder.y - j.spine_01.y) * ((f * 0.37) % 1.0);
            let at = Vec3::new(x, y, chest[1] * 1.02);
            let way = (X * (f * 1.7).cos() + UP * (f * 1.3).sin() * 0.6).normalize();
            let color = if k % 3 == 0 {
                GLOW
            } else if k % 2 == 0 {
                dark
            } else {
                pale
            };
            scar(
                b,
                (at - way * (0.16 * u), at + way * (0.16 * u)),
                FWD,
                0.02 * u,
                color,
                k % 3 == 0,
                s2,
            );
        }
        // Across the forearms, as a ladder of cuts.
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            let (el, wr) = (j.elbow * m, j.wrist * m);
            let r = self.t.shape.limbs[1];
            let fore = bone(&format!("lowerarm_{side}"));
            let along = (wr - el).normalize();
            let out = FWD;
            for k in 0..5 {
                let at = el + (wr - el) * (0.25 + 0.14 * k as f32) + out * (r * 0.95);
                let across = along.cross(out).normalize();
                let glow = k == 2;
                let color = if glow { GLOW } else { pale };
                scar(
                    b,
                    (at - across * (r * 0.6), at + across * (r * 0.6)),
                    out,
                    0.015 * u,
                    color,
                    glow,
                    fore,
                );
            }
        }
        // Over the face.
        let head = bone("head");
        b.part = HEAD_PART;
        for (a, z, glow) in [
            ((0.2f32, 0.3f32), (0.3, -0.15), true),
            ((-0.1, 0.38), (-0.3, 0.1), false),
            ((-0.15, -0.2), (0.05, -0.35), false),
        ] {
            let (p, q) = (self.face(a.0 * h, a.1 * h), self.face(z.0 * h, z.1 * h));
            scar(
                b,
                (p, q),
                FWD,
                h * 0.016,
                if glow { GLOW } else { pale },
                glow,
                head,
            );
        }
        b.part = BODY_PART;
    }

    /// An open staring eye stitched on the chest in dull dark red thread, its pupil glowing.
    fn eye_sigil(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let at = Vec3::new(0.0, j.spine_03.y - 0.05 * u, chest[1] * 1.04);
        let on = bone("spine_03");
        let r = 0.22 * u;
        for e in [1.0f32, -1.0] {
            let lid: Vec<Vec3> = (0..=10)
                .map(|k| {
                    let a = PI * k as f32 / 10.0;
                    at + X * (a.cos() * r) + UP * (e * a.sin() * r * 0.5)
                })
                .collect();
            chain(b, &lid, 0.022 * u, 0.022 * u, CRIMSON, on);
        }
        chain(b, &ring(at, X, UP, r * 0.3, 10), 0.02 * u, 0.02 * u, CRIMSON, on);
        b.glowing = true;
        b.ball(
            at + FWD * (0.01 * u),
            Vec3::new(0.06, 0.06, 0.02) * u,
            0.0,
            GLOW,
            on,
            6,
        );
        b.glowing = false;
    }

    /// Linen wound round the left hand and wrist, stained dark red where it seeps.
    fn bandage(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let (wr, el) = (j.wrist, j.elbow);
        let (grip, hand) = self.hand(1.0);
        let r = self.t.shape.limbs[1];
        let along = (wr - el).normalize();
        let side = along.cross(FWD).normalize();
        for k in 0..6 {
            let f = k as f32 / 5.0;
            let c = el + (wr - el) * 0.65 + (grip - (el + (wr - el) * 0.65)) * f;
            let rr = r * (1.08 + 0.1 * f) + 0.02 * u;
            let pts = ring(c, side, along.cross(side).normalize(), rr, 10);
            chain(
                b,
                &pts,
                0.03 * u,
                0.03 * u,
                if k == 4 { CRIMSON } else { LINEN },
                hand,
            );
        }
    }

    /// Hands stained dark red to the wrist, the stain glowing faintly at the fingertips.
    fn stained_hands(&self, b: &mut Build) {
        let hand_r = self.t.shape.hand;
        for s in [1.0f32, -1.0] {
            let (grip, hand) = self.hand(s);
            b.ball(grip, Vec3::new(0.42, 0.55, 0.42) * hand_r, 0.0, CRIMSON, hand, 8);
            b.glowing = true;
            b.ball(
                grip - UP * (hand_r * 0.45),
                Vec3::splat(hand_r * 0.18),
                0.0,
                GLOW,
                hand,
                6,
            );
            b.glowing = false;
        }
    }

    /// A long stole hanging down the front from the neck, black with dark red edges, an eye at
    /// each end, and a second layer over the shoulders.
    fn stole(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let low = j.knee.y;
        let cloth = shade(CLOTH, 0.5);
        let s2 = bone("spine_02");
        for (n, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let top = Vec3::new(s * chest[0] * 0.45, j.shoulder.y + 0.05 * u, chest[1] * 0.9);
            let bot = Vec3::new(s * chest[0] * 0.35, low, chest[1] * 1.25);
            slab(b, top, bot, X, 0.17 * u, 0.025 * u, cloth, s2);
            // Over the shoulder and down the back a way.
            let back = Vec3::new(s * chest[0] * 0.5, j.shoulder.y - 0.3 * u, -chest[1] * 1.05);
            let over = Vec3::new(s * chest[0] * 0.5, j.shoulder.y + 0.1 * u, -chest[1] * 0.1);
            slab(b, top, over, X, 0.17 * u, 0.025 * u, cloth, bone("spine_03"));
            slab(b, over, back, X, 0.17 * u, 0.025 * u, cloth, bone("spine_03"));
            // Sewn with dark red cross-stitches down its length.
            for k in 0..6 {
                let p = top + (bot - top) * (0.08 + 0.13 * k as f32) + FWD * (0.03 * u);
                for d in [-1.0f32, 1.0] {
                    chain(
                        b,
                        &[
                            p + X * (0.05 * u) + UP * (d * 0.04 * u),
                            p - X * (0.05 * u) - UP * (d * 0.04 * u),
                        ],
                        0.01 * u,
                        0.01 * u,
                        THREAD,
                        s2,
                    );
                }
            }
            tatters(
                b,
                bot,
                (X, FWD),
                -UP,
                (0.17 * u, 0.02 * u),
                4,
                0.3 * u,
                cloth,
                61 + n as u32,
                move |_| one(s2),
            );
            staring_eye(
                b,
                bot + UP * (0.3 * u) + FWD * (0.05 * u),
                FWD,
                0.13 * u,
                bone("pelvis"),
            );
        }
    }

    /// A chain of severed fingers worn across the chest from the left shoulder to the right hip.
    fn finger_chain(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let on = bone("spine_02");
        let pts: Vec<Vec3> = (0..=10)
            .map(|k| {
                let t = k as f32 / 10.0;
                Vec3::new(
                    chest[0] * (0.85 - 1.75 * t),
                    j.shoulder.y + 0.04 * u + (j.spine_01.y - j.shoulder.y) * t,
                    chest[1] * (0.75 + 0.6 * (PI * t).sin().min(0.75)) + 0.05 * u,
                )
            })
            .collect();
        chain(b, &pts, 0.015 * u, 0.015 * u, STEEL, on);
        for (k, p) in pts.iter().enumerate().skip(1).step_by(2) {
            let l = (0.12 + 0.06 * jit(71, k as u32)) * u;
            cone(
                b,
                *p,
                *p - UP * l + FWD * (0.03 * u) + X * (0.03 * u * (jit(73, k as u32) - 0.5)),
                0.03 * u,
                0.022 * u,
                WRONG,
                on,
            );
        }
    }

    /// A cutter's long leather apron, black with old stains, straps crossing at the back.
    fn cutter_apron(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let on = bone("spine_02");
        let top = Vec3::new(0.0, j.spine_03.y + 0.15 * u, chest[1] * 1.08);
        let mid = Vec3::new(0.0, j.pelvis.y, self.t.shape.torso[1][1].max(chest[1]) * 1.12);
        let bot = Vec3::new(0.0, j.knee.y - 0.2 * u, chest[1] * 1.0);
        slab(b, top, mid, X, chest[0] * 0.75, 0.04 * u, LEATHER, on);
        slab(b, mid, bot, X, chest[0] * 0.9, 0.04 * u, LEATHER, bone("pelvis"));
        for (x, y) in [(0.3f32, 0.2f32), (-0.25, -0.3), (0.1, -0.7)] {
            b.egg(
                mid + Vec3::new(x * chest[0], y * u, 0.045 * u),
                Vec3::new(0.12, 0.08, 0.01) * u,
                X,
                UP,
                0.0,
                [0.18, 0.06, 0.12],
                bone("pelvis"),
                6,
            );
        }
        // A strap round the neck.
        chain(
            b,
            &[
                top + X * (chest[0] * 0.6),
                Vec3::new(chest[0] * 0.45, j.neck.y + 0.05 * u, 0.0),
                Vec3::new(-chest[0] * 0.45, j.neck.y + 0.05 * u, 0.0),
                top - X * (chest[0] * 0.6),
            ],
            0.03 * u,
            0.03 * u,
            LEATHER,
            bone("spine_03"),
        );
        // Knives hung along its belt.
        for k in 0..3 {
            let x = (k as f32 - 1.0) * chest[0] * 0.45;
            let at = mid + Vec3::new(x, 0.05 * u, 0.06 * u);
            slab(
                b,
                at,
                at - UP * (0.12 * u),
                X,
                0.03 * u,
                0.03 * u,
                WOOD,
                bone("pelvis"),
            );
            cone(
                b,
                at - UP * (0.12 * u),
                at - UP * (0.42 * u),
                0.04 * u,
                0.0,
                STEEL,
                bone("pelvis"),
            );
        }
    }

    /// Glass jars hung from the belt, each with something given floating in dark red: an eye, a
    /// finger, a tongue.
    fn jars(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let hips = self.t.shape.torso[0];
        for (k, (x, z)) in [(0.95f32, 0.45f32), (-0.95, 0.4), (0.55, 0.9)]
            .into_iter()
            .enumerate()
        {
            let at = Vec3::new(
                x * hips[0] * 1.15,
                j.pelvis.y - (0.25 + 0.05 * k as f32) * u,
                z * hips[1] * 1.1,
            );
            let on = bone("pelvis");
            b.tube(
                at - UP * (0.18 * u),
                at + UP * (0.18 * u),
                X,
                10,
                &[0.0, 1.0],
                move |_| (0.12 * u, 0.12 * u),
                move |_| GLASS,
                move |_| one(on),
                true,
            );
            b.tube(
                at + UP * (0.18 * u),
                at + UP * (0.24 * u),
                X,
                10,
                &[0.0, 1.0],
                move |_| (0.1 * u, 0.1 * u),
                move |_| LEATHER,
                move |_| one(on),
                true,
            );
            b.glowing = true;
            b.ball(at + FWD * (0.06 * u), Vec3::splat(0.06 * u), 0.0, GLOW, on, 6);
            b.glowing = false;
            match k {
                0 => staring_eye(b, at + FWD * (0.12 * u), FWD, 0.06 * u, on),
                1 => cone(
                    b,
                    at - UP * (0.1 * u) + FWD * (0.12 * u),
                    at + UP * (0.1 * u) + FWD * (0.12 * u),
                    0.03 * u,
                    0.02 * u,
                    WRONG,
                    on,
                ),
                _ => b.egg(
                    at + FWD * (0.12 * u),
                    Vec3::new(0.04, 0.1, 0.02) * u,
                    X,
                    UP,
                    0.0,
                    [0.6, 0.3, 0.35],
                    on,
                    6,
                ),
            }
        }
    }

    /// A black box of offerings held before it in both hands, bound in dark red, with a jar on its
    /// lid where an eye watches.
    fn reliquary(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let on = bone("spine_01");
        let front = self.t.shape.torso[1][1].max(chest[1]);
        let half = Vec3::new(chest[0] * 0.75, 0.3 * u, 0.25 * u);
        let mid = Vec3::new(0.0, j.spine_01.y, front + half.z * 0.9);
        slab(
            b,
            mid - UP * half.y,
            mid + UP * half.y,
            X,
            half.x,
            half.z,
            WOOD,
            on,
        );
        slab(
            b,
            mid + UP * (half.y * 0.85),
            mid + UP * (half.y * 1.15),
            X,
            half.x * 1.08,
            half.z * 1.08,
            BLACK,
            on,
        );
        for f in [-0.6f32, 0.6] {
            slab(
                b,
                mid - UP * (half.y * 1.02) + X * (f * half.x),
                mid + UP * (half.y * 1.02) + X * (f * half.x),
                X,
                0.05 * u,
                half.z * 1.04,
                CRIMSON,
                on,
            );
        }
        staring_eye(b, mid + FWD * (half.z * 1.06), FWD, 0.16 * u, on);
        // Its strap round the neck.
        for e in [1.0f32, -1.0] {
            chain(
                b,
                &[
                    mid + UP * half.y + X * (e * half.x * 0.6),
                    Vec3::new(e * chest[0] * 0.55, j.spine_03.y, chest[1] * 1.05),
                    Vec3::new(e * chest[0] * 0.4, j.neck.y + 0.05 * u, 0.0),
                ],
                0.035 * u,
                0.035 * u,
                LEATHER,
                bone("spine_03"),
            );
        }
        let jar = mid + UP * (half.y * 1.15 + 0.2 * u);
        b.tube(
            jar - UP * (0.2 * u),
            jar + UP * (0.18 * u),
            X,
            10,
            &[0.0, 1.0],
            move |_| (0.15 * u, 0.15 * u),
            move |_| GLASS,
            move |_| one(on),
            true,
        );
        b.glowing = true;
        b.ball(jar, Vec3::splat(0.11 * u), 0.0, GLOW, on, 8);
        b.glowing = false;
        staring_eye(b, jar + FWD * (0.13 * u), FWD, 0.1 * u, on);
    }

    /// A little orb of the starless dark hovering over the left hand, a dark red ring round it.
    fn void_orb(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand(1.0);
        let at = grip + FWD * (0.35 * u) + UP * (0.25 * u);
        b.ball(at, Vec3::splat(0.17 * u), 0.0, [0.01, 0.01, 0.02], hand, 10);
        b.glowing = true;
        chain(
            b,
            &ring(at, X, (FWD + UP * 0.4).normalize(), 0.27 * u, 14),
            0.02 * u,
            0.02 * u,
            GLOW,
            hand,
        );
        for k in 0..5 {
            let a = TAU * k as f32 / 5.0;
            b.ball(
                at + Vec3::new(a.cos(), 0.6 * a.sin(), a.sin()) * (0.38 * u),
                Vec3::splat(0.03 * u),
                0.0,
                GLOW,
                hand,
                4,
            );
        }
        b.glowing = false;
    }

    /// An eye opened in the back of the left hand, facing out.
    fn palm_eye(&self, b: &mut Build) {
        let (grip, hand) = self.hand(1.0);
        let r = self.t.shape.hand;
        staring_eye(b, grip + FWD * (r * 0.45), FWD, r * 0.38, hand);
    }

    /// A mouth opened in the left hand, lips parted on teeth.
    fn palm_mouth(&self, b: &mut Build) {
        let (grip, hand) = self.hand(1.0);
        let r = self.t.shape.hand;
        let at = grip + FWD * (r * 0.42);
        b.egg(
            at,
            Vec3::new(r * 0.42, r * 0.22, r * 0.1),
            X,
            UP,
            0.0,
            shade(self.skin, 0.55),
            hand,
            10,
        );
        b.egg(
            at + FWD * (r * 0.04),
            Vec3::new(r * 0.32, r * 0.13, r * 0.1),
            X,
            UP,
            0.0,
            [0.1, 0.02, 0.05],
            hand,
            8,
        );
        for k in 0..5 {
            let x = (k as f32 - 2.0) * r * 0.12;
            for e in [1.0f32, -1.0] {
                let p = at + X * x + UP * (e * r * 0.12) + FWD * (r * 0.08);
                cone(b, p, p - UP * (e * r * 0.08), r * 0.04, 0.0, WHITE, hand);
            }
        }
    }

    /// The right hand become a spray of long fingers, too many and too jointed, pale and wrong,
    /// dark red light in the joints.
    fn finger_hand(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand(-1.0);
        let base = self.t.j.wrist * Vec3::new(-1.0, 1.0, 1.0);
        for k in 0..7 {
            let a = PI * (k as f32 / 6.0) - PI * 0.5;
            let spread = (X * (-a.sin()) + FWD * a.cos() * 0.6).normalize();
            let down = -UP;
            let pts: Vec<Vec3> = (0..5)
                .map(|i| {
                    let f = i as f32 / 4.0;
                    base + spread * (0.4 * u * f.sqrt() + 0.15 * u * f)
                        + down * (1.0 * u * f + 0.06 * u * (f * 9.0).sin())
                })
                .collect();
            chain(b, &pts, 0.05 * u, 0.025 * u, WRONG, hand);
            b.glowing = true;
            for p in pts.iter().skip(1).take(3) {
                b.ball(*p, Vec3::splat(0.04 * u), 0.0, GLOW, hand, 5);
            }
            b.glowing = false;
        }
        let _ = grip;
    }

    /// The left arm given up, and a bundle of long tongues hanging from the shoulder in its place,
    /// curling, wet dark red at the roots.
    fn tongue_arm(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let sh = j.shoulder;
        let el = j.elbow;
        let up_arm = bone("upperarm_l");
        let fore = bone("lowerarm_l");
        b.ball(
            sh,
            Vec3::splat(self.t.shape.limbs[0] * 1.2),
            0.0,
            CLOTH,
            up_arm,
            10,
        );
        b.glowing = true;
        b.ball(
            sh - UP * (self.t.shape.limbs[0] * 0.8),
            Vec3::splat(self.t.shape.limbs[0] * 0.9),
            0.0,
            GLOW,
            up_arm,
            8,
        );
        b.glowing = false;
        let flesh = [0.66, 0.36, 0.42];
        for k in 0..4 {
            let a = TAU * k as f32 / 4.0 + 0.4;
            let off = Vec3::new(a.cos(), 0.0, a.sin()) * (0.17 * u);
            let len = 1.0 + 0.25 * (k % 3) as f32;
            let pts: Vec<Vec3> = (0..6)
                .map(|i| {
                    let f = i as f32 / 5.0;
                    let curl = Vec3::new((f * 5.0 + a).sin() * 0.12, 0.0, (f * 4.0 + a).cos() * 0.12) * u;
                    sh - UP * (self.t.shape.limbs[0] * 0.8)
                        + off * (1.0 + f)
                        + (el - sh) * (f * len * 1.25)
                        + curl
                })
                .collect();
            chain(
                b,
                &pts,
                0.15 * u,
                0.06 * u,
                if k % 2 == 0 { flesh } else { shade(flesh, 0.85) },
                if k < 2 { up_arm } else { fore },
            );
        }
    }

    /// The left arm given up for a long black limb of too many joints, reaching nearly to the
    /// ground, dark red glowing in its cracks, three long fingers at its end.
    fn wrong_arm(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let sh = j.shoulder;
        let up_arm = bone("upperarm_l");
        let fore = bone("lowerarm_l");
        let hand = bone("hand_l");
        let ground = 0.35 * u;
        let pts: Vec<Vec3> = (0..6)
            .map(|i| {
                let f = i as f32 / 5.0;
                sh + X * (0.25 * u * (f * 3.0).sin() + 0.1 * u) + FWD * (0.15 * u * (f * 4.0).cos())
                    - UP * ((sh.y - ground) * f)
            })
            .collect();
        for (i, w) in pts.windows(2).enumerate() {
            let on = match i {
                0 | 1 => up_arm,
                2 | 3 => fore,
                _ => hand,
            };
            chain(
                b,
                &[w[0], w[1]],
                0.1 * u * (1.0 - 0.1 * i as f32),
                0.08 * u,
                BLACK,
                on,
            );
            b.glowing = true;
            b.ball(w[1], Vec3::splat(0.08 * u), 0.0, GLOW, on, 6);
            b.glowing = false;
        }
        let end = pts[5];
        for k in 0..3 {
            let a = (k as f32 - 1.0) * 0.5;
            chain(
                b,
                &[
                    end,
                    end + (X * a + FWD * 0.6 - UP).normalize() * (0.35 * u),
                    end + (X * a * 1.2 + FWD - UP * 0.4).normalize() * (0.6 * u),
                ],
                0.04 * u,
                0.015 * u,
                BLACK,
                hand,
            );
        }
    }

    /// The right leg given up for a stilt of black bone from the hip, bound in dark red cloth, a
    /// spike for a foot.
    fn stilt_leg(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let m = Vec3::new(-1.0, 1.0, 1.0);
        let (hip, kn, ank) = (j.hip * m, j.knee * m, j.ankle * m);
        let th = bone("thigh_r");
        let calf = bone("calf_r");
        let r = self.t.shape.limbs[2];
        b.tube(
            hip + UP * 0.1,
            hip + (kn - hip) * 0.35,
            X,
            8,
            &[0.0, 1.0],
            move |f| (r * (1.0 - 0.3 * f), r * (1.0 - 0.3 * f)),
            move |_| CLOTH,
            move |_| one(th),
            true,
        );
        chain(b, &[hip + (kn - hip) * 0.3, kn], 0.09 * u, 0.07 * u, BLACK, th);
        for f in [0.45f32, 0.6, 0.75] {
            let c = hip + (kn - hip) * f;
            chain(
                b,
                &ring(c, X, FWD, 0.11 * u, 8),
                0.025 * u,
                0.025 * u,
                CRIMSON,
                th,
            );
        }
        b.glowing = true;
        b.ball(kn, Vec3::splat(0.1 * u), 0.0, GLOW, calf, 6);
        b.glowing = false;
        cone(
            b,
            kn,
            Vec3::new(ank.x, 0.0, ank.z),
            0.07 * u,
            0.01 * u,
            BLACK,
            calf,
        );
    }

    /// A tall black staff crowned with a ring and an open eye in it.
    fn eye_staff(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand(-1.0);
        let low = Vec3::new(grip.x, 0.0, grip.z + 0.1 * u);
        let top = grip + UP * (2.6 * u) + FWD * (0.1 * u);
        chain(b, &[low, top], 0.06 * u, 0.05 * u, BLACK, hand);
        let at = top + UP * (0.35 * u);
        chain(
            b,
            &ring(at, X, UP, 0.32 * u, 16),
            0.04 * u,
            0.04 * u,
            CRIMSON,
            hand,
        );
        staring_eye(b, at, FWD, 0.22 * u, hand);
        for k in 0..4 {
            let a = PI * 0.25 + PI * 0.5 * k as f32;
            let p = at + (X * a.cos() + UP * a.sin()) * (0.34 * u);
            cone(
                b,
                p,
                p + (X * a.cos() + UP * a.sin()) * (0.2 * u),
                0.04 * u,
                0.0,
                CRIMSON,
                hand,
            );
        }
    }

    /// A scourge in the right hand: a short black handle and knotted cords, a dark red bead in each.
    fn scourge(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand(-1.0);
        let way = Troll::ahead();
        let top = grip + way * (0.3 * u);
        chain(
            b,
            &[grip - way * (0.12 * u), top],
            0.045 * u,
            0.04 * u,
            BLACK,
            hand,
        );
        for k in 0..5 {
            let a = (k as f32 - 2.0) * 0.22;
            let pts: Vec<Vec3> = (0..5)
                .map(|i| {
                    let f = i as f32 / 4.0;
                    top + (way * 0.3 + X * a - UP).normalize() * (0.9 * u * f)
                        + X * (0.05 * u * (f * 7.0 + a * 9.0).sin())
                })
                .collect();
            chain(b, &pts, 0.02 * u, 0.015 * u, LEATHER, hand);
            b.glowing = true;
            b.ball(pts[4], Vec3::splat(0.04 * u), 0.0, GLOW, hand, 5);
            b.glowing = false;
        }
    }

    /// A bone saw in the right hand, its blade toothed.
    fn bone_saw(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand(-1.0);
        let way = Troll::ahead();
        let tip = grip + way * (0.9 * u);
        slab(
            b,
            grip - way * (0.1 * u),
            grip + way * (0.12 * u),
            X,
            0.04 * u,
            0.06 * u,
            BONE,
            hand,
        );
        let blade_top = grip + way * (0.12 * u);
        slab(b, blade_top, tip, X, 0.01 * u, 0.1 * u, STEEL, hand);
        let below = way.cross(X).normalize();
        for k in 0..8 {
            let p = blade_top + (tip - blade_top) * (k as f32 / 8.0) + below * (0.1 * u);
            cone(b, p, p + below * (0.06 * u), 0.025 * u, 0.0, STEEL, hand);
        }
    }

    /// A curved ritual knife in the right hand, black handled, its blade edged dark red.
    fn ritual_knife(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand(-1.0);
        let way = Troll::ahead();
        slab(
            b,
            grip - way * (0.1 * u),
            grip + way * (0.1 * u),
            X,
            0.035 * u,
            0.035 * u,
            BLACK,
            hand,
        );
        let bend = way.cross(X).normalize();
        let pts = [
            grip + way * (0.1 * u),
            grip + way * (0.35 * u) + bend * (0.03 * u),
            grip + way * (0.55 * u) + bend * (0.12 * u),
        ];
        chain(b, &pts, 0.05 * u, 0.008 * u, STEEL, hand);
        b.glowing = true;
        chain(
            b,
            &pts.map(|p| p + bend * (0.04 * u)),
            0.012 * u,
            0.004 * u,
            GLOW,
            hand,
        );
        b.glowing = false;
    }
}
