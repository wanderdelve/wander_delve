//! Hand-posed clips, a port of the old client's `character/posed.js`, for what the baked clips
//! lack: sitting on the ground, two-handed weapons, bows, and running, strafing, backing up and
//! turning at the game's pace. Each is a list of keyframes, eased from one to the next, or a gait
//! that gives the pose at any time through its cycle. A pose gives:
//! - pelvis: how far the pelvis moves from rest, in feet for a 6ft body.
//! - bones: each bone's turn from rest, as XYZ Euler angles relative to its parent. Every bone
//!   points along its rest direction unturned, so a turn about x swings it: negative forward (+z),
//!   positive back. A turn about y turns it toward its left (+x); about z swings a left limb out,
//!   a right one in. Bones left out stay at rest.
//! - reach: places for the hands, which the arms bend to reach, overriding their bones' turns.
//! - feet: where the ankles go, the legs bending to reach them and the feet kept flat.
//! - feet yaw: how far each foot (and its knee) is turned about the vertical, toward the left.
//! - knees: the way each knee points, by its foot, overriding the turn its yaw gives it.
//!
//! Places are in feet for a 6ft body, from the ground beneath the character's middle, facing +z.
//! The math follows three.js's, step for step, so the poses match the old client's.

use std::collections::HashMap;
use std::f64::consts::PI;

use super::body::Bone;
use super::clips::Decoded;
use super::look::held;
use super::math::{V3, add, dot, mul, sub};
use super::quat::{
    IDENTITY, Quat, add_scaled, axis_angle, euler_xyz, frame, invert, length, qmul, rotate, slerp, unit,
    unit_vectors,
};

/// Straight up.
const UP: V3 = [0.0, 1.0, 0.0];

/// Where a held item's grip sits on its hand bone, in feet for a 6ft body (weapons.js's IN_HAND,
/// the same for every item a posed clip holds).
const IN_HAND: V3 = [0.0, -0.3, 0.02];

/// The names of every hand-posed clip.
pub const POSED: [&str; 38] = [
    "Run_Fwd_Loop",
    "Run_Left_Loop",
    "Run_Right_Loop",
    "Run_Back_Loop",
    "Run_Fwd_Carry_Loop",
    "Run_Left_Carry_Loop",
    "Run_Right_Carry_Loop",
    "Run_Back_Carry_Loop",
    "Run_Fwd_Armed_Loop",
    "Run_Left_Armed_Loop",
    "Run_Right_Armed_Loop",
    "Run_Back_Armed_Loop",
    "Walk_Left_Loop",
    "Walk_Right_Loop",
    "Walk_Back_Loop",
    "Turn_Left_Loop",
    "Turn_Right_Loop",
    "Sit_Ground_Enter",
    "Kneel_Yield",
    "Sit_Ground_Idle_Loop",
    "Sit_Ground_Exit",
    "TwoHand_Idle_Loop",
    "TwoHand_Chop",
    "TwoHand_Sweep",
    "Bow_Shoot",
    "Firearm_Shoot",
    "TwoHand_Windup_Loop",
    "TwoHand_Sweep_Release",
    "Draw_Back",
    "Draw_Hip",
    "Pray",
    "Battle_Cry",
    "Bow_Aim_Loop",
    "Use_Object_Loop",
    "Sneak_Fwd_Loop",
    "Sneak_Left_Loop",
    "Sneak_Right_Loop",
    "Sneak_Back_Loop",
];

/// The walker's turning speed, in radians a second, at which the turning gaits step round.
pub const TURN_RATE: f64 = 2.6;

/// A place for a hand. With `item`, the grip of that held item goes at `grip`, the item pointing
/// along `dir` with its front toward `front`. With `along`, the hand grips the other hand's item
/// `back` feet further down, turned `roll` radians round it from the way the other hand faces.
/// With `wrist`, the wrist goes there, the hand straight on the forearm. `elbow` is the way the
/// elbow points.
#[derive(Debug, Clone, Copy, Default)]
struct Reach {
    item: Option<&'static str>,
    grip: Option<V3>,
    dir: Option<V3>,
    front: Option<V3>,
    along: Option<&'static str>,
    back: Option<f64>,
    roll: Option<f64>,
    wrist: Option<V3>,
    elbow: Option<V3>,
}

/// A pose as a clip keys it, each part left out where it says nothing. `through` marks a
/// keyframe the body moves through without stopping.
#[derive(Debug, Clone, Default)]
struct Pose {
    pelvis: Option<V3>,
    bones: Vec<(&'static str, V3)>,
    reach: Vec<(&'static str, Reach)>,
    feet: Vec<(&'static str, V3)>,
    feet_yaw: Vec<(&'static str, f64)>,
    knees: Vec<(&'static str, V3)>,
    through: bool,
}

/// A pose blended from two, its bones' turns as quaternions.
#[derive(Debug, Clone)]
struct Blended {
    pelvis: V3,
    bones: Vec<(&'static str, Quat)>,
    reach: Vec<(&'static str, Reach)>,
    feet: Vec<(&'static str, V3)>,
    feet_yaw: Vec<(&'static str, f64)>,
    knees: Vec<(&'static str, V3)>,
}

/// The value for `key` in a list of named values.
fn get<T: Copy>(list: &[(&'static str, T)], key: &str) -> Option<T> {
    list.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// The names in either list, the first's first.
fn names<A, B>(a: &[(&'static str, A)], b: &[(&'static str, B)]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for name in a.iter().map(|(k, _)| *k).chain(b.iter().map(|(k, _)| *k)) {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// `v` clamped between `min` and `max`, as MathUtils.clamp does it.
fn clamp(v: f64, min: f64, max: f64) -> f64 {
    min.max(max.min(v))
}

/// The way a knee points unless a pose says: ahead and a little out, turned with its foot.
fn knee_of(foot: &str, yaw: Option<f64>) -> V3 {
    let out = if foot == "foot_l" { 0.15 } else { -0.15 };
    rotate([out, 0.0, 1.0], axis_angle(UP, yaw.unwrap_or(0.0)))
}

/// The pose `u` (0-1) of the way from one to another: turns slerped, places and directions
/// lerped.
fn blend(from: &Pose, to: &Pose, u: f64) -> Blended {
    let lerp = |a: V3, b: V3| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * u);
    let lerp1 = |a: f64, b: f64| a + (b - a) * u;
    let bones = names(&from.bones, &to.bones)
        .into_iter()
        .map(|bone| {
            let turn = |pose: &Pose| euler_xyz(get(&pose.bones, bone).unwrap_or([0.0; 3]));
            (bone, slerp(turn(from), turn(to), u))
        })
        .collect();
    let reach = to
        .reach
        .iter()
        .map(|&(hand, b)| {
            let a = get(&from.reach, hand).unwrap_or(b);
            let v = |a: Option<V3>, b: Option<V3>| b.map(|b| lerp(a.unwrap_or(b), b));
            let n = |a: Option<f64>, b: Option<f64>| b.map(|b| lerp1(a.unwrap_or(b), b));
            let place = Reach {
                item: b.item,
                grip: v(a.grip, b.grip),
                dir: v(a.dir, b.dir),
                front: v(a.front, b.front),
                along: b.along,
                back: n(a.back, b.back),
                roll: n(a.roll, b.roll),
                wrist: v(a.wrist, b.wrist),
                elbow: v(a.elbow, b.elbow),
            };
            (hand, place)
        })
        .collect();
    let feet = to
        .feet
        .iter()
        .map(|&(foot, b)| (foot, lerp(get(&from.feet, foot).unwrap_or(b), b)))
        .collect();
    let knees = names(&from.knees, &to.knees)
        .into_iter()
        .map(|foot| {
            let knee = |pose: &Pose| {
                get(&pose.knees, foot).unwrap_or_else(|| knee_of(foot, get(&pose.feet_yaw, foot)))
            };
            (foot, lerp(knee(from), knee(to)))
        })
        .collect();
    let feet_yaw = names(&from.feet_yaw, &to.feet_yaw)
        .into_iter()
        .map(|foot| {
            let yaw = |pose: &Pose| get(&pose.feet_yaw, foot).unwrap_or(0.0);
            (foot, lerp1(yaw(from), yaw(to)))
        })
        .collect();
    Blended {
        pelvis: lerp(from.pelvis.unwrap_or([0.0; 3]), to.pelvis.unwrap_or([0.0; 3])),
        bones,
        reach,
        feet,
        feet_yaw,
        knees,
    }
}

/// A keyframed clip's pose at a time, eased from the keyframe before it to the one after, or
/// across a run of keyframes the body moves through without stopping.
fn keyed(keys: &[(f64, Pose)], time: f64) -> Blended {
    let mut k = 0;
    while k < keys.len() - 2 && keys[k + 1].0 <= time {
        k += 1;
    }
    let (mut start, mut end) = (k, k + 1);
    while start > 0 && keys[start].1.through {
        start -= 1;
    }
    while end < keys.len() - 1 && keys[end].1.through {
        end += 1;
    }
    let (t0, t1) = (keys[start].0, keys[end].0);
    let u = clamp((time - t0) / (t1 - t0), 0.0, 1.0);
    let eased = t0 + u * u * (3.0 - 2.0 * u) * (t1 - t0);
    let mut i = start;
    while i < end - 1 && keys[i + 1].0 <= eased {
        i += 1;
    }
    let ((from0, from), (to0, to)) = (&keys[i], &keys[i + 1]);
    blend(from, to, clamp((eased - from0) / (to0 - from0), 0.0, 1.0))
}

/// A gait: the feet stepping by turns, each planted for `planted` of every `cycle` seconds and
/// swung forward the rest, carrying the body along `heading` (radians from straight ahead, toward
/// the left) at `speed`. While planted a foot slides back at that speed, so played at it the feet
/// hold the ground. With a foot planted less than half the time there's a moment in the air
/// between steps, as long as the stride's speed and planting allow, and the body rises through it
/// by as much as a jump that long would. The arms swing against the legs, the hips and shoulders
/// turn with them (by `twist`), and the body leans into the going. Sizes are feet for a 6ft body.
///
/// A gait can turn the body too, at `turn` radians a second toward the left. Then each planted
/// foot turns back against the body as the body turns over it, holding its spot on the ground,
/// and each lifted foot swings round ahead to catch up.
#[derive(Debug, Clone, Copy)]
struct Gait {
    speed: f64,
    cycle: f64,
    planted: f64,
    lift: f64,
    heading: f64,
    bob: f64,
    low: f64,
    lean: f64,
    swing: f64,
    elbow: f64,
    width: f64,
    twist: f64,
    turn: f64,
    /// Whether the hands carry a two-handed weapon across the body, steady, instead of swinging.
    carry: bool,
    /// Whether the right hand holds a one-handed weapon, its arm swinging less and less bent so
    /// the blade stays low and ahead.
    armed: bool,
}

/// Where a run carries a two-handed weapon: the right hand by the right hip, low and ahead, the
/// weapon angled up across the body past the left shoulder, as people carry long things running.
const CARRIED: (V3, V3, V3) = ([-0.3, 3.3, 1.05], [0.6, 0.78, 0.1], [0.0, 0.0, 1.0]);

impl Gait {
    /// The gait's pose `t` seconds in.
    fn at(&self, t: f64) -> Pose {
        let reach = self.speed * self.planted * self.cycle;
        let sweep = self.turn * self.planted * self.cycle;
        let way = [self.heading.sin(), self.heading.cos()];
        let airborne = ((0.5 - self.planted) * self.cycle).max(0.0);
        let rise = 32.0 * airborne * airborne / 8.0;
        let p = (t / self.cycle) % 1.0;
        let mut feet = Vec::new();
        let mut feet_yaw = Vec::new();
        for (foot, side, offset) in [("foot_l", 1.0, 0.0), ("foot_r", -1.0, 0.5)] {
            let q = (p + offset) % 1.0;
            // How far through its stride the foot is, from -0.5 to 0.5: back while planted, then
            // forward while it swings.
            let (stride, up) = if q < self.planted {
                (0.5 - q / self.planted, 0.0)
            } else {
                let u = (q - self.planted) / (1.0 - self.planted);
                (u * u * (3.0 - 2.0 * u) - 0.5, self.lift * (PI * u).sin())
            };
            let x = side * self.width + way[0] * reach * stride;
            let z = way[1] * reach * stride;
            let yaw = sweep * stride;
            feet.push((
                foot,
                [
                    x * yaw.cos() + z * yaw.sin(),
                    0.32 + up,
                    z * yaw.cos() - x * yaw.sin(),
                ],
            ));
            if sweep != 0.0 {
                feet_yaw.push((foot, yaw));
            }
        }
        // Through each step: down onto the planted foot, then up through the air or over the
        // stance.
        let h = (p % 0.5) / 0.5;
        let planted = self.planted;
        let dy = if planted >= 0.5 {
            -self.bob * (2.0 * PI * h).cos()
        } else if h < 2.0 * planted {
            -self.bob * ((PI * h) / (2.0 * planted)).sin()
        } else {
            rise * ((PI * (h - 2.0 * planted)) / (1.0 - 2.0 * planted)).sin()
        };
        let turn = (2.0 * PI * p).cos();
        let forward = self.heading.cos();
        let (lean, twist, swing) = (self.lean, self.twist, self.swing);
        let mut bones = vec![
            ("pelvis", [0.4 * lean * forward, -0.15 * twist * turn, 0.0]),
            (
                "spine_01",
                [0.35 * lean * forward, 0.0, -lean * self.heading.sin() * 0.5],
            ),
            ("spine_02", [0.25 * lean * forward, 0.25 * twist * turn, 0.0]),
            ("neck_01", [-0.5 * lean * forward, 0.0, 0.0]),
        ];
        let reach = if self.carry {
            // The shoulders hold still over the hips, so the weapon doesn't rock.
            bones[2].1[1] = 0.1 * twist * turn;
            let (grip, dir, front) = CARRIED;
            two_handed(Vec::new(), grip, dir, front, ARMS_DOWN, 0.0).reach
        } else {
            let (right, elbow) = if self.armed {
                (0.35 * swing, 0.6 * self.elbow)
            } else {
                (swing, self.elbow)
            };
            bones.extend([
                ("upperarm_l", [swing * turn, 0.0, 0.12]),
                ("upperarm_r", [-right * turn, 0.0, -0.12]),
                ("lowerarm_l", [self.elbow, 0.0, 0.0]),
                ("lowerarm_r", [elbow, 0.0, 0.0]),
            ]);
            Vec::new()
        };
        Pose {
            pelvis: Some([0.0, self.low + dy, 0.0]),
            feet,
            feet_yaw,
            // The lean tips the hips and bends the spine above them, and the head tips back up to
            // look ahead. The legs still reach their feet.
            bones,
            reach,
            ..Pose::default()
        }
    }
}

/// Running ahead.
const RUN: Gait = Gait {
    speed: 21.0,
    cycle: 0.66,
    planted: 0.22,
    lift: 0.75,
    heading: 0.0,
    bob: 0.12,
    low: -0.2,
    lean: 0.4,
    swing: 0.7,
    elbow: -1.4,
    width: 0.22,
    twist: 1.0,
    turn: 0.0,
    carry: false,
    armed: false,
};

/// Walking ahead.
const WALK: Gait = Gait {
    speed: 7.5,
    cycle: 1.1,
    planted: 0.6,
    lift: 0.25,
    heading: 0.0,
    bob: 0.06,
    low: -0.03,
    lean: 0.03,
    swing: 0.3,
    elbow: -0.35,
    width: 0.25,
    twist: 1.0,
    turn: 0.0,
    carry: false,
    armed: false,
};

/// Sneaking ahead in stealth, at a stealthed run's pace: crouched low and leaning in, short
/// soft steps, the arms held bent and barely swinging.
const SNEAK: Gait = Gait {
    speed: 12.6,
    cycle: 0.75,
    planted: 0.45,
    lift: 0.3,
    heading: 0.0,
    bob: 0.04,
    low: -0.8,
    lean: 1.0,
    swing: 0.2,
    elbow: -1.2,
    width: 0.3,
    twist: 0.5,
    turn: 0.0,
    carry: false,
    armed: false,
};

/// Stepping round on the spot, without the hips and shoulders swinging.
const TURN: Gait = Gait {
    speed: 0.0,
    cycle: 0.7,
    planted: 0.5,
    lift: 0.28,
    heading: 0.0,
    bob: 0.03,
    low: 0.0,
    lean: 0.0,
    swing: 0.08,
    elbow: -0.3,
    width: 0.3,
    twist: 0.0,
    turn: 0.0,
    carry: false,
    armed: false,
};

/// Strafing runs half turned toward the side, the feet a little further apart so they pass.
const STRAFE: f64 = PI / 4.0;

/// The gait clip `name` steps, or None for one that isn't a gait.
fn gait(name: &str) -> Option<Gait> {
    if let Some(base) = name.strip_suffix("_Carry_Loop") {
        let carried = gait(&format!("{base}_Loop")).filter(|_| base.starts_with("Run_"))?;
        return Some(Gait {
            carry: true,
            ..carried
        });
    }
    if let Some(base) = name.strip_suffix("_Armed_Loop") {
        let armed = gait(&format!("{base}_Loop")).filter(|_| base.starts_with("Run_"))?;
        return Some(Gait { armed: true, ..armed });
    }
    Some(match name {
        "Run_Fwd_Loop" => RUN,
        "Run_Left_Loop" => Gait {
            heading: STRAFE,
            width: 0.3,
            ..RUN
        },
        "Run_Right_Loop" => Gait {
            heading: -STRAFE,
            width: 0.3,
            ..RUN
        },
        "Run_Back_Loop" => Gait {
            speed: 13.5,
            cycle: 0.6,
            planted: 0.32,
            lift: 0.5,
            lean: -0.06,
            swing: 0.45,
            heading: PI,
            ..RUN
        },
        "Walk_Left_Loop" => Gait {
            heading: STRAFE,
            width: 0.3,
            ..WALK
        },
        "Walk_Right_Loop" => Gait {
            heading: -STRAFE,
            width: 0.3,
            ..WALK
        },
        "Walk_Back_Loop" => Gait {
            heading: PI,
            lean: -0.03,
            ..WALK
        },
        "Turn_Left_Loop" => Gait {
            turn: TURN_RATE,
            ..TURN
        },
        "Sneak_Fwd_Loop" => SNEAK,
        "Sneak_Left_Loop" => Gait {
            heading: STRAFE,
            width: 0.35,
            ..SNEAK
        },
        "Sneak_Right_Loop" => Gait {
            heading: -STRAFE,
            width: 0.35,
            ..SNEAK
        },
        "Sneak_Back_Loop" => Gait {
            heading: PI,
            lean: 0.2,
            ..SNEAK
        },
        "Turn_Right_Loop" => Gait {
            turn: -TURN_RATE,
            ..TURN
        },
        _ => return None,
    })
}

/// Left and right feet at these places.
fn feet(l: V3, r: V3) -> Vec<(&'static str, V3)> {
    vec![("foot_l", l), ("foot_r", r)]
}

/// Standing straight, feet a little apart.
fn standing() -> Pose {
    Pose {
        pelvis: Some([0.0; 3]),
        feet: feet([0.35, 0.32, 0.0], [-0.35, 0.32, 0.0]),
        ..Pose::default()
    }
}

/// Sitting cross-legged on the ground: knees out to the sides, each foot tucked under the other
/// knee, hands resting on the knees.
fn sitting() -> Pose {
    Pose {
        pelvis: Some([0.0, -2.72, -0.1]),
        feet: feet([-0.32, 0.18, 0.5], [0.32, 0.24, 0.72]),
        feet_yaw: vec![("foot_l", -1.3), ("foot_r", 1.3)],
        knees: vec![("foot_l", [1.0, 0.35, 0.5]), ("foot_r", [-1.0, 0.35, 0.5])],
        bones: vec![
            ("spine_01", [0.08, 0.0, 0.0]),
            ("spine_02", [0.06, 0.0, 0.0]),
            ("head", [0.06, 0.0, 0.0]),
            ("upperarm_l", [-0.25, 0.0, 0.2]),
            ("upperarm_r", [-0.25, 0.0, -0.2]),
            ("lowerarm_l", [-1.0, 0.0, 0.0]),
            ("lowerarm_r", [-1.0, 0.0, 0.0]),
        ],
        ..Pose::default()
    }
}

/// Breathing in while sitting: the chest lifts a little.
fn breath() -> Pose {
    let mut pose = sitting();
    for (bone, turn) in &mut pose.bones {
        match *bone {
            "spine_02" => *turn = [0.08, 0.0, 0.0],
            "head" => *turn = [0.06, 0.08, 0.0],
            _ => {}
        }
    }
    pose
}

/// Halfway down: crouched, leaning forward over the knees.
fn crouched() -> Pose {
    Pose {
        pelvis: Some([0.0, -1.45, -0.2]),
        feet: feet([0.4, 0.32, 0.1], [-0.4, 0.32, 0.1]),
        knees: vec![("foot_l", [0.6, 0.0, 1.0]), ("foot_r", [-0.6, 0.0, 1.0])],
        bones: vec![
            ("spine_01", [0.25, 0.0, 0.0]),
            ("spine_02", [0.15, 0.0, 0.0]),
            ("upperarm_l", [-0.5, 0.0, 0.1]),
            ("upperarm_r", [-0.5, 0.0, -0.1]),
            ("lowerarm_l", [-0.5, 0.0, 0.0]),
            ("lowerarm_r", [-0.5, 0.0, 0.0]),
        ],
        ..Pose::default()
    }
}

/// A wrist at `wrist`, the elbow pointing along `elbow`.
fn wrist(wrist: V3, elbow: V3) -> Reach {
    Reach {
        wrist: Some(wrist),
        elbow: Some(elbow),
        ..Reach::default()
    }
}

/// Kneeling beaten, as a foe that's yielded: down on the right knee, the left foot planted
/// ahead, the head bowed and both hands resting on the left knee.
fn kneeling() -> Pose {
    Pose {
        pelvis: Some([0.0, -1.45, -0.15]),
        feet: feet([0.35, 0.32, 1.05], [-0.35, 0.32, -1.25]),
        knees: vec![("foot_l", [0.0, 0.3, 1.0]), ("foot_r", [0.0, -1.0, 0.3])],
        bones: vec![
            ("spine_01", [0.2, 0.0, 0.0]),
            ("spine_02", [0.15, 0.0, 0.0]),
            ("neck_01", [0.35, 0.0, 0.0]),
            ("head", [0.6, 0.0, 0.0]),
        ],
        reach: vec![
            ("hand_l", wrist([0.4, 1.75, 1.0], [0.5, -0.5, -0.7])),
            ("hand_r", wrist([0.1, 1.7, 1.05], [-0.5, -0.5, -0.7])),
        ],
        ..Pose::default()
    }
}

/// A fighting stance with the left foot forward, for a two-handed weapon, `drop` feet lower.
fn stance(drop: f64) -> Pose {
    Pose {
        pelvis: Some([0.0, -0.2 - drop, 0.02]),
        feet: feet([0.6, 0.32, 0.55], [-0.6, 0.32, -0.45]),
        ..Pose::default()
    }
}

/// The ways the elbows point with the arms down, right then left.
const ARMS_DOWN: (V3, V3) = ([-0.6, -0.7, -0.2], [0.6, -0.7, -0.2]);

/// A two-handed weapon in a fighting stance: the right hand by the guard at `grip`, the blade
/// along `dir` with its front toward `front`, the left hand below it; the elbows, right then
/// left, pointing along `elbows`. The stance drops by `drop`.
fn two_handed(
    bones: Vec<(&'static str, V3)>,
    grip: V3,
    dir: V3,
    front: V3,
    elbows: (V3, V3),
    drop: f64,
) -> Pose {
    Pose {
        bones,
        reach: vec![
            (
                "hand_r",
                Reach {
                    item: Some("greatsword"),
                    grip: Some(grip),
                    dir: Some(dir),
                    front: Some(front),
                    elbow: Some(elbows.0),
                    ..Reach::default()
                },
            ),
            (
                "hand_l",
                Reach {
                    along: Some("hand_r"),
                    back: Some(0.5),
                    roll: Some(0.0),
                    elbow: Some(elbows.1),
                    ..Reach::default()
                },
            ),
        ],
        ..stance(drop)
    }
}

/// The weapon held at the ready, and breathing in so.
fn ready(breathing: bool) -> Pose {
    if breathing {
        let bones = vec![
            ("spine_01", [0.06, -0.15, 0.0]),
            ("spine_02", [-0.03, 0.0, 0.0]),
            ("head", [0.0, 0.15, 0.0]),
        ];
        two_handed(
            bones,
            [-0.1, 3.47, 1.03],
            [0.15, 0.75, 0.55],
            [0.0, 0.0, 1.0],
            ARMS_DOWN,
            0.0,
        )
    } else {
        let bones = vec![("spine_01", [0.08, -0.15, 0.0]), ("head", [0.0, 0.15, 0.0])];
        two_handed(
            bones,
            [-0.1, 3.4, 1.05],
            [0.15, 0.75, 0.55],
            [0.0, 0.0, 1.0],
            ARMS_DOWN,
            0.0,
        )
    }
}

/// The shoulders shrugged up by `up`.
fn shrug(up: f64) -> [(&'static str, V3); 2] {
    [("clavicle_l", [0.0, 0.0, up]), ("clavicle_r", [0.0, 0.0, -up])]
}

/// The overhead chop's poses after the ready: crouched, leaning back with the blade over the
/// right shoulder and the shoulders shrugged up, then rolling the blade up over the head and on
/// down ahead in one even arc, bending forward from the hips, knees giving, arms out straight,
/// and on down to the left.
fn chop() -> Vec<Pose> {
    let with = |bones: &[(&'static str, V3)], shrugged: Option<f64>| {
        let mut bones = bones.to_vec();
        bones.extend(shrugged.map(shrug).into_iter().flatten());
        bones
    };
    vec![
        two_handed(
            with(
                &[
                    ("pelvis", [-0.08, -0.15, 0.0]),
                    ("spine_01", [-0.12, -0.3, 0.0]),
                    ("spine_02", [-0.1, -0.15, 0.0]),
                    ("head", [0.15, 0.4, 0.0]),
                ],
                Some(0.3),
            ),
            [-0.4, 5.55, -0.15],
            [-0.25, 0.25, -0.95],
            [0.0, 1.0, 0.0],
            ([-1.0, 0.1, -0.3], [0.6, -0.4, 0.5]),
            0.15,
        ),
        two_handed(
            with(
                &[
                    ("pelvis", [-0.04, 0.0, 0.0]),
                    ("spine_01", [-0.08, -0.1, 0.0]),
                    ("spine_02", [-0.05, 0.0, 0.0]),
                    ("head", [0.1, 0.1, 0.0]),
                ],
                Some(0.35),
            ),
            [-0.15, 6.05, 0.55],
            [0.0, 0.55, -0.85],
            [0.0, 0.85, 0.55],
            ([-1.0, 0.0, 0.1], [1.0, 0.0, 0.1]),
            0.05,
        ),
        // The blade straight up over the head, then out ahead at shoulder height, its edge
        // leading.
        two_handed(
            with(
                &[
                    ("pelvis", [0.04, 0.03, 0.0]),
                    ("spine_01", [0.06, -0.04, 0.0]),
                    ("spine_02", [0.03, 0.0, 0.0]),
                    ("head", [0.0, 0.05, 0.0]),
                ],
                Some(0.3),
            ),
            [-0.08, 6.15, 1.2],
            [0.02, 1.0, 0.05],
            [0.0, -0.05, 1.0],
            ([-1.0, -0.2, 0.0], [1.0, -0.2, 0.0]),
            0.1,
        ),
        two_handed(
            with(
                &[
                    ("pelvis", [0.12, 0.06, 0.0]),
                    ("spine_01", [0.22, 0.04, 0.0]),
                    ("spine_02", [0.14, 0.0, 0.0]),
                    ("head", [-0.2, 0.0, 0.0]),
                ],
                Some(0.12),
            ),
            [0.0, 4.8, 2.3],
            [0.05, 0.4, 0.92],
            [0.0, -0.92, 0.4],
            ([-0.8, -0.5, -0.1], [0.8, -0.5, -0.1]),
            0.25,
        ),
        two_handed(
            with(
                &[
                    ("pelvis", [0.2, 0.08, 0.0]),
                    ("spine_01", [0.35, 0.08, 0.0]),
                    ("spine_02", [0.22, 0.0, 0.0]),
                    ("head", [-0.4, 0.0, 0.0]),
                ],
                None,
            ),
            [0.05, 2.85, 2.7],
            [0.1, -0.45, 0.9],
            [0.0, -0.9, -0.45],
            ARMS_DOWN,
            0.35,
        ),
        two_handed(
            with(
                &[
                    ("pelvis", [0.25, 0.2, 0.0]),
                    ("spine_01", [0.4, 0.25, 0.0]),
                    ("spine_02", [0.2, 0.1, 0.0]),
                    ("head", [-0.45, -0.25, 0.0]),
                ],
                None,
            ),
            [0.6, 2.0, 2.15],
            [0.35, -0.85, 0.35],
            [0.0, -0.5, -0.85],
            ARMS_DOWN,
            0.4,
        ),
    ]
}

/// A frame of the sweep: the pelvis's move, the bones' turns, the right hand's grip, the blade's
/// direction and front and the elbow, the left hand's roll and elbow, then the feet, their yaws
/// and the knees, left then right.
type SweepFrame = (
    V3,
    [(&'static str, V3); 8],
    [V3; 4],
    (f64, V3),
    [V3; 2],
    [f64; 2],
    [V3; 2],
);

/// The sweep: the whole body wound round to the right as it loads, the left shoulder leading,
/// the handle by the right side of the head and the blade out behind; then the hips open and haul
/// the blade round in a wide arc across the front, the right foot stepping through, to end on the
/// left pointing mostly ahead, a little down and left. Each pose is a frame of an animation posed
/// by hand, its blade smoothed onto an even arc.
const SWEEP: [SweepFrame; 7] = [
    (
        [0.02, -0.57, 0.27],
        [
            ("pelvis", [0.25, -0.62, 0.23]),
            ("spine_01", [0.01, -0.03, -0.01]),
            ("spine_02", [0.02, -0.03, -0.01]),
            ("spine_03", [0.02, -0.01, 0.0]),
            ("neck_01", [-0.07, 0.16, -0.03]),
            ("head", [-0.22, 0.19, 0.0]),
            ("clavicle_l", [0.1, -0.25, 0.69]),
            ("clavicle_r", [0.09, 0.02, -0.49]),
        ],
        [
            [-1.56, 5.65, 0.61],
            [0.41, 0.33, -0.85],
            [0.05, 0.92, 0.38],
            [-0.79, -0.61, -0.07],
        ],
        (0.0, [0.01, -0.17, 0.99]),
        [[1.1, 0.37, -0.14], [-0.23, 0.56, -0.08]],
        [-0.48, -0.76],
        [[-0.38, -0.38, 0.84], [-0.72, -0.05, 0.7]],
    ),
    (
        [0.03, -0.54, 0.25],
        [
            ("pelvis", [0.03, -0.66, 0.12]),
            ("spine_01", [0.13, -0.03, 0.0]),
            ("spine_02", [0.12, -0.02, -0.01]),
            ("spine_03", [0.06, 0.0, -0.01]),
            ("neck_01", [-0.17, 0.19, -0.04]),
            ("head", [-0.23, 0.24, 0.0]),
            ("clavicle_l", [0.26, -0.64, 0.46]),
            ("clavicle_r", [0.14, 0.34, -0.3]),
        ],
        [
            [-2.29, 4.1, 1.34],
            [-0.32, 0.47, -0.83],
            [-0.66, 0.45, 0.5],
            [0.05, -0.98, -0.2],
        ],
        (0.0, [0.44, -0.59, 0.68]),
        [[1.13, 0.34, -0.14], [-0.23, 0.55, -0.1]],
        [-0.39, -0.64],
        [[-0.25, -0.34, 0.91], [-0.61, -0.06, 0.79]],
    ),
    (
        [0.03, -0.54, 0.27],
        [
            ("pelvis", [0.19, -0.6, 0.13]),
            ("spine_01", [0.04, -0.05, 0.0]),
            ("spine_02", [0.04, -0.05, 0.0]),
            ("spine_03", [0.03, -0.01, 0.0]),
            ("neck_01", [-0.05, 0.1, -0.01]),
            ("head", [-0.12, 0.16, 0.0]),
            ("clavicle_l", [0.16, -0.35, 0.13]),
            ("clavicle_r", [0.21, 0.27, -0.16]),
        ],
        [
            [-1.89, 3.32, 1.76],
            [-0.76, 0.64, -0.11],
            [-0.13, -0.05, 0.92],
            [-0.17, -0.78, -0.6],
        ],
        (0.0, [0.62, -0.73, 0.29]),
        [[1.11, 0.37, -0.13], [-0.47, 0.42, 0.53]],
        [-0.37, -0.67],
        [[-0.28, -0.34, 0.89], [-0.66, 0.23, 0.72]],
    ),
    (
        [0.06, -0.58, 0.27],
        [
            ("pelvis", [0.42, -0.25, 0.07]),
            ("spine_01", [0.0, -0.02, -0.01]),
            ("spine_02", [0.03, -0.02, -0.01]),
            ("spine_03", [0.03, 0.0, -0.01]),
            ("neck_01", [-0.11, -0.07, 0.03]),
            ("head", [-0.23, -0.06, 0.01]),
            ("clavicle_l", [0.21, -0.12, 0.19]),
            ("clavicle_r", [0.2, 0.13, -0.08]),
        ],
        [
            [-0.84, 2.94, 2.03],
            [-0.5, 0.57, 0.65],
            [0.57, -0.35, 0.7],
            [-0.5, -0.5, -0.71],
        ],
        (-0.4, [0.58, -0.56, -0.59]),
        [[1.11, 0.39, -0.13], [-0.42, 0.39, 0.54]],
        [-0.31, -0.67],
        [[-0.25, -0.28, 0.92], [-0.61, 0.19, 0.77]],
    ),
    (
        [0.06, -0.57, 0.26],
        [
            ("pelvis", [0.35, 0.07, -0.01]),
            ("spine_01", [0.17, -0.02, 0.02]),
            ("spine_02", [0.13, -0.01, 0.01]),
            ("spine_03", [0.05, 0.0, 0.0]),
            ("neck_01", [-0.24, -0.03, 0.03]),
            ("head", [-0.27, -0.13, 0.0]),
            ("clavicle_l", [0.04, -0.06, 0.26]),
            ("clavicle_r", [0.09, 0.12, -0.08]),
        ],
        [
            [0.09, 2.53, 2.41],
            [-0.08, 0.35, 0.93],
            [0.91, -0.28, 0.17],
            [-0.65, -0.58, -0.49],
        ],
        (-1.4, [0.3, -0.37, -0.88]),
        [[1.08, 0.4, -0.13], [-0.48, 0.37, 0.48]],
        [-0.08, -0.38],
        [[-0.06, -0.18, 0.98], [-0.36, 0.14, 0.92]],
    ),
    (
        [0.07, -0.57, 0.26],
        [
            ("pelvis", [0.37, 0.2, -0.06]),
            ("spine_01", [0.14, 0.02, 0.07]),
            ("spine_02", [0.11, 0.02, 0.05]),
            ("spine_03", [0.05, 0.0, 0.02]),
            ("neck_01", [-0.23, 0.01, -0.05]),
            ("head", [-0.19, -0.07, -0.02]),
            ("clavicle_l", [0.0, -0.2, 0.32]),
            ("clavicle_r", [0.16, 0.24, -0.13]),
        ],
        [
            [0.77, 2.3, 2.48],
            [0.34, 0.1, 0.94],
            [0.91, 0.07, -0.35],
            [-0.62, -0.72, -0.3],
        ],
        (-2.3, [0.3, -0.27, -0.91]),
        [[1.08, 0.38, -0.12], [-0.52, 0.4, 0.49]],
        [0.08, -0.04],
        [[0.11, -0.1, 0.99], [-0.07, 0.11, 0.99]],
    ),
    (
        [0.07, -0.56, 0.27],
        [
            ("pelvis", [0.4, 0.17, -0.06]),
            ("spine_01", [0.1, 0.2, 0.06]),
            ("spine_02", [0.07, 0.25, 0.07]),
            ("spine_03", [0.03, 0.05, 0.05]),
            ("neck_01", [-0.18, -0.17, -0.16]),
            ("head", [-0.09, -0.3, -0.03]),
            ("clavicle_l", [0.05, -0.76, 0.38]),
            ("clavicle_r", [0.21, 0.12, -0.07]),
        ],
        [
            [1.2, 2.21, 2.15],
            [0.65, -0.17, 0.75],
            [0.76, 0.26, -0.6],
            [-0.67, -0.73, -0.11],
        ],
        (-2.8, [0.22, -0.11, -0.97]),
        [[1.02, 0.4, -0.12], [-0.5, 0.44, 0.53]],
        [0.36, 0.14],
        [[0.38, -0.01, 0.93], [0.13, 0.1, 0.99]],
    ),
];

/// Frame `i` of the sweep as a pose.
fn sweep(i: usize) -> Pose {
    let (pelvis, bones, [grip, dir, front, elbow], (roll, elbow_l), [l, r], [yaw_l, yaw_r], [knee_l, knee_r]) =
        SWEEP[i];
    Pose {
        pelvis: Some(pelvis),
        bones: bones.to_vec(),
        reach: vec![
            (
                "hand_r",
                Reach {
                    item: Some("greatsword"),
                    grip: Some(grip),
                    dir: Some(dir),
                    front: Some(front),
                    elbow: Some(elbow),
                    ..Reach::default()
                },
            ),
            (
                "hand_l",
                Reach {
                    along: Some("hand_r"),
                    back: Some(0.5),
                    roll: Some(roll),
                    elbow: Some(elbow_l),
                    ..Reach::default()
                },
            ),
        ],
        feet: feet(l, r),
        feet_yaw: vec![("foot_l", yaw_l), ("foot_r", yaw_r)],
        knees: vec![("foot_l", knee_l), ("foot_r", knee_r)],
        through: false,
    }
}

/// A bow held at `grip`, pointing along `dir` with its front toward `front`.
fn bow_at(grip: V3, dir: V3, front: V3) -> Reach {
    Reach {
        item: Some("bow"),
        grip: Some(grip),
        dir: Some(dir),
        front: Some(front),
        elbow: Some([0.6, -0.6, 0.0]),
        ..Reach::default()
    }
}

/// A bow's poses: turned side-on, the left arm holding the bow out ahead (or swaying a little
/// off it) and the right hand at `right`.
fn archer(bones: Vec<(&'static str, V3)>, bow: Reach, right: Reach) -> Pose {
    Pose {
        pelvis: Some([0.0, -0.06, 0.0]),
        feet: feet([0.45, 0.32, 0.35], [-0.35, 0.32, -0.3]),
        bones,
        reach: vec![("hand_l", bow), ("hand_r", right)],
        ..Pose::default()
    }
}

/// Turned side-on to draw a bow.
fn side_on() -> Vec<(&'static str, V3)> {
    vec![
        ("spine_01", [0.0, -0.35, 0.0]),
        ("spine_02", [0.0, -0.25, 0.0]),
        ("head", [0.0, 0.55, 0.0]),
    ]
}

/// The bow held out ahead.
fn bow_out() -> Reach {
    bow_at([0.2, 4.6, 2.0], [0.1, 1.0, 0.0], [0.0, 0.0, 1.0])
}

/// The bow held low, an arrow in the right hand.
fn bow_low() -> Pose {
    archer(
        vec![("spine_01", [0.0, -0.15, 0.0]), ("head", [0.0, 0.15, 0.0])],
        bow_at([0.55, 3.3, 0.9], [0.0, 0.8, 0.6], [0.0, -0.6, 0.8]),
        wrist([-0.6, 3.1, 0.3], [-0.4, -0.6, -0.5]),
    )
}

/// The arrow on the string.
fn nocked() -> Pose {
    archer(side_on(), bow_out(), wrist([0.12, 4.55, 1.5], [-0.5, -0.3, -0.6]))
}

/// The string drawn back to the jaw.
fn drawn() -> Pose {
    archer(
        side_on(),
        bow_out(),
        wrist([-0.05, 5.15, 0.45], [-0.5, 0.0, -1.0]),
    )
}

/// Drawn, the bow swaying a little.
fn aim_sway() -> Pose {
    archer(
        side_on(),
        bow_at([0.21, 4.63, 2.0], [0.12, 1.0, 0.0], [0.0, 0.0, 1.0]),
        wrist([-0.05, 5.15, 0.45], [-0.5, 0.0, -1.0]),
    )
}

/// The string let go.
fn loosed() -> Pose {
    archer(side_on(), bow_out(), wrist([-0.3, 5.1, 0.05], [-0.5, 0.0, -1.0]))
}

/// A crossbow or gun with its grip at `grip`, pointing along `dir`, by the right shoulder, the
/// left hand under the barrel.
fn shouldered(grip: V3, dir: V3) -> Pose {
    Pose {
        feet: feet([0.35, 0.32, 0.3], [-0.35, 0.32, -0.2]),
        bones: vec![
            ("spine_01", [0.0, -0.2, 0.0]),
            ("spine_02", [0.0, -0.1, 0.0]),
            ("head", [0.15, 0.3, 0.0]),
        ],
        reach: vec![
            (
                "hand_r",
                Reach {
                    item: Some("gun"),
                    grip: Some(grip),
                    dir: Some(dir),
                    front: Some([0.0, 1.0, 0.0]),
                    elbow: Some([-0.7, -0.6, 0.0]),
                    ..Reach::default()
                },
            ),
            (
                "hand_l",
                Reach {
                    along: Some("hand_r"),
                    back: Some(-0.75),
                    roll: Some(PI),
                    elbow: Some([0.4, -0.8, 0.0]),
                    ..Reach::default()
                },
            ),
        ],
        ..Pose::default()
    }
}

/// Feet planted a little apart, the left ahead.
fn planted() -> Pose {
    Pose {
        feet: feet([0.4, 0.32, 0.15], [-0.4, 0.32, -0.1]),
        ..Pose::default()
    }
}

/// The crouch before a battle cry.
fn gather() -> Pose {
    Pose {
        pelvis: Some([0.0, -0.35, 0.0]),
        bones: vec![
            ("spine_01", [0.25, 0.0, 0.0]),
            ("spine_02", [0.2, 0.0, 0.0]),
            ("neck_01", [-0.2, 0.0, 0.0]),
            ("upperarm_l", [-0.5, 0.0, 0.3]),
            ("upperarm_r", [-0.5, 0.0, -0.3]),
            ("lowerarm_l", [-1.2, 0.0, 0.0]),
            ("lowerarm_r", [-1.2, 0.0, 0.0]),
        ],
        ..planted()
    }
}

/// Up with the arms flung wide and the head thrown back, shaken by `shake`.
fn roar(shake: f64) -> Pose {
    Pose {
        pelvis: Some([0.0, -0.1, 0.0]),
        bones: vec![
            ("spine_01", [-0.1, 0.0, 0.0]),
            ("spine_02", [-0.15, 0.0, 0.0]),
            ("neck_01", [-0.25, 0.0, 0.0]),
            ("head", [-0.35 + shake, 0.0, 0.0]),
            ("upperarm_l", [-0.4, 0.0, 2.2 + shake]),
            ("upperarm_r", [-0.4, 0.0, -2.2 - shake]),
            ("lowerarm_l", [-0.5, 0.0, 0.0]),
            ("lowerarm_r", [-0.5, 0.0, 0.0]),
        ],
        ..planted()
    }
}

/// An oath: the head bowed by `bow` and the left hand over the heart, whatever the right is
/// holding.
fn heart(bow: f64) -> Pose {
    Pose {
        pelvis: Some([0.0, -0.02 - bow * 0.03, 0.0]),
        bones: vec![
            ("spine_01", [bow * 0.05, 0.0, 0.0]),
            ("spine_02", [bow * 0.05, 0.0, 0.0]),
            ("neck_01", [bow * 0.1, 0.0, 0.0]),
            ("head", [bow * 0.25, 0.0, 0.0]),
            ("upperarm_r", [-0.1, 0.0, -0.08]),
            ("lowerarm_r", [-0.25, 0.0, 0.0]),
        ],
        reach: vec![("hand_l", wrist([0.15, 4.5, 0.62], [0.85, -0.5, 0.1]))],
        ..planted()
    }
}

/// Bent over a bit, fiddling with something held in front at waist height: `turn` of 1 has the
/// left hand up and in, the right down and out, -1 the other way round.
fn fiddling(turn: f64) -> Pose {
    let (l, r) = (0.1 * turn, -0.1 * turn);
    Pose {
        pelvis: Some([0.0, -0.2, -0.15]),
        bones: vec![
            ("spine_01", [0.3, 0.0, 0.0]),
            ("spine_02", [0.2, 0.0, 0.0]),
            ("neck_01", [0.15, 0.0, 0.0]),
            ("head", [0.35, 0.0, 0.0]),
        ],
        reach: vec![
            ("hand_l", wrist([0.3 - l, 3.4 + l, 1.35], [0.8, -0.5, -0.3])),
            ("hand_r", wrist([-0.3 + r, 3.4 + r, 1.35], [-0.8, -0.5, -0.3])),
        ],
        ..planted()
    }
}

/// Reaching for a weapon: the right hand over the right shoulder for one on the back, or across
/// to the left hip for one there.
fn reach_for(back: bool) -> Pose {
    let (bones, hand) = if back {
        (
            vec![
                ("spine_01", [0.0, -0.12, 0.0]),
                ("spine_02", [0.0, -0.1, 0.0]),
                ("head", [0.0, 0.1, 0.0]),
            ],
            wrist([-0.5, 5.75, -0.2], [-1.0, 0.35, -0.1]),
        )
    } else {
        (
            vec![
                ("spine_01", [0.08, 0.2, 0.0]),
                ("spine_02", [0.04, 0.12, 0.0]),
                ("head", [0.05, -0.1, 0.0]),
            ],
            wrist([0.45, 3.25, 0.45], [-0.7, -0.45, 0.5]),
        )
    };
    Pose {
        bones,
        reach: vec![("hand_r", hand)],
        ..planted()
    }
}

/// Keyframes from `start` to `end` for `poses`, evenly spaced, after the first (already keyed at
/// `start`): the body moves through them without stopping, easing only out of the first and into
/// the last.
fn through(start: f64, end: f64, poses: Vec<Pose>) -> Vec<(f64, Pose)> {
    let n = poses.len() - 1;
    poses
        .into_iter()
        .skip(1)
        .enumerate()
        .map(|(i, mut pose)| {
            pose.through = i < n - 1;
            (start + ((i + 1) as f64 / n as f64) * (end - start), pose)
        })
        .collect()
}

/// The keyframes of clip `name`, or None for one that isn't keyed.
fn keys(name: &str) -> Option<Vec<(f64, Pose)>> {
    let then = |mut first: Vec<(f64, Pose)>, rest: Vec<(f64, Pose)>| {
        first.extend(rest);
        first
    };
    Some(match name {
        "Sit_Ground_Enter" => vec![(0.0, standing()), (0.45, crouched()), (1.0, sitting())],
        // Going down on one knee, and staying there.
        "Kneel_Yield" => vec![(0.0, standing()), (0.45, crouched()), (1.0, kneeling())],
        "Sit_Ground_Idle_Loop" => vec![(0.0, sitting()), (2.0, breath()), (4.0, sitting())],
        "Sit_Ground_Exit" => vec![(0.0, sitting()), (0.5, crouched()), (1.1, standing())],
        "TwoHand_Idle_Loop" => vec![(0.0, ready(false)), (1.5, ready(true)), (3.0, ready(false))],
        // A melee hit lands 0.3 s in, so each swing gets there by then.
        "TwoHand_Chop" => then(
            vec![(0.0, ready(false))],
            then(
                through(0.0, 0.44, [vec![ready(false)], chop()].concat()),
                vec![(1.0, ready(false))],
            ),
        ),
        "TwoHand_Sweep" => then(
            vec![(0.0, ready(false))],
            then(
                through(
                    0.0,
                    0.46,
                    [vec![ready(false)], (0..7).map(sweep).collect()].concat(),
                ),
                vec![(1.1, ready(false))],
            ),
        ),
        "Bow_Shoot" => vec![
            (0.0, bow_low()),
            (0.35, nocked()),
            (0.9, drawn()),
            (1.6, drawn()),
            (1.65, loosed()),
            (2.3, bow_low()),
        ],
        "Firearm_Shoot" => {
            let hip_fire = || shouldered([-0.45, 3.5, 0.7], [0.0, 0.35, 0.94]);
            let aimed = || shouldered([-0.3, 4.75, 0.85], [0.05, 0.02, 1.0]);
            let kicked = shouldered([-0.32, 4.85, 0.7], [0.05, 0.3, 0.95]);
            vec![
                (0.0, hip_fire()),
                (0.45, aimed()),
                (1.0, aimed()),
                (1.06, kicked),
                (1.3, aimed()),
                (1.8, hip_fire()),
            ]
        }
        // Held ready to swing through a long windup, then let go straight into the swing.
        "TwoHand_Windup_Loop" => {
            let mut lower = sweep(0);
            if let Some(p) = &mut lower.pelvis {
                p[1] -= 0.05;
            }
            vec![(0.0, sweep(0)), (1.0, lower), (2.0, sweep(0))]
        }
        "TwoHand_Sweep_Release" => then(
            vec![(0.0, sweep(0))],
            then(
                through(0.0, 0.35, (0..7).map(sweep).collect()),
                vec![(0.6, sweep(6)), (1.15, ready(false))],
            ),
        ),
        "Draw_Back" => vec![(0.0, standing()), (0.1, reach_for(true)), (0.3, standing())],
        "Draw_Hip" => vec![(0.0, standing()), (0.1, reach_for(false)), (0.3, standing())],
        "Pray" => vec![
            (0.0, standing()),
            (0.3, heart(1.0)),
            (0.95, heart(0.9)),
            (1.3, standing()),
        ],
        "Battle_Cry" => vec![
            (0.0, standing()),
            (0.35, gather()),
            (0.65, roar(0.0)),
            (0.9, roar(0.12)),
            (1.15, roar(-0.05)),
            (1.4, roar(0.12)),
            (1.65, roar(0.0)),
            (2.2, standing()),
        ],
        "Bow_Aim_Loop" => vec![(0.0, drawn()), (1.5, aim_sway()), (3.0, drawn())],
        // Busy at something in front of them, the hands taking turns at it.
        "Use_Object_Loop" => vec![
            (0.0, fiddling(0.0)),
            (0.45, fiddling(1.0)),
            (0.9, fiddling(-1.0)),
            (1.3, fiddling(0.5)),
            (1.8, fiddling(0.0)),
        ],
        _ => return None,
    })
}

/// Whether clip `name` is posed by hand.
pub fn is_posed(name: &str) -> bool {
    POSED.contains(&name)
}

/// How fast a hand-posed clip carries the body along the ground, in feet a second for a 6ft
/// body: a gait's speed, and 0 for any other clip.
pub fn posed_speed(name: &str) -> f64 {
    gait(name).map_or(0.0, |g| g.speed)
}

/// A bone of a rig being posed: its parent's place in the rig, where it rests against its parent,
/// and its turn.
struct RigBone {
    name: String,
    parent: Option<usize>,
    offset: V3,
    turn: Quat,
}

/// A bone's turn and place in the body.
#[derive(Clone, Copy)]
struct Placed {
    turn: Quat,
    at: V3,
}

/// Sets one pose's local turns on a rig: the trunk from its bones, then arms and legs bent to
/// reach their places. `s` is the character's height over 6ft. A limb whose bones the rig lacks
/// keeps its bones' turns.
fn pose_rig(rig: &mut [RigBone], index: &HashMap<String, usize>, pose: &Blended, s: f64) {
    for bone in rig.iter_mut() {
        bone.turn = get(&pose.bones, &bone.name).unwrap_or(IDENTITY);
    }
    // World turns and places, worked out parents first.
    let world = |rig: &[RigBone]| -> Vec<Placed> {
        let mut out: Vec<Placed> = Vec::with_capacity(rig.len());
        for bone in rig {
            let up = bone.parent.map_or(
                Placed {
                    turn: IDENTITY,
                    at: [0.0; 3],
                },
                |p| out[p],
            );
            let offset = if bone.name == "pelvis" {
                add_scaled(bone.offset, pose.pelvis, s)
            } else {
                bone.offset
            };
            out.push(Placed {
                turn: qmul(up.turn, bone.turn),
                at: add(rotate(offset, up.turn), up.at),
            });
        }
        out
    };
    // Bends a limb of three bones so its end joint lands at `target`, its middle joint toward
    // `bend`, and turns the end bone to `end_turn` in the world (or straight on the middle bone).
    let reach_for = |rig: &mut [RigBone], limb: [&str; 3], target: V3, bend: V3, end_turn: Option<Quat>| {
        let [Some(&top), Some(&middle), Some(&end)] = limb.map(|b| index.get(b)) else {
            return;
        };
        let placed = world(rig);
        let parent = rig[top].parent.map_or(IDENTITY, |p| placed[p].turn);
        let start = placed[top].at;
        let (upper, lower) = (rig[middle].offset, rig[end].offset);
        let (l1, l2) = (length(upper), length(lower));
        let to_target = sub(target, start);
        let reach = clamp(length(to_target), (l1 - l2).abs() * 1.01, (l1 + l2) * 0.999);
        let along = unit(to_target);
        let side = unit(add_scaled(bend, along, -dot(bend, along)));
        let a = (l1 * l1 - l2 * l2 + reach * reach) / (2.0 * reach);
        let joint = add_scaled(
            add_scaled(start, along, a),
            side,
            (l1 * l1 - a * a).max(0.0).sqrt(),
        );
        let tip = add_scaled(start, along, reach);
        let top_turn = unit_vectors(unit(upper), unit(sub(joint, start)));
        let lower_rest = rotate(unit(lower), top_turn);
        let middle_turn = qmul(unit_vectors(lower_rest, unit(sub(tip, joint))), top_turn);
        rig[top].turn = qmul(invert(parent), top_turn);
        rig[middle].turn = qmul(invert(top_turn), middle_turn);
        rig[end].turn = end_turn.map_or(IDENTITY, |e| qmul(invert(middle_turn), e));
    };

    // Each hand's grip on its item: the item, its turn, and where the grip is.
    let mut grips: Vec<(&str, (&'static str, Quat, V3))> = Vec::new();
    for (hand, side) in [("hand_r", "r"), ("hand_l", "l")] {
        let Some(place) = get(&pose.reach, hand) else {
            continue;
        };
        let (upper, lower) = (format!("upperarm_{side}"), format!("lowerarm_{side}"));
        let arm = [upper.as_str(), lower.as_str(), hand];
        let default_bend = [if side == "l" { 0.6 } else { -0.6 }, -0.6, -0.3];
        let bend = place.elbow.unwrap_or(default_bend);
        if let Some(w) = place.wrist {
            reach_for(rig, arm, mul(w, s), bend, None);
            continue;
        }
        // Gripping an item, either its own or further down the other hand's.
        let (item, turn, grip) = match place.along {
            Some(other) => {
                let Some((item, turn, grip)) = grips.iter().find(|(h, _)| *h == other).map(|(_, g)| *g)
                else {
                    continue;
                };
                let back = place.back.unwrap_or(0.0);
                (item, turn, add_scaled(grip, rotate(UP, turn), -back * s))
            }
            None => {
                let (Some(item), Some(dir), Some(front), Some(grip)) =
                    (place.item, place.dir, place.front, place.grip)
                else {
                    continue;
                };
                (item, frame(dir, front), mul(grip, s))
            }
        };
        // The item's turn in the hand, as the old client's mesh sets it, and where the grip sits.
        let Some(holding) = held(item) else {
            continue;
        };
        let in_hand = unit_vectors(UP, unit(holding.toward));
        let at = mul(IN_HAND, s);
        let roll = axis_angle(rotate(UP, turn), place.roll.unwrap_or(0.0));
        let hand_turn = qmul(qmul(roll, turn), invert(in_hand));
        let w = sub(grip, rotate(at, hand_turn));
        reach_for(rig, arm, w, bend, Some(hand_turn));
        grips.push((hand, (item, turn, grip)));
    }
    for (foot, side) in [("foot_l", "l"), ("foot_r", "r")] {
        let Some(target) = get(&pose.feet, foot) else {
            continue;
        };
        let yaw_by = get(&pose.feet_yaw, foot);
        let yaw = axis_angle(UP, yaw_by.unwrap_or(0.0));
        let knee = get(&pose.knees, foot).unwrap_or_else(|| knee_of(foot, yaw_by));
        let (thigh, calf) = (format!("thigh_{side}"), format!("calf_{side}"));
        reach_for(
            rig,
            [thigh.as_str(), calf.as_str(), foot],
            mul(target, s),
            knee,
            Some(yaw),
        );
    }
}

/// Hand-posed clip `name` for a body's bones, in the baked clips' decoded form, at `fps` frames a
/// second; `s` is the body's height over 6ft. None for a clip that isn't posed by hand.
pub fn posed_clip(name: &str, joints: &[Bone], s: f64, fps: f64) -> Option<Decoded> {
    enum Source {
        Keys(Vec<(f64, Pose)>),
        Gait(Gait),
    }
    let source = match gait(name) {
        Some(g) => Source::Gait(g),
        None => Source::Keys(keys(name)?),
    };
    let end = match &source {
        Source::Keys(keys) => keys[keys.len() - 1].0,
        Source::Gait(g) => g.cycle,
    };
    let frames = (end * fps + 0.5).floor() as usize + 1;
    let index: HashMap<String, usize> = joints
        .iter()
        .enumerate()
        .map(|(i, j)| (j.name.clone(), i))
        .collect();
    let mut rig: Vec<RigBone> = joints
        .iter()
        .map(|j| {
            let parent = j.parent.as_ref().and_then(|p| index.get(p).copied());
            let base = parent.map_or([0.0; 3], |p| joints[p].at);
            RigBone {
                name: j.name.clone(),
                parent,
                offset: sub(j.at, base),
                turn: IDENTITY,
            }
        })
        .collect();
    let times: Vec<f32> = (0..frames).map(|f| (f as f64 / fps) as f32).collect();
    let mut rotations: Vec<Vec<[f32; 4]>> = vec![Vec::with_capacity(frames); joints.len()];
    let mut pelvis = Vec::with_capacity(frames);
    for &time in &times {
        let time = f64::from(time);
        let pose = match &source {
            Source::Keys(keys) => keyed(keys, time),
            Source::Gait(g) => {
                let at = g.at(time);
                blend(&at, &at, 0.0)
            }
        };
        pose_rig(&mut rig, &index, &pose, s);
        for (bone, track) in rig.iter().zip(&mut rotations) {
            let mut turn = bone.turn;
            // Keep each quaternion on the same side as the frame before, for smooth blending.
            if let Some(last) = track.last() {
                let last = last.map(f64::from);
                if turn[0] * last[0] + turn[1] * last[1] + turn[2] * last[2] + turn[3] * last[3] < 0.0 {
                    turn = turn.map(|v| -v);
                }
            }
            track.push(turn.map(|v| v as f32));
        }
        pelvis.push(pose.pelvis.map(|v| v as f32));
    }
    Some(Decoded {
        times,
        rotations: joints.iter().map(|j| j.name.clone()).zip(rotations).collect(),
        pelvis,
    })
}
