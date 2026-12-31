//! Characters' animation clips, a port of the old client's `character/animations.js` as three.js
//! plays it: the clips baked onto the humanoid skeleton (a stock-models package's `clips`
//! asset), each frame a turn per bone and how far the pelvis moves from rest, in feet for a 6ft
//! body; made into each character's own clips, its pelvis moving in proportion to its height and
//! its tail and wings swaying; and played to pose its bones, as skinning matrices.

use std::collections::HashMap;

use glam::{DMat4, DQuat, DVec3};

use super::quat::{euler_xyz, slerp};
use serde::Deserialize;

use super::body::Bone;
use super::look::Look;
use super::posed::{is_posed, posed_clip, posed_speed};

/// The baked clips, as the package keeps them.
#[derive(Debug, Clone, Deserialize)]
pub struct Baked {
    pub fps: f64,
    /// The bones each frame turns, in its order.
    pub bones: Vec<String>,
    pub clips: HashMap<String, BakedClip>,
}

/// A baked clip: how many frames, the frames' numbers as base64 little-endian 16-bit integers,
/// and for one that moves along the ground, how fast, in feet a second for a 6ft body.
#[derive(Debug, Clone, Deserialize)]
pub struct BakedClip {
    pub frames: usize,
    pub data: String,
    #[serde(default)]
    pub speed: Option<f64>,
}

/// A clip's frames as numbers: when each is, each bone's turn at each, and how far the pelvis
/// has moved from rest.
#[derive(Debug, Clone)]
pub struct Decoded {
    pub times: Vec<f32>,
    pub rotations: HashMap<String, Vec<[f32; 4]>>,
    pub pelvis: Vec<[f32; 3]>,
}

impl Baked {
    /// The clips in a package's `clips` asset.
    pub fn parse(json: &str) -> serde_json::Result<Baked> {
        serde_json::from_str(json)
    }

    /// Clip `name`'s frames, straightened if it hunches (STRAIGHTENED), or None for one there
    /// isn't.
    pub fn decode(&self, name: &str) -> Option<Decoded> {
        let mut clip = self.decode_raw(name)?;
        if let Some((toward, bones)) = straightened(name)
            && let Some(toward) = self.decode_raw(toward)
        {
            straighten(&mut clip, &toward, bones);
        }
        Some(clip)
    }

    fn decode_raw(&self, name: &str) -> Option<Decoded> {
        let baked = self.clips.get(name)?;
        let bytes = base64(&baked.data);
        let values: Vec<i16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| i16::from_le_bytes(b))
            .collect();
        let n = self.bones.len();
        let stride = n * 4 + 3;
        let frames = baked.frames;
        let times = (0..frames).map(|f| (f as f64 / self.fps) as f32).collect();
        let mut rotations: HashMap<String, Vec<[f32; 4]>> = self
            .bones
            .iter()
            .map(|b| (b.clone(), Vec::with_capacity(frames)))
            .collect();
        let mut pelvis = Vec::with_capacity(frames);
        for f in 0..frames {
            for (b, bone) in self.bones.iter().enumerate() {
                let at = f * stride + b * 4;
                let q = [0, 1, 2, 3].map(|k| (f64::from(values[at + k]) / 32767.0) as f32);
                rotations.get_mut(bone).expect("each bone").push(q);
            }
            let at = f * stride + n * 4;
            pelvis.push([0, 1, 2].map(|k| (f64::from(values[at + k]) / 1000.0) as f32));
        }
        Some(Decoded {
            times,
            rotations,
            pelvis,
        })
    }
}

/// Standard base64, as `atob` reads it.
fn base64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for v in text.bytes().filter_map(value) {
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

/// Baked clips whose backs hunch more than they should: each named bone is turned that share of
/// the way toward how it stands in the first frame of another clip, every frame. The jump's loop
/// curls the upper back and pokes the head forward.
fn straightened(name: &str) -> Option<(&'static str, &'static [(&'static str, f64)])> {
    match name {
        "Jump_Loop" => Some((
            "Idle_Loop",
            &[
                ("spine_02", 0.5),
                ("spine_03", 0.7),
                ("neck_01", 0.7),
                ("head", 0.6),
            ],
        )),
        _ => None,
    }
}

/// Turns `clip`'s bones toward `toward`'s first frame by their shares, in place.
fn straighten(clip: &mut Decoded, toward: &Decoded, bones: &[(&str, f64)]) {
    for &(bone, share) in bones {
        let to = toward.rotations[bone][0].map(f64::from);
        for q in clip.rotations.get_mut(bone).into_iter().flatten() {
            *q = slerp(q.map(f64::from), to, share).map(|v| v as f32);
        }
    }
}

/// When a melee hit lands in a swing, in seconds.
const STRIKE_S: f64 = 0.3;

/// Baked swings too slow for a melee hit landing STRIKE_S in: when each reaches its target, and
/// how much faster to play what comes after.
fn slow_swing(name: &str) -> Option<(f64, f64)> {
    match name {
        "Sword_Attack" => Some((0.4, 1.5)),
        "Zombie_Scratch" => Some((0.57, 1.5)),
        _ => None,
    }
}

/// How a bone moves through a clip: turns, the pelvis's place, or how far it's stretched each way,
/// at each of the clip's times.
#[derive(Debug, Clone)]
pub enum Track {
    Turn(Vec<[f32; 4]>),
    Place(Vec<[f32; 3]>),
    Stretch(Vec<[f32; 3]>),
}

/// One of a character's clips: how long it is, how fast it moves along the ground for a 6ft
/// body (0 for one that doesn't), and each bone's track, by its place in the skeleton.
#[derive(Debug, Clone)]
pub struct Clip {
    pub name: String,
    pub duration: f64,
    pub speed: f64,
    /// When, for a clip that breathes fire or the like, the breath starts and stops, in seconds.
    pub breath: Option<[f64; 2]>,
    pub times: Vec<f32>,
    pub tracks: Vec<(usize, Track)>,
}

/// A character's skeleton as its clips pose it: its bones, where each rests against its parent,
/// and where each rests in the body.
#[derive(Debug, Clone)]
pub struct Rig {
    pub bones: Vec<Bone>,
    parents: Vec<Option<usize>>,
    offsets: Vec<DVec3>,
    /// How far clips move the pelvis, as far as for a 6ft body in proportion to its pelvis's
    /// height.
    pub scale: f64,
    /// Whether its small wings fold against its back.
    folded: bool,
    /// For a rig that stands up straight, each trunk bone's turn in the world as the idle clip
    /// starts, undone: the people clips lean, and these bodies stand straight in the idle.
    upright: Vec<Option<DQuat>>,
}

/// The trunk's bones and the head, which a rig that stands up straight turns from the idle.
const TRUNK: [&str; 6] = ["pelvis", "spine_01", "spine_02", "spine_03", "neck_01", "head"];
/// The clip a person stands in.
const IDLE: &str = "Idle_Loop";

/// How a rig's bones stand against their parents: each one's turn, place and stretch.
#[derive(Debug, Clone)]
pub struct Stood {
    turns: Vec<DQuat>,
    places: Vec<DVec3>,
    stretches: Vec<DVec3>,
}

impl Stood {
    /// Moves each bone `share` of it, 0 to 1, of the way to how it stands in `to`.
    pub fn toward(&mut self, to: &Stood, share: impl Fn(usize) -> f64) {
        for i in 0..self.turns.len() {
            let s = share(i);
            if s <= 0.0 {
                continue;
            }
            let [x, y, z, w] = slerp(self.turns[i].to_array(), to.turns[i].to_array(), s);
            self.turns[i] = DQuat::from_xyzw(x, y, z, w);
            self.places[i] = self.places[i].lerp(to.places[i], s);
            self.stretches[i] = self.stretches[i].lerp(to.stretches[i], s);
        }
    }
}

/// Whether a person's bone moves with the arms, rather than the legs, when they do different
/// things.
pub fn above_waist(bone: &str) -> bool {
    [
        "spine", "neck", "head", "clavicle", "upperarm", "lowerarm", "hand",
    ]
    .iter()
    .any(|part| bone.starts_with(part))
}

impl Rig {
    /// The rig of a body's bones.
    pub fn new(bones: &[Bone], look: &Look) -> Rig {
        let mut rig = Rig::scaled(bones, 1.0);
        rig.scale = bones
            .iter()
            .find(|b| b.name == "pelvis")
            .map_or(1.0, |b| b.at[1] / 3.15);
        rig.folded = look.wings == "small";
        rig
    }

    /// The rig of a body's bones whose clips move its pelvis by `scale`, as a creature frame's do.
    pub fn scaled(bones: &[Bone], scale: f64) -> Rig {
        let index: HashMap<&str, usize> = bones
            .iter()
            .enumerate()
            .map(|(i, b)| (b.name.as_str(), i))
            .collect();
        let parents: Vec<Option<usize>> = bones
            .iter()
            .map(|b| b.parent.as_deref().and_then(|p| index.get(p).copied()))
            .collect();
        let offsets = bones
            .iter()
            .zip(&parents)
            .map(|(b, p)| {
                let base = p.map_or([0.0; 3], |p| bones[p].at);
                DVec3::new(b.at[0] - base[0], b.at[1] - base[1], b.at[2] - base[2])
            })
            .collect();
        Rig {
            bones: bones.to_vec(),
            parents,
            offsets,
            scale,
            folded: false,
            upright: Vec::new(),
        }
    }

    /// The rig standing up straight: its trunk and head turned from where `baked`'s idle starts,
    /// not from where they rest, so it stands straight in the idle and leans only as clips move
    /// from it. Every other bone turns in the world as the clip turns it.
    pub fn upright(mut self, baked: &Baked) -> Rig {
        let Some(idle) = self.clip(baked, IDLE) else {
            return self;
        };
        let world = self.world_turns(&self.stood(Some(&idle), 0.0).turns);
        self.upright = self
            .bones
            .iter()
            .zip(world)
            .map(|(b, w)| TRUNK.contains(&b.name.as_str()).then(|| w.inverse()))
            .collect();
        self
    }

    /// Each bone's turn in the world, from each one's turn against its parent.
    fn world_turns(&self, turns: &[DQuat]) -> Vec<DQuat> {
        let mut world: Vec<DQuat> = Vec::with_capacity(turns.len());
        for (i, turn) in turns.iter().enumerate() {
            let w = match self.parents[i] {
                Some(p) => world[p] * *turn,
                None => *turn,
            };
            world.push(w);
        }
        world
    }

    /// Where a bone rests against its parent.
    pub fn offset(&self, i: usize) -> DVec3 {
        self.offsets[i]
    }

    pub fn index(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    /// Clip `name` made for this rig, posed by hand (`posed`) or baked, or None where there's no
    /// such clip.
    pub fn clip(&self, baked: &Baked, name: &str) -> Option<Clip> {
        let posed = is_posed(name);
        let decoded = if posed {
            posed_clip(name, &self.bones, self.scale, baked.fps)?
        } else {
            baked.decode(name)?
        };
        let times: Vec<f32> = match slow_swing(name) {
            Some((strikes, after)) => decoded
                .times
                .iter()
                .map(|&t| {
                    let t = f64::from(t);
                    (if t <= strikes {
                        t * STRIKE_S / strikes
                    } else {
                        STRIKE_S + (t - strikes) / after
                    }) as f32
                })
                .collect(),
            None => decoded.times.clone(),
        };
        // Tracks go in the skeleton's order, then the second pair of arms, then the pelvis's place
        // and what sways, since two tracks on one bone mix in the order they come.
        let mut tracks = Vec::new();
        for (i, bone) in self.bones.iter().enumerate() {
            if let Some(values) = decoded.rotations.get(&bone.name) {
                tracks.push((i, Track::Turn(values.clone())));
            }
        }
        // A second pair of arms moves as the first.
        if self.index("upperarm2_l").is_some() {
            for arm in ["clavicle", "upperarm", "lowerarm", "hand"] {
                for side in ["l", "r"] {
                    if let (Some(values), Some(i)) = (
                        decoded.rotations.get(&format!("{arm}_{side}")),
                        self.index(&format!("{arm}2_{side}")),
                    ) {
                        tracks.push((i, Track::Turn(values.clone())));
                    }
                }
            }
        }
        if let Some(pelvis) = self.index("pelvis") {
            let rest = self.offsets[pelvis];
            let s = self.scale;
            let places = decoded
                .pelvis
                .iter()
                .map(|v| {
                    [
                        (rest.x + f64::from(v[0]) * s) as f32,
                        (rest.y + f64::from(v[1]) * s) as f32,
                        (rest.z + f64::from(v[2]) * s) as f32,
                    ]
                })
                .collect();
            tracks.push((pelvis, Track::Place(places)));
        }
        let last = times.last().copied().map_or(0.0, f64::from);
        let duration = if last != 0.0 { last } else { 1.0 / baked.fps };
        let speed = if posed {
            posed_speed(name)
        } else {
            baked.clips[name].speed.unwrap_or(0.0)
        };
        // A tail and wings sway through every clip, since the baked clips don't move them.
        let extras: Vec<&str> = self
            .bones
            .iter()
            .map(|b| b.name.as_str())
            .filter(|n| {
                ["tail_0", "wing_0", "lower_0", "fore_0", "hind_0", "horsetail_0"]
                    .iter()
                    .any(|p| n.starts_with(p))
            })
            .collect();
        let spread = name.starts_with("Jump_") || name.starts_with("Spell_");
        for (bone, sway) in extra_sway(&extras, duration, speed, self.folded, spread) {
            let values = times
                .iter()
                .map(|&t| euler_xyz(sway(f64::from(t))).map(|v| v as f32))
                .collect();
            if let Some(i) = self.index(bone) {
                tracks.push((i, Track::Turn(values)));
            }
        }
        Some(Clip {
            name: name.to_string(),
            duration,
            speed,
            breath: None,
            times,
            tracks,
        })
    }

    /// Each bone's skinning matrix, column by column, with `clip` played to `t` seconds, looping:
    /// where it is in the world of the body times where it rests, undone.
    pub fn pose(&self, clip: Option<&Clip>, t: f64) -> Vec<[f32; 16]> {
        self.skin(&self.stood(clip, t))
    }

    /// How its bones stand with `clip` played to `t` seconds, looping.
    pub fn stood(&self, clip: Option<&Clip>, t: f64) -> Stood {
        let mut turns = vec![DQuat::IDENTITY; self.bones.len()];
        let mut places = self.offsets.clone();
        let mut stretches = vec![DVec3::ONE; self.bones.len()];
        if let Some(clip) = clip {
            let t = t - (t / clip.duration).floor() * clip.duration;
            let (k, alpha) = interval(&clip.times, t);
            // How many tracks have turned each bone so far: a bone two tracks turn is mixed
            // evenly between them, as three.js's mixer weighs them.
            let mut weights = vec![0.0; self.bones.len()];
            for (i, track) in &clip.tracks {
                match track {
                    Track::Turn(q) => {
                        let a = q[k].map(f64::from);
                        let b = q[(k + 1).min(q.len() - 1)].map(f64::from);
                        let mut turn = slerp(a, b, alpha);
                        weights[*i] += 1.0;
                        if weights[*i] > 1.0 {
                            let t = turns[*i];
                            turn = slerp([t.x, t.y, t.z, t.w], turn, 1.0 / weights[*i]);
                        }
                        let [x, y, z, w] = turn;
                        turns[*i] = DQuat::from_xyzw(x, y, z, w);
                    }
                    Track::Place(p) | Track::Stretch(p) => {
                        let a = p[k].map(f64::from);
                        let b = p[(k + 1).min(p.len() - 1)].map(f64::from);
                        let v = DVec3::new(
                            a[0] + (b[0] - a[0]) * alpha,
                            a[1] + (b[1] - a[1]) * alpha,
                            a[2] + (b[2] - a[2]) * alpha,
                        );
                        if matches!(track, Track::Place(_)) {
                            places[*i] = v;
                        } else {
                            stretches[*i] = v;
                        }
                    }
                }
            }
        }
        if !self.upright.is_empty() {
            turns = self.stood_up(&turns);
        }
        Stood {
            turns,
            places,
            stretches,
        }
    }

    /// Each bone's turn against its parent with the trunk turned from the idle's start, and every
    /// other bone turned in the world as before.
    fn stood_up(&self, turns: &[DQuat]) -> Vec<DQuat> {
        let world: Vec<DQuat> = self
            .world_turns(turns)
            .into_iter()
            .zip(&self.upright)
            .map(|(w, up)| up.map_or(w, |up| w * up))
            .collect();
        (0..turns.len())
            .map(|i| match self.parents[i] {
                Some(p) => (world[p].inverse() * world[i]).normalize(),
                None => world[i],
            })
            .collect()
    }

    /// Each bone's skinning matrix, column by column, with its bones standing as `stood`.
    pub fn skin(&self, stood: &Stood) -> Vec<[f32; 16]> {
        let Stood {
            turns,
            places,
            stretches,
        } = stood;
        let mut world: Vec<DMat4> = Vec::with_capacity(self.bones.len());
        for i in 0..self.bones.len() {
            let local = DMat4::from_scale_rotation_translation(stretches[i], turns[i], places[i]);
            let w = match self.parents[i] {
                Some(p) => world[p] * local,
                None => local,
            };
            world.push(w);
        }
        world
            .iter()
            .zip(&self.bones)
            .map(|(w, b)| {
                let rest = DMat4::from_translation(DVec3::new(-b.at[0], -b.at[1], -b.at[2]));
                (*w * rest).to_cols_array().map(|v| v as f32)
            })
            .collect()
    }
}

/// Which frame `t` is after, and how far on to the next it is, as three.js finds it.
fn interval(times: &[f32], t: f64) -> (usize, f64) {
    let n = times.len();
    if n < 2 || t <= f64::from(times[0]) {
        return (0, 0.0);
    }
    if t >= f64::from(times[n - 1]) {
        return (n - 1, 0.0);
    }
    let k = times.partition_point(|&v| f64::from(v) <= t) - 1;
    let (a, b) = (f64::from(times[k]), f64::from(times[k + 1]));
    (k, (t - a) / (b - a))
}

/// A sway: a bone's Euler angles at a time.
type Sway = Box<dyn Fn(f64) -> [f64; 3]>;

/// How the bones a body carries besides arms and legs sway through a clip `duration` long that
/// moves `speed` (extras.js's extraSway): a tail swishes, wings breathe and, folded small ones,
/// spread for a jump or a cast; a horse's or drake's legs step to the stride.
fn extra_sway<'a>(
    names: &[&'a str],
    duration: f64,
    speed: f64,
    folded: bool,
    spread: bool,
) -> Vec<(&'a str, Sway)> {
    use std::f64::consts::PI;
    let open = if folded && spread { 1.0 } else { 0.0 };
    let cycles = (duration / 1.6).round().max(1.0);
    let w = move |t: f64| PI * 2.0 * cycles * t / duration;
    let stride = move |t: f64| PI * 2.0 * t / duration;
    let fast = speed > 6.0;
    let mut sway: Vec<(&str, Sway)> = Vec::new();
    for &name in names {
        let digit = |prefix: &str| -> Option<u32> {
            name.strip_prefix(prefix)
                .and_then(|r| r.chars().next())
                .and_then(|c| c.to_digit(10))
        };
        if let Some(rest) = name
            .strip_prefix("fore_0")
            .or_else(|| name.strip_prefix("hind_0"))
        {
            let fore = name.starts_with("fore");
            let mut parts = rest.split('_');
            let (Some(n), Some(side)) = (parts.next(), parts.next()) else {
                continue;
            };
            if speed == 0.0 {
                continue;
            }
            let phase = match (fast, fore, side) {
                (true, false, "l") => 0.0,
                (true, false, _) => 0.08,
                (true, true, "l") => 0.5,
                (true, true, _) => 0.58,
                (false, false, "l") => 0.0,
                (false, true, "l") => 0.25,
                (false, false, _) => 0.5,
                (false, true, _) => 0.75,
            };
            let a = stride(0.0) + PI * 2.0 * phase;
            let (swing, lift) = if fast { (0.6, 1.1) } else { (0.32, 0.7) };
            let n = n.to_string();
            sway.push((
                name,
                Box::new(move |t| {
                    let turn = stride(t) + a;
                    let fold = lift * (-turn.cos()).max(0.0);
                    if n == "1" {
                        [swing * turn.sin() - if fore { 0.0 } else { 0.3 * fold }, 0.0, 0.0]
                    } else if n == "2" {
                        [if fore { 1.1 * fold } else { -0.8 * fold }, 0.0, 0.0]
                    } else {
                        [if fore { 0.6 * fold } else { 0.9 * fold }, 0.0, 0.0]
                    }
                }),
            ));
            continue;
        }
        if let Some(i) = digit("lower_0") {
            let i = f64::from(i);
            let amount = if speed != 0.0 { 0.18 } else { 0.06 };
            sway.push((
                name,
                Box::new(move |t| {
                    let at = if speed != 0.0 { stride(t) * 2.0 } else { w(t) };
                    [
                        0.0,
                        if i > 2.0 {
                            amount * (at - 0.9 * i).sin()
                        } else {
                            0.0
                        },
                        0.0,
                    ]
                }),
            ));
            continue;
        }
        if let Some(i) = digit("horsetail_0") {
            let i = f64::from(i);
            sway.push((
                name,
                Box::new(move |t| [if fast { -0.5 } else { 0.0 }, 0.1 * (w(t) - 0.6 * i).sin(), 0.0]),
            ));
            continue;
        }
        if let Some(i) = digit("tail_0") {
            let i = f64::from(i);
            sway.push((name, Box::new(move |t| [0.0, 0.12 * (w(t) - 0.6 * i).sin(), 0.0])));
        }
        if let Some(n) = digit("wing_0") {
            let x = if name.ends_with("_l") { 1.0 } else { -1.0 };
            let breathe_by =
                x * if n == 1 { 0.06 } else { 0.03 } * if folded && open == 0.0 { 0.2 } else { 1.0 };
            let (lift, turn) = match n {
                1 => (0.9, 0.55),
                2 => (0.45, 0.0),
                3 => (0.2, 0.0),
                4 => (0.15, 0.0),
                5 => (-0.65, 0.0),
                _ => (-1.45, 0.0),
            };
            sway.push((
                name,
                Box::new(move |t| [0.0, x * turn * open, breathe_by * w(t).sin() + x * lift * open]),
            ));
        }
    }
    sway
}

/// The kinds of melee swing an ability can look like, each its own role, and the plain swing a
/// body plays for one it has no clip for.
pub const SWINGS: [(&str, &str); 9] = [
    ("stab", "attack"),
    ("kick", "attack"),
    ("spinningKick", "attack"),
    ("punch", "attack"),
    ("offhandAttack", "attack"),
    ("dualAttack", "attack"),
    ("spinningAttack", "bigAttack"),
    ("shieldBash", "bigAttack"),
    ("groundSlam", "bigAttack"),
];

/// The plain swing `role` is, `attack` or `bigAttack`, or None for a role that's no swing.
pub fn plain_swing(role: &str) -> Option<&'static str> {
    match role {
        "attack" => Some("attack"),
        "bigAttack" => Some("bigAttack"),
        _ => SWINGS
            .iter()
            .find(|(kind, _)| *kind == role)
            .map(|(_, plain)| *plain),
    }
}

/// What a creature does, each played by one of its clips.
pub const ROLES: [&str; 16] = [
    "idle",
    "walk",
    "run",
    "fly",
    "attack",
    "bigAttack",
    "cast",
    "shoot",
    "breath",
    "battleCry",
    "hit",
    "death",
    "yield",
    "pray",
    "windup",
    "released",
];

/// The kind of attacks a weapon makes (weapons.js's attackGroup).
pub fn attack_group(weapon: &str) -> &'static str {
    match weapon {
        "sword" | "axe" | "mace" | "dagger" | "fist" | "wand" => "oneHanded",
        "greatsword" | "greataxe" | "maul" | "polearm" | "staff" => "twoHanded",
        "bow" => "bow",
        "crossbow" | "gun" => "firearm",
        "thrown" => "thrown",
        _ => "unarmed",
    }
}

/// The clip for each role a humanoid's look plays, by role (animations.js's roleClips): its
/// attacks go with how its weapon attacks, empty-handed with claws it tears, and a shambling one
/// stands, walks and runs as a zombie does. Each kind of swing has its own clip where one fits
/// what it holds (`swing_clips`). A role it has no clip for isn't there.
pub fn role_clips(look: &Look) -> HashMap<&'static str, &'static str> {
    let group = attack_group(&look.weapon);
    let (attack, big, shoot) = if group == "unarmed" && look.unarmed == "claw" {
        ("Zombie_Scratch", "Zombie_Scratch", None)
    } else {
        match group {
            "oneHanded" => ("Sword_Attack", "Sword_Regular_B", None),
            "twoHanded" => ("TwoHand_Strike", "TwoHand_Sweep", None),
            "bow" => ("Bow_Shoot", "Bow_Shoot", Some("Bow_Shoot")),
            "firearm" => ("Firearm_Shoot", "Firearm_Shoot", Some("Firearm_Shoot")),
            "thrown" => ("OverhandThrow", "OverhandThrow", Some("OverhandThrow")),
            _ => ("Punch_Jab", "Punch_Cross", None),
        }
    };
    let (idle, walk, run) = if look.gait == "shamble" {
        ("Zombie_Idle_Loop", "Zombie_Walk_Fwd_Loop", "Zombie_Walk_Fwd_Loop")
    } else {
        ("Idle_Loop", "Walk_Loop", "Run_Fwd_Loop")
    };
    let mut roles = HashMap::from([
        ("idle", idle),
        ("walk", walk),
        ("run", run),
        ("attack", attack),
        ("bigAttack", big),
        ("cast", "Spell_Simple_Shoot"),
        ("battleCry", "Battle_Cry"),
        ("hit", "Hit_Chest"),
        ("death", "Death01"),
        ("yield", "Kneel_Yield"),
        ("pray", "Pray"),
    ]);
    if let Some(shoot) = shoot {
        roles.insert("shoot", shoot);
    }
    if !(group == "unarmed" && look.unarmed == "claw") {
        roles.extend(swing_clips(group, &look.offhand));
    }
    match group {
        "oneHanded" => {
            roles.insert("windup", "Sword_Idle");
            roles.insert("ready", "Sword_Idle");
        }
        "twoHanded" => {
            roles.insert("windup", "TwoHand_Windup_Loop");
            roles.insert("released", "TwoHand_Sweep_Release");
            roles.insert("ready", "TwoHand_Idle_Loop");
        }
        _ => {}
    }
    roles
}

/// The clip for each kind of swing (SWINGS) a person plays with weapons of attack group `group`
/// and `offhand` in the other hand. A stab thrusts the weapon, a spinning attack spins with it, or
/// with both weapons in hand, and a slam strikes the ground with it or the right fist. A punch
/// with a weapon in hand comes from the left fist. Anyone kicks, and one with a shield shoves
/// with it. A kind without a clip here plays its plain swing.
fn swing_clips(group: &str, offhand: &str) -> Vec<(&'static str, &'static str)> {
    let dual = matches!(offhand, "sword" | "axe" | "mace" | "dagger" | "fist");
    let mut clips = vec![("kick", "Kick_Front")];
    clips.extend(match group {
        "oneHanded" => vec![
            ("stab", "Sword_Stab"),
            ("spinningAttack", if dual { "Dual_Spin" } else { "Sword_Spin" }),
            ("groundSlam", "Sword_Slam"),
            ("punch", "Punch_Offhand"),
        ],
        "twoHanded" => vec![
            ("stab", "TwoHand_Thrust"),
            ("spinningAttack", "TwoHand_Spin"),
            ("groundSlam", "TwoHand_Slam"),
            ("punch", "Punch_Offhand"),
        ],
        "unarmed" => vec![("spinningAttack", "Punch_Spin"), ("groundSlam", "Punch_Slam")],
        _ => vec![],
    });
    if offhand == "shield" {
        clips.push(("shieldBash", "Shield_Shove"));
    }
    clips
}

/// How fast to play a clip that moves along the ground so a character's feet keep pace with it
/// going `speed` ft a second, and don't slide: 1 for a clip that doesn't move.
pub fn stride_rate(clip: &Clip, rig: &Rig, speed: f64) -> f64 {
    let ground = clip.speed * rig.scale;
    if ground > 0.0 { speed / ground } else { 1.0 }
}

impl Rig {
    /// Clip `name` of `model` made for this rig, or None where the model hasn't got it: its turns
    /// and sizes as the model has them, and its bones' places moved from their rest as the
    /// model's are, by this rig's size against the model's.
    pub fn model_clip(&self, model: &super::gltf::Model, name: &str) -> Option<Clip> {
        let sampled = model.clips.iter().find(|c| c.name == name)?;
        let notes = &model.extras["clips"][name];
        let breath = notes["breath"]
            .as_array()
            .filter(|b| b.len() == 2)
            .map(|b| [0, 1].map(|k| b[k].as_f64().unwrap_or(0.0)));
        let by = self.scale / model.extras["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0);
        let at = |i: usize| DVec3::from(model.bones[i].at);
        let rest = |i: usize| {
            let parent = model.bones[i]
                .parent
                .as_deref()
                .and_then(|p| model.bones.iter().position(|b| b.name == p));
            parent.map_or(at(i), |p| at(i) - at(p))
        };
        let mut turns = Vec::new();
        let mut stretches = Vec::new();
        let mut places = Vec::new();
        for (b, bone) in model.bones.iter().enumerate() {
            let Some(i) = self.index(&bone.name) else {
                continue;
            };
            if let Some(r) = sampled.rotations.get(b).filter(|r| !r.is_empty()) {
                // Each turn on the same side as the frame before's, so they blend the short way.
                let mut kept: Vec<[f32; 4]> = Vec::with_capacity(r.len());
                for q in r {
                    let flip = kept
                        .last()
                        .is_some_and(|l| l[0] * q[0] + l[1] * q[1] + l[2] * q[2] + l[3] * q[3] < 0.0);
                    kept.push(if flip { q.map(|v| -v) } else { *q });
                }
                turns.push((i, Track::Turn(kept)));
            }
            if let Some(s) = sampled.scales.get(b).filter(|s| !s.is_empty()) {
                stretches.push((i, Track::Stretch(s.clone())));
            }
            if let Some(t) = sampled.translations.get(b).filter(|t| !t.is_empty()) {
                let (from, to) = (rest(b), self.offset(i));
                let moved = t
                    .iter()
                    .map(|p| {
                        let p = (DVec3::from(p.map(f64::from)) - from) * by + to;
                        [p.x as f32, p.y as f32, p.z as f32]
                    })
                    .collect();
                places.push((i, Track::Place(moved)));
            }
        }
        turns.extend(stretches);
        turns.extend(places);
        Some(Clip {
            name: name.to_string(),
            duration: sampled.times.last().map_or(0.0, |t| f64::from(*t)),
            speed: notes["speed"].as_f64().unwrap_or(0.0),
            breath,
            times: sampled.times.clone(),
            tracks: turns,
        })
    }
}

/// The clip `model` plays for each role it has one for, as its extras' `roles` name them, or
/// None where it names none.
pub fn model_roles(model: &super::gltf::Model) -> Option<Vec<(String, String)>> {
    let roles = model.extras["roles"].as_object()?;
    Some(
        roles
            .iter()
            .filter_map(|(role, clip)| Some((role.clone(), clip.as_str()?.to_string())))
            .collect(),
    )
}

/// The clip for each creature role (clips.rs's ROLES) a look plays on its frame, None where it
/// has none, in the order the frame gives them.
pub type Roles = Vec<(&'static str, Option<&'static str>)>;

/// The clip a role plays, if the roles give one.
pub fn role(roles: &Roles, role: &str) -> Option<&'static str> {
    roles.iter().find(|(r, _)| *r == role).and_then(|(_, c)| *c)
}
