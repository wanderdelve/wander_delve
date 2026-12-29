//! Play's controls on a phone, held sideways: a thumbstick at the bottom left runs forward and
//! back and strafes, and a jump button sits at the bottom right, with a down button right of the
//! stick while you swim, which jump swims up from. A finger dragged anywhere else turns you and
//! the camera together, and two pinch to zoom, or swipe together to open things. The registers on the right fire your bars, as
//! `registers` says, with shift at the bottom firing their shifted bars. Several fingers work at once.
//!
//! On a desktop in phone mode, the mouse is a finger, so the controls can be tried without a
//! phone.

use std::collections::BTreeMap;

use egui::{Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

use crate::registers::{self, REGISTERS, Way};
use crate::walking::Held;

// Sizes are the screen's own points, which the interface's size doesn't shrink.

/// How far in from the screen's sides a touch can start the phone's back swipe. What's touched
/// keeps clear of it, but down the bottom `KEPT` of each side, which the app takes back from the
/// phone, and where the stick, jump and the last register sit further out.
pub const SIDE: f32 = 48.0;
/// The most of each side, up from the bottom, a phone lets an app take back.
pub const KEPT: f32 = 200.0;
/// How far in from the screen's top and bottom the phone's own swipes start, which it never gives
/// up.
pub const EDGE: f32 = 24.0;
/// The stick's round, from the screen's bottom left corner to its middle, and how wide.
const STICK_FROM: Vec2 = vec2(28.0 + 60.0, EDGE + 8.0 + 60.0);
const STICK_RADIUS: f32 = 60.0;
const KNOB_RADIUS: f32 = 26.0;
/// How far the knob goes, and the share of that it goes before it moves you.
const REACH: f32 = 50.0;
const DEAD: f32 = 0.35;
/// Jump, from the screen's bottom right corner to its middle.
const JUMP_FROM: Vec2 = vec2(28.0 + 28.0, EDGE + 8.0 + 28.0);
const JUMP_RADIUS: f32 = 28.0;
/// Down, from the bottom left corner, while you swim: over the menu button.
const DOWN_FROM: Vec2 = vec2(186.0 + 26.0, EDGE + 106.0 + 26.0);
const DOWN_RADIUS: f32 = 26.0;

/// The first three registers, from the screen's top right corner to the first's middle, and how
/// far down each next one is.
const REGISTERS_FROM: Vec2 = vec2(SIDE + 17.0 + 28.0, 68.0 + 28.0);
const REGISTER_STEP: f32 = 70.0;
/// The fourth register, from the bottom right corner, left of jump.
const MORE_FROM: Vec2 = vec2(98.0 + 28.0, EDGE + 8.0 + 28.0);
const REGISTER_RADIUS: f32 = 28.0;
/// Shift, from the bottom left corner, right of the stick with room between.
const SHIFT_FROM: Vec2 = vec2(186.0 + 26.0, EDGE + 4.0 + 26.0);
const SHIFT_RADIUS: f32 = 26.0;
/// The menu button's middle, from the bottom left corner, over shift, and half its size.
const MENU_FROM: Vec2 = vec2(186.0 + 26.0, EDGE + 64.0 + MENU_HALF);
pub const MENU_HALF: f32 = 17.0;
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

/// How far a swipe across goes, and how much more across than up or down, to count.
const SWIPE_ACROSS: f32 = 40.0;
/// About how big the chat button is, which the corner keeps clear of a cutout for.
const CHAT_W: f32 = 56.0;
const CHAT_H: f32 = 24.0;

/// Which way a finger from `from` to `to` swiped across: 1 for to the left, as to bring on what's
/// next, -1 for to the right, or None for up, down or a little.
pub fn swiped_across(from: Pos2, to: Pos2) -> Option<isize> {
    let by = to - from;
    (by.x.abs() >= SWIPE_ACROSS && by.x.abs() > 1.5 * by.y.abs()).then_some(if by.x < 0.0 { 1 } else { -1 })
}

/// How far two fingers' middle goes in a swipe, how much more that way than across it, and how much
/// the gap between them can change, past which they're pinching.
const SWIPE_TOGETHER: f32 = 70.0;
const SWIPE_STRAIGHT: f32 = 2.0;
const SWIPE_GAP: f32 = 40.0;

/// The key action two fingers run by swiping together `by`, if it's far enough one way: down
/// opens chat, up the quick map, right the spellbook, to arrange your bars, and left your bags.
fn swiped_together(by: Vec2) -> Option<&'static str> {
    let (x, y) = (by.x.abs(), by.y.abs());
    if y >= SWIPE_TOGETHER && y > SWIPE_STRAIGHT * x {
        Some(if by.y > 0.0 { "chat" } else { "quickMap" })
    } else if x >= SWIPE_TOGETHER && x > SWIPE_STRAIGHT * y {
        Some(if by.x > 0.0 { "spellbook" } else { "bags" })
    } else {
        None
    }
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
    /// The menu button's middle.
    pub menu: Pos2,
    /// The screen's top right corner.
    pub corner: Pos2,
    /// The whole screen.
    pub screen: Rect,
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
            menu: pos2(
                screen.left() + MENU_FROM.x * scale,
                screen.bottom() - MENU_FROM.y * scale,
            ),
            corner: screen.right_top(),
            screen,
            scale,
        }
    }

    /// The controls in `ctx`'s window, as big as the screen's own points say however big the
    /// interface is.
    pub fn in_window(ctx: &egui::Context) -> Layout {
        let mut layout = Layout::on(ctx.content_rect(), 1.0 / ctx.zoom_factor());
        layout.clear_of(&crate::cutouts::of(ctx), ctx.content_rect());
        layout
    }

    /// Moves each control that meets one of `cutouts` on `screen` clear of it, and the corner,
    /// which what goes along the top right is placed from, clear for the chat button.
    pub fn clear_of(&mut self, cutouts: &[Rect], screen: Rect) {
        let s = self.scale;
        let clear = |at: &mut Pos2, radius: f32| {
            let round = Rect::from_center_size(*at, Vec2::splat(2.0 * radius * s));
            *at += crate::cutouts::clearing(cutouts, screen, round);
        };
        clear(&mut self.stick, STICK_RADIUS);
        clear(&mut self.jump, JUMP_RADIUS);
        clear(&mut self.down, DOWN_RADIUS);
        clear(&mut self.shift, SHIFT_RADIUS);
        clear(&mut self.menu, MENU_HALF);
        for at in &mut self.registers {
            clear(at, REGISTER_RADIUS);
        }
        let chat = self.chat_button();
        self.corner.x += crate::cutouts::clearing(cutouts, screen, chat).x;
    }

    /// About where the chat button is, in the top right corner, which windows keep below.
    pub fn chat_button(&self) -> Rect {
        let s = self.scale;
        Rect::from_min_max(
            pos2(self.top_right() - CHAT_W * s, self.corner.y + 8.0),
            pos2(self.top_right(), self.corner.y + 8.0 + CHAT_H * s),
        )
    }

    /// How far right what's touched along the top can reach, clear of the back swipe.
    pub fn top_right(&self) -> f32 {
        self.corner.x - SIDE * self.scale
    }

    /// The right edge of the stick's round, for what goes beside it.
    pub fn stick_right(&self) -> f32 {
        self.stick.x + STICK_RADIUS * self.scale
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

    /// Whether a control's under `at`, for taps on the view to pass it by, counting the bars'
    /// slots while you arrange them.
    pub fn covers(&self, at: Pos2, swimming: bool, binding: bool) -> bool {
        self.under(at, swimming).is_some() || (binding && self.slot_under(at).is_some())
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
    /// Flicking the party grid's cell for member `id`, whose middle is `middle`, from where it
    /// touched.
    Cell {
        id: i64,
        middle: Pos2,
        from: Pos2,
    },
    Shift,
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
    /// Whether it's gone out of a register's or a cell's ring, so it's no tap.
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
    /// The key action two fingers swiping together run, if they just did.
    pub swiped: Option<&'static str>,
    /// The slots the registers fired, as bar and slot on a phone's bars.
    pub fired: Vec<(usize, usize)>,
    /// The members whose cells were flicked, each with the bar and slot to cast on them.
    pub cast: Vec<(i64, (usize, usize))>,
    /// The slots tapped while you arrange the bars.
    pub tapped: Vec<(usize, usize)>,
}

/// Two fingers on the view, since the second touched.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pair {
    /// Their middle and gap as the second touched.
    middle: Pos2,
    gap: f32,
    /// The gap the camera's zoomed to.
    zoomed: f32,
    doing: PairDoing,
}

/// What two fingers on the view are doing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PairDoing {
    /// Pinching or swiping: it isn't clear yet.
    Either,
    /// Pinching, so they can't swipe any more.
    Pinching,
    /// They've swiped, and do nothing more till one's lifted.
    Swiped,
}

/// The fingers on the screen, and what each does.
#[derive(Debug, Default)]
pub struct Touch {
    fingers: BTreeMap<u64, Finger>,
    turned: Vec2,
    /// The two fingers on the view, while two are.
    pair: Option<Pair>,
    swiped: Option<&'static str>,
    fired: Vec<(usize, usize)>,
    /// The party grid's cells and their members, while they flick.
    pub cells: Vec<(Rect, i64)>,
    /// The slots a cell can't cast, what's in them not being for a friend.
    pub unhelpful: Vec<(usize, usize)>,
    cast: Vec<(i64, (usize, usize))>,
    /// Whether you're arranging the bars, the spellbook open: the registers' slots show beside
    /// them to tap, and they flick nothing.
    pub binding: bool,
    /// While you arrange the bars, whether the shifted bars show, as if shift were held: the
    /// spellbook's over shift.
    pub shift_shown: bool,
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
        self.swipe(layout);
    }

    /// Tells a swipe from a pinch, once all a frame's moves are in, as each finger's come apart.
    fn swipe(&mut self, layout: &Layout) {
        let (Some(mut pair), Some((a, b))) = (self.pair, self.two()) else {
            return;
        };
        if pair.doing != PairDoing::Either {
            return;
        }
        if (a.distance(b) - pair.gap).abs() >= SWIPE_GAP * layout.scale {
            pair.doing = PairDoing::Pinching;
        } else if let Some(action) = swiped_together((a.lerp(b, 0.5) - pair.middle) / layout.scale) {
            pair.doing = PairDoing::Swiped;
            self.swiped = Some(action);
        }
        self.pair = Some(pair);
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
        let cell = self.cells.iter().find(|(r, _)| !self.binding && r.contains(at));
        let mut role = layout
            .under(at, swimming)
            .or(cell.map(|(r, id)| Role::Cell {
                id: *id,
                middle: r.center(),
                from: at,
            }))
            .unwrap_or(Role::Turn);
        if self.binding {
            let shifted = self.shifted();
            if let Some((r, way)) = layout.slot_under(at) {
                self.tapped.push(registers::slot_at(r, way, shifted));
                role = Role::Idle;
            } else if let Role::Register(r) = role {
                self.tapped.push(registers::tap_at(r, shifted));
                role = Role::Idle;
            }
        }
        // One flick at a time: a second finger on a register or a cell does nothing.
        if matches!(role, Role::Register(_) | Role::Cell { .. }) && self.flicking().is_some() {
            role = Role::Idle;
        }
        let finger = Finger {
            role,
            at,
            since: now,
            left: false,
        };
        self.fingers.insert(id, finger);
        // A second finger on the view pinches or swipes, and neither turns till one's lifted. A
        // swipe from the screen's edge is the phone's own.
        if role == Role::Turn {
            let inside = layout.screen.shrink2(vec2(SIDE, EDGE) * layout.scale);
            self.pair = self.two().map(|(a, b)| Pair {
                middle: a.lerp(b, 0.5),
                gap: a.distance(b),
                zoomed: a.distance(b),
                doing: if inside.contains(a) && inside.contains(b) {
                    PairDoing::Either
                } else {
                    PairDoing::Pinching
                },
            });
        }
    }

    fn moved(&mut self, id: u64, to: Pos2, layout: &Layout) {
        let Some(finger) = self.fingers.get_mut(&id) else {
            return;
        };
        let by = to - finger.at;
        finger.at = to;
        if let Some(from) = flicked_from(finger.role, layout)
            && (to - from).length() >= registers::FLICK * layout.scale
        {
            finger.left = true;
        }
        if finger.role == Role::Turn && self.pair.is_none() {
            self.turned += by;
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
                Some(w) => self.fired.push(registers::slot_at(r, w, shifted)),
                None if registers::is_tap(finger.left, now - finger.since) => {
                    self.fired.push(registers::tap_at(r, shifted));
                }
                None => {}
            }
        }
        if let (Role::Cell { id, from, .. }, true) = (finger.role, lifted)
            && let Some(w) = registers::flick_way((finger.at - from) / layout.scale, &registers::WAYS)
        {
            self.cast.push((id, registers::cell_slot(w)));
        }
        if self.two().is_none() {
            self.pair = None;
        }
    }

    /// Forgets each finger lifted in a frame that doesn't show play, such as one loading where a
    /// portal took you, so a stick let go of then stops you. What it was doing doesn't happen.
    pub fn hear_lifts(&mut self, events: &[egui::Event]) {
        for event in events {
            match *event {
                egui::Event::Touch {
                    id,
                    phase: egui::TouchPhase::End | egui::TouchPhase::Cancel,
                    ..
                } => {
                    self.fingers.remove(&id.0);
                }
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    self.fingers.remove(&MOUSE);
                }
                _ => {}
            }
        }
        if self.two().is_none() {
            self.pair = None;
        }
    }

    /// Lets go of a cell being flicked, its finger having done something else by being held.
    pub fn let_go(&mut self) {
        for finger in self.fingers.values_mut() {
            if matches!(finger.role, Role::Cell { .. }) {
                finger.role = Role::Idle;
            }
        }
    }

    /// Whether a finger's holding shift, or the shifted bars are shown to arrange.
    fn shifted(&self) -> bool {
        (self.binding && self.shift_shown) || self.fingers.values().any(|f| f.role == Role::Shift)
    }

    /// The register or cell being flicked, and where the finger is, if one is.
    fn flicking(&self) -> Option<(Role, Pos2)> {
        self.fingers
            .values()
            .find(|f| matches!(f.role, Role::Register(_) | Role::Cell { .. }))
            .map(|f| (f.role, f.at))
    }

    /// Where the two fingers on the view are, if two are.
    fn two(&self) -> Option<(Pos2, Pos2)> {
        let mut turning = self.fingers.values().filter(|f| f.role == Role::Turn);
        Some((turning.next()?.at, turning.next()?.at))
    }

    /// How far the two fingers on the view have pinched since it was last asked: the gap then and
    /// now. While they might be swiping, they pinch only once the gap's changed more than their
    /// middle's moved.
    fn pinched(&mut self) -> Option<(f32, f32)> {
        let (a, b) = self.two()?;
        let pair = self.pair.as_mut()?;
        let gap = a.distance(b);
        let pinching = match pair.doing {
            PairDoing::Pinching => true,
            PairDoing::Either => (gap - pair.gap).abs() > a.lerp(b, 0.5).distance(pair.middle),
            PairDoing::Swiped => false,
        };
        let from = pair.zoomed;
        if !pinching || gap == from {
            return None;
        }
        pair.zoomed = gap;
        Some((from, gap))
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
        let pinch = self.pinched();
        Moves {
            held,
            turn: (turned != Vec2::ZERO).then_some(turned),
            pinch,
            turning: self.turning(),
            swiped: self.swiped.take(),
            fired: std::mem::take(&mut self.fired),
            cast: std::mem::take(&mut self.cast),
            tapped: std::mem::take(&mut self.tapped),
        }
    }

    /// Whether a finger's turning you.
    pub fn turning(&self) -> bool {
        self.pair.is_none() && self.fingers.values().any(|f| f.role == Role::Turn)
    }

    /// Draws the controls, the registers labelled by `named(bar, slot)`, the name of what a
    /// phone's bar holds there, "" for nothing, and ringed and flashed by `waits(bar)`, what the
    /// register firing `bar` shows of its waits. While you arrange the bars, `held` is the slot
    /// you've tapped to move.
    pub fn draw(
        &self,
        painter: &egui::Painter,
        layout: &Layout,
        swimming: bool,
        named: impl Fn(usize, usize) -> String,
        waits: impl Fn(usize) -> crate::phone_hud::RegisterWaits,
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
            let on = flicking.is_some_and(|(f, _)| f == Role::Register(r));
            let (bar, slot) = registers::tap_at(r, shifted);
            let (fill, edge) = match (on, r == registers::MORE) {
                _ if self.binding && held == Some((bar, slot)) => (dark, Color32::WHITE),
                _ if self.binding => (dark, Color32::from_rgba_unmultiplied(143, 183, 217, 220)),
                (true, _) => (Color32::from_rgba_unmultiplied(224, 164, 58, 64), lit),
                (false, true) => (dark, Color32::from_rgba_unmultiplied(224, 164, 58, 180)),
                (false, false) => (dark, Color32::from_white_alpha(140)),
            };
            painter.circle(*at, REGISTER_RADIUS * k, fill, Stroke::new(2.0 * k, edge));
            if !self.binding {
                let shown = waits(bar);
                for (n, share) in shown.rings.into_iter().enumerate() {
                    let radius = (REGISTER_RADIUS + WAIT_RING_OUT + n as f32 * WAIT_RING_STEP) * k;
                    wait_ring(painter, *at, radius, share, k);
                }
                if let Some(t) = shown.flash {
                    ready_flash(painter, *at, t, k);
                }
            }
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
        if self.binding {
            self.draw_slots(painter, layout, &named, held);
        }
        // The flick going on: its ring, and what it'd fire, out the way it points.
        if let Some((role, finger)) = flicking
            && let Some(from) = flicked_from(role, layout)
        {
            // A cell's ring goes round the cell, wherever on it the finger touched.
            let (round, ways) = match role {
                Role::Cell { middle, .. } => (middle, &registers::WAYS[..]),
                Role::Register(r) => (from, registers::ways_of(r)),
                _ => return,
            };
            let ring = Stroke::new(2.0 * k, Color32::from_rgba_unmultiplied(224, 164, 58, 204));
            painter.circle_stroke(round, RING_RADIUS * k, ring);
            // Past far it still shows what's that way, dimmed, as it fires nothing.
            let by = (finger - from) / layout.scale;
            if let Some(w) = registers::pointed(by, ways) {
                let (bar, slot) = match role {
                    Role::Register(r) => registers::slot_at(r, w, shifted),
                    _ => registers::cell_slot(w),
                };
                // A cell greys what isn't for a friend, as it casts nothing.
                let grey = matches!(role, Role::Cell { .. }) && self.unhelpful.contains(&(bar, slot));
                let text = named(bar, slot);
                let middle = round + w.toward().normalized() * PICKED_OUT * k;
                let edge = if by.length() > registers::FAR || grey {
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
                    if grey {
                        Color32::from_gray(110)
                    } else {
                        Color32::WHITE
                    },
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
                let at = registers::slot_at(r, *way, shifted);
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

/// How far out past a register its first wait's ring goes, how far apart its rings are, and
/// how thick they are.
const WAIT_RING_OUT: f32 = 3.5;
const WAIT_RING_STEP: f32 = 3.0;
const WAIT_RING_W: f32 = 1.5;

/// A wait's ring round `middle`: a faint track, and over it what's still to go, `share` of the
/// way round clockwise from the top, shrinking back to it.
fn wait_ring(painter: &egui::Painter, middle: Pos2, radius: f32, share: f32, k: f32) {
    let track = Stroke::new(WAIT_RING_W * k, Color32::from_white_alpha(40));
    painter.circle_stroke(middle, radius, track);
    let steps = (64.0 * share).ceil().max(2.0) as usize;
    let turn = std::f32::consts::TAU * share;
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = turn * i as f32 / steps as f32;
            middle + Vec2::new(a.sin(), -a.cos()) * radius
        })
        .collect();
    let left = Stroke::new(WAIT_RING_W * k, Color32::from_white_alpha(215));
    painter.add(egui::Shape::line(points, left));
}

/// How far past a register's rim its flash spreads as a wait ends.
const FLASH_OUT: f32 = 12.0;

/// A register's flash as a wait ends, `t` of the way through: its face lit and a bright ring
/// spreading out from its rim, both fading.
fn ready_flash(painter: &egui::Painter, middle: Pos2, t: f32, k: f32) {
    let fade = (1.0 - t).clamp(0.0, 1.0);
    let glow = Color32::from_rgba_unmultiplied(255, 240, 200, (110.0 * fade) as u8);
    painter.circle_filled(middle, REGISTER_RADIUS * k, glow);
    let ring = Color32::from_rgba_unmultiplied(255, 244, 214, (235.0 * fade) as u8);
    let radius = (REGISTER_RADIUS + FLASH_OUT * t) * k;
    painter.circle_stroke(middle, radius, Stroke::new((3.0 - 2.0 * t) * k, ring));
}

/// Where a flick `role` is doing is measured from: the middle of a register, or where a finger
/// touched a cell.
fn flicked_from(role: Role, layout: &Layout) -> Option<Pos2> {
    match role {
        Role::Register(r) => Some(layout.registers[r]),
        Role::Cell { from, .. } => Some(from),
        _ => None,
    }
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
