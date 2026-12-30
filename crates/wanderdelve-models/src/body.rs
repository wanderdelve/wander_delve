//! A body's mesh as the game draws it: its bones and each corner's place, color, bones, paint
//! and the rest the shader reads, whether a model was put together into it or a builder made it.

use super::math::V3;
use super::mesh::Paint;
use super::paint::Painter;

/// A bone of the skeleton: its name, its parent's, and its place in the bind pose.
#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<String>,
    pub at: V3,
}

/// A body's mesh: one entry per corner of each triangle, so each face keeps its own flat color.
/// `skin_index` and `skin_weight` give each corner four bones (indices into `bones`) and how much
/// each carries; `mail` is 1 on chain mail. `scale` is how big the body is against a 6ft one, for
/// moving its clips; `glow` is whether it shines by itself, its colors the
/// same in any light (never, for these).
#[derive(Debug, Clone, PartialEq)]
pub struct BodyMesh {
    pub bones: Vec<Bone>,
    pub positions: Vec<f32>,
    pub colors: Vec<f32>,
    pub skin_index: Vec<u16>,
    pub skin_weight: Vec<f32>,
    pub mail: Vec<f32>,
    /// Up to two marks the shader draws over a corner's faces, by its place, each packed as
    /// `ShaderMark::packed` gives it; none where it's empty.
    pub patterns: Vec<[[u32; 4]; 2]>,
    /// Where each corner sits for the shader's marks, three numbers a corner, when that isn't
    /// where it rests: a serpent's body laid out straight along its spine, so bands ring it.
    pub pattern_at: Vec<f32>,
    pub scale: f64,
    pub glow: bool,
    /// The corners that shine by themselves, as a monster's eyes do, by their place; none where
    /// it's empty.
    pub glows: Vec<bool>,
    /// The corners on a flowing surface, as flames are, by their place; none where it's empty.
    /// Each is its surface (0 none, 1 flame, 2 lava), how far round its tube (0 to 1), how far
    /// along in feet, the share of the way to its tip, how far its tip sways in feet, and a seed.
    pub flows: Vec<[f32; 6]>,
    /// The corners colored from the skin, darkened, for lips and scars, that the old client left
    /// with no color, by their place.
    pub tinted: Vec<usize>,
    /// Each corner's part (hair, ears, armor:chest, a limb's tube), as its place in `part_names`.
    pub parts: Vec<u16>,
    pub part_names: Vec<String>,
    /// Each corner's paint before any wear, as its place in `paint_list`, and the wear on it as
    /// it was made, one more than its place in `wear_list` (0 for none): what painting it again
    /// needs.
    pub paints: Vec<u16>,
    pub paint_list: Vec<super::mesh::Paint>,
    /// What a paint in `paint_list` carries besides its area and tone, by place: the marks a body
    /// draws of its own, as a fish's bars, and an area to paint plain where the coloration
    /// patches it. Null for none, and empty where no paint carries anything.
    pub paint_notes: Vec<serde_json::Value>,
    pub wears: Vec<u16>,
    pub wear_list: Vec<super::mesh::Wear>,
    /// For a creature on a frame, what its painter was made from besides the look.
    pub frame_painting: Option<super::paint::FramePainting>,
}

impl BodyMesh {
    /// Its corners' colors painted again by `painter` from each corner's paint, at its face's
    /// middle as it stands now, as the builder painted them: what a mesh read from a file is
    /// painted by. Wear isn't put on.
    pub fn painted_by(&self, painter: &Painter) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.colors.len());
        for face in 0..self.positions.len() / 9 {
            let corner = |k: usize| {
                let i = (face * 3 + k) * 3;
                [0, 1, 2].map(|j| f64::from(self.positions[i + j]))
            };
            let mid = super::math::middle(&[corner(0), corner(1), corner(2)]);
            for k in 0..3 {
                let rgb = match &self.paint_list[self.paints[face * 3 + k] as usize] {
                    Paint::Rgb(c) => *c,
                    Paint::Area(area, tone) => painter.paint(area, *tone, mid),
                    Paint::Tinted(area, shares) => {
                        let c = painter.paint(area, 1.0, mid);
                        [0, 1, 2].map(|i| super::math::js_min(c[i] * shares[i], 1.0))
                    }
                };
                out.extend(rgb.map(|v| v as f32));
            }
        }
        out
    }
}

/// A bone's corners carried in a hand, as a headless body carries its head: every corner a bone
/// or one below it moves most, moved so the bone's place, `up` feet above it, sits `reach` feet on
/// past the hand along its forearm and `out` feet ahead of it, and held to the hand alone.
#[derive(Debug, Clone, PartialEq)]
pub struct Carry {
    pub bone: String,
    pub hand: String,
    pub reach: f64,
    pub out: f64,
    pub up: f64,
}

impl Carry {
    /// A carry as a model keeps it: `{"bone", "hand", "reach", "out", "up"}`.
    pub fn from_value(v: &serde_json::Value) -> Option<Carry> {
        Some(Carry {
            bone: v["bone"].as_str()?.to_string(),
            hand: v["hand"].as_str()?.to_string(),
            reach: v["reach"].as_f64()?,
            out: v["out"].as_f64()?,
            up: v["up"].as_f64()?,
        })
    }

    /// The carry as a model keeps it.
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::json!({
            "bone": self.bone,
            "hand": self.hand,
            "reach": self.reach,
            "out": self.out,
            "up": self.up,
        })
    }
}

impl BodyMesh {
    /// Its corners `carry` takes moved into its hand. Nothing moves where it lacks either bone or
    /// the hand's parent.
    pub fn carry(&mut self, carry: &Carry) {
        let find = |name: &str| self.bones.iter().position(|b| b.name == name);
        let (Some(bone), Some(hand)) = (find(&carry.bone), find(&carry.hand)) else {
            return;
        };
        let Some(arm) = self.bones[hand].parent.as_deref().and_then(find) else {
            return;
        };
        let (h, a) = (self.bones[hand].at, self.bones[arm].at);
        let fore = super::math::norm(super::math::sub(h, a));
        let at = super::math::add(
            super::math::add(h, super::math::mul(fore, carry.reach)),
            [0.0, 0.0, carry.out],
        );
        let from = super::math::add(self.bones[bone].at, [0.0, carry.up, 0.0]);
        let by = super::math::sub(at, from).map(|v| v as f32);
        // The bone and every bone below it.
        let below: Vec<bool> = (0..self.bones.len())
            .map(|i| {
                let mut at = Some(i);
                while let Some(b) = at {
                    if b == bone {
                        return true;
                    }
                    at = self.bones[b].parent.as_deref().and_then(find);
                }
                false
            })
            .collect();
        for c in 0..self.positions.len() / 3 {
            let most = (0..4)
                .max_by(|&x, &y| self.skin_weight[c * 4 + x].total_cmp(&self.skin_weight[c * 4 + y]))
                .unwrap_or(0);
            if !below
                .get(self.skin_index[c * 4 + most] as usize)
                .copied()
                .unwrap_or(false)
            {
                continue;
            }
            for k in 0..3 {
                self.positions[c * 3 + k] += by[k];
            }
            self.skin_index[c * 4..c * 4 + 4].copy_from_slice(&[hand as u16, 0, 0, 0]);
            self.skin_weight[c * 4..c * 4 + 4].copy_from_slice(&[1.0, 0.0, 0.0, 0.0]);
        }
    }
}
