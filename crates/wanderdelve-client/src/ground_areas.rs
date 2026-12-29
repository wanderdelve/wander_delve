//! The effect areas on the ground round you, as the server tells of them, each drawn as a sheet
//! over what it covers (`area_sheet`): a sheet with fainter copies lifted over it and a low
//! curtain round its edges, in one look for an area that harms and another for one that helps.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use wanderdelve_nav::cover::{Cover, Form};
use wanderdelve_protocol::messages::{EffectAreaFromServer, ServerMessage};
use wanderdelve_render::shapes::{Geometry, Mesh, Shape, ShapeLook, repeating_layer};

use crate::area_sheet::{self, Sheet};

/// How near you an area has to be to be drawn, past its own radius, in feet.
pub const SEEN_FT: f64 = 150.0;

/// How far an area that moves goes before its sheet's built again, in feet, and how often at most.
const REBUILD_FT: f64 = 0.5;
const REBUILD_EVERY: f64 = 0.2;

/// How high the sheet's fainter copies lie over it, in feet, and how opaque each is, the sheet's
/// own first.
const LIFTS_FT: [f32; 4] = [0.0, 0.33, 0.66, 1.0];
const OPACITIES: [f32; 4] = [0.32, 0.2, 0.12, 0.06];
const CURTAIN_OPACITY: f32 = 0.6;

/// How opaque an area's drawn while it warns, flat, and its sweeps: at how many seconds left each
/// sweeps out, for how long, and how opaque.
const WARNING_OPACITY: f32 = 0.08;
const SWEEPS: [(f64, f64); 3] = [(2.0, 0.2), (1.0, 0.1), (0.5, 0.05)];
const SWEEP_OPACITY: f32 = 0.3;

/// The colours of an area that harms and of one that helps, sRGB, and the colour their brightest
/// parts go toward.
const HARMFUL: [f32; 3] = [0.9, 0.14, 0.06];
const HARMFUL_HOT: [f32; 3] = [1.0, 0.45, 0.2];
const HELPFUL: [f32; 3] = [0.2, 0.75, 0.9];
const HELPFUL_HOT: [f32; 3] = [0.75, 1.0, 1.0];

/// An area's sheet as last built, round where, and when.
struct Built {
    at: [f64; 3],
    when: f64,
    floor: Arc<Mesh>,
    curtain: Arc<Mesh>,
}

/// An area as last heard, when, and its sheet.
struct Shown {
    area: EffectAreaFromServer,
    heard: f64,
    built: Option<Built>,
}

/// The areas on the ground heard of, by id.
#[derive(Default)]
pub struct GroundAreas {
    shown: BTreeMap<i64, Shown>,
}

impl GroundAreas {
    /// Takes in what the server said, at `now`.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::EffectArea(m) => {
                self.shown.insert(
                    m.id,
                    Shown {
                        area: m.clone(),
                        heard: now,
                        built: None,
                    },
                );
            }
            ServerMessage::EffectAreaGone(m) => {
                self.shown.remove(&m.id);
            }
            ServerMessage::Welcome(_) => self.shown.clear(),
            _ => {}
        }
    }

    /// How many areas are on the ground.
    pub fn len(&self) -> usize {
        self.shown.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// The shapes the areas near `you` are drawn as at `now`: `unit_at` says where a unit an area
    /// moves with is, and `surfaces` the heights of what faces up at (x, z).
    pub fn shapes(
        &mut self,
        you: [f64; 3],
        now: f64,
        unit_at: &dyn Fn(i64) -> Option<[f64; 3]>,
        surfaces: &dyn Fn(f64, f64) -> Vec<f64>,
    ) -> Vec<Shape> {
        self.shown
            .retain(|_, s| s.area.lasts <= 0.0 || now < s.heard + s.area.lasts);
        let mut out = Vec::new();
        for s in self.shown.values_mut() {
            let a = &s.area;
            let center = (a.follows != 0)
                .then(|| unit_at(a.follows))
                .flatten()
                .unwrap_or(a.at);
            if (center[0] - you[0]).hypot(center[2] - you[2]) > SEEN_FT + a.radius {
                continue;
            }
            let stale = match &s.built {
                None => true,
                Some(Built { at, when, .. }) => {
                    let moved = (at[0] - center[0]).hypot(at[2] - center[2]) + (at[1] - center[1]).abs();
                    moved > REBUILD_FT && now - when >= REBUILD_EVERY
                }
            };
            if stale {
                let Sheet { floor, curtain } = area_sheet::build(&cover_of(a, center), surfaces);
                s.built = Some(Built {
                    at: center,
                    when: now,
                    floor: Arc::new(floor),
                    curtain: Arc::new(curtain),
                });
            }
            let Some(Built { floor, curtain, .. }) = &s.built else {
                continue;
            };
            let left = s.heard + a.warning - now;
            if left > 0.0 {
                out.extend(warning(a, center, floor, left, now as f32));
            } else {
                out.extend(looks(a, floor, curtain, now as f32));
            }
        }
        out
    }
}

/// The shapes an area that's still to land is drawn as, `left` seconds before it does: its sheet
/// flat and faint, and a brighter copy sweeping out from its middle, or from its axis for a line
/// or tube, at each of SWEEPS.
fn warning(
    a: &EffectAreaFromServer,
    center: [f64; 3],
    floor: &Arc<Mesh>,
    left: f64,
    seconds: f32,
) -> Vec<Shape> {
    let mut out = looks(a, floor, &Arc::new(Mesh::default()), seconds);
    out.truncate(1);
    let Some(faint) = out.first_mut() else {
        return out;
    };
    faint.look.color[3] = WARNING_OPACITY;
    let Some(t) = SWEEPS
        .iter()
        .find(|(at, long)| left <= *at && left > at - long)
        .map(|(at, long)| (at - left) / long)
    else {
        return out;
    };
    let cover = cover_of(a, center);
    let axis = matches!(cover.form, Form::Line | Form::Tube);
    let reach = if axis { cover.width / 2.0 } else { cover.radius };
    // How far out a point is: from the axis, or from the middle.
    let gap = |p: [f32; 3]| {
        let (dx, dz) = (f64::from(p[0]) - center[0], f64::from(p[2]) - center[2]);
        if axis {
            (dx * cover.dir[1] - dz * cover.dir[0]).abs()
        } else {
            dx.hypot(dz)
        }
    };
    let within = reach * t;
    let mut swept = Mesh {
        corners: floor.corners.clone(),
        triangles: Vec::new(),
    };
    for tri in floor.triangles.chunks(3) {
        if tri
            .iter()
            .all(|&i| gap(floor.corners[i as usize].place) <= within)
        {
            swept.triangles.extend_from_slice(tri);
        }
    }
    if !swept.triangles.is_empty() {
        let mut sweep = out[0].clone();
        sweep.geometry = Geometry::Mesh(Arc::new(swept));
        sweep.look.color[3] = SWEEP_OPACITY;
        out.push(sweep);
    }
    out
}

/// What an area covers with its middle at `center`.
pub fn cover_of(a: &EffectAreaFromServer, center: [f64; 3]) -> Cover {
    let form = match a.form.as_str() {
        "" if a.line => Form::Line,
        name => Form::named(name),
    };
    Cover {
        form,
        center,
        radius: a.radius,
        width: a.width,
        dir: a.dir,
        height: a.height,
        cone: a.cone,
    }
}

/// The colour an area's drawn in, sRGB, and the colour its brightest parts go toward: its own, or
/// the standard one for harm or help.
pub fn colors(a: &EffectAreaFromServer) -> ([f32; 3], [f32; 3]) {
    let own = a.color.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| {
        let channel = |i: usize| {
            u8::from_str_radix(&h[i..i + 2], 16)
                .ok()
                .map(|c| f32::from(c) / 255.0)
        };
        Some([channel(0)?, channel(2)?, channel(4)?])
    });
    match own {
        // Its brightest parts toward white.
        Some(c) => (c, c.map(|v| v + (1.0 - v) * 0.6)),
        None if a.harmful => (HARMFUL, HARMFUL_HOT),
        None => (HELPFUL, HELPFUL_HOT),
    }
}

/// The repeating texture an area's look is drawn with.
pub fn texture(a: &EffectAreaFromServer) -> &'static str {
    match a.look.as_str() {
        "flames" => "energy",
        "mist" => "swirl",
        "sparks" => "motes",
        "ripples" => "ripple",
        _ if a.harmful => "energy",
        _ => "swirl",
    }
}

/// The shapes a sheet's drawn as: the sheet and its lifted copies, and its curtain.
fn looks(a: &EffectAreaFromServer, floor: &Arc<Mesh>, curtain: &Arc<Mesh>, seconds: f32) -> Vec<Shape> {
    let (color, hot) = colors(a);
    let [r, g, b] = color;
    let [hr, hg, hb] = hot;
    let layer = repeating_layer(texture(a)) as f32;
    let mut out: Vec<Shape> = LIFTS_FT
        .iter()
        .zip(OPACITIES)
        .filter(|_| !floor.triangles.is_empty())
        .map(|(&lift, opacity)| Shape {
            geometry: Geometry::Mesh(floor.clone()),
            look: ShapeLook {
                model: Mat4::from_translation(Vec3::Y * lift).to_cols_array_2d(),
                color: [r, g, b, opacity],
                hot: [hr, hg, hb, 0.5],
                // Drifting slowly, each copy a little faster than the one under it.
                repeat_scroll: [1.0, 1.0, 0.04 + lift * 0.03, 0.02],
                play: [seconds, 0.0, 0.0, 0.0],
                misc: [1.0, layer, 0.0, 0.0],
            },
        })
        .collect();
    if !curtain.triangles.is_empty() {
        out.push(Shape {
            geometry: Geometry::Mesh(curtain.clone()),
            look: ShapeLook {
                model: Mat4::IDENTITY.to_cols_array_2d(),
                color: [r, g, b, CURTAIN_OPACITY],
                hot: [hr, hg, hb, 0.5],
                repeat_scroll: [1.0, 1.0, 0.0, 0.3],
                play: [seconds, 0.5, 0.0, 0.0],
                misc: [0.0, layer, 0.0, 0.0],
            },
        });
    }
    out
}
