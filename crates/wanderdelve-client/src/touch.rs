//! Play's controls on a phone, held sideways: a thumbstick at the bottom left runs forward and
//! back and strafes, and a jump button sits at the bottom right, with a down button right of the
//! stick while you swim, which jump swims up from. A finger dragged anywhere else turns you and
//! the camera together, and two pinch to zoom. The registers on the right fire your bars, as
//! `registers` says, with shift at the bottom and the buttons picking their pair of bars at the
//! top. Several fingers work at once.
//!
//! On a desktop in phone mode, the mouse is a finger, so the controls can be tried without a
//! phone.

use std::collections::BTreeMap;

use egui::{Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

use crate::registers::{self, PAIRS, REGISTERS, Way};
use crate::walking::Held;

// Sizes are the screen's own points, which the interface's size doesn't shrink.

/// How far in from the screen's sides and bottom the controls keep, clear of the phone's own
/// swipes from its edges.
const EDGE: f32 = 24.0;
/// The stick's round, from the screen's bottom left corner to its middle, and how wide.
const STICK_FROM: Vec2 = vec2(EDGE + 28.0 + 60.0, EDGE + 28.0 + 60.0);
const STICK_RADIUS: f32 = 60.0;
const KNOB_RADIUS: f32 = 26.0;
/// How far the knob goes, and the share of that it goes before it moves you.
const REACH: f32 = 50.0;
const DEAD: f32 = 0.35;
/// Jump, from the screen's bottom right corner to its middle.
const JUMP_FROM: Vec2 = vec2(EDGE + 41.0 + 28.0, EDGE + 25.0 + 28.0);
const JUMP_RADIUS: f32 = 28.0;
/// Down, from the bottom left corner, while you swim.
const DOWN_FROM: Vec2 = vec2(EDGE + 170.0 + 26.0, EDGE + 86.0 + 26.0);
const DOWN_RADIUS: f32 = 26.0;

/// The first three registers, from the screen's top right corner to the first's middle, and how
/// far down each next one is.
const REGISTERS_FROM: Vec2 = vec2(EDGE + 41.0 + 28.0, 68.0 + 28.0);
const REGISTER_STEP: f32 = 70.0;
/// The fourth register, from the bottom right corner, left of jump.
const MORE_FROM: Vec2 = vec2(EDGE + 111.0 + 28.0, EDGE + 20.0 + 28.0);
const REGISTER_RADIUS: f32 = 28.0;
/// Shift, from the bottom left corner, right of the stick.
const SHIFT_FROM: Vec2 = vec2(EDGE + 170.0 + 26.0, EDGE + 22.0 + 26.0);
const SHIFT_RADIUS: f32 = 26.0;
/// The buttons picking the pair of bars, from the top right corner, bars 1 and 2 rightmost.
const PAIRS_FROM: Vec2 = vec2(16.0, 8.0);
const PAIR_SIZE: Vec2 = vec2(44.0, 30.0);
const PAIR_GAP: f32 = 6.0;
/// The ring a flick has to leave, and how far out what it picks shows.
const RING_RADIUS: f32 = 45.0;
const PICKED_OUT: f32 = 48.0;
const PICKED_SIZE: f32 = 40.0;

/// While you arrange the bars, a register's slots in a row to its left: how far from it, how
/// big, and the gap between.
const SLOTS_OFF: f32 = 10.0;
const SLOT_SIZE: f32 = 40.0;
const SLOT_GAP: f32 = 6.0;

/// How far a swipe up goes, and how much more up than across, to count.
const SWIPE_UP: f32 = 60.0;

/// Whether a finger from `from` to `to` swiped up, rather than across or a little.
pub fn swiped_up(from: Pos2, to: Pos2) -> bool {
    let by = to - from;
    by.y <= -SWIPE_UP && -by.y > 1.5 * by.x.abs()
}

/// The mouse's finger, in phone mode on a desktop.
const MOUSE: u64 = u64::MAX;

/// Where the controls are on a screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub stick: Pos2,
    pub jump: Pos2,
    pub down: Pos2,
    pub registers: [Pos2; REGISTERS],
    pub shift: Pos2,
    /// The buttons picking the pair of bars, by pair.
    pub pairs: [Rect; PAIRS],
    /// The interface's points to one of the screen's own.
    pub scale: f32,
}

impl Layout {
    /// The controls on `screen`, in the interface's points, `scale` of them to one of the
    /// screen's own.
    pub fn on(screen: Rect, scale: f32) -> Layout {
        Layout {
            stick: pos2(
                screen.left() + STICK_FROM.x * scale,
                screen.bottom() - STICK_FROM.y * scale,
            ),
            jump: pos2(
                screen.right() - JUMP_FROM.x * scale,
                screen.bottom() - JUMP_FROM.y * scale,
            ),
            down: pos2(
                screen.left() + DOWN_FROM.x * scale,
                screen.bottom() - DOWN_FROM.y * scale,
            ),
            registers: std::array::from_fn(|r| {
                if r == registers::MORE {
                    pos2(
                        screen.right() - MORE_FROM.x * scale,
                        screen.bottom() - MORE_FROM.y * scale,
                    )
                } else {
                    let y = REGISTERS_FROM.y + r as f32 * REGISTER_STEP;
                    pos2(
                        screen.right() - REGISTERS_FROM.x * scale,
                        screen.top() + y * scale,
                    )
                }
            }),
            shift: pos2(
                screen.left() + SHIFT_FROM.x * scale,
                screen.bottom() - SHIFT_FROM.y * scale,
            ),
            pairs: std::array::from_fn(|b| {
                let right = PAIRS_FROM.x + b as f32 * (PAIR_SIZE.x + PAIR_GAP);
                let corner = pos2(
                    screen.right() - right * scale,
                    screen.top() + PAIRS_FROM.y * scale,
                );
                Rect::from_min_size(corner - vec2(PAIR_SIZE.x * scale, 0.0), PAIR_SIZE * scale)
            }),
            scale,
        }
    }

    /// The controls in `ctx`'s window, as big as the screen's own points say however big the
    /// interface is.
    pub fn in_window(ctx: &egui::Context) -> Layout {
        Layout::on(ctx.content_rect(), 1.0 / ctx.zoom_factor())
    }

    /// The left edge of the controls along the top, for what goes beside them.
    pub fn top_left(&self) -> f32 {
        self.pairs.iter().map(|r| r.left()).fold(f32::INFINITY, f32::min)
    }

    /// The left edge of the registers down the right, for what goes beside them.
    pub fn registers_left(&self) -> f32 {
        self.registers[0].x - REGISTER_RADIUS * self.scale
    }

    /// Where register `register`'s `k`th slot sits while you arrange the bars, in the order its
    /// ways go.
    pub fn slot(&self, register: usize, k: usize) -> Rect {
        let n = registers::ways_of(register).len() as f32;
        let s = self.scale;
        let at = self.registers[register];
        let right = at.x - (REGISTER_RADIUS + SLOTS_OFF) * s;
        let left = right - (n * SLOT_SIZE + (n - 1.0) * SLOT_GAP) * s;
        let x = left + k as f32 * (SLOT_SIZE + SLOT_GAP) * s;
        Rect::from_min_size(pos2(x, at.y - SLOT_SIZE / 2.0 * s), Vec2::splat(SLOT_SIZE * s))
    }

    /// The register and way of the slot under `at` while you arrange the bars, if one is.
    fn slot_under(&self, at: Pos2) -> Option<(usize, Way)> {
        (0..REGISTERS).find_map(|r| {
            let ways = registers::ways_of(r);
            (0..ways.len())
                .find(|k| self.slot(r, *k).contains(at))
                .map(|k| (r, ways[k]))
        })
    }

    /// The control under `at`, if any, with down only while you swim.
    fn under(&self, at: Pos2, swimming: bool) -> Option<Role> {
        let near = |to: Pos2, radius: f32| at.distance(to) <= radius * self.scale;
        if let Some(r) = (0..REGISTERS).find(|r| near(self.registers[*r], REGISTER_RADIUS)) {
            Some(Role::Register(r))
        } else if let Some(b) = (0..PAIRS).find(|b| self.pairs[*b].contains(at)) {
            Some(Role::Pair(b))
        } else if near(self.shift, SHIFT_RADIUS) {
            Some(Role::Shift)
        } else if near(self.stick, STICK_RADIUS) {
            Some(Role::Stick)
        } else if near(self.jump, JUMP_RADIUS) {
            Some(Role::Jump)
        } else if swimming && near(self.down, DOWN_RADIUS) {
            Some(Role::Down)
        } else {
            None
        }
    }

    /// Whether a control's under `at`, for taps on the view to pass it by.
    pub fn covers(&self, at: Pos2, swimming: bool) -> bool {
        self.under(at, swimming).is_some()
    }
}

/// What a finger's doing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Role {
    Stick,
    Jump,
    Down,
    /// Flicking or tapping a register.
    Register(usize),
    Shift,
    /// Picking a pair of bars.
    Pair(usize),
    /// Dragging the view, which turns you.
    Turn,
    /// Doing nothing till it's lifted.
    Idle,
}

#[derive(Debug, Clone, Copy)]
struct Finger {
    role: Role,
    at: Pos2,
    /// When it touched, in egui's seconds.
    since: f64,
    /// Whether it's gone out of a register's ring, so it's no tap.
    left: bool,
}

/// What the fingers did since it was last asked.
#[derive(Debug, Default, PartialEq)]
pub struct Moves {
    /// The moving actions held: forward, back, strafing, jump and down ("sit", as its key).
    pub held: Held,
    /// How far a finger turning you went.
    pub turn: Option<Vec2>,
    /// Two fingers pinching: how far apart they were, and are.
    pub pinch: Option<(f32, f32)>,
    /// Whether a finger's on the view turning you, moving or not.
    pub turning: bool,
    /// The slots the registers fired, as bar and slot on a phone's bars.
    pub fired: Vec<(usize, usize)>,
    /// The slots tapped while you arrange the bars.
    pub tapped: Vec<(usize, usize)>,
}

/// The fingers on the screen, and what each does.
#[derive(Debug, Default)]
pub struct Touch {
    fingers: BTreeMap<u64, Finger>,
    turned: Vec2,
    /// Two fingers' gap as it was and is, while they pinch.
    pinch: Option<(f32, f32)>,
    /// The pair of bars the registers fire, but for shift.
    pair: usize,
    fired: Vec<(usize, usize)>,
    /// Whether you're arranging the bars, the spellbook open: the registers' slots show beside
    /// them to tap, and they flick nothing.
    pub binding: bool,
    tapped: Vec<(usize, usize)>,
}

impl Touch {
    /// Takes in a frame's `events`, at `now` in egui's seconds: touches, or with `mouse` the
    /// mouse's left button as a finger. A finger that starts where `covered` says a window is
    /// is left to the window.
    pub fn feed(
        &mut self,
        events: &[egui::Event],
        layout: &Layout,
        swimming: bool,
        mouse: bool,
        now: f64,
        covered: impl Fn(Pos2) -> bool,
    ) {
        for event in events {
            match *event {
                egui::Event::Touch { id, phase, pos, .. } if !mouse => match phase {
                    egui::TouchPhase::Start if covered(pos) => self.left_to_window(id.0, pos, now),
                    egui::TouchPhase::Start => self.down(id.0, pos, layout, swimming, now),
                    egui::TouchPhase::Move => self.moved(id.0, pos, layout),
                    egui::TouchPhase::End => {
                        self.moved(id.0, pos, layout);
                        self.up(id.0, layout, true, now);
                    }
                    egui::TouchPhase::Cancel => self.up(id.0, layout, false, now),
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    ..
                } if mouse => {
                    if pressed && covered(pos) {
                        self.left_to_window(MOUSE, pos, now);
                    } else if pressed {
                        self.down(MOUSE, pos, layout, swimming, now);
                    } else {
                        self.moved(MOUSE, pos, layout);
                        self.up(MOUSE, layout, true, now);
                    }
                }
                egui::Event::PointerMoved(pos) if mouse => self.moved(MOUSE, pos, layout),
                _ => {}
            }
        }
    }

    /// A finger on a window, which does nothing here till it's lifted.
    fn left_to_window(&mut self, id: u64, at: Pos2, now: f64) {
        let finger = Finger {
            role: Role::Idle,
            at,
            since: now,
            left: false,
        };
        self.fingers.insert(id, finger);
    }

    fn down(&mut self, id: u64, at: Pos2, layout: &Layout, swimming: bool, now: f64) {
        let mut role = layout.under(at, swimming).unwrap_or(Role::Turn);
        if self.binding {
            let shifted = self.shifted();
            if let Some((r, way)) = layout.slot_under(at) {
                self.tapped.push(self.bound_at(r, way, shifted));
                role = Role::Idle;
            } else if let Role::Register(r) = role {
                self.tapped.push(registers::tap_at(r, shifted));
                role = Role::Idle;
            }
        }
        if let Role::Pair(b) = role {
            self.pair = b;
        }
        // One flick at a time: a second finger on a register does nothing.
        if matches!(role, Role::Register(_)) && self.flicking().is_some() {
            role = Role::Idle;
        }
        let finger = Finger {
            role,
            at,
            since: now,
            left: false,
        };
        self.fingers.insert(id, finger);
        // A second finger on the view pinches, and neither turns till one's lifted.
        self.pinch = self.gap().map(|gap| (gap, gap));
    }

    fn moved(&mut self, id: u64, to: Pos2, layout: &Layout) {
        let Some(finger) = self.fingers.get_mut(&id) else {
            return;
        };
        let by = to - finger.at;
        finger.at = to;
        if let Role::Register(r) = finger.role
            && (to - layout.registers[r]).length() >= registers::FLICK * layout.scale
        {
            finger.left = true;
        }
        if finger.role != Role::Turn {
            return;
        }
        match (self.pinch, self.gap()) {
            (Some((from, _)), Some(gap)) => self.pinch = Some((from, gap)),
            _ => self.turned += by,
        }
    }

    /// A finger's gone: `lifted`, or called off. A register it's on fires as it lifts, the way it
    /// flicked, or its tap.
    fn up(&mut self, id: u64, layout: &Layout, lifted: bool, now: f64) {
        let Some(finger) = self.fingers.remove(&id) else {
            return;
        };
        if let (Role::Register(r), true) = (finger.role, lifted) {
            let shifted = self.shifted();
            match way(layout, r, finger.at) {
                Some(w) => self.fired.push(registers::slot_at(r, w, self.pair, shifted)),
                None if registers::is_tap(finger.left, now - finger.since) => {
                    self.fired.push(registers::tap_at(r, shifted));
                }
                None => {}
            }
        }
        if self.gap().is_none() {
            self.pinch = None;
        }
    }

    /// The slot register `register`'s way `way` shows while you arrange the bars: the picked
    /// pair's, shift changing only the fourth's.
    fn bound_at(&self, register: usize, way: Way, shifted: bool) -> (usize, usize) {
        let shifted = shifted && register == registers::MORE;
        registers::slot_at(register, way, self.pair, shifted)
    }

    /// Whether a finger's holding shift.
    fn shifted(&self) -> bool {
        self.fingers.values().any(|f| f.role == Role::Shift)
    }

    /// The register being flicked, and where the finger is, if one is.
    fn flicking(&self) -> Option<(usize, Pos2)> {
        self.fingers.values().find_map(|f| match f.role {
            Role::Register(r) => Some((r, f.at)),
            _ => None,
        })
    }

    /// The pair of bars the registers fire now, which shift changes.
    pub fn firing(&self) -> usize {
        registers::shifted_pair(self.pair, self.shifted() && !self.binding)
    }

    /// How far apart the two fingers on the view are, if two are.
    fn gap(&self) -> Option<f32> {
        let mut turning = self.fingers.values().filter(|f| f.role == Role::Turn);
        let (a, b) = (turning.next()?, turning.next()?);
        Some(a.at.distance(b.at))
    }

    /// Where the stick's knob is pushed, from its middle, if a finger's on it.
    fn knob(&self, layout: &Layout) -> Option<Vec2> {
        let finger = self.fingers.values().find(|f| f.role == Role::Stick)?;
        let by = (finger.at - layout.stick) / layout.scale;
        Some(if by.length() > REACH {
            by.normalized() * REACH
        } else {
            by
        })
    }

    /// What the fingers do now: what they hold, and how far they've turned and pinched since it
    /// was last asked.
    pub fn take(&mut self, layout: &Layout, swimming: bool) -> Moves {
        let mut held = Held::new();
        if let Some(knob) = self.knob(layout) {
            let by = knob / REACH;
            for (on, action) in [
                (by.y < -DEAD, "forward"),
                (by.y > DEAD, "back"),
                (by.x < -DEAD, "strafeLeft"),
                (by.x > DEAD, "strafeRight"),
            ] {
                if on {
                    held.insert(action);
                }
            }
        }
        for finger in self.fingers.values() {
            match finger.role {
                Role::Jump => held.insert("jump"),
                Role::Down if swimming => held.insert("sit"),
                _ => false,
            };
        }
        let turned = std::mem::take(&mut self.turned);
        let pinch = self.pinch.filter(|(from, to)| from != to);
        if let Some((_, to)) = &mut self.pinch {
            self.pinch = Some((*to, *to));
        }
        Moves {
            held,
            turn: (turned != Vec2::ZERO).then_some(turned),
            pinch,
            turning: self.turning(),
            fired: std::mem::take(&mut self.fired),
            tapped: std::mem::take(&mut self.tapped),
        }
    }

    /// Whether a finger's turning you.
    pub fn turning(&self) -> bool {
        self.pinch.is_none() && self.fingers.values().any(|f| f.role == Role::Turn)
    }

    /// Draws the controls, the registers labelled by `named(bar, slot)`, the name of what a
    /// phone's bar holds there, "" for nothing. While you arrange the bars, `held` is the slot
    /// you've tapped to move.
    pub fn draw(
        &self,
        painter: &egui::Painter,
        layout: &Layout,
        swimming: bool,
        named: impl Fn(usize, usize) -> String,
        held: Option<(usize, usize)>,
    ) {
        let k = layout.scale;
        let rim = Stroke::new(2.0 * k, Color32::from_white_alpha(90));
        let dark = Color32::from_black_alpha(70);
        painter.circle(layout.stick, STICK_RADIUS * k, Color32::from_black_alpha(64), rim);
        let knob = layout.stick + self.knob(layout).unwrap_or_default() * k;
        painter.circle_filled(knob, KNOB_RADIUS * k, Color32::from_white_alpha(115));
        let label = |at: Pos2, radius: f32, text: &str| {
            painter.circle(at, radius * k, dark, rim);
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(14.0 * k),
                Color32::from_gray(238),
            );
        };
        label(layout.jump, JUMP_RADIUS, "jump");
        if swimming {
            label(layout.down, DOWN_RADIUS, "down");
        }
        let lit = Color32::from_rgb(224, 164, 58);
        let shifted = self.shifted();
        let shift_fill = if shifted {
            Color32::from_rgba_unmultiplied(143, 183, 217, 115)
        } else {
            dark
        };
        let blue = Stroke::new(2.0 * k, Color32::from_rgba_unmultiplied(143, 183, 217, 180));
        painter.circle(layout.shift, SHIFT_RADIUS * k, shift_fill, blue);
        painter.text(
            layout.shift,
            egui::Align2::CENTER_CENTER,
            "shift",
            egui::FontId::proportional(12.0 * k),
            Color32::from_gray(238),
        );
        let flicking = self.flicking();
        for (r, at) in layout.registers.iter().enumerate() {
            let on = flicking.is_some_and(|(f, _)| f == r);
            let (bar, slot) = registers::tap_at(r, shifted);
            let (fill, edge) = match (on, r == registers::MORE) {
                _ if self.binding && held == Some((bar, slot)) => (dark, Color32::WHITE),
                _ if self.binding => (dark, Color32::from_rgba_unmultiplied(143, 183, 217, 220)),
                (true, _) => (Color32::from_rgba_unmultiplied(224, 164, 58, 64), lit),
                (false, true) => (dark, Color32::from_rgba_unmultiplied(224, 164, 58, 180)),
                (false, false) => (dark, Color32::from_white_alpha(140)),
            };
            painter.circle(*at, REGISTER_RADIUS * k, fill, Stroke::new(2.0 * k, edge));
            let width = 2.0 * (REGISTER_RADIUS - 6.0) * k;
            small(
                painter,
                *at,
                named(bar, slot),
                width,
                10.0 * k,
                Color32::from_white_alpha(200),
            );
        }
        let firing = self.firing();
        for (b, rect) in layout.pairs.iter().enumerate() {
            let on = b == firing;
            let fill = if on {
                lit
            } else {
                Color32::from_rgba_unmultiplied(20, 24, 22, 150)
            };
            painter.rect(
                *rect,
                8.0 * k,
                fill,
                Stroke::new(1.0 * k, Color32::from_white_alpha(128)),
                egui::StrokeKind::Inside,
            );
            let text = if on {
                Color32::from_rgb(29, 36, 32)
            } else {
                Color32::from_white_alpha(180)
            };
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{}-{}", 2 * b + 1, 2 * b + 2),
                egui::FontId::proportional(13.0 * k),
                text,
            );
        }
        if self.binding {
            self.draw_slots(painter, layout, &named, held);
        }
        // The flick going on: its ring, and what it'd fire, out the way it points.
        if let Some((r, finger)) = flicking {
            let from = layout.registers[r];
            let ring = Stroke::new(2.0 * k, Color32::from_rgba_unmultiplied(224, 164, 58, 204));
            painter.circle_stroke(from, RING_RADIUS * k, ring);
            // Past far it still shows what's that way, dimmed, as it fires nothing.
            let by = (finger - from) / layout.scale;
            if let Some(w) = registers::pointed(by, registers::ways_of(r)) {
                let (bar, slot) = registers::slot_at(r, w, self.pair, shifted);
                let text = named(bar, slot);
                let middle = from + w.toward().normalized() * PICKED_OUT * k;
                let edge = if by.length() > registers::FAR {
                    Color32::from_white_alpha(60)
                } else if text.is_empty() {
                    Color32::from_white_alpha(100)
                } else {
                    lit
                };
                let rect = Rect::from_center_size(middle, Vec2::splat(PICKED_SIZE * k));
                painter.rect(
                    rect,
                    8.0 * k,
                    Color32::from_rgb(20, 18, 24),
                    Stroke::new(2.0 * k, edge),
                    egui::StrokeKind::Inside,
                );
                small(
                    painter,
                    middle,
                    text,
                    (PICKED_SIZE - 6.0) * k,
                    9.0 * k,
                    Color32::WHITE,
                );
            }
        }
    }
}

impl Touch {
    /// Each register's slots in a row beside it, to tap while you arrange the bars, `held`
    /// ringed white, each with its way's arrow.
    fn draw_slots(
        &self,
        painter: &egui::Painter,
        layout: &Layout,
        named: &impl Fn(usize, usize) -> String,
        held: Option<(usize, usize)>,
    ) {
        let k = layout.scale;
        let shifted = self.shifted();
        let lit = Color32::from_rgb(224, 164, 58);
        for r in 0..REGISTERS {
            for (n, way) in registers::ways_of(r).iter().enumerate() {
                let rect = layout.slot(r, n);
                let at = self.bound_at(r, *way, shifted);
                let edge = if held == Some(at) { Color32::WHITE } else { lit };
                let fill = Color32::from_rgba_unmultiplied(20, 18, 24, 224);
                painter.rect(
                    rect,
                    6.0 * k,
                    fill,
                    Stroke::new(2.0 * k, edge),
                    egui::StrokeKind::Inside,
                );
                small(
                    painter,
                    rect.center(),
                    named(at.0, at.1),
                    rect.width() - 4.0 * k,
                    8.0 * k,
                    Color32::WHITE,
                );
                // Its way, as a little arrow in the corner.
                let tip = rect.right_bottom() - vec2(7.0, 7.0) * k;
                let toward = way.toward() * 4.0 * k;
                painter.arrow(tip - toward, toward * 2.0, Stroke::new(1.5 * k, Color32::WHITE));
            }
        }
    }
}

/// Writes `text` small round `middle`, wrapped to `width`.
fn small(painter: &egui::Painter, middle: Pos2, text: String, width: f32, size: f32, color: Color32) {
    let mut job = egui::text::LayoutJob::simple(text, egui::FontId::proportional(size), color, width);
    job.halign = egui::Align::Center;
    let galley = painter.layout_job(job);
    painter.galley(middle - vec2(0.0, galley.size().y / 2.0), galley, color);
}

/// The way a finger at `at` has flicked register `register`, if it's out of the ring and not
/// past far.
fn way(layout: &Layout, register: usize, at: Pos2) -> Option<Way> {
    let by = (at - layout.registers[register]) / layout.scale;
    registers::flick_way(by, registers::ways_of(register))
}

#[cfg(test)]
#[path = "touch_tests.rs"]
mod tests;
