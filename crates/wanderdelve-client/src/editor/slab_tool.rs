//! The Slab tool, as the old browser editor drew slabs: a floor dragged corner to corner, square to
//! the way the camera looks; a polygon floor clicked out corner by corner, level with where it
//! started; a ramp's bottom edge dragged, then its top edge; or a flight's bottom edge dragged,
//! then its top edge pointed at and clicked. Corners snap to slabs' corners near them on the
//! screen, or else their edges, and a floor started from a floor's is flush with it.

use serde_json::{Value, json};
use wanderdelve_edit::slab_shapes::{SlabShape, Stuff};
use wanderdelve_edit::slabs::Draw;

use super::view::{View, distance};

type Vec3 = [f64; 3];

/// How near a slab's corner, on the screen, a point snaps to it, points.
pub const SNAP_CORNER_PX: f32 = 12.0;
/// How near a slab's edge, the same.
pub const SNAP_EDGE_PX: f32 = 8.0;
/// How near a polygon's first corner a click closes it, points.
pub const CLOSE_PX: f32 = 12.0;
/// How short an edge drawn is let go as no edge, ft.
const SHORTEST_FT: f64 = 0.5;
/// How thick a slab can be, ft.
pub const THICKNESS_FT: [f64; 2] = [0.1, 16.0];

/// What the Slab tool draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Floor,
    Polygon,
    Ramp,
    Stairs,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Floor, Mode::Polygon, Mode::Ramp, Mode::Stairs];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Floor => "Floor",
            Mode::Polygon => "Polygon",
            Mode::Ramp => "Slab ramp",
            Mode::Stairs => "Stairs",
        }
    }

    /// How it's drawn, said over the view.
    pub fn tip(self) -> &'static str {
        match self {
            Mode::Floor => "Drag a floor from corner to corner  ·  Esc drops it",
            Mode::Polygon => {
                "Click a floor's corners in turn, then its first again or Enter  ·  Esc drops it"
            }
            Mode::Ramp => "Drag a ramp's bottom edge, then drag its top edge  ·  Esc drops it",
            Mode::Stairs => "Drag a flight's bottom edge, then click where its top reaches  ·  Esc drops it",
        }
    }
}

/// A point the pointer gives: where it is, and whether it snapped to a floor's corner or edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: Vec3,
    pub on_floor: bool,
}

/// How the tool wants the pointer read: onto whatever's under it, onto the level at height `y`
/// (keeping it there even where it snaps, if `keep`), or onto the plane through `at` facing
/// `normal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pointing {
    Hit,
    Level { y: f64, keep: bool },
    Plane { at: Vec3, normal: Vec3 },
}

/// Where a ramp or flight is in its drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Its bottom edge being dragged.
    Base,
    /// Its top edge to come.
    Top,
    /// A ramp's top edge being dragged.
    Topping,
}

/// What's half drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawing {
    /// A floor from corner `a` to `b`, its top `flush` with a floor it started on, its sides
    /// square to `yaw`.
    Floor { a: Vec3, b: Vec3, flush: bool, yaw: f64 },
    /// A polygon floor's corners at height `y`, the floor's bottom, and the pointer's.
    Polygon {
        y: f64,
        points: Vec<[f64; 2]>,
        to: Option<[f64; 2]>,
    },
    /// A ramp: its bottom edge a to b, and its top edge c to d.
    Ramp {
        phase: Phase,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
    },
    /// A flight: its bottom edge a to b, and how far it runs and rises to its right.
    Stairs {
        phase: Phase,
        a: Vec3,
        b: Vec3,
        run: f64,
        rise: f64,
    },
}

/// The Slab tool's state.
pub struct SlabTool {
    pub mode: Mode,
    /// The surface's preset, and the colour it's tinted, if it is.
    pub surface: String,
    pub tint: Option<[u8; 3]>,
    pub thickness: f64,
    /// Whether corners snap to slabs'.
    pub snapping: bool,
    pub drawing: Option<Drawing>,
}

impl Default for SlabTool {
    fn default() -> Self {
        SlabTool {
            mode: Mode::Floor,
            surface: "floorboards".into(),
            tint: None,
            thickness: 1.0,
            snapping: true,
            drawing: None,
        }
    }
}

fn length(p: Vec3, q: Vec3) -> f64 {
    (q[0] - p[0]).hypot(q[1] - p[1]).hypot(q[2] - p[2])
}

fn sub(p: Vec3, q: Vec3) -> Vec3 {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

fn cross(p: Vec3, q: Vec3) -> Vec3 {
    [
        p[1] * q[2] - p[2] * q[1],
        p[2] * q[0] - p[0] * q[2],
        p[0] * q[1] - p[1] * q[0],
    ]
}

fn dot(p: Vec3, q: Vec3) -> f64 {
    p[0] * q[0] + p[1] * q[1] + p[2] * q[2]
}

impl SlabTool {
    /// What it draws in: its surface, tinted if it is, and thickness.
    pub fn stuff(&self) -> Stuff {
        Stuff {
            thickness: self.thickness.clamp(THICKNESS_FT[0], THICKNESS_FT[1]),
            surface: surface_of(&self.surface, self.tint),
        }
    }

    /// Draws `mode` from now on, dropping what's half drawn.
    pub fn choose(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.drawing = None;
        }
    }

    /// How the pointer's read for what's being drawn.
    pub fn pointing(&self) -> Pointing {
        match &self.drawing {
            None => Pointing::Hit,
            Some(Drawing::Floor { a, .. }) => Pointing::Level { y: a[1], keep: true },
            Some(Drawing::Polygon { y, .. }) => Pointing::Level { y: *y, keep: true },
            Some(Drawing::Stairs {
                phase: Phase::Base,
                a,
                ..
            }) => Pointing::Level { y: a[1], keep: true },
            Some(Drawing::Stairs { .. }) => Pointing::Hit,
            Some(Drawing::Ramp {
                phase: Phase::Base,
                a,
                ..
            }) => Pointing::Level { y: a[1], keep: false },
            Some(Drawing::Ramp {
                phase: Phase::Top, ..
            }) => Pointing::Hit,
            Some(Drawing::Ramp { a, b, c, .. }) => Pointing::Plane {
                at: *a,
                normal: cross(sub(*b, *a), sub(*c, *a)),
            },
        }
    }

    /// The pointer's at `p`: what's being drawn follows it.
    pub fn point(&mut self, p: Point) {
        match &mut self.drawing {
            None => {}
            Some(Drawing::Floor { b, .. }) => *b = p.at,
            Some(Drawing::Polygon { to, .. }) => *to = Some([p.at[0], p.at[2]]),
            Some(Drawing::Ramp { phase, b, d, .. }) => match phase {
                Phase::Base => *b = p.at,
                Phase::Topping => *d = p.at,
                Phase::Top => {}
            },
            Some(Drawing::Stairs {
                phase: Phase::Base,
                b,
                ..
            }) => *b = p.at,
            Some(Drawing::Stairs { a, b, run, rise, .. }) => {
                let width = (b[0] - a[0]).hypot(b[2] - a[2]);
                if width == 0.0 {
                    return;
                }
                // How far the point is across the edge, to the right looking from a to b; to the
                // left, the edge turns round so the flight goes that way.
                let mut across =
                    ((p.at[0] - a[0]) * -(b[2] - a[2]) + (p.at[2] - a[2]) * (b[0] - a[0])) / width;
                if across < 0.0 {
                    std::mem::swap(a, b);
                    across = -across;
                }
                *run = across;
                *rise = p.at[1] - a[1];
            }
        }
    }

    /// A press at `p`, `near_first` if it's near a polygon's first corner on the screen. Gives
    /// what to draw, where it finishes something.
    pub fn press(&mut self, p: Point, near_first: bool) -> Option<Draw> {
        let at = p.at;
        match &mut self.drawing {
            None => {
                self.drawing = Some(match self.mode {
                    Mode::Floor => Drawing::Floor {
                        a: at,
                        b: at,
                        flush: p.on_floor,
                        yaw: 0.0,
                    },
                    // Started from a floor, it's level with it.
                    Mode::Polygon => Drawing::Polygon {
                        y: if p.on_floor { at[1] - self.thickness } else { at[1] },
                        points: vec![[at[0], at[2]]],
                        to: None,
                    },
                    Mode::Ramp => Drawing::Ramp {
                        phase: Phase::Base,
                        a: at,
                        b: at,
                        c: at,
                        d: at,
                    },
                    Mode::Stairs => Drawing::Stairs {
                        phase: Phase::Base,
                        a: at,
                        b: at,
                        run: 0.0,
                        rise: 0.0,
                    },
                });
                None
            }
            Some(Drawing::Polygon { points, .. }) => {
                if points.len() >= 3 && near_first {
                    return self.close();
                }
                points.push([at[0], at[2]]);
                None
            }
            Some(Drawing::Ramp { phase, c, d, .. }) if *phase == Phase::Top => {
                *phase = Phase::Topping;
                (*c, *d) = (at, at);
                None
            }
            Some(Drawing::Stairs {
                phase: Phase::Top, ..
            }) => self.draw(),
            Some(_) => None,
        }
    }

    /// The button's let go. Gives what to draw, where it finishes something.
    pub fn release(&mut self) -> Option<Draw> {
        match &mut self.drawing {
            Some(Drawing::Floor { a, b, .. }) => {
                let small = (b[0] - a[0]).abs().max((b[2] - a[2]).abs()) < SHORTEST_FT;
                let draw = (!small).then(|| self.draw()).flatten();
                self.drawing = None;
                draw
            }
            Some(Drawing::Ramp { phase, a, b, c, d }) => match phase {
                Phase::Base if length(*a, *b) < SHORTEST_FT => {
                    self.drawing = None;
                    None
                }
                Phase::Base => {
                    *phase = Phase::Top;
                    None
                }
                Phase::Topping => {
                    *phase = Phase::Top;
                    (length(*c, *d) >= SHORTEST_FT).then(|| Draw::Ramp {
                        a: *a,
                        b: *b,
                        c: *c,
                        d: *d,
                    })
                }
                Phase::Top => None,
            },
            Some(Drawing::Stairs {
                phase: phase @ Phase::Base,
                a,
                b,
                ..
            }) => {
                if length(*a, *b) < SHORTEST_FT {
                    self.drawing = None;
                } else {
                    *phase = Phase::Top;
                }
                None
            }
            _ => None,
        }
    }

    /// Enter: closes a polygon of three corners or more.
    pub fn close(&mut self) -> Option<Draw> {
        let Some(Drawing::Polygon { points, .. }) = &self.drawing else {
            return None;
        };
        if points.len() < 3 {
            return None;
        }
        let Some(Drawing::Polygon { y, points, .. }) = self.drawing.take() else {
            unreachable!("just matched")
        };
        Some(Draw::Polygon {
            points,
            top: y + self.thickness,
        })
    }

    /// Sets the yaw a floor being dragged is square to.
    pub fn square_to(&mut self, to: f64) {
        if let Some(Drawing::Floor { yaw, .. }) = &mut self.drawing {
            *yaw = to;
        }
    }

    /// What's being drawn as it stands, to show; a polygon to the pointer.
    pub fn draw(&self) -> Option<Draw> {
        match self.drawing.as_ref()? {
            Drawing::Floor { a, b, flush, yaw } => {
                let a = match flush {
                    true => [a[0], a[1] - self.thickness, a[2]],
                    false => *a,
                };
                Some(Draw::Floor { a, b: *b, yaw: *yaw })
            }
            Drawing::Polygon { y, points, to } => {
                let mut points = points.clone();
                points.extend(to.iter().copied());
                (points.len() >= 3).then(|| Draw::Polygon {
                    points,
                    top: y + self.thickness,
                })
            }
            Drawing::Ramp {
                phase: Phase::Topping,
                a,
                b,
                c,
                d,
            } => (length(*c, *d) >= SHORTEST_FT).then_some(Draw::Ramp {
                a: *a,
                b: *b,
                c: *c,
                d: *d,
            }),
            Drawing::Ramp { .. } => None,
            Drawing::Stairs {
                phase: Phase::Top,
                a,
                b,
                run,
                rise,
            } => Some(Draw::Stairs {
                a: *a,
                b: *b,
                run: *run,
                rise: *rise,
                steps: None,
                risers: None,
            }),
            Drawing::Stairs { .. } => None,
        }
    }

    /// The lines to show of what's half drawn and not yet a slab: a ramp's or flight's edges, and
    /// a polygon's corners to the pointer.
    pub fn lines(&self) -> Vec<[Vec3; 2]> {
        match &self.drawing {
            Some(Drawing::Ramp { phase, a, b, c, d }) => {
                let mut out = vec![[*a, *b]];
                if *phase == Phase::Topping {
                    out.push([*c, *d]);
                }
                out
            }
            Some(Drawing::Stairs { a, b, .. }) => vec![[*a, *b]],
            Some(Drawing::Polygon { y, points, to }) => {
                let mut corners: Vec<Vec3> = points.iter().map(|p| [p[0], *y, p[1]]).collect();
                corners.extend(to.iter().map(|p| [p[0], *y, p[1]]));
                corners.windows(2).map(|w| [w[0], w[1]]).collect()
            }
            _ => Vec::new(),
        }
    }

    /// A polygon's first corner, to close it on.
    pub fn first(&self) -> Option<Vec3> {
        match &self.drawing {
            Some(Drawing::Polygon { y, points, .. }) => points.first().map(|p| [p[0], *y, p[1]]),
            _ => None,
        }
    }

    /// The slab drawn's been made: start again.
    pub fn made(&mut self) {
        self.drawing = None;
    }

    /// Escape: drops what's half drawn. Gives whether there was something.
    pub fn escape(&mut self) -> bool {
        self.drawing.take().is_some()
    }
}

/// Whether slab `s` lies near enough flat to be a floor, so slabs started from it sit flush.
pub fn covering(s: &SlabShape) -> bool {
    s.up()[1] > 0.5
}

/// What a point snapped to: where, and whether that's a floor's corner or edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapped {
    pub at: Vec3,
    pub on_floor: bool,
}

/// Point `at` moved onto the corner of `slabs` nearest it on the screen, within SNAP_CORNER_PX, or
/// else their nearest edge, within SNAP_EDGE_PX, kept at its height if `level`. None where there's
/// none near. Upright slabs' bottom corners and edges count too.
pub fn snap(at: Vec3, slabs: &[SlabShape], view: &dyn View, level: bool) -> Option<Snapped> {
    let screen = |p: Vec3| view.screen([p[0], p[2]], p[1]);
    let pointer = screen(at)?;
    let rings: Vec<(Vec<Vec3>, bool)> = slabs
        .iter()
        .flat_map(|s| {
            let floor = covering(s);
            let mut rings = vec![(s.top(), floor)];
            if !floor {
                rings.push((s.bottom(), false));
            }
            rings
        })
        .collect();
    let mut best: Option<(f32, Vec3, bool)> = None;
    let consider = |best: &mut Option<(f32, Vec3, bool)>, d: f32, p: Vec3, floor: bool, within: f32| {
        if d <= within && best.is_none_or(|b| d < b.0) {
            *best = Some((d, p, floor));
        }
    };
    for (ring, floor) in &rings {
        for &corner in ring {
            if let Some(s) = screen(corner) {
                consider(&mut best, distance(s, pointer), corner, *floor, SNAP_CORNER_PX);
            }
        }
    }
    if best.is_none() {
        for (ring, floor) in &rings {
            for (i, &p) in ring.iter().enumerate() {
                let q = ring[(i + 1) % ring.len()];
                let (Some(sp), Some(sq)) = (screen(p), screen(q)) else {
                    continue;
                };
                // The nearest point along the edge on the screen, taken back to the same share
                // of the way along it.
                let along = [sq[0] - sp[0], sq[1] - sp[1]];
                let span = along[0] * along[0] + along[1] * along[1];
                if span == 0.0 {
                    continue;
                }
                let t = (((pointer[0] - sp[0]) * along[0] + (pointer[1] - sp[1]) * along[1]) / span)
                    .clamp(0.0, 1.0);
                let on = [sp[0] + along[0] * t, sp[1] + along[1] * t];
                let t = f64::from(t);
                let point = [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * t);
                consider(&mut best, distance(on, pointer), point, *floor, SNAP_EDGE_PX);
            }
        }
    }
    best.map(|(_, p, on_floor)| Snapped {
        at: if level { [p[0], at[1], p[2]] } else { p },
        on_floor,
    })
}

/// Where the way from `from` along `along` first meets the top of one of `slabs`, how far along it
/// is, and which it is.
pub fn top_hit(slabs: &[SlabShape], from: Vec3, along: Vec3) -> Option<(f64, Vec3, usize)> {
    let mut best: Option<(f64, Vec3, usize)> = None;
    for (index, s) in slabs.iter().enumerate() {
        let normal = s.up();
        let facing = dot(normal, along);
        if facing.abs() < 1e-9 {
            continue;
        }
        let t = dot(normal, sub(s.at, from)) / facing;
        if t <= 0.0 || best.is_some_and(|b| t >= b.0) {
            continue;
        }
        let p = [0, 1, 2].map(|k| from[k] + along[k] * t);
        if s.span_at(p[0], p[2])
            .is_some_and(|[_, top]| (top - p[1]).abs() < 0.01)
        {
            best = Some((t, p, index));
        }
    }
    best
}

/// A surface as a preset's name and the colour it's tinted, if any; None for one that isn't a
/// preset's.
pub fn surface_parts(surface: &Value) -> Option<(String, Option<[u8; 3]>)> {
    let hex = |v: &Value| -> Option<[u8; 3]> {
        let h = v.as_str()?.strip_prefix('#')?;
        let n = u32::from_str_radix(h, 16).ok().filter(|_| h.len() == 6)?;
        Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
    };
    match surface {
        Value::String(name) => Some((name.clone(), None)),
        Value::Object(o) => Some((
            o.get("preset")?.as_str()?.to_string(),
            o.get("color").and_then(hex),
        )),
        _ => None,
    }
}

/// A surface of preset `name`, tinted `tint` if it is.
pub fn surface_of(name: &str, tint: Option<[u8; 3]>) -> Value {
    match tint {
        Some([r, g, b]) => json!({ "preset": name, "color": format!("#{r:02x}{g:02x}{b:02x}") }),
        None => Value::String(name.to_string()),
    }
}

/// The yaw, degrees, to the nearest 5°, that squares a floor to a camera looking along
/// `forward`, putting its first side to the camera's right.
pub fn camera_yaw(forward: [f32; 3]) -> f64 {
    let (rx, rz) = (f64::from(-forward[2]), f64::from(forward[0]));
    ((-rz).atan2(rx).to_degrees() / 5.0).round() * 5.0
}
