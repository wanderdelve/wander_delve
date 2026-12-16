//! Handles to move, turn and size one thing along the axes of a frame, its own or the world's: an
//! arrow along each axis, a ring about each, or a knob on each face with one in the middle. What a
//! drag's done is told from where it began, so whoever holds them can work from how the thing was.

use super::handles::{ARROW_PX, NEAR_PX, RING_PX};
use super::view::{Shown, View, distance, to_segment};
use egui::{Color32, Pos2, Stroke, pos2};
use glam::DVec3;

const RING_POINTS: usize = 48;
/// The least a face's knob is from the middle, and how big the knobs are, points.
const KNOB_OUT_PX: f64 = 22.;
const KNOB_PX: f32 = 5.;
/// How far the middle knob's dragged to double the size, points.
const DOUBLE_PX: f32 = 100.;
/// The least a ring faces you to be turned by where the pointer is on its level, not how far it's
/// gone along it.
const FACING: f64 = 0.2;
const COLOURS: [Color32; 3] = [
    Color32::from_rgb(240, 70, 70),
    Color32::from_rgb(90, 220, 90),
    Color32::from_rgb(80, 140, 255),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Move,
    Turn,
    Size,
}

/// What the handles are round: its middle, its axes, each a unit vector, and how far it reaches
/// along each, feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub middle: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub half: [f64; 3],
}

/// One handle: along or about an axis, 0 to 2, a face by its axis and which end, -1 or 1, or the
/// middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    Arrow(usize),
    Ring(usize),
    Face(usize, f64),
    Middle,
}

/// What a drag's done since it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pull {
    /// So far along an axis, feet.
    Move(usize, f64),
    /// So far about an axis, degrees, the way a right hand's fingers curl round it.
    Turn(usize, f64),
    /// A face so far out along its axis, feet.
    Face(usize, f64, f64),
    /// All of it, so many times as big.
    Grow(f64),
}

#[derive(Clone, Copy, Debug)]
struct Held {
    grip: Grip,
    frame: Frame,
    from: Pos2,
    /// For a ring that's edge on: the way along it on the screen, points a radian.
    along: Option<egui::Vec2>,
}

#[derive(Clone, Debug, Default)]
pub struct FrameHandles {
    pub mode: Mode,
    held: Option<Held>,
}

fn at(view: &Shown, p: DVec3) -> Option<Pos2> {
    view.screen([p.x, p.z], p.y).map(|[x, y]| pos2(x, y))
}

fn ray(view: &Shown, p: Pos2) -> (DVec3, DVec3) {
    (view.camera.at.as_dvec3(), view.ray(p).as_dvec3().normalize())
}

/// How far along the line through `middle` the way `axis` the pointer at `p` is, feet.
fn along_axis(view: &Shown, middle: DVec3, axis: DVec3, p: Pos2) -> Option<f64> {
    let (from, way) = ray(view, p);
    let (w, b) = (from - middle, way.dot(axis));
    let apart = 1. - b * b;
    (apart > 1e-3).then(|| (axis.dot(w) - b * way.dot(w)) / apart)
}

impl Frame {
    fn middle(&self) -> DVec3 {
        DVec3::from_array(self.middle)
    }

    fn axis(&self, k: usize) -> DVec3 {
        DVec3::from_array(self.axes[k])
    }

    /// How many feet a point on the screen covers at its middle.
    fn per_point(&self, view: &Shown) -> f64 {
        view.feet_per_point([self.middle[0], self.middle[2]], self.middle[1])
    }

    fn arrow_end(&self, view: &Shown, k: usize) -> DVec3 {
        self.middle() + self.axis(k) * f64::from(ARROW_PX) * self.per_point(view)
    }

    /// Where the ring about axis `k` is, `turn` radians round.
    fn on_ring(&self, view: &Shown, k: usize, turn: f64) -> DVec3 {
        let (u, v) = (self.axis((k + 1) % 3), self.axis((k + 2) % 3));
        self.middle() + (u * turn.cos() + v * turn.sin()) * f64::from(RING_PX) * self.per_point(view)
    }

    fn ring(&self, view: &Shown, k: usize) -> Vec<Pos2> {
        (0..=RING_POINTS)
            .filter_map(|n| {
                let turn = n as f64 / RING_POINTS as f64 * std::f64::consts::TAU;
                at(view, self.on_ring(view, k, turn))
            })
            .collect()
    }

    fn knob(&self, view: &Shown, k: usize, side: f64) -> DVec3 {
        let out = self.half[k].max(KNOB_OUT_PX * self.per_point(view));
        self.middle() + self.axis(k) * side * out
    }

    /// How far round the ring about axis `k` the pointer is, radians, where the ring's level
    /// faces you enough to say.
    fn turn_at(&self, view: &Shown, k: usize, p: Pos2) -> Option<f64> {
        let (from, way) = ray(view, p);
        let axis = self.axis(k);
        let facing = way.dot(axis);
        if facing.abs() < FACING {
            return None;
        }
        let t = (self.middle() - from).dot(axis) / facing;
        let out = from + way * t - self.middle();
        let (u, v) = (self.axis((k + 1) % 3), self.axis((k + 2) % 3));
        (t > 0.).then(|| out.dot(v).atan2(out.dot(u)))
    }
}

/// Where handle `grip` can be taken on the screen.
pub fn grip_place(view: &Shown, frame: &Frame, grip: Grip) -> Option<Pos2> {
    match grip {
        Grip::Arrow(k) => at(view, frame.arrow_end(view, k)),
        // Away from where it crosses the others.
        Grip::Ring(k) => at(view, frame.on_ring(view, k, std::f64::consts::FRAC_PI_4)),
        Grip::Face(k, side) => at(view, frame.knob(view, k, side)),
        Grip::Middle => at(view, frame.middle()),
    }
}

impl FrameHandles {
    pub fn new(mode: Mode) -> Self {
        Self { mode, held: None }
    }

    /// The handle near `p`, the nearest of them.
    pub fn grip_at(&self, view: &Shown, frame: &Frame, p: Pos2) -> Option<Grip> {
        let here = [p.x, p.y];
        let gap = |q: Option<Pos2>| q.map_or(f32::INFINITY, |q| distance(here, [q.x, q.y]));
        let middle = at(view, frame.middle())?;
        let all: Vec<(f32, Grip)> = match self.mode {
            Mode::Move => (0..3)
                .filter_map(|k| {
                    let end = at(view, frame.arrow_end(view, k))?;
                    Some((to_segment(here, middle.into(), end.into()), Grip::Arrow(k)))
                })
                .collect(),
            Mode::Turn => (0..3)
                .flat_map(|k| {
                    let ring = frame.ring(view, k);
                    let near = |w: &[Pos2]| (to_segment(here, w[0].into(), w[1].into()), Grip::Ring(k));
                    ring.windows(2).map(near).collect::<Vec<_>>()
                })
                .collect(),
            Mode::Size => (0..3)
                .flat_map(|k| [(k, -1.), (k, 1.)])
                .map(|(k, side)| (gap(at(view, frame.knob(view, k, side))), Grip::Face(k, side)))
                .chain([(gap(Some(middle)), Grip::Middle)])
                .collect(),
        };
        all.into_iter()
            .filter(|(d, _)| *d <= NEAR_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, grip)| grip)
    }

    /// A press at `p`: takes the handle there. Gives whether there was one.
    pub fn press(&mut self, view: &Shown, frame: &Frame, p: Pos2) -> bool {
        let Some(grip) = self.grip_at(view, frame, p) else {
            return false;
        };
        let along = match grip {
            Grip::Ring(k) if frame.turn_at(view, k, p).is_none() => Self::way_along(view, frame, k, p),
            _ => None,
        };
        self.held = Some(Held {
            grip,
            frame: *frame,
            from: p,
            along,
        });
        true
    }

    /// The way along the ring about axis `k` where it's nearest `p`, points a radian.
    fn way_along(view: &Shown, frame: &Frame, k: usize, p: Pos2) -> Option<egui::Vec2> {
        let step = std::f64::consts::TAU / RING_POINTS as f64;
        let place = |n: usize| at(view, frame.on_ring(view, k, n as f64 * step));
        let gap = |n: &usize| place(*n).map_or(f32::INFINITY, |q| q.distance(p));
        let nearest = (0..RING_POINTS).min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
        Some((place(nearest + 1)? - place(nearest)?) / step as f32)
    }

    pub fn held(&self) -> Option<Grip> {
        self.held.map(|h| h.grip)
    }

    /// What's been done once the pointer's at `p`, from where it was pressed.
    pub fn drag_to(&self, view: &Shown, p: Pos2) -> Option<Pull> {
        let Held {
            grip,
            frame,
            from,
            along,
        } = self.held?;
        let feet = |k: usize| {
            let on = |p| along_axis(view, frame.middle(), frame.axis(k), p);
            Some(on(p)? - on(from)?)
        };
        Some(match grip {
            Grip::Arrow(k) => Pull::Move(k, feet(k)?),
            Grip::Face(k, side) => Pull::Face(k, side, feet(k)? * side),
            Grip::Middle => {
                let by = (p.x - from.x) - (p.y - from.y);
                Pull::Grow(f64::from(2f32.powf(by / DOUBLE_PX)))
            }
            Grip::Ring(k) => {
                let turned = match along {
                    Some(way) => f64::from((p - from).dot(way) / way.length_sq().max(1e-3)),
                    None => frame.turn_at(view, k, p)? - frame.turn_at(view, k, from)?,
                };
                Pull::Turn(k, (turned.to_degrees() + 540.).rem_euclid(360.) - 180.)
            }
        })
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    pub fn draw(&self, painter: &egui::Painter, view: &Shown, frame: &Frame) {
        let held = self.held();
        let shade = |grip: Grip, colour: Color32| {
            if held == Some(grip) {
                Color32::WHITE
            } else {
                colour
            }
        };
        let Some(middle) = at(view, frame.middle()) else {
            return;
        };
        for (k, colour) in COLOURS.into_iter().enumerate() {
            match self.mode {
                Mode::Move => {
                    if let Some(end) = at(view, frame.arrow_end(view, k)) {
                        let stroke = Stroke::new(3., shade(Grip::Arrow(k), colour));
                        painter.arrow(middle, end - middle, stroke);
                    }
                }
                Mode::Turn => {
                    let stroke = Stroke::new(2.5, shade(Grip::Ring(k), colour));
                    painter.add(egui::Shape::line(frame.ring(view, k), stroke));
                }
                Mode::Size => {
                    for side in [-1., 1.] {
                        if let Some(knob) = at(view, frame.knob(view, k, side)) {
                            let colour = shade(Grip::Face(k, side), colour);
                            painter.line_segment([middle, knob], Stroke::new(1.5, colour));
                            let square = egui::Rect::from_center_size(knob, egui::Vec2::splat(2. * KNOB_PX));
                            painter.rect_filled(square, 1., colour);
                        }
                    }
                }
            }
        }
        let colour = shade(Grip::Middle, Color32::from_rgb(255, 210, 60));
        let size = if self.mode == Mode::Size { KNOB_PX } else { 3. };
        painter.circle_filled(middle, size, colour);
    }
}
