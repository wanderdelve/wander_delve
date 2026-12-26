//! What orcs grow and wear on a person's body, so they play the people clips: the muscle of
//! their chests and long arms, iron rings and studs through their ears, brows and lips, and
//! bone worn as ornament. The look's `trappings` lists them, as it does a troll's
//! (toon/troll.rs); `bare` shows their skin where a shirt would be (toon.rs).

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::super::look::Look;
use super::troll::Troll;
use super::{BODY, BODY_PART, Build, Colors, HEAD_PART, Joints, Shape, bone, chain, cone, shade};

const X: Vec3 = Vec3::X;
const UP: Vec3 = Vec3::Y;
const FWD: Vec3 = Vec3::Z;

const IRON: [f32; 3] = [0.24, 0.23, 0.24];
const BONE: [f32; 3] = [0.86, 0.82, 0.7];
const CORD: [f32; 3] = [0.2, 0.14, 0.1];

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
    b.region = BODY;
    b.part = BODY_PART;
}

struct Orc<'a> {
    t: &'a Troll<'a>,
    skin: [f32; 3],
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
}
