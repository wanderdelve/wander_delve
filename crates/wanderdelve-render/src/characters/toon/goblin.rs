//! What goblins grow, carry and wear on a person's body, so they play the people clips: a
//! brute's gut and brawn, a sapper's
//! keg and goggles, a junk knight's colander visor, door and fork, a hexer's bone mask, charms
//! and skull staff, a cave grub's mushroom cap and spores, a scout's lantern pole, a trapper's
//! net, jaw traps and hook, an alchemist's vials and flask, a warlock's grimoire and green fire,
//! a giant's nail club and too-small helmet, and a tinker's tool belt, wrench and gear pack. The
//! look's `trappings` lists them, as it does a troll's (toon/troll.rs).

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::super::look::Look;
use super::troll::Troll;
use super::{
    BODY, BODY_PART, Build, Colors, HEAD_PART, Joints, LEATHER, Shape, bone, chain, cone, one, shade,
};

const X: Vec3 = Vec3::X;
const UP: Vec3 = Vec3::Y;
const FWD: Vec3 = Vec3::Z;

const WOOD: [f32; 3] = [0.55, 0.4, 0.24];
const DARKWOOD: [f32; 3] = [0.36, 0.25, 0.15];
const IRON: [f32; 3] = [0.3, 0.3, 0.32];
const TIN: [f32; 3] = [0.5, 0.5, 0.53];
const BRASS: [f32; 3] = [0.78, 0.62, 0.28];
const BONE: [f32; 3] = [0.88, 0.84, 0.72];
const GLASS: [f32; 3] = [0.62, 0.84, 0.9];
const DARK: [f32; 3] = [0.04, 0.03, 0.03];
const ROPE: [f32; 3] = [0.62, 0.52, 0.34];
const RED: [f32; 3] = [0.7, 0.16, 0.12];
const SPARK: [f32; 3] = [1.0, 0.72, 0.25];
const WITCHFIRE: [f32; 3] = [0.5, 1.0, 0.45];
const SPORE: [f32; 3] = [0.6, 1.0, 0.85];

/// What a body's goblin trappings put on it.
pub(super) fn dress(b: &mut Build, shape: &Shape, look: &Look, j: &Joints, c: &Colors) {
    let has = |t: &str| look.trappings.iter().any(|w| w == t);
    b.region = BODY;
    b.part = BODY_PART;
    let t = Troll::of(shape, j);
    let g = Goblin { t: &t, skin: c.skin };
    for name in [
        "gut",
        "brawn",
        "goggles",
        "kegpack",
        "colander",
        "door",
        "bonemask",
        "charms",
        "mushroom-cap",
        "spores",
        "net",
        "traps",
        "vials",
        "grimoire",
        "witchfire",
        "tiny-helm",
        "toolbelt",
        "gearpack",
    ] {
        if has(name) {
            g.wear(b, name);
        }
    }
    // What the right hand holds: the first listed of these.
    if let Some(name) = [
        "fork",
        "skull-staff",
        "lantern-pole",
        "hook-pole",
        "flask",
        "club",
        "wrench",
    ]
    .into_iter()
    .find(|n| has(n))
    {
        g.wear(b, name);
    }
    b.glowing = false;
    b.region = BODY;
    b.part = BODY_PART;
}

struct Goblin<'a> {
    t: &'a Troll<'a>,
    skin: [f32; 3],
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

/// A ring of `n` points round `c`, `r` out along `x` and `y`.
fn ring(c: Vec3, x: Vec3, y: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    (0..=n)
        .map(|k| {
            let a = TAU * k as f32 / n as f32;
            c + x * (a.cos() * r) + y * (a.sin() * r)
        })
        .collect()
}

/// A pole from below the hand at `grip` along `way`, `len` long, on `hand`. Gives back its top.
fn pole(b: &mut Build, grip: Vec3, way: Vec3, len: f32, r: f32, color: [f32; 3], hand: u16) -> Vec3 {
    let top = grip + way * len;
    chain(
        b,
        &[grip - way * (len * 0.25), grip, top],
        r,
        r * 0.85,
        color,
        hand,
    );
    top
}

impl Goblin<'_> {
    fn wear(&self, b: &mut Build, name: &str) {
        match name {
            "gut" => self.gut(b),
            "brawn" => self.brawn(b),
            "goggles" => self.goggles(b),
            "kegpack" => self.kegpack(b),
            "colander" => self.colander(b),
            "door" => self.door(b),
            "bonemask" => self.bonemask(b),
            "charms" => self.charms(b),
            "mushroom-cap" => self.mushroom_cap(b),
            "spores" => self.spores(b),
            "net" => self.net(b),
            "traps" => self.traps(b),
            "vials" => self.vials(b),
            "grimoire" => self.grimoire(b),
            "witchfire" => self.witchfire(b),
            "tiny-helm" => self.tiny_helm(b),
            "toolbelt" => self.toolbelt(b),
            "gearpack" => self.gearpack(b),
            "fork" => self.fork(b),
            "skull-staff" => self.skull_staff(b),
            "lantern-pole" => self.lantern_pole(b),
            "hook-pole" => self.hook_pole(b),
            "flask" => self.flask(b),
            "club" => self.club(b),
            "wrench" => self.wrench(b),
            _ => {}
        }
    }

    fn hand_r(&self) -> (Vec3, u16) {
        (self.t.grip(-1.0), bone("hand_r"))
    }

    /// A great bare gut bulging out over the belt and down over the hips, a navel in it, the
    /// belt cinched under it.
    fn gut(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let hips = self.t.shape.torso[0];
        let s1 = bone("spine_01");
        let span = j.spine_03.y - j.pelvis.y;
        let y = j.pelvis.y + span * 0.95;
        let at = Vec3::new(0.0, y, chest[1] * 0.75);
        // Twice as tall as it is deep, up into the chest.
        let r = Vec3::new(chest[0] * 1.25, span * 1.15, chest[1] * 1.5);
        b.egg(at, r, X, UP, 0.3, self.skin, s1, 14);
        b.ball(
            at + Vec3::new(0.0, -r.y * 0.1, r.z * 0.98),
            Vec3::new(0.05, 0.07, 0.03) * u,
            0.0,
            shade(self.skin, 0.55),
            s1,
            6,
        );
        // The belt, sunk under the overhang.
        let by = j.pelvis.y - 0.02 * u;
        let belt: Vec<Vec3> = ring(Vec3::ZERO, X, FWD, 1.0, 16)
            .iter()
            .map(|p| {
                Vec3::new(
                    p.x * hips[0] * 1.15,
                    by,
                    p.z * hips[1] * 1.2 + chest[1] * 0.3 * p.z.max(0.0),
                )
            })
            .collect();
        chain(b, &belt, 0.06 * u, 0.06 * u, LEATHER, bone("pelvis"));
        b.ball(
            Vec3::new(0.0, by, hips[1] * 1.2 + chest[1] * 0.3),
            Vec3::new(0.12, 0.1, 0.05) * u,
            0.0,
            IRON,
            bone("pelvis"),
            6,
        );
    }

    /// A bare barrel chest over the shoulders and slabs of muscle on thick arms.
    fn brawn(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        b.egg(
            // Its widest at the shoulders, so the torso's top corners sink into it.
            Vec3::new(0.0, j.shoulder.y + 0.12 * u, 0.0),
            Vec3::new(
                chest[0] * 1.6,
                (j.shoulder.y - j.spine_02.y) * 0.8,
                chest[1] * 1.85,
            ),
            X,
            UP,
            -0.15,
            self.skin,
            s3,
            14,
        );
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            // The joints are the left's; the right mirrors them.
            let m = Vec3::new(s, 1.0, 1.0);
            let (sho, elbow, wrist) = (j.shoulder * m, j.elbow * m, j.wrist * m);
            let arm = bone(&format!("lowerarm_{side}"));
            let w = self.t.shape.limbs[1] * 1.6;
            b.egg(
                elbow + (wrist - elbow) * 0.4,
                Vec3::new(w, (wrist - elbow).length() * 0.5, w * 0.9),
                X,
                (wrist - elbow).normalize(),
                -0.3,
                self.skin,
                arm,
                10,
            );
            let up = bone(&format!("upperarm_{side}"));
            let w = self.t.shape.limbs[0] * 1.5;
            b.egg(
                sho + (elbow - sho) * 0.45,
                Vec3::new(w, (elbow - sho).length() * 0.55, w),
                X,
                (elbow - sho).normalize(),
                0.1,
                self.skin,
                up,
                10,
            );
        }
    }

    /// Goggles pushed up on the forehead: two brass rims with glass in them, on a strap.
    fn goggles(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let y = h * 0.2;
        let strap = ring(hc + UP * y, X, FWD, h * 0.4, 14);
        chain(b, &strap, h * 0.035, h * 0.035, LEATHER, head);
        for s in [1.0f32, -1.0] {
            let at = hc + Vec3::new(s * h * 0.15, y + h * 0.03, h * 0.36);
            let out = (FWD + UP * 0.35).normalize();
            b.tube(
                at,
                at + out * (h * 0.12),
                X,
                10,
                &[0.0, 1.0],
                move |_| (h * 0.11, h * 0.11),
                |_| BRASS,
                move |_| one(head),
                false,
            );
            b.egg(
                at + out * (h * 0.1),
                Vec3::new(h * 0.09, h * 0.09, h * 0.015),
                X,
                out.cross(X),
                0.0,
                GLASS,
                head,
                10,
            );
        }
        b.part = BODY_PART;
    }

    /// A keg twice its size on its back, iron hoops round it, a fuse curling up from its top to a
    /// glowing spark.
    fn kegpack(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let r = chest[0] * 1.15;
        let low = j.pelvis.y - 0.2 * u;
        let top = self.t.hc.y + 0.1 * u;
        let z = -chest[1] - r * 0.85;
        b.tube(
            Vec3::new(0.0, low, z),
            Vec3::new(0.0, top, z),
            X,
            12,
            &[0.0, 0.5, 1.0],
            move |f| {
                let k = 1.0 + 0.12 * (PI * f).sin();
                (r * k, r * k)
            },
            |_| WOOD,
            move |_| one(s3),
            true,
        );
        for f in [0.12f32, 0.5, 0.88] {
            let y = low + (top - low) * f;
            let k = 1.0 + 0.12 * (PI * f).sin();
            chain(
                b,
                &ring(Vec3::new(0.0, y, z), X, FWD, r * k * 1.02, 16),
                0.04 * u,
                0.04 * u,
                IRON,
                s3,
            );
        }
        // Straps over the shoulders.
        for s in [1.0f32, -1.0] {
            let front = Vec3::new(s * chest[0] * 0.5, j.shoulder.y, chest[1] * 0.95);
            let under = Vec3::new(s * chest[0] * 0.9, j.spine_02.y, chest[1] * 0.6);
            let over = Vec3::new(s * chest[0] * 0.5, j.shoulder.y + 0.15 * u, -chest[1] * 0.4);
            chain(
                b,
                &[
                    under,
                    front,
                    over,
                    Vec3::new(s * r * 0.6, j.shoulder.y, z + r * 0.6),
                ],
                0.04 * u,
                0.04 * u,
                LEATHER,
                s3,
            );
        }
        let base = Vec3::new(0.0, top, z);
        let fuse = [
            base,
            base + Vec3::new(0.1, 0.35, 0.05) * u,
            base + Vec3::new(-0.1, 0.6, 0.15) * u,
            base + Vec3::new(0.05, 0.8, 0.1) * u,
        ];
        chain(b, &fuse, 0.025 * u, 0.02 * u, DARK, s3);
        b.glowing = true;
        b.ball(fuse[3], Vec3::splat(0.08 * u), 0.0, SPARK, s3, 6);
        for k in 0..4 {
            let a = k as f32 * 1.6;
            cone(
                b,
                fuse[3],
                fuse[3] + Vec3::new(a.cos(), 0.8, a.sin()) * (0.14 * u),
                0.025 * u,
                0.025 * u,
                SPARK,
                s3,
            );
        }
        b.glowing = false;
    }

    /// A colander for a visor, down over the face, dark holes all over it, on a pot rim.
    fn colander(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        // One bowl upside down, tipped forward so its front rim comes down over the eyes.
        let tilt: f32 = 0.5;
        let up = (UP * tilt.cos() + FWD * tilt.sin()).normalize();
        let deep = X.cross(up);
        let c = hc + UP * (h * 0.18) + FWD * (h * 0.06);
        let r = [h * 0.6, h * 0.5, h * 0.6];
        b.egg(c, Vec3::new(r[0], r[1], r[2]), X, up, 0.0, TIN, head, 14);
        let on = |phi: f32, th: f32, out: f32| {
            c + X * (r[0] * out * phi.sin() * th.cos())
                + up * (r[1] * out * phi.cos())
                + deep * (r[2] * out * phi.sin() * th.sin())
        };
        // Holes all over it, in rings.
        for (ring_at, n) in [(0.35f32, 6), (0.75, 10), (1.15, 14)] {
            for k in 0..n {
                let th = TAU * (k as f32 + 0.5 * (ring_at * 3.0).fract()) / n as f32;
                b.ball(on(ring_at, th, 0.99), Vec3::splat(h * 0.045), 0.0, DARK, head, 5);
            }
        }
        // The rim, and a handle out each side.
        let rim: Vec<Vec3> = (0..=20)
            .map(|k| on(PI / 2.0, TAU * k as f32 / 20.0, 1.03))
            .collect();
        chain(b, &rim, h * 0.04, h * 0.04, shade(TIN, 1.3), head);
        for s in [1.0f32, -1.0] {
            let base = on(PI / 2.0 - 0.15, if s > 0.0 { 0.0 } else { PI }, 1.0);
            let tip = base + X * (s * h * 0.2) - up * (h * 0.05);
            chain(
                b,
                &[base, tip, tip + up * (h * 0.12)],
                h * 0.03,
                h * 0.03,
                shade(TIN, 1.3),
                head,
            );
        }
        b.part = BODY_PART;
    }

    /// A door for a shield on the left forearm: planks, a cross brace and a knob.
    fn door(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let arm = bone("lowerarm_l");
        let mid = (j.elbow + j.wrist) / 2.0 + X * (self.t.shape.limbs[1] * 2.0) + FWD * (0.1 * u);
        let half = 0.95 * u;
        slab(
            b,
            mid - UP * half,
            mid + UP * half,
            FWD,
            0.6 * u,
            0.05 * u,
            WOOD,
            arm,
        );
        for k in [-1.0f32, 0.0, 1.0] {
            let z = k * 0.3 * u;
            slab(
                b,
                mid + Vec3::new(0.06 * u, -half * 0.97, z),
                mid + Vec3::new(0.06 * u, half * 0.97, z),
                FWD,
                0.015 * u,
                0.02 * u,
                DARKWOOD,
                arm,
            );
        }
        slab(
            b,
            mid + Vec3::new(0.07 * u, -half * 0.8, -0.5 * u),
            mid + Vec3::new(0.07 * u, half * 0.8, 0.5 * u),
            FWD,
            0.07 * u,
            0.025 * u,
            DARKWOOD,
            arm,
        );
        b.ball(
            mid + Vec3::new(0.1 * u, 0.0, 0.42 * u),
            Vec3::splat(0.07 * u),
            0.0,
            BRASS,
            arm,
            6,
        );
    }

    /// A fork for a lance, held out ahead in the right hand, three tines at its end.
    fn fork(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand_r();
        let way = (FWD * 0.95 + UP * 0.1).normalize();
        let end = pole(b, grip, way, 3.6 * u, 0.05 * u, WOOD, hand);
        b.ball(end, Vec3::new(0.2, 0.06, 0.08) * u, 0.0, TIN, hand, 6);
        for k in [-1.0f32, 0.0, 1.0] {
            let base = end + X * (k * 0.13 * u);
            cone(b, base, base + way * (0.7 * u), 0.03 * u, 0.03 * u, TIN, hand);
        }
    }

    /// A mask of bone over the face: dark eye holes and a row of teeth, two little horns.
    fn bonemask(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let front = hc + FWD * (h * 0.24);
        b.egg(
            front,
            Vec3::new(h * 0.46, h * 0.52, h * 0.32),
            X,
            UP,
            0.3,
            BONE,
            head,
            12,
        );
        for s in [1.0f32, -1.0] {
            b.ball(
                front + Vec3::new(s * h * 0.17, h * 0.08, h * 0.28),
                Vec3::new(h * 0.1, h * 0.12, h * 0.06),
                0.0,
                DARK,
                head,
                8,
            );
            let base = front + Vec3::new(s * h * 0.3, h * 0.38, -h * 0.05);
            cone(
                b,
                base,
                base + Vec3::new(s * 0.15, 0.4, -0.1) * h,
                h * 0.07,
                h * 0.07,
                BONE,
                head,
            );
        }
        for k in 0..6 {
            let a = (k as f32 - 2.5) * 0.22;
            b.ball(
                front + Vec3::new(a.sin() * h * 0.3, -h * 0.3, a.cos() * h * 0.28),
                Vec3::new(h * 0.035, h * 0.06, h * 0.03),
                0.0,
                shade(BONE, 1.1),
                head,
                5,
            );
        }
        b.part = BODY_PART;
    }

    /// Strings of charms round the neck: teeth, little bones and red beads hanging from a cord.
    fn charms(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        for (row, drop) in [(0, 0.25f32), (1, 0.5)] {
            let pts: Vec<Vec3> = (0..=10)
                .map(|k| {
                    let a = PI * (0.1 + 0.8 * k as f32 / 10.0);
                    Vec3::new(
                        a.cos() * chest[0] * 0.75,
                        j.shoulder.y + 0.05 * u - drop * u * a.sin(),
                        a.sin() * chest[1] * 1.12,
                    )
                })
                .collect();
            chain(b, &pts, 0.02 * u, 0.02 * u, ROPE, s3);
            for (k, p) in pts.iter().enumerate().skip(1).step_by(2) {
                match (k + row) % 3 {
                    0 => cone(
                        b,
                        *p,
                        *p - UP * (0.15 * u) + FWD * (0.03 * u),
                        0.04 * u,
                        0.03 * u,
                        BONE,
                        s3,
                    ),
                    1 => b.ball(*p, Vec3::splat(0.05 * u), 0.0, RED, s3, 6),
                    _ => chain(b, &[*p, *p - UP * (0.14 * u)], 0.025 * u, 0.025 * u, BONE, s3),
                }
            }
        }
    }

    /// A staff taller than the head, a skull on top with green light in its eyes.
    fn skull_staff(&self, b: &mut Build) {
        let (u, h) = (self.t.u, self.t.h);
        let (grip, hand) = self.hand_r();
        let way = (UP * 0.97 + FWD * 0.25).normalize();
        let len = (self.t.hc.y - grip.y) + h * 1.1;
        let top = pole(b, grip, way, len, 0.045 * u, DARKWOOD, hand);
        let sk = top + way * (h * 0.22);
        b.ball(sk, Vec3::new(h * 0.24, h * 0.24, h * 0.27), 0.1, BONE, hand, 10);
        b.ball(
            sk - UP * (h * 0.14) + FWD * (h * 0.06),
            Vec3::new(h * 0.16, h * 0.1, h * 0.16),
            0.0,
            BONE,
            hand,
            8,
        );
        b.glowing = true;
        for s in [1.0f32, -1.0] {
            b.ball(
                sk + Vec3::new(s * h * 0.09, 0.0, h * 0.22),
                Vec3::splat(h * 0.06),
                0.0,
                WITCHFIRE,
                hand,
                6,
            );
        }
        b.glowing = false;
        // Feathers tied below it.
        for s in [1.0f32, -1.0] {
            let at = top - way * (h * 0.1);
            b.egg(
                at + Vec3::new(s * 0.12, -0.25, 0.0) * u,
                Vec3::new(0.05, 0.22, 0.015) * u,
                FWD,
                (-UP + X * s * 0.3).normalize(),
                0.5,
                [0.12, 0.12, 0.14],
                hand,
                6,
            );
        }
    }

    /// A broad mushroom cap for a hat, red with pale spots.
    fn mushroom_cap(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let at = hc + UP * (h * 0.42);
        b.egg(
            at,
            Vec3::new(h * 0.85, h * 0.38, h * 0.85),
            X,
            UP,
            -0.6,
            RED,
            head,
            14,
        );
        b.ball(
            at - UP * (h * 0.12),
            Vec3::new(h * 0.8, h * 0.05, h * 0.8),
            0.0,
            [0.9, 0.86, 0.74],
            head,
            14,
        );
        for k in 0..7 {
            let a = k as f32 * 2.4;
            let r = h * (0.25 + 0.3 * (k % 3) as f32 / 2.0);
            let y = (1.0 - (r / (h * 0.85)).powi(2)).max(0.0).sqrt() * h * 0.36;
            b.ball(
                at + Vec3::new(a.cos() * r, y, a.sin() * r),
                Vec3::new(h * 0.08, h * 0.03, h * 0.08),
                0.0,
                [0.95, 0.92, 0.84],
                head,
                6,
            );
        }
        b.part = BODY_PART;
    }

    /// Glowing spores over the shoulders and back, and little mushrooms sprouting there.
    fn spores(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        for k in 0..6 {
            let a = k as f32 * 1.9;
            let at = Vec3::new(
                a.cos() * chest[0] * 0.8,
                j.shoulder.y - 0.05 * u - 0.12 * u * (k % 3) as f32,
                -chest[1] * (0.5 + 0.4 * a.sin().abs()),
            );
            chain(
                b,
                &[at, at + UP * (0.12 * u)],
                0.02 * u,
                0.02 * u,
                [0.85, 0.8, 0.7],
                s3,
            );
            b.egg(
                at + UP * (0.14 * u),
                Vec3::new(0.09, 0.05, 0.09) * u,
                X,
                UP,
                -0.4,
                [0.75, 0.68, 0.5],
                s3,
                8,
            );
        }
        b.glowing = true;
        for k in 0..16 {
            let a = k as f32 * 2.399;
            let y = j.spine_02.y + (j.shoulder.y + 0.3 * u - j.spine_02.y) * ((k * 7) % 16) as f32 / 15.0;
            let at = Vec3::new(
                a.cos() * chest[0] * 1.0,
                y,
                -chest[1] * 0.9 + a.sin() * chest[1] * 0.5 - 0.1 * u,
            );
            b.ball(at, Vec3::splat(0.035 * u), 0.0, SPORE, self.t.back_bone(y), 5);
        }
        b.glowing = false;
    }

    /// A tall pole held up and ahead, a lantern swinging from a hook at its end.
    fn lantern_pole(&self, b: &mut Build) {
        let (u, h) = (self.t.u, self.t.h);
        let (grip, hand) = self.hand_r();
        let way = (UP * 0.75 + FWD * 0.66).normalize();
        let len = (self.t.hc.y - grip.y) + h * 1.6;
        let top = pole(b, grip, way, len, 0.04 * u, DARKWOOD, hand);
        let tip = top + FWD * (0.25 * u);
        chain(
            b,
            &[top, top + UP * (0.08 * u) + FWD * (0.12 * u), tip],
            0.025 * u,
            0.025 * u,
            IRON,
            hand,
        );
        let lantern = tip - UP * (0.45 * u);
        chain(
            b,
            &[tip, lantern + UP * (0.2 * u)],
            0.012 * u,
            0.012 * u,
            IRON,
            hand,
        );
        b.egg(
            lantern + UP * (0.22 * u),
            Vec3::new(0.14, 0.07, 0.14) * u,
            X,
            UP,
            -0.5,
            IRON,
            hand,
            8,
        );
        b.glowing = true;
        b.egg(
            lantern,
            Vec3::new(0.12, 0.18, 0.12) * u,
            X,
            UP,
            0.0,
            SPARK,
            hand,
            8,
        );
        b.glowing = false;
        for k in 0..4 {
            let a = TAU * k as f32 / 4.0 + PI / 4.0;
            let off = Vec3::new(a.cos(), 0.0, a.sin()) * (0.13 * u);
            chain(
                b,
                &[lantern + off - UP * (0.18 * u), lantern + off + UP * (0.18 * u)],
                0.015 * u,
                0.015 * u,
                IRON,
                hand,
            );
        }
        b.ball(
            lantern - UP * (0.2 * u),
            Vec3::new(0.14, 0.04, 0.14) * u,
            0.0,
            IRON,
            hand,
            8,
        );
    }

    /// A net bundled over the left shoulder, its mesh hanging down the back, cork floats on it.
    fn net(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let top = Vec3::new(j.shoulder.x * 0.7, j.shoulder.y + 0.15 * u, -chest[1] * 0.2);
        b.egg(top, Vec3::new(0.3, 0.2, 0.45) * u, X, UP, 0.0, ROPE, s3, 8);
        // The mesh, a grid of cords draped down the back.
        let (w, d) = (chest[0] * 1.2, 1.3 * u);
        for k in 0..6 {
            let f = k as f32 / 5.0;
            let x = j.shoulder.x * 0.7 - w * f;
            chain(
                b,
                &[
                    top + Vec3::new(x - top.x, 0.0, -0.2 * u),
                    Vec3::new(x * 0.9, top.y - d * 0.5, -chest[1] - 0.12 * u),
                    Vec3::new(x * 0.8, top.y - d, -chest[1] - 0.05 * u),
                ],
                0.015 * u,
                0.015 * u,
                ROPE,
                s3,
            );
        }
        for r in 1..5 {
            let y = top.y - d * r as f32 / 4.6;
            chain(
                b,
                &[
                    Vec3::new(j.shoulder.x * 0.7, y, -chest[1] - 0.12 * u),
                    Vec3::new(j.shoulder.x * 0.7 - w, y, -chest[1] - 0.12 * u),
                ],
                0.015 * u,
                0.015 * u,
                ROPE,
                s3,
            );
        }
        for k in 0..3 {
            let at = Vec3::new(
                j.shoulder.x * 0.7 - w * (0.2 + 0.3 * k as f32),
                top.y - d,
                -chest[1] - 0.05 * u,
            );
            b.ball(at, Vec3::new(0.08, 0.06, 0.06) * u, 0.0, [0.75, 0.6, 0.4], s3, 6);
        }
    }

    /// Two iron jaw traps hanging at the belt, their teeth up.
    fn traps(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let hips = self.t.shape.torso[0];
        let pelvis = bone("pelvis");
        for s in [1.0f32, -1.0] {
            let at = Vec3::new(s * hips[0] * 1.05, j.pelvis.y - 0.35 * u, hips[1] * 0.2);
            let side = Vec3::new(s, 0.0, 0.0);
            chain(
                b,
                &[at + UP * (0.3 * u), at + UP * (0.25 * u)],
                0.02 * u,
                0.02 * u,
                IRON,
                pelvis,
            );
            let jaws = ring(at, UP, FWD, 0.22 * u, 12);
            chain(b, &jaws, 0.03 * u, 0.03 * u, IRON, pelvis);
            for k in 0..8 {
                let a = TAU * k as f32 / 8.0;
                let p = at + UP * (a.cos() * 0.22 * u) + FWD * (a.sin() * 0.22 * u);
                cone(
                    b,
                    p,
                    p + (at - p) * 0.4 + side * (0.05 * u),
                    0.025 * u,
                    0.025 * u,
                    TIN,
                    pelvis,
                );
            }
        }
    }

    /// A long pole with an iron hook at its top.
    fn hook_pole(&self, b: &mut Build) {
        let (u, h) = (self.t.u, self.t.h);
        let (grip, hand) = self.hand_r();
        let way = (UP * 0.95 + FWD * 0.3).normalize();
        let len = (self.t.hc.y - grip.y) + h * 1.3;
        let top = pole(b, grip, way, len, 0.04 * u, WOOD, hand);
        let curl: Vec<Vec3> = (0..=8)
            .map(|k| {
                let a = PI * 1.3 * k as f32 / 8.0;
                top + FWD * (0.22 * u * (1.0 - a.cos())) + UP * (0.25 * u * a.sin())
            })
            .collect();
        chain(b, &curl, 0.035 * u, 0.02 * u, IRON, hand);
    }

    /// A bandolier from the left shoulder to the right hip, vials of glowing brews along it.
    fn vials(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let a = Vec3::new(chest[0] * 0.75, j.shoulder.y + 0.05 * u, chest[1] * 1.05);
        let z = Vec3::new(-chest[0] * 0.9, j.pelvis.y + 0.05 * u, chest[1] * 1.15);
        let back = Vec3::new(chest[0] * 0.2, j.spine_02.y, -chest[1] * 1.1);
        chain(
            b,
            &[
                back,
                Vec3::new(chest[0] * 0.75, j.shoulder.y + 0.15 * u, 0.0),
                a,
                z,
            ],
            0.05 * u,
            0.05 * u,
            LEATHER,
            s3,
        );
        let brews = [
            [0.45, 1.0, 0.4],
            [0.85, 0.45, 1.0],
            [1.0, 0.6, 0.25],
            [0.45, 0.8, 1.0],
            [1.0, 0.4, 0.5],
        ];
        // Big enough to read from afar.
        let u = u * 1.7;
        for (k, brew) in brews.iter().enumerate() {
            let f = 0.12 + 0.18 * k as f32;
            let at = a + (z - a) * f + FWD * (0.06 * u);
            b.tube(
                at - UP * (0.1 * u),
                at + UP * (0.06 * u),
                X,
                6,
                &[0.0, 1.0],
                move |_| (0.05 * u, 0.05 * u),
                |_| GLASS,
                move |_| one(s3),
                false,
            );
            b.glowing = true;
            b.ball(
                at - UP * (0.06 * u),
                Vec3::new(0.055, 0.07, 0.055) * u,
                0.0,
                *brew,
                s3,
                6,
            );
            b.glowing = false;
            b.ball(
                at + UP * (0.09 * u),
                Vec3::new(0.03, 0.03, 0.03) * u,
                0.0,
                DARKWOOD,
                s3,
                5,
            );
        }
    }

    /// A round flask in the right hand, its brew glowing and bubbling out of its neck.
    fn flask(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand_r();
        let at = grip + FWD * (0.2 * u) + UP * (0.05 * u);
        b.ball(at, Vec3::splat(0.3 * u), 0.0, GLASS, hand, 10);
        b.tube(
            at + UP * (0.15 * u),
            at + UP * (0.45 * u),
            X,
            8,
            &[0.0, 1.0],
            move |_| (0.06 * u, 0.06 * u),
            |_| GLASS,
            move |_| one(hand),
            false,
        );
        b.glowing = true;
        b.ball(
            at - UP * (0.03 * u),
            Vec3::new(0.18, 0.13, 0.18) * u,
            0.0,
            [0.45, 1.0, 0.4],
            hand,
            8,
        );
        for k in 0..4 {
            let p = at + UP * (0.5 * u + 0.12 * u * k as f32) + X * (0.04 * u * (k as f32 * 2.0).sin());
            b.ball(
                p,
                Vec3::splat((0.05 - 0.008 * k as f32) * u),
                0.0,
                [0.6, 1.0, 0.55],
                hand,
                5,
            );
        }
        b.glowing = false;
    }

    /// A grimoire chained at the left hip, dark covers with brass corners and a glowing sigil.
    fn grimoire(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let hips = self.t.shape.torso[0];
        let pelvis = bone("pelvis");
        let at = Vec3::new(hips[0] * 1.15, j.pelvis.y - 0.45 * u, 0.05 * u);
        slab(
            b,
            at - UP * (0.3 * u),
            at + UP * (0.3 * u),
            FWD,
            0.24 * u,
            0.09 * u,
            [0.22, 0.1, 0.14],
            pelvis,
        );
        slab(
            b,
            at - UP * (0.27 * u) + X * (0.01 * u),
            at + UP * (0.27 * u) + X * (0.01 * u),
            FWD,
            0.22 * u,
            0.1 * u,
            [0.85, 0.8, 0.66],
            pelvis,
        );
        for (y, z) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            b.ball(
                at + Vec3::new(0.1 * u, y * 0.27 * u, z * 0.21 * u),
                Vec3::splat(0.04 * u),
                0.0,
                BRASS,
                pelvis,
                5,
            );
        }
        chain(
            b,
            &[
                Vec3::new(hips[0] * 0.9, j.pelvis.y + 0.05 * u, 0.1 * u),
                at + UP * (0.3 * u),
            ],
            0.025 * u,
            0.025 * u,
            IRON,
            pelvis,
        );
        b.glowing = true;
        b.egg(
            at + X * (0.1 * u),
            Vec3::new(0.1, 0.1, 0.012) * u,
            FWD,
            UP,
            0.0,
            WITCHFIRE,
            pelvis,
            6,
        );
        b.glowing = false;
    }

    /// Green fire held over the left palm, flickering up, motes rising off it.
    fn witchfire(&self, b: &mut Build) {
        let u = self.t.u;
        let hand = bone("hand_l");
        let at = self.t.grip(1.0) + FWD * (0.3 * u) + UP * (0.15 * u);
        b.glowing = true;
        b.egg(
            at,
            Vec3::new(0.18, 0.26, 0.18) * u,
            X,
            UP,
            0.7,
            WITCHFIRE,
            hand,
            8,
        );
        for k in 0..3 {
            let a = k as f32 * 2.1;
            let base = at + Vec3::new(a.cos() * 0.08, 0.05, a.sin() * 0.08) * u;
            cone(
                b,
                base,
                base + Vec3::new(a.cos() * 0.06, 0.4, a.sin() * 0.06) * u,
                0.06 * u,
                0.06 * u,
                shade(WITCHFIRE, 1.1),
                hand,
            );
        }
        for k in 0..4 {
            let a = k as f32 * 1.7;
            b.ball(
                at + Vec3::new(a.cos() * 0.2, 0.5 + 0.12 * k as f32, a.sin() * 0.2) * u,
                Vec3::splat(0.03 * u),
                0.0,
                WITCHFIRE,
                hand,
                5,
            );
        }
        b.glowing = false;
    }

    /// A knobbly log of a club in the right hand, thick at its end and studded with nails.
    fn club(&self, b: &mut Build) {
        let u = self.t.u;
        let (grip, hand) = self.hand_r();
        let way = (FWD * 0.5 - UP * 0.87).normalize();
        let start = grip - way * (0.25 * u);
        let end = grip + way * (grip.y / 0.87 - 0.15 * u).min(3.2 * u);
        b.tube(
            start,
            end,
            X,
            7,
            &[0.0, 0.4, 0.8, 1.0],
            move |f| {
                let r = (0.08 + 0.2 * f * f) * u;
                (r, r)
            },
            |_| WOOD,
            move |_| one(hand),
            true,
        );
        for k in 0..8 {
            let a = k as f32 * 2.4;
            let f = 0.6 + 0.35 * (k % 3) as f32 / 2.0;
            let at = start + (end - start) * f;
            let side = way.cross(X).normalize();
            let out = (X * a.cos() + side * a.sin()).normalize();
            let r = (0.08 + 0.2 * f * f) * u;
            cone(
                b,
                at + out * (r * 0.9),
                at + out * (r + 0.16 * u),
                0.025 * u,
                0.025 * u,
                IRON,
                hand,
            );
        }
    }

    /// A helmet far too small for it, perched on top of its head, a spike on top.
    fn tiny_helm(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let at = hc + UP * (h * 0.5) + X * (h * 0.06);
        b.egg(
            at,
            Vec3::new(h * 0.2, h * 0.14, h * 0.2),
            X,
            (UP + X * 0.2).normalize(),
            -0.3,
            IRON,
            head,
            10,
        );
        chain(
            b,
            &ring(at - UP * (h * 0.04), X, FWD, h * 0.21, 12),
            h * 0.02,
            h * 0.02,
            shade(IRON, 1.4),
            head,
        );
        cone(
            b,
            at + UP * (h * 0.1),
            at + Vec3::new(0.05, 0.3, 0.0) * h,
            h * 0.04,
            h * 0.04,
            shade(IRON, 1.4),
            head,
        );
        b.part = BODY_PART;
    }

    /// A tool belt: pouches, a hammer and a screwdriver standing out of loops.
    fn toolbelt(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let hips = self.t.shape.torso[0];
        let pelvis = bone("pelvis");
        let y = j.pelvis.y - 0.05 * u;
        chain(
            b,
            &ring(Vec3::new(0.0, y, 0.0), X, FWD, 1.0, 16)
                .iter()
                .map(|p| Vec3::new(p.x * hips[0] * 1.12, y, p.z * hips[1] * 1.15))
                .collect::<Vec<_>>(),
            0.05 * u,
            0.05 * u,
            LEATHER,
            pelvis,
        );
        let u = u * 1.4;
        for (a, kind) in [(0.5f32, 0), (1.1, 1), (-0.5, 2), (-1.1, 0)] {
            let at = Vec3::new(a.sin() * hips[0] * 1.2, y - 0.15 * u, a.cos() * hips[1] * 1.2);
            match kind {
                0 => b.ball(
                    at,
                    Vec3::new(0.14, 0.16, 0.1) * u,
                    0.3,
                    shade(LEATHER, 0.8),
                    pelvis,
                    8,
                ),
                1 => {
                    chain(
                        b,
                        &[at - UP * (0.15 * u), at + UP * (0.25 * u)],
                        0.025 * u,
                        0.025 * u,
                        WOOD,
                        pelvis,
                    );
                    slab(
                        b,
                        at + UP * (0.25 * u) - FWD * (0.1 * u),
                        at + UP * (0.25 * u) + FWD * (0.1 * u),
                        X,
                        0.05 * u,
                        0.05 * u,
                        IRON,
                        pelvis,
                    );
                }
                _ => {
                    chain(
                        b,
                        &[at - UP * (0.2 * u), at + UP * (0.05 * u)],
                        0.02 * u,
                        0.015 * u,
                        TIN,
                        pelvis,
                    );
                    chain(
                        b,
                        &[at + UP * (0.05 * u), at + UP * (0.22 * u)],
                        0.04 * u,
                        0.04 * u,
                        RED,
                        pelvis,
                    );
                }
            }
        }
    }

    /// A big wrench in the right hand, its open jaw at the end.
    fn wrench(&self, b: &mut Build) {
        let u = self.t.u;
        let u = u * 1.5;
        let (grip, hand) = self.hand_r();
        let way = (FWD * 0.6 - UP * 0.8).normalize();
        let end = grip + way * (1.4 * u);
        slab(b, grip - way * (0.2 * u), end, X, 0.05 * u, 0.09 * u, TIN, hand);
        let side = way.cross(X).normalize();
        b.ball(
            end + way * (0.08 * u),
            Vec3::new(0.1, 0.16, 0.16) * u,
            0.0,
            TIN,
            hand,
            8,
        );
        for k in [1.0f32, -1.0] {
            let base = end + way * (0.12 * u) + side * (k * 0.1 * u);
            slab(b, base, base + way * (0.22 * u), X, 0.04 * u, 0.04 * u, TIN, hand);
        }
    }

    /// A pack of gears on the back: a box with toothed wheels on its sides and a little chimney
    /// puffing smoke.
    fn gearpack(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let at = Vec3::new(0.0, j.spine_03.y, -chest[1] - 0.4 * u);
        slab(
            b,
            at - UP * (0.6 * u),
            at + UP * (0.5 * u),
            X,
            chest[0] * 0.9,
            0.38 * u,
            shade(BRASS, 0.75),
            s3,
        );
        for (s, y, r) in [(1.0f32, 0.15f32, 0.32f32), (-1.0, -0.2, 0.26), (1.0, -0.35, 0.2)] {
            let c = at + Vec3::new(s * chest[0] * 0.92, y * u, 0.0);
            b.egg(c, Vec3::new(r * u, r * u, 0.05 * u), FWD, UP, 0.0, BRASS, s3, 12);
            for k in 0..10 {
                let a = TAU * k as f32 / 10.0;
                let out = Vec3::new(0.0, a.cos(), a.sin());
                slab(
                    b,
                    c + out * (r * u * 0.9),
                    c + out * (r * u + 0.08 * u),
                    X,
                    0.04 * u,
                    0.04 * u,
                    BRASS,
                    s3,
                );
            }
            b.ball(c + X * (s * 0.05 * u), Vec3::splat(0.07 * u), 0.0, IRON, s3, 6);
        }
        let stack = at + Vec3::new(-chest[0] * 0.4, 0.5 * u, -0.15 * u);
        b.tube(
            stack,
            stack + UP * (0.6 * u),
            X,
            8,
            &[0.0, 1.0],
            move |_| (0.08 * u, 0.08 * u),
            |_| IRON,
            move |_| one(s3),
            false,
        );
        for k in 0..3 {
            let p = stack + UP * (0.75 * u + 0.18 * u * k as f32) + X * (0.06 * u * k as f32);
            b.ball(
                p,
                Vec3::splat((0.1 + 0.04 * k as f32) * u),
                0.0,
                [0.7, 0.7, 0.72],
                s3,
                7,
            );
        }
    }
}
