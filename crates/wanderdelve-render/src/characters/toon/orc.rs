//! What orcs grow, carry and wear on a person's body, so they play the people clips: the muscle
//! of their shoulders and long arms, iron rings and studs through their ears, brows and lips,
//! bone worn as ornament, and the gear of their smoky trades: a stoker's apron, goggles, shovel
//! and coal, a smelter's tongs and ladle, a raider's respirator and cleaver, a furnace on the
//! back and bellows, riveted plate and a maul, a foreman's keys, tokens and chain whip, chains
//! and an anchor, a hood and censer, buckets of burning tar, powder canisters, an iron jaw and
//! great iron armor, and smoking javelins. The look's `trappings` lists them, as it does a
//! troll's (toon/troll.rs); `bare` shows their skin where a shirt would be (toon.rs).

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

const IRON: [f32; 3] = [0.24, 0.23, 0.24];
const BONE: [f32; 3] = [0.86, 0.82, 0.7];
const CORD: [f32; 3] = [0.2, 0.14, 0.1];
const DARKIRON: [f32; 3] = [0.15, 0.145, 0.15];
const WOOD: [f32; 3] = [0.36, 0.25, 0.15];
const BRASS: [f32; 3] = [0.7, 0.55, 0.25];
const GLASS: [f32; 3] = [0.55, 0.62, 0.55];
const EMBER: [f32; 3] = [1.0, 0.45, 0.12];
const SOOT: [f32; 3] = [0.1, 0.09, 0.09];
const ASH: [f32; 3] = [0.33, 0.31, 0.3];
const SMOKE: [f32; 3] = [0.42, 0.41, 0.4];
const TAR: [f32; 3] = [0.05, 0.045, 0.04];

/// How much bigger than its trappings' measure an orc's gear is: its legs are short for its size.
const GEAR: f32 = 1.5;

/// What a body's orc trappings put on it.
pub(super) fn dress(b: &mut Build, shape: &Shape, look: &Look, j: &Joints, c: &Colors) {
    let has = |t: &str| look.trappings.iter().any(|w| w == t);
    b.region = BODY;
    b.part = BODY_PART;
    let t = Troll::of(shape, j);
    let o = Orc { t: &t, skin: c.skin };
    if has("muscle") {
        o.muscle(b);
    }
    if has("piercings") {
        o.piercings(b);
    }
    if has("bones") {
        o.bones(b);
    }
    for name in [
        "apron",
        "goggles-up",
        "coal",
        "tongs",
        "respirator",
        "furnace",
        "bellows",
        "rivets",
        "keys",
        "tokens",
        "chains",
        "hood",
        "tar-buckets",
        "canisters",
        "ironjaw",
        "iron-bulk",
        "javelins",
    ] {
        if has(name) {
            o.wear(b, name);
        }
    }
    // What the right hand holds: the first listed of these.
    if let Some(name) = [
        "shovel",
        "slag-ladle",
        "cleaver",
        "maul",
        "chain-whip",
        "anchor",
        "censer",
    ]
    .into_iter()
    .find(|n| has(n))
    {
        o.wear(b, name);
    }
    b.glowing = false;
    b.region = BODY;
    b.part = BODY_PART;
}

struct Orc<'a> {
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

/// A drum from `a` to `z`, `r` round, capped.
fn drum(b: &mut Build, a: Vec3, z: Vec3, r: f32, color: [f32; 3], on: u16) {
    let side = if (z - a).normalize().dot(UP).abs() > 0.9 {
        X
    } else {
        UP
    };
    b.tube(
        a,
        z,
        side,
        10,
        &[0.0, 1.0],
        move |_| (r, r),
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

impl Orc<'_> {
    /// A hump of muscle from the neck to each shoulder. Its bulk and long thick arms are its
    /// shape's (toon.rs).
    fn muscle(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let skin = self.skin;
        for s in [1.0f32, -1.0] {
            // The hump of muscle from the neck out over the shoulder.
            b.egg(
                Vec3::new(s * chest[0] * 0.45, j.shoulder.y + 0.06 * u, -chest[1] * 0.1),
                Vec3::new(chest[0] * 0.5, 0.2 * u, chest[1] * 0.7),
                X,
                (UP + X * (s * 0.35)).normalize(),
                0.2,
                shade(skin, 0.97),
                s3,
                10,
            );
        }
    }

    /// Iron rings up the edge of each ear, two studs over each brow, and a ring through the
    /// lower lip.
    fn piercings(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        for s in [1.0f32, -1.0] {
            for k in 0..3 {
                let f = k as f32;
                let at = hc + Vec3::new(s * h * (0.43 + 0.07 * f), h * (0.05 * f), -h * (0.02 + 0.02 * f));
                chain(
                    b,
                    &ring(at, UP, FWD, h * 0.035, 8),
                    h * 0.009,
                    h * 0.009,
                    IRON,
                    head,
                );
            }
            for k in 0..2 {
                let at = hc
                    + Vec3::new(
                        s * h * (0.12 + 0.08 * k as f32),
                        h * (0.17 + 0.015 * k as f32),
                        h * 0.44,
                    );
                b.ball(at, Vec3::splat(h * 0.022), 0.0, IRON, head, 5);
            }
        }
        let lip = hc + Vec3::new(h * 0.05, -h * 0.27, h * 0.44);
        chain(
            b,
            &ring(lip, UP, FWD, h * 0.03, 8),
            h * 0.008,
            h * 0.008,
            IRON,
            head,
        );
        b.part = BODY_PART;
    }

    /// Bone worn as ornament: a beast's jaw strapped over the left shoulder, bone bands round
    /// the upper arms, and a fringe of long bones hung from the belt.
    fn bones(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        // The jaw: a curved bar of bone with teeth up along it, on the left shoulder.
        let sho = Vec3::new(j.shoulder.x * 0.9, j.shoulder.y + 0.12 * u, 0.0);
        let jaw: Vec<Vec3> = (0..=6)
            .map(|k| {
                let a = PI * (k as f32 / 6.0 - 0.5) * 0.9;
                sho + FWD * (a.sin() * 0.42 * u) + X * (a.cos() * 0.12 * u)
            })
            .collect();
        chain(b, &jaw, 0.07 * u, 0.06 * u, BONE, s3);
        for p in jaw.iter().skip(1).take(5) {
            cone(
                b,
                *p + UP * (0.04 * u),
                *p + UP * (0.17 * u) + X * (0.02 * u),
                0.03 * u,
                0.03 * u,
                BONE,
                s3,
            );
        }
        // Its strap across the chest to the other hip.
        chain(
            b,
            &[
                sho - X * (0.1 * u),
                Vec3::new(0.0, j.spine_02.y + 0.2 * u, chest[1] * 1.2),
                Vec3::new(-chest[0] * 0.95, j.pelvis.y + 0.1 * u, chest[1] * 0.6),
            ],
            0.03 * u,
            0.03 * u,
            CORD,
            s3,
        );
        // Bands round the upper arms.
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            let (shoulder, elbow) = (j.shoulder * m, j.elbow * m);
            let at = shoulder + (elbow - shoulder) * 0.62;
            let r = self.t.shape.limbs[0] * 1.08;
            let way = (elbow - shoulder).normalize();
            let x = way.cross(FWD).normalize();
            let y = way.cross(x).normalize();
            chain(
                b,
                &ring(at, x, y, r, 12),
                0.035 * u,
                0.035 * u,
                BONE,
                bone(&format!("upperarm_{side}")),
            );
        }
        // A fringe of long bones from the front of the belt.
        let hips = self.t.shape.torso[0];
        let pelvis = bone("pelvis");
        for k in 0..5 {
            let a = (k as f32 - 2.0) * 0.32;
            let top = Vec3::new(
                a.sin() * hips[0] * 1.1,
                j.pelvis.y - 0.05 * u,
                a.cos() * hips[1] * 1.15,
            );
            let end = top - UP * ((0.42 + 0.08 * (k % 2) as f32) * u) + FWD * (0.04 * u);
            chain(b, &[top, end], 0.03 * u, 0.025 * u, BONE, pelvis);
            b.ball(end, Vec3::new(0.05, 0.035, 0.035) * u, 0.0, BONE, pelvis, 5);
        }
    }

    fn wear(&self, b: &mut Build, name: &str) {
        match name {
            "apron" => self.apron(b),
            "goggles-up" => self.goggles_up(b),
            "coal" => self.coal(b),
            "tongs" => self.tongs(b),
            "respirator" => self.respirator(b),
            "furnace" => self.furnace(b),
            "bellows" => self.bellows(b),
            "rivets" => self.rivets(b),
            "keys" => self.keys(b),
            "tokens" => self.tokens(b),
            "chains" => self.chains(b),
            "hood" => self.hood(b),
            "tar-buckets" => self.tar_buckets(b),
            "canisters" => self.canisters(b),
            "ironjaw" => self.ironjaw(b),
            "iron-bulk" => self.iron_bulk(b),
            "javelins" => self.javelins(b),
            "shovel" => self.shovel(b),
            "slag-ladle" => self.ladle(b),
            "cleaver" => self.cleaver(b),
            "maul" => self.maul(b),
            "chain-whip" => self.chain_whip(b),
            "anchor" => self.anchor(b),
            "censer" => self.censer(b),
            _ => {}
        }
    }

    fn hand(&self, s: f32) -> (Vec3, u16) {
        (self.t.grip(s), bone(if s > 0.0 { "hand_l" } else { "hand_r" }))
    }

    /// How far a thing held point down can reach from `grip` along `way` before the ground.
    fn reach_down(&self, grip: Vec3, way: Vec3, most: f32) -> f32 {
        ((grip.y - 0.1 * self.t.u) / -way.y.min(-0.2)).min(most)
    }

    /// A smith's leather apron: a narrow bib on the chest on a strap round the neck, and below
    /// the belt three overlapping panels to the knees, each turned a little its own way.
    fn apron(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let hips = self.t.shape.torso[0];
        let hide = shade(LEATHER, 0.9);
        let edge = shade(LEATHER, 0.55);
        let bib_top = j.neck.y - 0.75 * u;
        let belt = j.pelvis.y + 0.25 * u;
        let s2 = bone("spine_02");
        let z = chest[1] * 1.05;
        slab(
            b,
            Vec3::new(0.0, belt, z),
            Vec3::new(0.0, bib_top, z),
            X,
            chest[0] * 0.42,
            0.03 * u,
            hide,
            s2,
        );
        // Its edges stitched darker.
        for s in [1.0f32, -1.0] {
            slab(
                b,
                Vec3::new(s * chest[0] * 0.42, belt, z + 0.01 * u),
                Vec3::new(s * chest[0] * 0.42, bib_top, z + 0.01 * u),
                X,
                0.03 * u,
                0.035 * u,
                edge,
                s2,
            );
            chain(
                b,
                &[
                    Vec3::new(s * chest[0] * 0.38, bib_top, z),
                    Vec3::new(s * chest[0] * 0.3, j.neck.y, chest[1] * 0.4),
                    Vec3::new(0.0, j.neck.y + 0.05 * u, -chest[1] * 0.3),
                ],
                0.03 * u,
                0.03 * u,
                edge,
                bone("spine_03"),
            );
        }
        let pelvis = bone("pelvis");
        let knee = j.knee.y + 0.1 * u;
        for (k, (x, turn, drop, tone)) in [
            (0.0f32, 0.0f32, 0.0f32, 0.85f32),
            (0.55, 0.35, 0.12, 0.72),
            (-0.55, -0.35, 0.08, 0.78),
        ]
        .into_iter()
        .enumerate()
        {
            let side = (X + FWD * -turn).normalize();
            let top = Vec3::new(
                x * hips[0],
                belt,
                hips[1] * (1.12 - 0.04 * k as f32) - x.abs() * 0.2 * hips[1],
            );
            let bottom = top - UP * (belt - knee - drop * u) + FWD * (0.12 * u);
            slab(
                b,
                top,
                bottom,
                side,
                hips[0] * 0.42,
                0.03 * u,
                shade(LEATHER, tone),
                pelvis,
            );
            slab(
                b,
                bottom + UP * (0.05 * u),
                bottom,
                side,
                hips[0] * 0.43,
                0.04 * u,
                edge,
                pelvis,
            );
        }
        chain(
            b,
            &ring(Vec3::new(0.0, belt, 0.0), X, FWD, 1.0, 16)
                .iter()
                .map(|p| Vec3::new(p.x * hips[0] * 1.12, belt, p.z * hips[1] * 1.15))
                .collect::<Vec<_>>(),
            0.04 * u,
            0.04 * u,
            edge,
            pelvis,
        );
    }

    /// Smoked goggles pushed up on the brow, on a strap round the head.
    fn goggles_up(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let y = h * 0.33;
        chain(
            b,
            &ring(hc + UP * y, X, FWD, h * 0.47, 14),
            h * 0.03,
            h * 0.03,
            LEATHER,
            head,
        );
        for s in [1.0f32, -1.0] {
            let at = hc + Vec3::new(s * h * 0.15, y + h * 0.04, h * 0.42);
            let out = (FWD + UP * 0.8).normalize();
            b.tube(
                at,
                at + out * (h * 0.09),
                X,
                10,
                &[0.0, 1.0],
                move |_| (h * 0.1, h * 0.1),
                |_| BRASS,
                move |_| one(head),
                false,
            );
            b.egg(
                at + out * (h * 0.08),
                Vec3::new(h * 0.085, h * 0.085, h * 0.012),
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

    /// A lump of live coal in the left hand, crusted dark round its glow.
    fn coal(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(1.0);
        let at = grip + FWD * (0.12 * u) - UP * (0.05 * u);
        b.glowing = true;
        b.ball(at, Vec3::new(0.15, 0.12, 0.13) * u, 0.4, EMBER, hand, 7);
        b.glowing = false;
        for k in 0..4 {
            let a = k as f32 * 1.7;
            b.ball(
                at + Vec3::new(a.cos() * 0.1, 0.04, a.sin() * 0.1) * u,
                Vec3::splat(0.06 * u),
                0.5,
                SOOT,
                hand,
                5,
            );
        }
    }

    /// Long tongs in the left hand, their jaws on a glowing bar.
    fn tongs(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(1.0);
        let way = (FWD * 0.9 - UP * 0.44).normalize();
        let len = self.reach_down(grip, way, 1.3 * u);
        let end = grip + way * len;
        for s in [1.0f32, -1.0] {
            chain(
                b,
                &[
                    grip - way * (0.25 * u) + X * (s * 0.04 * u),
                    grip + way * (len * 0.6),
                    end + X * (s * 0.07 * u),
                ],
                0.022 * u,
                0.02 * u,
                DARKIRON,
                hand,
            );
        }
        b.glowing = true;
        slab(
            b,
            end - FWD * (0.02 * u),
            end + way * (0.3 * u),
            X,
            0.08 * u,
            0.06 * u,
            EMBER,
            hand,
        );
        b.glowing = false;
    }

    /// A riveted iron respirator over the mouth and nose, a filter can out at each side.
    fn respirator(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let at = hc + Vec3::new(0.0, -h * 0.2, h * 0.36);
        b.egg(
            at,
            Vec3::new(h * 0.3, h * 0.22, h * 0.18),
            X,
            UP,
            -0.2,
            DARKIRON,
            head,
            10,
        );
        b.ball(
            at + FWD * (h * 0.16) - UP * (h * 0.04),
            Vec3::new(h * 0.1, h * 0.08, h * 0.06),
            0.0,
            IRON,
            head,
            8,
        );
        for s in [1.0f32, -1.0] {
            let from = at + Vec3::new(s * h * 0.2, -h * 0.06, h * 0.02);
            let to = from + Vec3::new(s * h * 0.22, -h * 0.12, h * 0.06);
            drum(b, from, to, h * 0.1, IRON, head);
            chain(
                b,
                &ring(to, UP, FWD, h * 0.105, 10),
                h * 0.015,
                h * 0.015,
                BRASS,
                head,
            );
            for k in 0..3 {
                let a = k as f32 * 2.1;
                b.ball(
                    at + Vec3::new(
                        s * h * 0.24 * a.cos().abs().max(0.6),
                        h * 0.12 * a.sin(),
                        h * 0.05,
                    ),
                    Vec3::splat(h * 0.02),
                    0.0,
                    BRASS,
                    head,
                    4,
                );
            }
        }
        chain(
            b,
            &ring(hc - UP * (h * 0.12), X, FWD, h * 0.46, 14),
            h * 0.025,
            h * 0.025,
            LEATHER,
            head,
        );
        b.part = BODY_PART;
    }

    /// A little iron furnace on the back, its grate glowing, a sooty chimney standing over the
    /// head, on straps over the shoulders.
    fn furnace(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let w = chest[0] * 0.85;
        let z = -chest[1] * 1.7 - w * 0.75;
        let low = j.spine_01.y - 0.1 * u;
        let top = j.shoulder.y + 0.1 * u;
        slab(
            b,
            Vec3::new(0.0, low, z),
            Vec3::new(0.0, top, z),
            X,
            w,
            w * 0.75,
            DARKIRON,
            s3,
        );
        b.glowing = true;
        slab(
            b,
            Vec3::new(0.0, low + 0.15 * u, z - w * 0.76),
            Vec3::new(0.0, low + 0.45 * u, z - w * 0.76),
            X,
            w * 0.6,
            0.02 * u,
            EMBER,
            s3,
        );
        b.glowing = false;
        for k in 0..3 {
            let y = low + (0.2 + 0.11 * k as f32) * u;
            slab(
                b,
                Vec3::new(-w * 0.62, y, z - w * 0.8),
                Vec3::new(w * 0.62, y, z - w * 0.8),
                UP,
                0.02 * u,
                0.02 * u,
                SOOT,
                s3,
            );
        }
        let stack = Vec3::new(w * 0.45, top, z + w * 0.2);
        let tip = stack + UP * (self.t.hc.y + self.t.h * 0.9 - top);
        drum(b, stack, tip, 0.09 * u, SOOT, s3);
        drum(
            b,
            tip - UP * (0.06 * u),
            tip + UP * (0.04 * u),
            0.13 * u,
            DARKIRON,
            s3,
        );
        for k in 0..3 {
            let f = k as f32;
            b.ball(
                tip + Vec3::new(0.05 * f, 0.18 + 0.2 * f, -0.04 * f) * u,
                Vec3::splat((0.1 + 0.05 * f) * u),
                0.0,
                SMOKE,
                s3,
                6,
            );
        }
        for s in [1.0f32, -1.0] {
            chain(
                b,
                &[
                    Vec3::new(s * chest[0] * 0.9, j.spine_02.y, chest[1] * 0.6),
                    Vec3::new(s * chest[0] * 0.5, j.shoulder.y, chest[1] * 0.95),
                    Vec3::new(s * chest[0] * 0.5, j.shoulder.y + 0.15 * u, -chest[1] * 0.4),
                    Vec3::new(s * w * 0.6, top, z + w * 0.6),
                ],
                0.04 * u,
                0.04 * u,
                LEATHER,
                s3,
            );
        }
    }

    /// Bellows slung at the belly, two boards and the leather between, the nozzle forward.
    fn bellows(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u * GEAR);
        let hips = self.t.shape.torso[0];
        let on = bone("spine_01");
        let at = Vec3::new(0.0, j.spine_01.y - 0.05 * u, hips[1] * 1.3 + 0.2 * u);
        let way = (FWD + UP * 0.1).normalize();
        for k in [-1.0f32, 1.0] {
            b.tube(
                at - way * (0.25 * u) + UP * (k * 0.12 * u),
                at + way * (0.3 * u) + UP * (k * 0.04 * u),
                X,
                4,
                &[0.0, 1.0],
                move |f| (u * (0.26 - 0.14 * f), 0.025 * u),
                |_| WOOD,
                move |_| one(on),
                true,
            );
        }
        b.egg(
            at - way * (0.05 * u),
            Vec3::new(0.24, 0.1, 0.24) * u,
            X,
            UP,
            0.0,
            LEATHER,
            on,
            10,
        );
        cone(
            b,
            at + way * (0.28 * u),
            at + way * (0.6 * u),
            0.06 * u,
            0.06 * u,
            BRASS,
            on,
        );
        chain(
            b,
            &[
                at - way * (0.2 * u) + UP * (0.15 * u),
                Vec3::new(0.0, j.spine_03.y, self.t.chest[1]),
                Vec3::new(0.0, j.neck.y, -self.t.chest[1] * 0.3),
            ],
            0.025 * u,
            0.025 * u,
            LEATHER,
            bone("spine_03"),
        );
    }

    /// Plates of mismatched iron riveted over the chest, belly and shoulders.
    fn rivets(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let plates = [
            (
                Vec3::new(chest[0] * 0.45, j.neck.y - 0.55 * u, chest[1] * 1.75),
                0.95,
                0.7,
                0.1f32,
                IRON,
                "spine_03",
            ),
            (
                Vec3::new(-chest[0] * 0.42, j.neck.y - 0.65 * u, chest[1] * 1.75),
                0.85,
                0.8,
                -0.12,
                shade(IRON, 1.25),
                "spine_03",
            ),
            (
                Vec3::new(0.05 * u, j.spine_02.y, chest[1] * 1.6),
                1.2,
                0.45,
                0.05,
                DARKIRON,
                "spine_01",
            ),
        ];
        for (at, w, hgt, tilt, color, on) in plates {
            let on = bone(on);
            let side = (X + UP * tilt).normalize();
            let up = FWD.cross(side).normalize() * -1.0;
            slab(
                b,
                at - up * (hgt * 0.5 * u),
                at + up * (hgt * 0.5 * u),
                side,
                w * 0.5 * u,
                0.03 * u,
                color,
                on,
            );
            for (a, c) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                b.ball(
                    at + side * (a * w * 0.42 * u) + up * (c * hgt * 0.4 * u) + FWD * (0.035 * u),
                    Vec3::splat(0.025 * u),
                    0.0,
                    shade(IRON, 1.6),
                    on,
                    4,
                );
            }
        }
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let at = Vec3::new(chest[0] * 1.0 * s, j.neck.y - 0.12 * u, 0.0);
            let on = bone(&format!("upperarm_{side}"));
            b.egg(
                at,
                Vec3::new(0.42, 0.22, 0.42) * u,
                X,
                (UP + X * (s * 0.4)).normalize(),
                -0.4,
                shade(IRON, 0.9),
                on,
                10,
            );
            for k in 0..5 {
                let a = PI * (k as f32 / 4.0 - 0.5);
                b.ball(
                    at + Vec3::new(s * a.cos() * 0.08, 0.12, a.sin() * 0.28) * u,
                    Vec3::splat(0.025 * u),
                    0.0,
                    shade(IRON, 1.6),
                    on,
                    4,
                );
            }
        }
    }

    /// A ring of great iron keys hung at the left hip.
    fn keys(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u * GEAR);
        let hips = self.t.shape.torso[0];
        let pelvis = bone("pelvis");
        let at = Vec3::new(hips[0] * 1.15, j.pelvis.y - 0.15 * u, hips[1] * 0.3);
        chain(
            b,
            &ring(at, UP, FWD, 0.1 * u, 10),
            0.02 * u,
            0.02 * u,
            IRON,
            pelvis,
        );
        for k in 0..5 {
            let a = (k as f32 - 2.0) * 0.35;
            let top = at - UP * (0.08 * u) + FWD * (a * 0.12 * u);
            let end = top - UP * ((0.3 + 0.06 * (k % 2) as f32) * u) + FWD * (a * 0.1 * u);
            chain(
                b,
                &ring(top - UP * (0.04 * u), UP, FWD, 0.04 * u, 6),
                0.012 * u,
                0.012 * u,
                IRON,
                pelvis,
            );
            chain(
                b,
                &[top - UP * (0.08 * u), end],
                0.018 * u,
                0.018 * u,
                IRON,
                pelvis,
            );
            slab(
                b,
                end,
                end + UP * (0.08 * u),
                FWD,
                0.05 * u,
                0.012 * u,
                IRON,
                pelvis,
            );
        }
    }

    /// A strap across the chest hung with rank tokens, iron discs and carved bone in turn.
    fn tokens(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let from = Vec3::new(chest[0] * 0.8, j.neck.y - 0.05 * u, chest[1] * 0.9);
        let to = Vec3::new(-chest[0] * 1.1, j.pelvis.y + 0.3 * u, chest[1] * 1.55);
        let mid = Vec3::new(0.0, j.neck.y - 0.85 * u, chest[1] * 1.8);
        chain(b, &[from, mid, to], 0.04 * u, 0.04 * u, LEATHER, s3);
        for k in 0..5 {
            let f = 0.2 + 0.15 * k as f32;
            let at = if f < 0.5 {
                from + (mid - from) * (f * 2.0)
            } else {
                mid + (to - mid) * (f * 2.0 - 1.0)
            } + FWD * (0.04 * u);
            if k % 2 == 0 {
                b.egg(
                    at,
                    Vec3::new(0.08, 0.08, 0.015) * u,
                    X,
                    UP,
                    0.0,
                    shade(IRON, 1.5),
                    s3,
                    8,
                );
            } else {
                slab(
                    b,
                    at - UP * (0.07 * u),
                    at + UP * (0.07 * u),
                    X,
                    0.035 * u,
                    0.02 * u,
                    BONE,
                    s3,
                );
            }
        }
    }

    /// Chain wound round both arms, shoulder to wrist.
    fn chains(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            for (from, to, r, p) in [
                (
                    j.shoulder * m,
                    j.elbow * m,
                    self.t.shape.limbs[0] * 1.12,
                    "upperarm",
                ),
                (j.elbow * m, j.wrist * m, self.t.shape.limbs[1] * 1.14, "lowerarm"),
            ] {
                let way = (to - from).normalize();
                let x = way.cross(FWD).normalize();
                let y = way.cross(x).normalize();
                let turns = 3.0;
                let pts: Vec<Vec3> = (0..=36)
                    .map(|k| {
                        let f = k as f32 / 36.0;
                        let a = TAU * turns * f;
                        from + (to - from) * (0.1 + 0.8 * f) + x * (a.cos() * r) + y * (a.sin() * r)
                    })
                    .collect();
                chain(
                    b,
                    &pts,
                    0.035 * u,
                    0.035 * u,
                    DARKIRON,
                    bone(&format!("{p}_{side}")),
                );
            }
            // A loose end hanging from the wrist.
            let w = j.wrist * m;
            chain(
                b,
                &[w, w - UP * (0.25 * u) + FWD * (0.05 * u), w - UP * (0.45 * u)],
                0.035 * u,
                0.035 * u,
                DARKIRON,
                bone(&format!("hand_{side}")),
            );
        }
    }

    /// A soot-grey cloth hood, open at the face, and its cloth over the shoulders.
    fn hood(&self, b: &mut Build) {
        let (j, u, hc, h) = (self.t.j, self.t.u, self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        b.egg(
            hc - FWD * (h * 0.2) + UP * (h * 0.06),
            Vec3::new(h * 0.6, h * 0.64, h * 0.52),
            X,
            UP,
            0.15,
            ASH,
            head,
            12,
        );
        let rim: Vec<Vec3> = (0..=14)
            .map(|k| {
                let a = PI * (k as f32 / 14.0) - PI * 0.05;
                hc + Vec3::new(
                    a.cos() * h * 0.5,
                    a.sin() * h * 0.62 - h * 0.08,
                    h * 0.22 + a.sin() * h * 0.05,
                )
            })
            .collect();
        chain(b, &rim, h * 0.06, h * 0.06, shade(ASH, 0.85), head);
        b.part = BODY_PART;
        b.egg(
            Vec3::new(0.0, j.neck.y - 0.1 * u, -self.t.chest[1] * 0.2),
            Vec3::new(self.t.chest[0] * 1.05, 0.32 * u, self.t.chest[1] * 1.15),
            X,
            UP,
            -0.4,
            ASH,
            bone("spine_03"),
            12,
        );
    }

    /// A bucket of burning tar in each hand.
    fn tar_buckets(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        for s in [1.0f32, -1.0] {
            let (grip, hand) = self.hand(s);
            let top = grip - UP * (0.18 * u) + X * (s * 0.04 * u);
            let low = top - UP * (0.42 * u);
            b.tube(
                low,
                top,
                X,
                10,
                &[0.0, 1.0],
                move |f| (u * (0.17 + 0.05 * f), u * (0.17 + 0.05 * f)),
                |_| WOOD,
                move |_| one(hand),
                true,
            );
            for f in [0.2f32, 0.8] {
                chain(
                    b,
                    &ring(low + (top - low) * f, X, FWD, u * (0.175 + 0.05 * f), 12),
                    0.02 * u,
                    0.02 * u,
                    DARKIRON,
                    hand,
                );
            }
            b.egg(
                top - UP * (0.02 * u),
                Vec3::new(0.2, 0.03, 0.2) * u,
                X,
                UP,
                0.0,
                TAR,
                hand,
                10,
            );
            chain(
                b,
                &[top + X * (0.22 * u), grip + UP * (0.04 * u), top - X * (0.22 * u)],
                0.015 * u,
                0.015 * u,
                DARKIRON,
                hand,
            );
            b.glowing = true;
            for k in 0..3 {
                let a = k as f32 * 2.2 + s;
                let base = top + Vec3::new(a.cos() * 0.09, 0.0, a.sin() * 0.09) * u;
                cone(
                    b,
                    base,
                    base + Vec3::new(a.cos() * 0.03, 0.3 - 0.06 * k as f32, a.sin() * 0.03) * u,
                    0.06 * u,
                    0.06 * u,
                    EMBER,
                    hand,
                );
            }
            b.glowing = false;
        }
    }

    /// A bandolier of iron powder canisters with fuse cord, and one lit in the right hand.
    fn canisters(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u * GEAR, self.t.chest);
        let s3 = bone("spine_03");
        let from = Vec3::new(-chest[0] * 0.8, j.neck.y - 0.05 * u, chest[1] * 0.9);
        let to = Vec3::new(chest[0] * 1.1, j.pelvis.y + 0.3 * u, chest[1] * 1.55);
        let mid = Vec3::new(0.0, j.neck.y - 0.85 * u, chest[1] * 1.8);
        chain(b, &[from, mid, to], 0.05 * u, 0.05 * u, LEATHER, s3);
        for k in 0..6 {
            let f = 0.12 + 0.15 * k as f32;
            let at = if f < 0.5 {
                from + (mid - from) * (f * 2.0)
            } else {
                mid + (to - mid) * (f * 2.0 - 1.0)
            } + FWD * (0.08 * u);
            let way = (to - from).normalize().cross(FWD).normalize();
            drum(
                b,
                at - way * (0.1 * u),
                at + way * (0.1 * u),
                0.06 * u,
                if k % 2 == 0 { IRON } else { DARKIRON },
                s3,
            );
            cone(
                b,
                at + way * (0.1 * u),
                at + way * (0.18 * u),
                0.012 * u,
                0.012 * u,
                CORD,
                s3,
            );
        }
        let (grip, hand) = self.hand(-1.0);
        let at = grip + FWD * (0.1 * u);
        drum(
            b,
            at - UP * (0.12 * u),
            at + UP * (0.12 * u),
            0.08 * u,
            IRON,
            hand,
        );
        let fuse = [
            at + UP * (0.12 * u),
            at + Vec3::new(0.05, 0.25, 0.03) * u,
            at + Vec3::new(-0.02, 0.36, 0.06) * u,
        ];
        chain(b, &fuse, 0.015 * u, 0.012 * u, CORD, hand);
        b.glowing = true;
        b.ball(fuse[2], Vec3::splat(0.05 * u), 0.0, EMBER, hand, 5);
        b.glowing = false;
    }

    /// A jaw of riveted iron in place of its own lower jaw, jagged iron teeth up along it.
    fn ironjaw(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let at = hc + Vec3::new(0.0, -h * 0.3, h * 0.2);
        b.egg(
            at,
            Vec3::new(h * 0.42, h * 0.2, h * 0.32),
            X,
            UP,
            0.3,
            DARKIRON,
            head,
            12,
        );
        for k in 0..6 {
            let a = (k as f32 - 2.5) * 0.3;
            let base = at + Vec3::new(a.sin() * h * 0.3, h * 0.12, a.cos() * h * 0.28);
            cone(
                b,
                base,
                base + UP * (h * (0.1 + 0.03 * (k % 2) as f32)),
                h * 0.04,
                h * 0.04,
                shade(IRON, 1.4),
                head,
            );
        }
        for s in [1.0f32, -1.0] {
            b.ball(
                at + Vec3::new(s * h * 0.38, h * 0.08, -h * 0.05),
                Vec3::splat(h * 0.06),
                0.0,
                IRON,
                head,
                6,
            );
            for k in 0..3 {
                b.ball(
                    at + Vec3::new(s * h * (0.15 + 0.08 * k as f32), -h * 0.12, h * 0.25),
                    Vec3::splat(h * 0.02),
                    0.0,
                    shade(IRON, 1.6),
                    head,
                    4,
                );
            }
        }
        b.part = BODY_PART;
    }

    /// Great chunky iron armor: blocks over the shoulders, a slab of a breastplate, plates down
    /// the belly and over the thighs, and thick gauntlets, knees and greaves.
    fn iron_bulk(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let rivet = shade(IRON, 1.6);
        let plate = shade(IRON, 0.85);
        let s3 = bone("spine_03");
        // The breastplate, wider and deeper than the chest.
        slab(
            b,
            Vec3::new(0.0, j.spine_02.y - 0.05 * u, 0.0),
            Vec3::new(0.0, j.neck.y + 0.05 * u, 0.0),
            X,
            chest[0] * 1.4,
            chest[1] * 1.95,
            plate,
            s3,
        );
        slab(
            b,
            Vec3::new(0.0, j.spine_02.y + 0.3 * u, chest[1] * 1.96),
            Vec3::new(0.0, j.neck.y - 0.2 * u, chest[1] * 1.96),
            X,
            chest[0] * 0.8,
            0.04 * u,
            DARKIRON,
            s3,
        );
        // Belly plates, one over another.
        for k in 0..3 {
            let y = j.spine_02.y - (0.12 + 0.16 * k as f32) * u;
            slab(
                b,
                Vec3::new(0.0, y - 0.08 * u, 0.0),
                Vec3::new(0.0, y + 0.08 * u, 0.0),
                X,
                chest[0] * (1.25 - 0.06 * k as f32),
                chest[1] * (1.8 - 0.06 * k as f32),
                if k % 2 == 0 { IRON } else { plate },
                self.t.back_bone(y),
            );
        }
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            // A block over the shoulder, stepped.
            let sh = Vec3::new(chest[0] * 1.15 * s, j.neck.y - 0.05 * u, 0.0);
            let on = bone(&format!("clavicle_{side}"));
            for (k, w) in [(0, 0.34f32), (1, 0.3), (2, 0.25)] {
                let y = sh.y - 0.12 * u * k as f32;
                slab(
                    b,
                    Vec3::new(sh.x + s * 0.06 * u * k as f32, y - 0.07 * u, 0.0),
                    Vec3::new(sh.x + s * 0.06 * u * k as f32, y + 0.07 * u, 0.0),
                    X,
                    w * u,
                    0.3 * u,
                    if k == 0 { DARKIRON } else { IRON },
                    on,
                );
            }
            for k in 0..3 {
                b.ball(
                    Vec3::new(sh.x, sh.y + 0.08 * u, (k as f32 - 1.0) * 0.2 * u),
                    Vec3::splat(0.035 * u),
                    0.0,
                    rivet,
                    on,
                    4,
                );
            }
            // A thick gauntlet over the forearm and hand.
            let (elbow, wrist) = (j.elbow * m, j.wrist * m);
            let fore = bone(&format!("lowerarm_{side}"));
            let r = self.t.shape.limbs[1] * 1.4;
            b.tube(
                elbow + (wrist - elbow) * 0.25,
                wrist + (wrist - elbow) * 0.15,
                X,
                6,
                &[0.0, 1.0],
                move |_| (r, r),
                move |_| plate,
                move |_| one(fore),
                true,
            );
            let (grip, hand) = self.hand(s);
            b.ball(grip, Vec3::splat(self.t.shape.hand * 0.42), 0.2, IRON, hand, 8);
            // Over the thigh, the knee and the shin.
            let (hip, knee, ankle) = (j.hip * m, j.knee * m, j.ankle * m);
            let thigh = bone(&format!("thigh_{side}"));
            slab(
                b,
                hip + (knee - hip) * 0.1 + FWD * (0.1 * u),
                hip + (knee - hip) * 0.7 + FWD * (0.12 * u),
                X,
                0.26 * u,
                0.06 * u,
                IRON,
                thigh,
            );
            let calf = bone(&format!("calf_{side}"));
            b.egg(
                knee + FWD * (0.14 * u),
                Vec3::new(0.2, 0.18, 0.14) * u,
                X,
                UP,
                0.0,
                DARKIRON,
                calf,
                8,
            );
            let r = self.t.shape.limbs[3] * 1.3;
            b.tube(
                knee + (ankle - knee) * 0.15,
                ankle + UP * (0.05 * u),
                X,
                6,
                &[0.0, 1.0],
                move |f| (r * (1.0 - 0.15 * f), r * (1.0 - 0.15 * f)),
                move |_| plate,
                move |_| one(calf),
                true,
            );
        }
    }

    /// A bundle of javelins slung on the back, their tips smouldering, and one in the right hand.
    fn javelins(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u * GEAR, self.t.chest);
        let s3 = bone("spine_03");
        for k in 0..4 {
            let f = k as f32 - 1.5;
            let low = Vec3::new(chest[0] * (0.6 + 0.08 * f), j.pelvis.y, -chest[1] * 1.2);
            let tip = Vec3::new(
                -chest[0] * (0.9 + 0.1 * f),
                self.t.hc.y + 0.6 * u + 0.05 * f * u,
                -chest[1] * 1.3,
            );
            chain(b, &[low, tip], 0.022 * u, 0.022 * u, WOOD, s3);
            let way = (tip - low).normalize();
            cone(b, tip, tip + way * (0.2 * u), 0.04 * u, 0.04 * u, DARKIRON, s3);
            b.glowing = true;
            b.ball(tip + way * (0.08 * u), Vec3::splat(0.035 * u), 0.0, EMBER, s3, 5);
            b.glowing = false;
            b.ball(
                tip + way * (0.25 * u) + UP * (0.12 * u),
                Vec3::splat(0.07 * u),
                0.0,
                SMOKE,
                s3,
                5,
            );
        }
        chain(
            b,
            &[
                Vec3::new(chest[0] * 0.7, j.spine_01.y, -chest[1] * 1.1),
                Vec3::new(chest[0] * 0.8, j.spine_02.y, chest[1] * 0.9),
                Vec3::new(-chest[0] * 0.6, j.shoulder.y + 0.1 * u, chest[1] * 0.3),
                Vec3::new(-chest[0] * 0.7, j.shoulder.y, -chest[1] * 1.2),
            ],
            0.035 * u,
            0.035 * u,
            LEATHER,
            s3,
        );
        let (grip, hand) = self.hand(-1.0);
        let way = (UP * 0.95 + FWD * 0.3).normalize();
        let top = grip + way * (1.6 * u);
        chain(
            b,
            &[grip - way * (0.7 * u), top],
            0.022 * u,
            0.022 * u,
            WOOD,
            hand,
        );
        cone(b, top, top + way * (0.22 * u), 0.04 * u, 0.04 * u, DARKIRON, hand);
        b.glowing = true;
        b.ball(
            top + way * (0.08 * u),
            Vec3::splat(0.035 * u),
            0.0,
            EMBER,
            hand,
            5,
        );
        b.glowing = false;
    }

    /// A coal shovel slung across the back, its blade up over the left shoulder, black with soot.
    fn shovel(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u * GEAR, self.t.chest);
        let s3 = bone("spine_03");
        let low = Vec3::new(-chest[0] * 0.9, j.pelvis.y, -chest[1] * 1.5);
        let top = Vec3::new(chest[0] * 0.75, self.t.hc.y - 0.1 * u, -chest[1] * 1.6);
        let way = (top - low).normalize();
        chain(b, &[low, top], 0.03 * u, 0.03 * u, WOOD, s3);
        b.tube(
            low - way * (0.06 * u),
            low + way * (0.06 * u),
            FWD,
            6,
            &[0.0, 1.0],
            move |_| (0.1 * u, 0.03 * u),
            |_| WOOD,
            move |_| one(s3),
            true,
        );
        slab(b, top, top + way * (0.5 * u), FWD, 0.015 * u, 0.22 * u, SOOT, s3);
    }

    /// A long iron ladle in the right hand, its cup full of glowing slag.
    fn ladle(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (FWD * 0.6 + UP * 0.8).normalize();
        let len = 1.5 * u;
        let end = grip + way * len;
        chain(
            b,
            &[grip - way * (0.3 * u), end],
            0.03 * u,
            0.03 * u,
            DARKIRON,
            hand,
        );
        let cup = end + FWD * (0.12 * u) - UP * (0.1 * u);
        b.egg(
            cup,
            Vec3::new(0.2, 0.14, 0.2) * u,
            X,
            UP,
            -0.6,
            DARKIRON,
            hand,
            10,
        );
        b.glowing = true;
        b.egg(
            cup + UP * (0.09 * u),
            Vec3::new(0.17, 0.03, 0.17) * u,
            X,
            UP,
            0.0,
            EMBER,
            hand,
            10,
        );
        b.glowing = false;
    }

    /// A heavy cleaver in the right hand, its blade a broad square of iron.
    fn cleaver(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (FWD * 0.4 - UP * 0.92).normalize();
        let end = grip + way * (0.3 * u);
        chain(
            b,
            &[grip - way * (0.15 * u), end],
            0.035 * u,
            0.035 * u,
            WOOD,
            hand,
        );
        let edge = way.cross(X).normalize();
        b.tube(
            end - edge * (0.02 * u),
            end + way * (0.75 * u) - edge * (0.02 * u),
            X,
            4,
            &[0.0, 1.0],
            move |_| (0.02 * u, 0.32 * u),
            |_| IRON,
            move |_| one(hand),
            true,
        );
    }

    /// A maul in the right hand: a long haft and a great block of iron for a head.
    fn maul(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (FWD * 0.6 + UP * 0.8).normalize();
        let len = 1.8 * u;
        let end = grip + way * len;
        chain(
            b,
            &[grip - way * (0.35 * u), end],
            0.035 * u,
            0.035 * u,
            WOOD,
            hand,
        );
        let across = way.cross(X).normalize();
        slab(
            b,
            end - across * (0.32 * u),
            end + across * (0.32 * u),
            X,
            0.19 * u,
            0.19 * u,
            DARKIRON,
            hand,
        );
        for s in [1.0f32, -1.0] {
            slab(
                b,
                end + across * (s * 0.3 * u),
                end + across * (s * 0.36 * u),
                X,
                0.22 * u,
                0.22 * u,
                IRON,
                hand,
            );
        }
    }

    /// A chain whip from a short handle in the right hand, trailing on the ground ahead.
    fn chain_whip(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        chain(
            b,
            &[grip + UP * (0.12 * u), grip - UP * (0.22 * u)],
            0.035 * u,
            0.035 * u,
            LEATHER,
            hand,
        );
        let start = grip - UP * (0.22 * u);
        let pts: Vec<Vec3> = (0..=10)
            .map(|k| {
                let f = k as f32 / 10.0;
                let drop = (start.y - 0.04 * u) * (1.0 - (1.0 - f).powi(2));
                start - UP * drop + FWD * (f * f * 1.4 * u) + X * ((f * 9.0).sin() * 0.08 * u)
            })
            .collect();
        chain(b, &pts, 0.03 * u, 0.03 * u, DARKIRON, hand);
        for p in pts.iter().skip(1) {
            b.ball(*p, Vec3::splat(0.04 * u), 0.0, IRON, hand, 4);
        }
        cone(
            b,
            pts[10],
            pts[10] + FWD * (0.15 * u),
            0.05 * u,
            0.05 * u,
            IRON,
            hand,
        );
    }

    /// An anchor carried by its ring in the right hand: shaft, stock, and hooked arms below.
    fn anchor(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (-FWD * 0.7 - UP * 0.71).normalize();
        let len = self.reach_down(grip, way, 2.6 * u);
        let crown = grip + way * len;
        chain(
            b,
            &ring(grip, UP, FWD, 0.09 * u, 8),
            0.03 * u,
            0.03 * u,
            DARKIRON,
            hand,
        );
        chain(
            b,
            &[grip + way * (0.08 * u), crown],
            0.06 * u,
            0.07 * u,
            DARKIRON,
            hand,
        );
        let stock = grip + way * (0.25 * u);
        slab(
            b,
            stock - X * (0.4 * u),
            stock + X * (0.4 * u),
            UP,
            0.04 * u,
            0.04 * u,
            WOOD,
            hand,
        );
        let side = way.cross(X).normalize();
        for s in [1.0f32, -1.0] {
            let arm: Vec<Vec3> = (0..=5)
                .map(|k| {
                    let a = PI * 0.5 * k as f32 / 5.0;
                    crown + side * (s * a.sin() * 0.45 * u) - way * ((1.0 - a.cos()) * 0.45 * u)
                })
                .collect();
            chain(b, &arm, 0.06 * u, 0.045 * u, DARKIRON, hand);
            let tip = arm[5];
            cone(
                b,
                tip - way * (0.02 * u),
                tip - way * (0.22 * u) + side * (s * 0.08 * u),
                0.1 * u,
                0.04 * u,
                IRON,
                hand,
            );
        }
    }

    /// A censer swung from a tall pole in the right hand, embers through its holes and smoke
    /// curling up from it.
    fn censer(&self, b: &mut Build) {
        let (u, h) = (self.t.u * GEAR, self.t.h);
        let (grip, hand) = self.hand(-1.0);
        let way = (UP * 0.85 + FWD * 0.52).normalize();
        let len = (self.t.hc.y - grip.y) + h * 1.2;
        let top = grip + way * len;
        chain(
            b,
            &[grip - way * (len * 0.2), top],
            0.035 * u,
            0.03 * u,
            WOOD,
            hand,
        );
        let tip = top + FWD * (0.2 * u) + UP * (0.05 * u);
        chain(
            b,
            &[top, top + UP * (0.1 * u) + FWD * (0.1 * u), tip],
            0.025 * u,
            0.025 * u,
            DARKIRON,
            hand,
        );
        let pot = tip - UP * (0.5 * u);
        chain(
            b,
            &[tip, pot + UP * (0.15 * u)],
            0.012 * u,
            0.012 * u,
            DARKIRON,
            hand,
        );
        b.egg(
            pot,
            Vec3::new(0.15, 0.16, 0.15) * u,
            X,
            UP,
            0.0,
            DARKIRON,
            hand,
            10,
        );
        b.glowing = true;
        for k in 0..6 {
            let a = k as f32 * TAU / 6.0;
            b.ball(
                pot + Vec3::new(a.cos() * 0.14, 0.02, a.sin() * 0.14) * u,
                Vec3::splat(0.03 * u),
                0.0,
                EMBER,
                hand,
                4,
            );
        }
        b.glowing = false;
        for k in 0..4 {
            let f = k as f32;
            b.ball(
                pot + Vec3::new((f * 1.3).sin() * 0.06, 0.25 + 0.2 * f, 0.0) * u,
                Vec3::splat((0.07 + 0.03 * f) * u),
                0.0,
                SMOKE,
                hand,
                6,
            );
        }
    }
}
