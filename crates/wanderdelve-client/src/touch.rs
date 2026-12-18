//! Play's controls on a phone, held sideways: a thumbstick at the bottom left runs forward and
//! back and strafes, and a jump button sits at the bottom right, with a down button right of the
//! stick while you swim, which jump swims up from. A finger dragged anywhere else turns you and
//! the camera together, and two pinch to zoom. Several fingers work at once.
//!
//! On a desktop in phone mode, the mouse is a finger, so the controls can be tried without a
//! phone.

use std::collections::BTreeMap;

use egui::{Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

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
            scale,
        }
    }

    /// The controls in `ctx`'s window, as big as the screen's own points say however big the
    /// interface is.
    pub fn in_window(ctx: &egui::Context) -> Layout {
        Layout::on(ctx.content_rect(), 1.0 / ctx.zoom_factor())
    }

    /// The control under `at`, if any, with down only while you swim.
    fn under(&self, at: Pos2, swimming: bool) -> Option<Role> {
        let near = |to: Pos2, radius: f32| at.distance(to) <= radius * self.scale;
        if near(self.stick, STICK_RADIUS) {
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
    /// Dragging the view, which turns you.
    Turn,
}

#[derive(Debug, Clone, Copy)]
struct Finger {
    role: Role,
    at: Pos2,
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
}

/// The fingers on the screen, and what each does.
#[derive(Debug, Default)]
pub struct Touch {
    fingers: BTreeMap<u64, Finger>,
    turned: Vec2,
    /// Two fingers' gap as it was and is, while they pinch.
    pinch: Option<(f32, f32)>,
}

impl Touch {
    /// Takes in a frame's `events`: touches, or with `mouse` the mouse's left button as a finger.
    pub fn feed(&mut self, events: &[egui::Event], layout: &Layout, swimming: bool, mouse: bool) {
        for event in events {
            match *event {
                egui::Event::Touch { id, phase, pos, .. } if !mouse => match phase {
                    egui::TouchPhase::Start => self.down(id.0, pos, layout, swimming),
                    egui::TouchPhase::Move => self.moved(id.0, pos),
                    egui::TouchPhase::End | egui::TouchPhase::Cancel => self.up(id.0),
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    ..
                } if mouse => {
                    if pressed {
                        self.down(MOUSE, pos, layout, swimming);
                    } else {
                        self.up(MOUSE);
                    }
                }
                egui::Event::PointerMoved(pos) if mouse => self.moved(MOUSE, pos),
                _ => {}
            }
        }
    }

    fn down(&mut self, id: u64, at: Pos2, layout: &Layout, swimming: bool) {
        let role = layout.under(at, swimming).unwrap_or(Role::Turn);
        self.fingers.insert(id, Finger { role, at });
        // A second finger on the view pinches, and neither turns till one's lifted.
        self.pinch = self.gap().map(|gap| (gap, gap));
    }

    fn moved(&mut self, id: u64, to: Pos2) {
        let Some(finger) = self.fingers.get_mut(&id) else {
            return;
        };
        let by = to - finger.at;
        finger.at = to;
        if finger.role != Role::Turn {
            return;
        }
        match (self.pinch, self.gap()) {
            (Some((from, _)), Some(gap)) => self.pinch = Some((from, gap)),
            _ => self.turned += by,
        }
    }

    fn up(&mut self, id: u64) {
        self.fingers.remove(&id);
        if self.gap().is_none() {
            self.pinch = None;
        }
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
        }
    }

    /// Whether a finger's turning you.
    pub fn turning(&self) -> bool {
        self.pinch.is_none() && self.fingers.values().any(|f| f.role == Role::Turn)
    }

    /// Draws the controls.
    pub fn draw(&self, painter: &egui::Painter, layout: &Layout, swimming: bool) {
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
    }
}

#[cfg(test)]
#[path = "touch_tests.rs"]
mod tests;
