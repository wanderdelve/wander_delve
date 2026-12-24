//! The play windows on a phone: each opens clear of the stick and the registers, or to one side
//! where two are used together, stays put, and scrolls inside when it's too tall. A finger held
//! still on something shows its tooltip till it lifts, and doesn't use it; a quick tap does.

use egui::{Align2, Context, Id, InputOptions, Rect, pos2, vec2};

use crate::touch::{EDGE, Layout};

/// How long a finger holds still on something before its tooltip shows, in seconds, and how far
/// it can slip and still be holding.
pub const HOLD_SECS: f64 = 0.45;
const SLIP: f32 = 10.0;
/// A tooltip wait no finger reaches, for while none's held.
const NEVER: f32 = 1.0e6;
/// What's left round a window, and between two side by side.
const GAP: f32 = 8.0;

/// Where a window goes on a phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// In the middle, between the stick and the registers.
    Middle,
    /// The left half of the screen, or the right, for two used together.
    Left,
    Right,
    /// Down the left, clear of the slots beside the registers while you arrange them.
    ByBars,
}

fn id() -> Id {
    Id::unique("on a phone")
}

/// Whether `ctx` is laid out for a phone.
pub fn on(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(id())).unwrap_or(false)
}

/// Lays `ctx` out for a `phone` or not, and has a held finger stand in for a pointer resting on
/// something. Call it each frame, before anything shows.
pub fn set(ctx: &Context, phone: bool) {
    let was = on(ctx);
    if !phone && !was {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(id(), phone));
    if phone != was {
        ctx.options_mut(|o| {
            let usual = InputOptions::default();
            o.input_options.max_click_duration = if phone {
                HOLD_SECS
            } else {
                usual.max_click_duration
            };
            o.input_options.max_click_dist = if phone { SLIP } else { usual.max_click_dist };
        });
    }
    let usual = egui::style::Interaction::default();
    let (delay, still) = match (phone, held(ctx)) {
        (false, _) => (usual.tooltip_delay, usual.show_tooltips_only_when_still),
        // A finger's never quite still, so how long it's held is all that counts.
        (true, true) => (0.0, false),
        (true, false) => (NEVER, true),
    };
    if ctx.global_style().interaction.tooltip_delay != delay {
        ctx.global_style_mut(|s| {
            s.interaction.tooltip_delay = delay;
            s.interaction.show_tooltips_only_when_still = still;
        });
    }
}

/// Whether a finger's been held on one spot long enough to show what's there.
pub fn held(ctx: &Context) -> bool {
    ctx.input(|i| {
        let p = &i.pointer;
        let long = p.press_start_time().is_some_and(|at| i.time - at >= HOLD_SECS);
        let near = p
            .press_origin()
            .zip(p.latest_pos())
            .is_some_and(|(from, at)| from.distance(at) <= SLIP);
        p.primary_down() && long && near
    })
}

/// The part of a phone's screen a window can take: clear of the back swipe and the camera at its
/// sides, and of the home swipe along its bottom.
pub fn room(ctx: &Context) -> Rect {
    let screen = ctx.content_rect();
    let across = crate::cutouts::across(ctx, screen, screen.top(), screen.bottom());
    Rect::from_min_max(
        pos2(across.min, screen.top() + GAP),
        pos2(across.max, screen.bottom() - EDGE / ctx.zoom_factor()),
    )
}

/// The part of it a window on `side` can take.
pub fn part(ctx: &Context, side: Side) -> Rect {
    let mut part = room(ctx);
    let layout = Layout::in_window(ctx);
    match side {
        Side::Middle => {
            part.min.x = part.min.x.max(layout.stick_right() + GAP);
            part.max.x = part.max.x.min(layout.registers_left() - GAP);
        }
        Side::Left => part.max.x = part.center().x - GAP / 2.0,
        Side::Right => part.min.x = part.center().x + GAP / 2.0,
        Side::ByBars => part.max.x = part.max.x.min(layout.slot(0, 0).left() - GAP),
    }
    // The chat button's drawn over windows, so one reaching under it starts below it.
    let chat = layout.chat_button();
    if part.intersects(chat) {
        part.min.y = part.min.y.max(chat.bottom() + GAP);
    }
    part
}

/// A window laid out for a phone.
pub trait OnPhone {
    /// On a phone, puts it on `side` and has it scroll there; elsewhere leaves it as it is.
    fn on_phone(self, ctx: &Context, side: Side) -> Self;
}

impl OnPhone for egui::Window<'_> {
    fn on_phone(self, ctx: &Context, side: Side) -> Self {
        if !on(ctx) {
            return self;
        }
        let part = part(ctx, side);
        let (pivot, at) = match side {
            Side::Middle => (Align2::CENTER_CENTER, part.center()),
            Side::Left | Side::ByBars => (Align2::LEFT_CENTER, part.left_center()),
            Side::Right => (Align2::RIGHT_CENTER, part.right_center()),
        };
        self.pivot(pivot)
            .fixed_pos(at)
            .constrain_to(part)
            .default_size(part.size())
            .min_size(vec2(0.0, 0.0))
            .max_size(part.size())
            .resizable(false)
            .collapsible(false)
            .vscroll(true)
    }
}

/// How wide the answers are, beside what they answer.
const ANSWERS_W: f32 = 200.0;

/// Shows what's said and what you can answer, each given `state`: one over the other, or on a
/// phone side by side, so the answers show without scrolling to them.
pub fn beside<S, R>(
    ui: &mut egui::Ui,
    state: &mut S,
    said: impl FnOnce(&mut egui::Ui, &mut S),
    answers: impl FnOnce(&mut egui::Ui, &mut S) -> R,
) -> R {
    if !on(ui.ctx()) {
        said(ui, state);
        ui.add_space(6.0);
        return answers(ui, state);
    }
    ui.horizontal_top(|ui| {
        let wide = ui.available_width() - ANSWERS_W - ui.spacing().item_spacing.x;
        ui.vertical(|ui| {
            ui.set_width(wide);
            said(ui, state);
        });
        ui.vertical(|ui| {
            ui.set_width(ANSWERS_W);
            answers(ui, state)
        })
        .inner
    })
    .inner
}

#[cfg(test)]
#[path = "phone_windows_tests.rs"]
mod tests;
