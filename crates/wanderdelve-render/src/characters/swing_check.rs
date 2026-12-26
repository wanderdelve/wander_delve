//! Judges a weapon swing against the rules that keep it from looking wrong (`plans/melee-attacks.md`
//! in the cluster):
//!
//! - no joint bends drastically in a short time;
//! - the weapon swings in an arc, turning about no point of itself but its center of balance;
//! - the hips and shoulders turn the way the weapon moves.
//!
//! It plays the clip on a rig and measures each frame: how fast each bone turns on its parent, where
//! the weapon in the right hand is, and where it's turning about.

use glam::{DMat4, DQuat, DVec3};

use super::clips::{Clip, Rig};

/// How often a swing is measured, frames a second.
const FPS: f64 = 120.0;

/// How fast a joint may turn on its parent, radians a second. The baked library's swings, made by
/// an animator, turn a shoulder at up to about 34.
pub const MOST_TURN: f64 = 40.0;

/// How fast a wrist may bend on its forearm: wrists stay mostly set through a swing, the arm doing
/// the work. The baked library's bend at up to about 20, at the strike. Its twist about the
/// forearm, which the forearm does in life, counts as any other joint's turn.
pub const MOST_WRIST_TURN: f64 = 22.0;

/// How far along the weapon from the right hand's grip its center of balance is, for a 6 ft body:
/// somewhat above the guard.
pub const BALANCE_FT: f64 = 0.45;

/// How far the point the weapon turns about may be from its center of balance, ft for a 6 ft body.
const PIVOT_SLACK_FT: f64 = 0.35;

/// How fast the weapon's center of balance has to go round the body before the trunk's turn is
/// held to its way, radians a second.
const SWEEPING: f64 = 6.0;

/// How far out from over the hips the weapon's balance has to be before its way round counts, ft
/// for a 6 ft body.
const OUT_FT: f64 = 1.0;

/// How fast the trunk may turn against the weapon going round, radians a second: the baked
/// library's do, a little, at up to about 1.
const AGAINST_SLACK: f64 = 1.2;

/// How fast the weapon's tip has to be going, ft a second for a 6 ft body, before where it's
/// turning about counts: in a slow windup the wrists may set it.
const SWINGING_FT: f64 = 16.0;

/// What breaks the rules in a swing, each with when.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// Joints turning too fast: the bone, when, and how fast.
    pub fast: Vec<(String, f64, f64)>,
    /// When the weapon turned about a point of itself away from its balance, and how far along
    /// it from the grip that point was, ft for a 6 ft body.
    pub pivots: Vec<(f64, f64)>,
    /// When the hips or shoulders turned against the weapon's way round, which, and how fast.
    pub against: Vec<(String, f64, f64)>,
}

impl Report {
    pub fn is_clean(&self) -> bool {
        self.fast.is_empty() && self.pivots.is_empty() && self.against.is_empty()
    }
}

/// The weapon in the right hand: the grip's place on the hand bone and the way along it from
/// there, both in the hand's own frame, for a 6 ft body, and how long it is.
#[derive(Debug, Clone, Copy)]
pub struct Weapon {
    pub grip: [f64; 3],
    pub toward: [f64; 3],
    pub length: f64,
}

/// One measured frame: each bone's turn in the world and place.
struct Frame {
    turns: Vec<DQuat>,
    places: Vec<DVec3>,
}

fn frames(rig: &Rig, clip: &Clip) -> (Vec<f64>, Vec<Frame>) {
    // Short of the end, which a looping clip plays as its start.
    let n = ((clip.duration * FPS).ceil() as usize).max(2);
    let times: Vec<f64> = (0..n).map(|k| k as f64 / FPS).collect();
    let frames = times
        .iter()
        .map(|&t| {
            let skin = rig.pose(Some(clip), t);
            let (mut turns, mut places) = (Vec::new(), Vec::new());
            for (m, b) in skin.iter().zip(&rig.bones) {
                let m = DMat4::from_cols_array(&m.map(f64::from));
                let (_, turn, _) = m.to_scale_rotation_translation();
                turns.push(turn);
                places.push(m.transform_point3(DVec3::from(b.at)));
            }
            Frame { turns, places }
        })
        .collect();
    (times, frames)
}

/// How far `a` is turned from `b`, radians.
fn apart(a: DQuat, b: DQuat) -> f64 {
    let d = (a * b.inverse()).normalize();
    2.0 * d.w.abs().min(1.0).acos()
}

/// How far `a` is turned from `b`, radians, apart from twist about `axis`: how far it bends, and
/// how far it twists.
fn bent(a: DQuat, b: DQuat, axis: DVec3) -> (f64, f64) {
    let d = (a * b.inverse()).normalize();
    let along = axis * DVec3::new(d.x, d.y, d.z).dot(axis);
    let twist = DQuat::from_xyzw(along.x, along.y, along.z, d.w);
    let twist = if twist.length_squared() < 1e-12 {
        DQuat::IDENTITY
    } else {
        twist.normalize()
    };
    let swing = (d * twist.inverse()).normalize();
    let angle = |q: DQuat| 2.0 * q.w.abs().min(1.0).acos();
    (angle(swing), angle(twist))
}

/// The yaw of `v` about the up axis, radians.
fn yaw(v: DVec3) -> f64 {
    v.x.atan2(v.z)
}

/// The change from yaw `a` to yaw `b`, the short way round.
fn turned(a: f64, b: f64) -> f64 {
    let d = b - a;
    (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

/// Judges clip `clip` played on `rig`, the right hand holding `weapon`.
pub fn check(rig: &Rig, clip: &Clip, weapon: &Weapon) -> Report {
    let (times, frames) = frames(rig, clip);
    let s = rig.scale;
    let index = |name: &str| rig.bones.iter().position(|b| b.name == name);
    let parents: Vec<Option<usize>> = rig
        .bones
        .iter()
        .map(|b| b.parent.as_deref().and_then(index))
        .collect();
    let mut report = Report::default();
    let dt = 1.0 / FPS;
    let local = |f: &Frame, i: usize| match parents[i] {
        Some(p) => f.turns[p].inverse() * f.turns[i],
        None => f.turns[i],
    };
    // Joints turning too fast, each counted once at its fastest.
    let fastest = |turns: &mut dyn Iterator<Item = (f64, f64)>| {
        turns.fold((0.0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
    };
    for (i, bone) in rig.bones.iter().enumerate() {
        let wrist = bone.name.starts_with("hand_").then(|| parents[i]).flatten();
        let turned = frames
            .windows(2)
            .enumerate()
            .map(|(k, w)| (times[k], local(&w[1], i), local(&w[0], i)));
        let (most, name, (when, speed)) = match wrist {
            Some(p) => {
                // The forearm's axis, about which the hand twists.
                let axis = (DVec3::from(bone.at) - DVec3::from(rig.bones[p].at)).normalize();
                let bends: Vec<(f64, (f64, f64))> = turned.map(|(t, a, b)| (t, bent(a, b, axis))).collect();
                let twist = fastest(&mut bends.iter().map(|(t, (_, tw))| (*t, tw / dt)));
                if twist.1 > MOST_TURN {
                    report
                        .fast
                        .push((format!("{} twist", bone.name), twist.0, twist.1));
                }
                (
                    MOST_WRIST_TURN,
                    bone.name.clone(),
                    fastest(&mut bends.iter().map(|(t, (b, _))| (*t, b / dt))),
                )
            }
            None => (
                MOST_TURN,
                bone.name.clone(),
                fastest(&mut turned.map(|(t, a, b)| (t, apart(a, b) / dt))),
            ),
        };
        if speed > most {
            report.fast.push((name, when, speed));
        }
    }
    let (Some(hand), Some(pelvis), Some(chest)) = (index("hand_r"), index("pelvis"), index("spine_03"))
    else {
        return report;
    };
    // The weapon's grip and its way along, in the world.
    let held = |f: &Frame| {
        let turn = f.turns[hand];
        let grip = f.places[hand] + turn * DVec3::from(weapon.grip) * s;
        (grip, (turn * DVec3::from(weapon.toward)).normalize())
    };
    let mut pivoted = None;
    for (k, w) in frames.windows(2).enumerate() {
        let ((g0, a0), (g1, a1)) = (held(&w[0]), held(&w[1]));
        // The point along the weapon that moves least, between the pommel's end of the grip and
        // the tip, is the one it's turning about.
        let point = |g: DVec3, a: DVec3, along: f64| g + a * along * s;
        let speed = |along: f64| (point(g1, a1, along) - point(g0, a0, along)).length() / dt;
        let tip_speed = speed(weapon.length);
        if tip_speed < SWINGING_FT * s {
            continue;
        }
        let steps = 40;
        let (along, least) = (0..=steps)
            .map(|j| {
                let along = -0.3 + (weapon.length + 0.3) * j as f64 / steps as f64;
                (along, speed(along))
            })
            .fold((0.0, f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a });
        // Turning about a point inside it: that point has to be its balance. A slowest point at
        // either end of the range means it's turning about something off the weapon, as an arc does.
        let inside = along > -0.3 + 1e-9 && along < weapon.length - 1e-9 && least < 0.25 * tip_speed;
        // The baked library's strikes turn about points up to halfway along the blade.
        let balanced = along >= BALANCE_FT - PIVOT_SLACK_FT && along <= weapon.length / 2.0;
        if inside && !balanced {
            if pivoted.is_none() {
                report.pivots.push((times[k], along));
            }
            pivoted = Some(());
        } else {
            pivoted = None;
        }
    }
    // The trunk turning against the weapon going round it.
    for (k, w) in frames.windows(2).enumerate() {
        let center = |f: &Frame| f.places[pelvis];
        let balance = |f: &Frame| {
            let (g, a) = held(f);
            g + a * BALANCE_FT * s - center(f)
        };
        // Near over the hips, which way round the weapon is means little.
        let (b0, b1) = (balance(&w[0]), balance(&w[1]));
        if b0.x.hypot(b0.z).min(b1.x.hypot(b1.z)) < OUT_FT * s {
            continue;
        }
        let round = turned(yaw(b0), yaw(b1)) / dt;
        if round.abs() < SWEEPING {
            continue;
        }
        for (name, i) in [("pelvis", pelvis), ("spine_03", chest)] {
            let facing = |f: &Frame| yaw(f.turns[i] * DVec3::Z);
            let trunk = turned(facing(&w[0]), facing(&w[1])) / dt;
            if trunk * round.signum() < -AGAINST_SLACK && !report.against.iter().any(|(n, _, _)| n == name) {
                report.against.push((name.to_string(), times[k], trunk));
            }
        }
    }
    report
}
