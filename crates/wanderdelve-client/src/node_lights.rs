//! What points out gathering nodes, as the old client's `play/gatherNodes.js` has it: a tall
//! column of light over each a status reveals from farther off than you'd see it, in its
//! profession's color, and gold motes rising off those near you that you can gather, so a small
//! herb shows in the grass.

use std::collections::HashMap;

use glam::{Mat4, Vec3};
use wanderdelve_protocol::messages::GatherNode;
use wanderdelve_render::Camera;
use wanderdelve_render::shapes::{Geometry, Shape, ShapeLook};

use crate::clickables::Standing;
use crate::cursors::Kind;
use crate::glows::facing_disc;

/// How high a column stands over the ground and how far it goes into it, so it has no end you can
/// see on a slope, in feet, and how much of its length fades at each end.
const COLUMN_FT: f32 = 120.0;
const SUNK_FT: f32 = 20.0;
const COLUMN_FADE: f32 = 0.14;
/// How far across one is, in feet, and the least share of the view's height it's drawn across.
const COLUMN_ACROSS_FT: f32 = 2.4;
const LEAST_SHARE: f32 = 0.004;
const COLUMN_OPACITY: f32 = 0.45;

/// How many motes rise off a node, how high, in how many seconds, how far round it they turn and
/// how far across each is, in feet.
const MOTES: usize = 16;
const RISE_FT: f32 = 4.5;
const RISE_S: f64 = 1.8;
const TURN_FT: f32 = 0.7;
const MOTE_FT: f32 = 0.45;
const GOLD: [f32; 3] = [1.0, 0.84, 0.38];

/// The columns over revealed nodes, with the ground's height under each as it was first found.
#[derive(Debug, Default)]
pub struct Columns(HashMap<String, Option<f64>>);

impl Columns {
    /// A column over each revealed one of `nodes`, seen from `camera`, on the ground as
    /// `height_at` gives it.
    pub fn shapes(
        &mut self,
        nodes: &[GatherNode],
        camera: &Camera,
        height_at: impl Fn(f64, f64) -> Option<f64>,
    ) -> Vec<Shape> {
        let revealed = || nodes.iter().filter(|n| n.revealed);
        self.0.retain(|key, _| revealed().any(|n| n.key == *key));
        revealed()
            .filter_map(|n| {
                let [x, z] = n.at;
                let foot = match n.y {
                    Some(y) => y,
                    None => (*self.0.entry(n.key.clone()).or_insert_with(|| height_at(x, z)))?,
                };
                let foot = glam::DVec3::new(x, foot, z).as_vec3();
                Some(column(foot, color(&n.profession), camera))
            })
            .collect()
    }
}

/// The color of `profession`'s columns.
fn color(profession: &str) -> [f32; 3] {
    match profession {
        "mining" => [1.0, 0.627, 0.251],
        "herbalism" => [0.439, 0.878, 0.376],
        _ => [1.0, 0.878, 0.439],
    }
}

fn column(foot: Vec3, color: [f32; 3], camera: &Camera) -> Shape {
    let view_ft = 2.0 * camera.at.distance(foot) * (camera.fov.to_radians() / 2.0).tan();
    let half = COLUMN_ACROSS_FT.max(view_ft * LEAST_SHARE) / 2.0;
    let model = Mat4::from_translation(foot - Vec3::Y * SUNK_FT)
        * Mat4::from_scale(Vec3::new(half, COLUMN_FT + SUNK_FT, half));
    let [r, g, b] = color;
    Shape {
        geometry: Geometry::Cylinder,
        look: ShapeLook {
            model: model.to_cols_array_2d(),
            color: [r, g, b, COLUMN_OPACITY],
            // It only adds light.
            hot: [r, g, b, 0.0],
            repeat_scroll: [1.0, 1.0, 0.0, 0.0],
            play: [0.0, COLUMN_FADE, 0.0, 0.0],
            misc: [0.0, 0.0, 1.0, 0.0],
        },
    }
}

/// The motes rising off those of `standing` that are nodes you can gather, seen from `camera` at
/// `now` seconds.
pub fn motes(standing: &[Standing], camera: &Camera, now: f64) -> Vec<Shape> {
    standing
        .iter()
        .filter(|s| s.clickable.pointer == Some(Kind::Gather))
        .flat_map(|s| {
            let [x, middle, z] = s.middle;
            let foot = glam::DVec3::new(x, middle - s.height / 2.0, z).as_vec3();
            (0..MOTES).map(move |i| mote(foot, i, camera, now))
        })
        .collect()
}

/// Mote `i` of a node at `foot`: it climbs in a slow spiral, drawing in, brightens and fades out
/// at the top, then starts again.
fn mote(foot: Vec3, i: usize, camera: &Camera, now: f64) -> Shape {
    // Each starts round the circle, turns and stands off by its own, the same every time.
    let own = |salt: f64| ((i as f64 + 1.0) * salt).fract();
    let up = (now / RISE_S + i as f64 / MOTES as f64).fract();
    let angle = own(0.618) * std::f64::consts::TAU + now * (0.6 + 0.8 * own(0.755));
    let out = TURN_FT * (0.4 + 0.6 * own(0.57) as f32) * (1.0 - 0.5 * up as f32);
    let at = foot
        + Vec3::new(
            angle.cos() as f32 * out,
            up as f32 * RISE_FT,
            angle.sin() as f32 * out,
        );
    let opacity = (std::f64::consts::PI * up).sin() as f32;
    facing_disc(at, MOTE_FT, GOLD, opacity, camera)
}
