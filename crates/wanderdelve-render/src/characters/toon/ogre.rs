//! What ogres wear and carry on a person's body, so they play the people clips: a loincloth,
//! slabs of rough hide, burlap with bones sewn to it, skulls on a cord, scars, rocks lashed over
//! the knuckles, rocks in a net or a sack or held, and clubs of wood, bone or stone. Ogres strike
//! bargains with spirits, and the spirit's mark shows: a club smouldering and a little fire spirit
//! on the shoulder, stone grown over the arms and pebbles circling the head, weed and mud hung on
//! them and a bog spirit riding, or a great skull worn as a helm and a pale wisp beside it. The
//! look's `trappings` lists them, as it does a troll's (toon/troll.rs). A loincloth bares the legs
//! and feet, `fat` thickens the body and an ettin has two heads (toon.rs).

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::super::look::Look;
use super::troll::Troll;
use super::{BODY, BODY_PART, Build, Colors, HEAD_PART, Joints, Shape, bone, chain, cone, one, shade};

const X: Vec3 = Vec3::X;
const UP: Vec3 = Vec3::Y;
const FWD: Vec3 = Vec3::Z;

const HIDE: [f32; 3] = [0.42, 0.32, 0.22];
const DARK_HIDE: [f32; 3] = [0.3, 0.22, 0.15];
const BURLAP: [f32; 3] = [0.55, 0.46, 0.32];
const ROPE: [f32; 3] = [0.45, 0.37, 0.24];
const BONE: [f32; 3] = [0.86, 0.82, 0.7];
const WOOD: [f32; 3] = [0.36, 0.26, 0.16];
const BARK: [f32; 3] = [0.28, 0.21, 0.14];
const ROCK: [f32; 3] = [0.48, 0.46, 0.43];
const DARK_ROCK: [f32; 3] = [0.34, 0.33, 0.31];
const EMBER: [f32; 3] = [1.0, 0.45, 0.12];
const FLAME: [f32; 3] = [1.0, 0.75, 0.25];
const CHAR: [f32; 3] = [0.12, 0.1, 0.09];
const WEED: [f32; 3] = [0.26, 0.34, 0.16];
const MUD: [f32; 3] = [0.24, 0.2, 0.14];
const BOG: [f32; 3] = [0.3, 0.36, 0.22];
const GLOW_GREEN: [f32; 3] = [0.6, 1.0, 0.4];
const WISP: [f32; 3] = [0.75, 0.9, 1.0];

/// How much bigger than its trappings' measure an ogre's gear is.
const GEAR: f32 = 1.4;

/// What a body's ogre trappings put on it.
pub(super) fn dress(b: &mut Build, shape: &Shape, look: &Look, j: &Joints, c: &Colors) {
    let has = |t: &str| look.trappings.iter().any(|w| w == t);
    b.region = BODY;
    b.part = BODY_PART;
    let t = Troll::of(shape, j);
    let o = Ogre {
        t: &t,
        skin: c.skin,
        gut: has("gut"),
        ettin: has("ettin"),
    };
    for name in [
        "loincloth",
        "burlap",
        "hide",
        "sewn-bones",
        "skulls",
        "scars",
        "fist-rocks",
        "rock-net",
        "rock-sack",
        "boulder",
        "fire-spirit",
        "stone-growth",
        "pebble-spirit",
        "weeds",
        "bog-spirit",
        "skull-helm",
        "wisp",
        "brute-head",
        "ember-skin",
        "stone-skin",
        "bog-touch",
        "grave-touch",
    ] {
        if has(name) {
            o.wear(b, name);
        }
    }
    // What the right hand holds: the first listed of these.
    if let Some(name) = [
        "log-club",
        "tree-club",
        "femur",
        "stone-axe",
        "ember-club",
        "mud-club",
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

struct Ogre<'a> {
    t: &'a Troll<'a>,
    skin: [f32; 3],
    /// Whether it has a goblin's gut (toon/goblin.rs), which what it wears goes over.
    gut: bool,
    /// Whether it has an ettin's two heads (toon.rs).
    ettin: bool,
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

/// A lumpy rock `r` round at `at`, its lumps set by `k`.
fn rock(b: &mut Build, at: Vec3, r: f32, k: usize, color: [f32; 3], on: u16) {
    let f = k as f32;
    let squash = Vec3::new(1.0 + 0.15 * (f * 1.7).sin(), 0.8 + 0.15 * (f * 2.3).cos(), 1.0);
    b.ball(at, squash * r, 0.15, color, on, 6);
    b.ball(
        at + Vec3::new((f * 2.1).cos(), 0.4, (f * 1.3).sin()) * (r * 0.55),
        Vec3::splat(r * 0.55),
        0.1,
        shade(color, 0.9),
        on,
        5,
    );
}

impl Ogre<'_> {
    fn wear(&self, b: &mut Build, name: &str) {
        match name {
            "loincloth" => self.loincloth(b),
            "burlap" => self.burlap(b),
            "hide" => self.hide(b),
            "sewn-bones" => self.sewn_bones(b),
            "skulls" => self.skulls(b),
            "scars" => self.scars(b),
            "fist-rocks" => self.fist_rocks(b),
            "rock-net" => self.rock_net(b),
            "rock-sack" => self.rock_sack(b),
            "boulder" => self.boulder(b),
            "fire-spirit" => self.fire_spirit(b),
            "stone-growth" => self.stone_growth(b),
            "pebble-spirit" => self.pebble_spirit(b),
            "weeds" => self.weeds(b),
            "bog-spirit" => self.bog_spirit(b),
            "skull-helm" => self.skull_helm(b),
            "wisp" => self.wisp(b),
            "brute-head" => self.brute_head(b),
            "ember-skin" => self.ember_skin(b),
            "stone-skin" => self.stone_skin(b),
            "bog-touch" => self.bog_touch(b),
            "grave-touch" => self.grave_touch(b),
            "log-club" => self.club(b, WOOD, false),
            "tree-club" => self.tree_club(b),
            "femur" => self.femur(b),
            "stone-axe" => self.stone_axe(b),
            "ember-club" => self.club(b, CHAR, true),
            "mud-club" => self.mud_club(b),
            _ => {}
        }
    }

    /// The gut's middle and its half sizes, as toon/goblin.rs grows it.
    fn gut_egg(&self) -> (Vec3, Vec3) {
        let (j, chest) = (self.t.j, self.t.chest);
        let span = j.spine_03.y - j.pelvis.y;
        (
            Vec3::new(0.0, j.pelvis.y + span * 0.95, chest[1] * 0.75),
            Vec3::new(chest[0] * 1.25, span * 1.15, chest[1] * 1.5),
        )
    }

    /// A point on the front of the gut, `across` and `high` round it in radians, `out` past it.
    fn on_gut(&self, across: f32, high: f32, out: f32) -> Vec3 {
        let (at, r) = self.gut_egg();
        at + Vec3::new(
            r.x * across.sin() * high.cos(),
            r.y * high.sin(),
            r.z * across.cos() * high.cos(),
        ) * (1.0 + out)
    }

    /// How far forward the gut's front is at `x` and `y`, if it reaches there.
    fn gut_front(&self, x: f32, y: f32) -> Option<f32> {
        if !self.gut {
            return None;
        }
        let (at, r) = self.gut_egg();
        let (dx, dy) = ((x - at.x) / r.x, (y - at.y) / r.y);
        let left = 1.0 - dx * dx - dy * dy;
        (left > 0.0).then(|| at.z + r.z * left.sqrt())
    }

    /// The right hand's grip and bone, or the left's for `s` positive.
    fn hand(&self, s: f32) -> (Vec3, u16) {
        (self.t.grip(s), bone(if s > 0.0 { "hand_l" } else { "hand_r" }))
    }

    /// A rope belt under the gut, and a hide flap hanging from it before and behind.
    fn loincloth(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        let hips = self.t.shape.torso[0];
        let pelvis = bone("pelvis");
        let belt = j.pelvis.y + 0.05 * u;
        let rope: Vec<Vec3> = ring(Vec3::ZERO, X, FWD, 1.0, 16)
            .iter()
            .map(|p| Vec3::new(p.x * hips[0] * 1.06, belt, p.z * hips[1] * 1.08))
            .collect();
        chain(b, &rope, 0.05 * u, 0.05 * u, ROPE, pelvis);
        let drop = (j.pelvis.y - j.knee.y) * 0.75;
        for (z, w, tone) in [(1.0f32, 0.55f32, 1.0f32), (-1.0, 0.65, 0.85)] {
            let top = Vec3::new(0.0, belt, z * hips[1] * 1.02);
            let bottom = top - UP * drop + FWD * (z * 0.08 * u);
            b.tube(
                top,
                bottom,
                X,
                4,
                &[0.0, 0.6, 1.0],
                move |f| (hips[0] * w * (1.0 - 0.25 * f), 0.03 * u),
                move |f| shade(HIDE, tone * (1.0 - 0.15 * f)),
                move |_| one(pelvis),
                true,
            );
        }
    }

    /// A rough sack of burlap over the torso, a hole for the head, roped at the waist, with
    /// darker patches stitched on.
    fn burlap(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let waist = self.t.shape.torso[1];
        let s2 = bone("spine_02");
        let top = j.neck.y - 0.1 * u;
        let bottom = j.pelvis.y + 0.1 * u;
        b.tube(
            Vec3::new(0.0, bottom, 0.0),
            Vec3::new(0.0, top, 0.0),
            X,
            8,
            &[0.0, 0.4, 0.8, 1.0],
            move |f| {
                let w = waist[0] + (chest[0] - waist[0]) * f;
                let d = waist[1] + (chest[1] - waist[1]) * f;
                let edge = if f > 0.95 { 0.85 } else { 1.0 };
                (w * 1.12 * edge, d * 1.15 * edge)
            },
            move |f| shade(BURLAP, 0.85 + 0.15 * f),
            move |f| one(if f < 0.4 { bone("spine_01") } else { s2 }),
            true,
        );
        for (x, y, k) in [(0.4f32, 0.6f32, 0.75f32), (-0.35, 0.3, 0.68), (0.1, 0.15, 0.8)] {
            let at = Vec3::new(
                x * chest[0],
                bottom + (top - bottom) * y,
                (waist[1] + (chest[1] - waist[1]) * y) * 1.12,
            );
            b.egg(
                at,
                Vec3::new(0.22, 0.2, 0.05) * u,
                X,
                UP,
                0.0,
                shade(BURLAP, k),
                s2,
                4,
            );
            // Cross stitches along its top.
            for i in 0..3 {
                let p = at + X * ((i as f32 - 1.0) * 0.12 * u) + UP * (0.18 * u) + FWD * (0.03 * u);
                slab(
                    b,
                    p - UP * (0.04 * u),
                    p + UP * (0.04 * u),
                    X,
                    0.008 * u,
                    0.01 * u,
                    ROPE,
                    s2,
                );
            }
        }
        let rope: Vec<Vec3> = ring(Vec3::ZERO, X, FWD, 1.0, 16)
            .iter()
            .map(|p| Vec3::new(p.x * waist[0] * 1.2, j.spine_01.y, p.z * waist[1] * 1.25))
            .collect();
        chain(b, &rope, 0.04 * u, 0.04 * u, ROPE, bone("spine_01"));
        // Stretched over a gut.
        if self.gut {
            let (at, r) = self.gut_egg();
            b.egg(at, r * 1.04, X, UP, 0.3, BURLAP, bone("spine_01"), 14);
            for (a, h, k) in [(0.5f32, -0.3f32, 0.75f32), (-0.4, 0.1, 0.7)] {
                let p = self.on_gut(a, h, 0.05);
                b.egg(
                    p,
                    Vec3::new(0.3, 0.26, 0.06) * u,
                    X,
                    UP,
                    0.0,
                    shade(BURLAP, k),
                    bone("spine_01"),
                    4,
                );
            }
        }
    }

    /// Slabs of rough hide: one over the left shoulder and chest, one across the back, tied
    /// with thongs.
    fn hide(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        // Over the shoulder, a slab down the front and the back.
        for z in [1.0f32, -1.0] {
            let top = Vec3::new(chest[0] * 0.5, j.shoulder.y + 0.1 * u, z * chest[1] * 0.6);
            let bottom = Vec3::new(-chest[0] * 0.2, j.spine_02.y - 0.2 * u, z * chest[1] * 1.25);
            b.tube(
                top,
                bottom,
                (X + UP * 0.6 * z).normalize(),
                5,
                &[0.0, 0.5, 1.0],
                move |f| (chest[0] * (0.55 + 0.15 * f), 0.05 * u),
                move |f| if f > 0.9 { DARK_HIDE } else { HIDE },
                move |_| one(s3),
                true,
            );
        }
        // A pauldron of hide on the left shoulder.
        b.egg(
            Vec3::new(j.shoulder.x * 1.05, j.shoulder.y + 0.12 * u, 0.0),
            Vec3::new(0.45, 0.18, 0.5) * u,
            X,
            (UP + X * 0.4).normalize(),
            0.0,
            DARK_HIDE,
            bone("upperarm_l"),
            7,
        );
        // Thongs tying it under the right arm.
        chain(
            b,
            &[
                Vec3::new(-chest[0] * 0.2, j.spine_02.y, chest[1] * 1.2),
                Vec3::new(-chest[0] * 1.05, j.spine_02.y + 0.1 * u, 0.0),
                Vec3::new(-chest[0] * 0.2, j.spine_02.y, -chest[1] * 1.2),
            ],
            0.025 * u,
            0.025 * u,
            ROPE,
            bone("spine_02"),
        );
    }

    /// Bones sewn on in rows down the front, and long bones up the shoulders.
    fn sewn_bones(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s2 = bone("spine_02");
        for row in 0..3 {
            let y = j.spine_02.y + (0.45 - 0.35 * row as f32) * u;
            for k in 0..4 {
                let x = (k as f32 - 1.5) * chest[0] * 0.38;
                let z = chest[1] * (1.22 - 0.15 * (x / chest[0]).powi(2));
                let tilt = if (row + k) % 2 == 0 { 0.4 } else { -0.4 };
                let way = (UP + X * tilt).normalize();
                let at = if self.gut {
                    self.on_gut((k as f32 - 1.5) * 0.38, 0.5 - 0.35 * row as f32, 0.06)
                } else {
                    Vec3::new(x, y, z)
                };
                b.tube(
                    at - way * (0.14 * u),
                    at + way * (0.14 * u),
                    FWD,
                    5,
                    &[0.0, 0.1, 0.9, 1.0],
                    move |f| {
                        let r = if !(0.1..=0.9).contains(&f) { 0.05 } else { 0.03 };
                        (r * u, r * u)
                    },
                    move |_| BONE,
                    move |_| one(s2),
                    true,
                );
            }
        }
        for s in [1.0f32, -1.0] {
            let a = Vec3::new(s * chest[0] * 0.4, j.shoulder.y + 0.1 * u, chest[1] * 0.5);
            let z = Vec3::new(s * chest[0] * 1.1, j.shoulder.y + 0.05 * u, -chest[1] * 0.2);
            b.tube(
                a,
                z,
                UP,
                5,
                &[0.0, 0.1, 0.9, 1.0],
                move |f| {
                    let r = if !(0.1..=0.9).contains(&f) { 0.07 } else { 0.045 };
                    (r * u, r * u)
                },
                move |_| BONE,
                move |_| one(bone("spine_03")),
                true,
            );
        }
    }

    /// A cord of skulls hung round the neck.
    fn skulls(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let cord: Vec<Vec3> = (0..=10)
            .map(|k| {
                let a = PI * (k as f32 / 10.0);
                let hang = Vec3::new(
                    a.cos() * chest[0] * 0.7,
                    j.neck.y - 0.05 * u - a.sin() * 0.7 * u,
                    chest[1] * (0.4 + 0.85 * a.sin()),
                );
                // Lying over a gut.
                let front = self.gut_front(hang.x, hang.y).map_or(hang.z, |z| z + 0.05 * u);
                Vec3::new(hang.x, hang.y, hang.z.max(front))
            })
            .collect();
        chain(b, &cord, 0.025 * u, 0.025 * u, ROPE, s3);
        for k in [2usize, 4, 5, 6, 8] {
            let at = cord[k] + FWD * (0.08 * u) - UP * (0.08 * u);
            self.skull(b, at, 0.14 * u, s3);
        }
    }

    /// A small skull at `at`, `r` round, its sockets and teeth facing forward.
    fn skull(&self, b: &mut Build, at: Vec3, r: f32, on: u16) {
        b.ball(at, Vec3::new(r, r * 1.05, r), 0.25, BONE, on, 8);
        for s in [1.0f32, -1.0] {
            b.ball(
                at + Vec3::new(s * r * 0.38, r * 0.05, r * 0.8),
                Vec3::splat(r * 0.27),
                0.0,
                CHAR,
                on,
                6,
            );
        }
        b.ball(
            at + Vec3::new(0.0, -r * 0.6, r * 0.65),
            Vec3::new(r * 0.45, r * 0.18, r * 0.25),
            0.0,
            shade(BONE, 0.85),
            on,
            6,
        );
    }

    /// Pale scars and bite marks over the arms and chest, from fights with its own kind.
    fn scars(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let pale = shade(self.skin, 1.25);
        let s2 = bone("spine_02");
        for (x, y, tilt) in [(0.5f32, 0.35f32, 0.6f32), (-0.3, 0.1, -0.4), (0.1, 0.55, 0.2)] {
            let at = Vec3::new(x * chest[0], j.spine_02.y + y * u, chest[1] * 1.0);
            let way = (X + UP * tilt).normalize();
            slab(
                b,
                at - way * (0.3 * u),
                at + way * (0.3 * u),
                FWD,
                0.025 * u,
                0.035 * u,
                pale,
                s2,
            );
        }
        // A bite, a ring of dents on the left upper arm.
        let sh = self.t.j.shoulder;
        let el = self.t.j.elbow;
        let at = sh + (el - sh) * 0.5 + FWD * (self.t.shape.limbs[0] * 0.95);
        for k in 0..8 {
            let a = TAU * k as f32 / 8.0;
            b.ball(
                at + X * (a.cos() * 0.12 * u) + UP * (a.sin() * 0.1 * u),
                Vec3::splat(0.03 * u),
                0.0,
                pale,
                bone("upperarm_l"),
                4,
            );
        }
    }

    /// Hide wrapped round each fist with a rock lashed over the knuckles.
    fn fist_rocks(&self, b: &mut Build) {
        let u = self.t.u;
        for s in [1.0f32, -1.0] {
            let (grip, hand) = self.hand(s);
            b.ball(
                grip,
                Vec3::splat(self.t.shape.hand * 0.5),
                0.1,
                DARK_HIDE,
                hand,
                7,
            );
            rock(
                b,
                grip + FWD * (self.t.shape.hand * 0.35),
                0.17 * u,
                3 + s as usize,
                ROCK,
                hand,
            );
        }
    }

    /// A net of rocks slung on the back.
    fn rock_net(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let back = Vec3::new(0.0, j.spine_02.y + 0.2 * u, -chest[1] * 1.0 - 0.55 * u);
        for (k, (x, y, z)) in [
            (0.0f32, 0.0f32, 0.0f32),
            (0.45, 0.25, 0.05),
            (-0.4, 0.3, -0.05),
            (0.2, -0.35, 0.1),
            (-0.25, -0.3, 0.0),
            (0.0, 0.55, -0.1),
        ]
        .into_iter()
        .enumerate()
        {
            rock(b, back + Vec3::new(x, y, z) * u, 0.32 * u, k, ROCK, s3);
        }
        // The net's cords over them, and the strap across the chest.
        for k in 0..4 {
            let x = (k as f32 - 1.5) * 0.3 * u;
            chain(
                b,
                &[
                    back + Vec3::new(x, 0.85 * u, 0.1 * u),
                    back + Vec3::new(x * 1.2, 0.0, -0.45 * u),
                    back + Vec3::new(x, -0.7 * u, 0.0),
                ],
                0.015 * u,
                0.015 * u,
                ROPE,
                s3,
            );
        }
        chain(
            b,
            &[
                Vec3::new(chest[0] * 0.7, j.shoulder.y + 0.1 * u, -chest[1] * 0.5),
                Vec3::new(0.0, j.spine_02.y + 0.3 * u, chest[1] * 1.2),
                Vec3::new(-chest[0] * 0.95, j.spine_01.y, chest[1] * 0.3),
            ],
            0.035 * u,
            0.035 * u,
            ROPE,
            s3,
        );
    }

    /// A lumpy sack of rocks over the left shoulder, held by its neck.
    fn rock_sack(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        let at = Vec3::new(chest[0] * 0.6, j.spine_02.y + 0.3 * u, -chest[1] - 0.45 * u);
        b.egg(at, Vec3::new(0.5, 0.65, 0.45) * u, X, UP, 0.2, BURLAP, s3, 10);
        for k in 0..4 {
            let f = k as f32;
            b.ball(
                at + Vec3::new((f * 1.9).cos() * 0.3, (f * 0.7).sin() * 0.4, -0.3) * u,
                Vec3::splat(0.22 * u),
                0.1,
                shade(BURLAP, 0.92),
                s3,
                6,
            );
        }
        chain(
            b,
            &[
                at + UP * (0.6 * u),
                Vec3::new(chest[0] * 0.75, j.shoulder.y + 0.15 * u, 0.0),
            ],
            0.07 * u,
            0.05 * u,
            BURLAP,
            s3,
        );
    }

    /// A boulder held in the left hand.
    fn boulder(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(1.0);
        rock(b, grip + X * (0.2 * u) + FWD * (0.2 * u), 0.42 * u, 5, ROCK, hand);
    }

    /// A knotted log club in the right hand, held up, or charred and glowing with embers.
    fn club(&self, b: &mut Build, color: [f32; 3], embers: bool) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (FWD * 0.45 + UP * 0.8 - X * 0.4).normalize();
        let len = 1.6 * u;
        b.tube(
            grip - way * (0.25 * u),
            grip + way * len,
            X,
            7,
            &[0.0, 0.3, 0.7, 1.0],
            move |f| {
                let r = (0.07 + 0.14 * f * f) * u;
                (r, r)
            },
            move |f| if f > 0.97 { shade(color, 0.8) } else { color },
            move |_| one(hand),
            true,
        );
        // Knots on it.
        for k in 0..4 {
            let f = 0.4 + 0.15 * k as f32;
            let a = k as f32 * 2.1;
            let out = (X * a.cos() + way.cross(X).normalize() * a.sin()) * ((0.06 + 0.14 * f * f) * u);
            b.ball(
                grip + way * (len * f) + out,
                Vec3::splat(0.07 * u),
                0.0,
                shade(color, 0.85),
                hand,
                5,
            );
        }
        if embers {
            b.glowing = true;
            for k in 0..7 {
                let f = 0.55 + 0.065 * k as f32;
                let a = k as f32 * 2.4;
                let out = (X * a.cos() + way.cross(X).normalize() * a.sin()) * ((0.08 + 0.14 * f * f) * u);
                b.ball(
                    grip + way * (len * f) + out,
                    Vec3::splat(0.045 * u),
                    0.0,
                    if k % 2 == 0 { EMBER } else { FLAME },
                    hand,
                    5,
                );
            }
            b.glowing = false;
        }
    }

    /// A whole young tree for a club, roots and all, over the right shoulder.
    fn tree_club(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (UP * 0.85 - FWD * 0.35 - X * 0.2).normalize();
        let len = 2.6 * u;
        b.tube(
            grip - way * (0.4 * u),
            grip + way * len,
            X,
            7,
            &[0.0, 0.5, 1.0],
            move |f| {
                let r = (0.1 + 0.12 * f) * u;
                (r, r)
            },
            move |_| BARK,
            move |_| one(hand),
            true,
        );
        // Its roots splayed at the top, and a broken branch.
        let end = grip + way * len;
        let side = way.cross(X).normalize();
        for k in 0..5 {
            let a = TAU * k as f32 / 5.0;
            let out = (X * a.cos() + side * a.sin()) * 0.35 + way * 0.25;
            cone(
                b,
                end,
                end + out * u,
                0.06 * u,
                0.015 * u,
                shade(BARK, 0.85),
                hand,
            );
        }
        let mid = grip + way * (len * 0.55);
        cone(
            b,
            mid,
            mid + (side * 0.7 + way * 0.4) * (0.5 * u),
            0.05 * u,
            0.02 * u,
            BARK,
            hand,
        );
    }

    /// A great thighbone for a club, knob up.
    fn femur(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (FWD * 0.45 + UP * 0.8 - X * 0.4).normalize();
        let len = 1.4 * u;
        b.tube(
            grip - way * (0.15 * u),
            grip + way * len,
            X,
            7,
            &[0.0, 0.5, 1.0],
            move |f| {
                let r = (0.07 - 0.015 * (f * PI).sin()) * u;
                (r, r)
            },
            move |_| BONE,
            move |_| one(hand),
            true,
        );
        let end = grip + way * len;
        for s in [1.0f32, -1.0] {
            b.ball(
                end + X * (s * 0.08 * u),
                Vec3::splat(0.13 * u),
                0.0,
                BONE,
                hand,
                7,
            );
            b.ball(
                grip - way * (0.15 * u) + X * (s * 0.06 * u),
                Vec3::splat(0.1 * u),
                0.0,
                BONE,
                hand,
                6,
            );
        }
    }

    /// A stone blade lashed to a thick haft.
    fn stone_axe(&self, b: &mut Build) {
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (FWD * 0.45 + UP * 0.8 - X * 0.4).normalize();
        let len = 1.45 * u;
        b.tube(
            grip - way * (0.2 * u),
            grip + way * len,
            X,
            6,
            &[0.0, 1.0],
            move |_| (0.06 * u, 0.06 * u),
            move |_| WOOD,
            move |_| one(hand),
            true,
        );
        let head = grip + way * (len * 0.88);
        let out = way.cross(X).normalize();
        b.egg(
            head + out * (0.22 * u),
            Vec3::new(0.08, 0.3, 0.26) * u,
            X,
            way,
            0.4,
            DARK_ROCK,
            hand,
            6,
        );
        for k in 0..3 {
            let p = head + way * ((k as f32 - 1.0) * 0.08 * u);
            chain(b, &ring(p, X, out, 0.09 * u, 6), 0.02 * u, 0.02 * u, ROPE, hand);
        }
    }

    /// A club caked and dripping with bog mud, weed trailing from it.
    fn mud_club(&self, b: &mut Build) {
        self.club(b, MUD, false);
        let u = self.t.u * GEAR;
        let (grip, hand) = self.hand(-1.0);
        let way = (FWD * 0.45 + UP * 0.8 - X * 0.4).normalize();
        for k in 0..4 {
            let at = grip + way * ((0.9 + 0.2 * k as f32) * u) + X * ((k as f32 - 1.5) * 0.08 * u);
            cone(b, at, at - UP * (0.35 * u), 0.03 * u, 0.008 * u, WEED, hand);
        }
    }

    /// A little fire spirit squatting on the left shoulder: a flame with two bright eyes.
    fn fire_spirit(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u * 2.0);
        let on = bone("clavicle_l");
        let at = Vec3::new(j.shoulder.x * 1.05, j.shoulder.y + 0.45 * u, 0.0);
        b.glowing = true;
        b.egg(at, Vec3::new(0.22, 0.3, 0.22) * u, X, UP, 0.6, EMBER, on, 8);
        cone(
            b,
            at + UP * (0.15 * u),
            at + UP * (0.65 * u) + X * (0.05 * u),
            0.18 * u,
            0.0,
            FLAME,
            on,
        );
        for k in 0..3 {
            let a = TAU * k as f32 / 3.0;
            let p = at + Vec3::new(a.cos() * 0.14, 0.1, a.sin() * 0.14) * u;
            cone(b, p, p + UP * (0.35 * u), 0.07 * u, 0.0, EMBER, on);
        }
        b.glowing = false;
        for s in [1.0f32, -1.0] {
            b.ball(
                at + Vec3::new(s * 0.08, 0.05, 0.2) * u,
                Vec3::splat(0.045 * u),
                0.0,
                CHAR,
                on,
                5,
            );
        }
        // The scorch it leaves on the shoulder.
        b.egg(
            at - UP * (0.3 * u),
            Vec3::new(0.3, 0.06, 0.3) * u,
            X,
            UP,
            0.0,
            CHAR,
            on,
            6,
        );
    }

    /// Stone grown over the shoulders and forearms, the arms' skin cracking into it.
    fn stone_growth(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u);
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            let (sh, el, wr) = (j.shoulder * m, j.elbow * m, j.wrist * m);
            let up_bone = bone(&format!("upperarm_{side}"));
            let fore = bone(&format!("lowerarm_{side}"));
            for k in 0..3 {
                rock(
                    b,
                    sh + UP * (0.25 * u) + X * (s * (k as f32 - 1.0) * 0.2 * u)
                        - FWD * ((k as f32 - 1.0) * 0.1 * u),
                    0.4 * u,
                    k + if s > 0.0 { 0 } else { 3 },
                    DARK_ROCK,
                    up_bone,
                );
            }
            let r = self.t.shape.limbs[1];
            for k in 0..4 {
                let f = 0.15 + 0.22 * k as f32;
                let a = k as f32 * 1.9;
                let out = Vec3::new(s * a.cos(), 0.0, a.sin()) * r;
                rock(b, el + (wr - el) * f + out, 0.3 * u, k + 1, ROCK, fore);
            }
        }
    }

    /// A spirit of pebbles circling the head: a ring of stones round a little lump of rock with
    /// glowing eyes.
    fn pebble_spirit(&self, b: &mut Build) {
        let (hc, h, u) = (self.t.hc, self.t.h, self.t.u * 1.8);
        let head = bone("head");
        b.part = HEAD_PART;
        let at = hc + Vec3::new(h * 0.8, h * 0.3, h * 0.1);
        rock(b, at, 0.2 * u, 2, ROCK, head);
        b.glowing = true;
        for s in [1.0f32, -1.0] {
            b.ball(
                at + Vec3::new(s * 0.07, 0.03, 0.18) * u,
                Vec3::splat(0.035 * u),
                0.0,
                GLOW_GREEN,
                head,
                5,
            );
        }
        b.glowing = false;
        for k in 0..7 {
            let a = TAU * k as f32 / 7.0;
            let p = hc + UP * (h * 0.45) + Vec3::new(a.cos(), 0.12 * (a * 3.0).sin(), a.sin()) * (h * 0.7);
            rock(b, p, 0.08 * u, k, DARK_ROCK, head);
        }
        b.part = BODY_PART;
    }

    /// Weed hung over the shoulders and from the belt, and mud caked on the shins.
    fn weeds(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        for k in 0..9 {
            let a = PI * (k as f32 / 8.0);
            let top = Vec3::new(
                a.cos() * chest[0] * 0.95,
                j.shoulder.y + 0.05 * u,
                a.sin() * chest[1] * 0.8 - chest[1] * 0.1,
            );
            let hang = (0.5 + 0.35 * ((k * 7 % 5) as f32 / 4.0)) * u;
            let out = Vec3::new(a.cos(), 0.0, a.sin().max(0.3)) * 0.12 * u;
            chain(b, &[top, top + out - UP * hang], 0.08 * u, 0.02 * u, WEED, s3);
        }
        let hips = self.t.shape.torso[0];
        for k in 0..7 {
            let a = PI * (k as f32 / 6.0);
            let top = Vec3::new(a.cos() * hips[0] * 1.05, j.pelvis.y, a.sin() * hips[1] * 1.1);
            chain(
                b,
                &[top, top - UP * (0.6 * u) + FWD * (0.05 * u)],
                0.035 * u,
                0.01 * u,
                shade(WEED, 0.85),
                bone("pelvis"),
            );
        }
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let (kn, an) = (j.knee * Vec3::new(s, 1.0, 1.0), j.ankle * Vec3::new(s, 1.0, 1.0));
            let r = self.t.shape.limbs[3] * 1.08;
            b.tube(
                an + UP * (0.05 * u),
                kn + (an - kn) * 0.35,
                X,
                8,
                &[0.0, 1.0],
                move |_| (r, r),
                move |_| MUD,
                move |_| one(bone(&format!("calf_{side}"))),
                true,
            );
        }
    }

    /// A bog spirit riding the left shoulder: a lump of wet moss and mud, two green lights
    /// for eyes, dripping.
    fn bog_spirit(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u * 1.8);
        let on = bone("clavicle_l");
        let at = Vec3::new(j.shoulder.x * 1.05, j.shoulder.y + 0.35 * u, -0.05 * u);
        b.egg(at, Vec3::new(0.3, 0.25, 0.28) * u, X, UP, 0.3, BOG, on, 9);
        b.ball(
            at + Vec3::new(0.1, 0.15, -0.05) * u,
            Vec3::splat(0.15 * u),
            0.0,
            WEED,
            on,
            6,
        );
        b.glowing = true;
        for s in [1.0f32, -1.0] {
            b.ball(
                at + Vec3::new(s * 0.09, 0.04, 0.24) * u,
                Vec3::splat(0.04 * u),
                0.0,
                GLOW_GREEN,
                on,
                5,
            );
        }
        b.glowing = false;
        for k in 0..4 {
            let a = TAU * k as f32 / 4.0 + 0.4;
            let p = at + Vec3::new(a.cos() * 0.22, -0.15, a.sin() * 0.2) * u;
            cone(b, p, p - UP * (0.3 * u), 0.04 * u, 0.0, MUD, on);
        }
    }

    /// A great horned skull of some beast worn over the head as a helm, the face under it.
    fn skull_helm(&self, b: &mut Build) {
        let (hc, h) = (self.t.hc, self.t.h);
        let head = bone("head");
        b.part = HEAD_PART;
        let top = hc + Vec3::new(0.0, h * 0.42, h * 0.05);
        b.egg(
            top,
            Vec3::new(h * 0.55, h * 0.32, h * 0.6),
            X,
            UP,
            0.0,
            BONE,
            head,
            12,
        );
        // Its snout jutting over the brow, with sockets.
        let snout = top + Vec3::new(0.0, -h * 0.05, h * 0.55);
        b.egg(
            snout,
            Vec3::new(h * 0.24, h * 0.16, h * 0.32),
            X,
            UP,
            0.4,
            shade(BONE, 0.95),
            head,
            8,
        );
        for s in [1.0f32, -1.0] {
            b.ball(
                top + Vec3::new(s * h * 0.25, 0.0, h * 0.48),
                Vec3::splat(h * 0.1),
                0.0,
                CHAR,
                head,
                6,
            );
            // Horns sweeping out and up.
            let base = top + Vec3::new(s * h * 0.45, h * 0.1, h * 0.1);
            chain(
                b,
                &[
                    base,
                    base + Vec3::new(s * h * 0.35, h * 0.1, -h * 0.05),
                    base + Vec3::new(s * h * 0.55, h * 0.45, h * 0.05),
                ],
                h * 0.09,
                h * 0.02,
                shade(BONE, 0.85),
                head,
            );
        }
        b.part = BODY_PART;
    }

    /// A pale wisp of a death spirit hanging over the right shoulder, a little skull at its head.
    fn wisp(&self, b: &mut Build) {
        let (j, u) = (self.t.j, self.t.u * 2.0);
        let on = bone("clavicle_r");
        let at = Vec3::new(-j.shoulder.x * 1.15, j.shoulder.y + 0.7 * u, -0.1 * u);
        b.glowing = true;
        b.egg(at, Vec3::new(0.2, 0.24, 0.2) * u, X, UP, 0.0, WISP, on, 8);
        cone(
            b,
            at - UP * (0.1 * u),
            at - UP * (0.75 * u) + Vec3::new(-0.15, 0.0, -0.2) * u,
            0.17 * u,
            0.0,
            shade(WISP, 0.85),
            on,
        );
        b.glowing = false;
        for s in [1.0f32, -1.0] {
            b.ball(
                at + Vec3::new(s * 0.07, 0.03, 0.17) * u,
                Vec3::splat(0.045 * u),
                0.0,
                CHAR,
                on,
                5,
            );
        }
    }

    /// A brute's head: a heavy ridge of brow, a jaw jutting out under the face with tusks up from
    /// it, and a thick neck sunk into the shoulders.
    fn brute_head(&self, b: &mut Build) {
        if self.ettin {
            // On each of an ettin's heads, as toon.rs sets them.
            for (s, k) in [(1.0f32, 1.0f32), (-1.0, 0.82)] {
                let mut shape = *self.t.shape;
                shape.head *= k;
                let h = shape.head;
                let hc = Joints::of(&shape).head + X * (s * h * 0.48) + UP * (h * 0.22);
                self.brute_face(b, hc, h);
            }
        } else {
            self.brute_face(b, self.t.hc, self.t.h);
        }
        // The neck, thick as the head, down into the shoulders.
        let (j, h) = (self.t.j, self.t.h);
        let neck = (j.neck + j.head) * 0.5;
        let w = if self.ettin { 0.95 } else { 0.5 };
        b.egg(
            neck,
            Vec3::new(h * w, h * 0.3, h * 0.45),
            X,
            UP,
            0.0,
            self.skin,
            bone("neck_01"),
            10,
        );
    }

    /// The brow and jaw of a brute's head centred at `hc`, `h` tall, and tusks up from the jaw.
    fn brute_face(&self, b: &mut Build, hc: Vec3, h: f32) {
        let head = bone("head");
        let skin = self.skin;
        b.part = HEAD_PART;
        b.egg(
            hc + Vec3::new(0.0, h * 0.07, h * 0.33),
            Vec3::new(h * 0.4, h * 0.08, h * 0.12),
            X,
            UP,
            0.0,
            shade(skin, 0.92),
            head,
            10,
        );
        let jaw = hc + Vec3::new(0.0, -h * 0.34, h * 0.18);
        b.egg(
            jaw,
            Vec3::new(h * 0.42, h * 0.19, h * 0.33),
            X,
            UP,
            0.25,
            shade(skin, 0.97),
            head,
            12,
        );
        // The mouth, a dark slit along the jaw's top.
        b.egg(
            jaw + Vec3::new(0.0, h * 0.1, h * 0.3),
            Vec3::new(h * 0.26, h * 0.025, h * 0.04),
            X,
            UP,
            0.0,
            shade(skin, 0.25),
            head,
            8,
        );
        for s in [1.0f32, -1.0] {
            let root = jaw + Vec3::new(s * h * 0.2, h * 0.08, h * 0.28);
            cone(
                b,
                root,
                root + Vec3::new(s * h * 0.03, h * 0.2, h * 0.04),
                h * 0.05,
                h * 0.01,
                BONE,
                head,
            );
        }
        b.part = BODY_PART;
    }

    /// Cracks glowing like embers up the forearms and over the chest, and the skin scorched
    /// round them.
    fn ember_skin(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s2 = bone("spine_02");
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            let (el, wr) = (j.elbow * m, j.wrist * m);
            let fore = bone(&format!("lowerarm_{side}"));
            let r = self.t.shape.limbs[1];
            for k in 0..3 {
                let a = k as f32 * 2.1 + 0.4;
                let out = Vec3::new(s * a.cos(), 0.0, a.sin()) * r;
                let (p, q) = (el + (wr - el) * 0.15 + out, el + (wr - el) * 0.75 + out * 1.02);
                b.egg(
                    (p + q) * 0.5,
                    Vec3::new(0.09, 0.06, 0.09) * u,
                    X,
                    UP,
                    0.0,
                    CHAR,
                    fore,
                    5,
                );
                b.glowing = true;
                chain(
                    b,
                    &[p, (p + q) * 0.5 + out * 0.08, q],
                    0.025 * u,
                    0.01 * u,
                    EMBER,
                    fore,
                );
                b.glowing = false;
            }
        }
        for (x, tilt) in [(0.35f32, 0.5f32), (-0.4, -0.3)] {
            let at = Vec3::new(x * chest[0], j.spine_03.y, chest[1] * 1.02);
            let way = (X * tilt + UP).normalize();
            b.egg(at, Vec3::new(0.16, 0.3, 0.04) * u, X, way, 0.0, CHAR, s2, 6);
            b.glowing = true;
            chain(
                b,
                &[at - way * (0.26 * u), at + X * (0.04 * u), at + way * (0.26 * u)],
                0.025 * u,
                0.01 * u,
                FLAME,
                s2,
            );
            b.glowing = false;
        }
        // Smoke curling off the shoulders.
        for s in [1.0f32, -1.0] {
            let at = Vec3::new(s * chest[0] * 0.9, j.shoulder.y + 0.25 * u, -0.1 * u);
            for k in 0..3 {
                let f = k as f32;
                b.ball(
                    at + Vec3::new(s * 0.05 * f, 0.22 * f, -0.06 * f) * u,
                    Vec3::splat((0.12 - 0.025 * f) * u),
                    0.0,
                    shade(CHAR, 2.8 + 0.4 * f),
                    bone("spine_03"),
                    6,
                );
            }
        }
    }

    /// Skin turned to rough stone in patches over the gut, thighs and brow, and crystals
    /// jutting from the back of the shoulders.
    fn stone_skin(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        let s3 = bone("spine_03");
        for (k, (a, hgt)) in [(0.3f32, 0.2f32), (-0.4, -0.2), (0.1, -0.5), (-0.1, 0.5)]
            .into_iter()
            .enumerate()
        {
            let at = if self.gut {
                self.on_gut(a, hgt, -0.02)
            } else {
                Vec3::new(a * chest[0], j.spine_02.y + hgt * u, chest[1] * 0.95)
            };
            rock(b, at, 0.24 * u, k + 2, DARK_ROCK, bone("spine_01"));
        }
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            let (hip, kn) = (j.hip * m, j.knee * m);
            let r = self.t.shape.limbs[2];
            rock(
                b,
                hip + (kn - hip) * 0.5 + Vec3::new(s * r * 0.6, 0.0, r * 0.75),
                0.28 * u,
                if s > 0.0 { 4 } else { 6 },
                DARK_ROCK,
                bone(&format!("thigh_{side}")),
            );
        }
        let (hc, h) = (self.t.hc, self.t.h);
        b.part = HEAD_PART;
        rock(
            b,
            hc + Vec3::new(h * 0.2, h * 0.32, h * 0.3),
            0.14 * u,
            3,
            DARK_ROCK,
            bone("head"),
        );
        b.part = BODY_PART;
        // Crystals.
        b.glowing = true;
        for (k, (x, lean)) in [(0.5f32, 0.4f32), (0.25, 0.1), (-0.35, -0.3), (-0.6, -0.5)]
            .into_iter()
            .enumerate()
        {
            let base = Vec3::new(x * chest[0], j.shoulder.y - 0.1 * u, -chest[1] * 0.9);
            let tip = base + Vec3::new(lean * 0.4, 0.9 - 0.12 * k as f32, -0.5) * u;
            cone(b, base, tip, 0.12 * u, 0.0, GLOW_GREEN, s3);
        }
        b.glowing = false;
    }

    /// Moss over the scalp, reeds stuck through the belt, mud dripping from the gut, and little
    /// marsh lights hanging round it.
    fn bog_touch(&self, b: &mut Build) {
        let (j, u, hc, h) = (self.t.j, self.t.u, self.t.hc, self.t.h);
        b.part = HEAD_PART;
        b.egg(
            hc + UP * (h * 0.38),
            Vec3::new(h * 0.42, h * 0.16, h * 0.42),
            X,
            UP,
            0.0,
            WEED,
            bone("head"),
            10,
        );
        for k in 0..5 {
            let a = TAU * k as f32 / 5.0;
            let p = hc + Vec3::new(a.cos() * h * 0.38, h * 0.3, a.sin() * h * 0.38);
            cone(
                b,
                p,
                p - UP * (h * 0.3),
                h * 0.06,
                h * 0.01,
                shade(WEED, 0.8),
                bone("head"),
            );
        }
        b.part = BODY_PART;
        let hips = self.t.shape.torso[0];
        for k in 0..6 {
            let a = PI * (0.15 + 0.7 * k as f32 / 5.0);
            let base = Vec3::new(a.cos() * hips[0] * 1.1, j.pelvis.y, -a.sin() * hips[1] * 1.1);
            let tip = base + Vec3::new(a.cos() * 0.2, 1.1 + 0.15 * (k % 3) as f32, -0.25) * u;
            chain(b, &[base, tip], 0.025 * u, 0.012 * u, BOG, bone("pelvis"));
            b.egg(
                tip,
                Vec3::new(0.04, 0.14, 0.04) * u,
                X,
                UP,
                0.0,
                MUD,
                bone("pelvis"),
                5,
            );
        }
        if self.gut {
            for k in 0..5 {
                let p = self.on_gut((k as f32 - 2.0) * 0.35, -0.55, 0.0);
                cone(
                    b,
                    p,
                    p - UP * ((0.25 + 0.1 * (k % 2) as f32) * u),
                    0.06 * u,
                    0.0,
                    MUD,
                    bone("spine_01"),
                );
            }
        }
        b.glowing = true;
        for k in 0..4 {
            let a = TAU * k as f32 / 4.0 + 0.6;
            let p = Vec3::new(a.cos() * 1.4, 0.0, a.sin() * 1.2) * u
                + UP * (j.spine_02.y + (0.3 * (k % 2) as f32) * u);
            b.ball(p, Vec3::splat(0.07 * u), 0.0, GLOW_GREEN, bone("spine_02"), 6);
        }
        b.glowing = false;
    }

    /// Ribs painted in bone-white over the front, the skin gone grey and blue in patches as a
    /// corpse's, and pale ghost-flames burning on the shoulders.
    fn grave_touch(&self, b: &mut Build) {
        let (j, u, chest) = (self.t.j, self.t.u, self.t.chest);
        for k in 0..4 {
            let hgt = 0.6 - 0.25 * k as f32;
            for s in [1.0f32, -1.0] {
                let pts: Vec<Vec3> = (0..4)
                    .map(|i| {
                        let a = s * (0.12 + 0.2 * i as f32);
                        if self.gut {
                            self.on_gut(a, hgt, 0.08)
                        } else {
                            Vec3::new(a * chest[0] * 1.5, j.spine_02.y + hgt * u, chest[1] * 1.05)
                        }
                    })
                    .collect();
                chain(b, &pts, 0.035 * u, 0.025 * u, BONE, bone("spine_02"));
            }
        }
        let grey = [0.55, 0.58, 0.6];
        for side in ["l", "r"] {
            let s = if side == "l" { 1.0 } else { -1.0 };
            let m = Vec3::new(s, 1.0, 1.0);
            let (sh, el) = (j.shoulder * m, j.elbow * m);
            let r = self.t.shape.limbs[0];
            b.egg(
                sh + (el - sh) * 0.55 + Vec3::new(s * r * 0.55, 0.0, r * 0.65),
                Vec3::new(0.22, 0.3, 0.14) * u,
                X,
                (el - sh).normalize(),
                0.0,
                grey,
                bone(&format!("upperarm_{side}")),
                6,
            );
        }
        b.glowing = true;
        for s in [1.0f32, -1.0] {
            let at = Vec3::new(s * chest[0] * 0.95, j.shoulder.y + 0.15 * u, 0.0);
            cone(b, at, at + UP * (0.5 * u), 0.1 * u, 0.0, WISP, bone("spine_03"));
            cone(
                b,
                at + X * (s * 0.12 * u),
                at + UP * (0.32 * u) + X * (s * 0.15 * u),
                0.06 * u,
                0.0,
                shade(WISP, 0.8),
                bone("spine_03"),
            );
        }
        b.glowing = false;
    }
}
