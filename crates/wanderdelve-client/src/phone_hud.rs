//! What a phone shows along the screen's edges in place of the desktop's bars and frames'
//! statuses, as the old client's `cooldownRow.js` and `frameLayout.js` place them: your target's
//! statuses along the top, right of the frames; your cooldowns, soonest ready first, in a row along
//! the bottom between the stick's controls and the registers', over your statuses; and the global
//! cooldown as a thin line on the bottom edge, shrinking to the middle.

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};

use crate::hud::{Book, PHONE_CLEAR_RIGHT, initials};
use crate::scene::Scene;

/// The rows along the bottom: in from the left past shift, and from the right past the utility
/// register, how far up each sits from the bottom, and how tall.
const ROW_LEFT: f32 = 256.0;
const ROW_RIGHT: f32 = 196.0;
const COOLDOWNS_UP: f32 = 26.0;
const STATUSES_UP: f32 = 3.0;
const ROW_H: f32 = 20.0;
/// Your target's statuses: down from the top, and in from the left at least.
const TARGET_DOWN: f32 = 14.0;
const TARGET_LEFT: f32 = 452.0;
/// A cooldown's icon, and the gap after it.
const ICON_PX: f32 = 18.0;
const ICON_GAP: f32 = 6.0;
/// Cooldowns ending within this many seconds of each other show as one.
const TOGETHER_SECS: f64 = 0.1;
/// The global cooldown's line.
const GCD_H: f32 = 2.0;
const GCD_COLOR: Color32 = Color32::from_rgb(0xe0, 0xa4, 0x3a);

/// Where your target's statuses start and how far right they run, in `view`, past the frames
/// along the top, which reach `frames_right`.
pub fn target_strip(view: Rect, frames_right: f32) -> (Pos2, f32) {
    let left = (view.left() + TARGET_LEFT).max(frames_right + 12.0);
    (
        pos2(left, view.top() + TARGET_DOWN),
        view.right() - PHONE_CLEAR_RIGHT,
    )
}

/// Where your statuses start and how far right they run, in `view`.
pub fn your_strip(view: Rect) -> (Pos2, f32) {
    let top = view.bottom() - STATUSES_UP - ROW_H + 1.0;
    (pos2(view.left() + ROW_LEFT, top), view.right() - ROW_RIGHT)
}

/// Your abilities still cooling down at `now`, by id with the seconds left, soonest ready first,
/// those ending within a tenth of a second of the one before left out as the same.
pub fn cooling<'a>(
    cooldowns: impl IntoIterator<Item = (&'a String, &'a crate::bars::Wait)>,
    now: f64,
) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = cooldowns
        .into_iter()
        .filter(|(_, (_, until))| *until > now)
        .map(|(id, (_, until))| (id.clone(), until - now))
        .collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let mut kept: Vec<(String, f64)> = Vec::new();
    for (id, left) in out {
        if kept.last().is_none_or(|(_, last)| left - last > TOGETHER_SECS) {
            kept.push((id, left));
        }
    }
    kept
}

/// Draws your cooldowns in their row along the bottom of `view`, each its ability's initials
/// with the time left beside, as many as fit.
pub fn cooldowns(painter: &Painter, view: Rect, scene: &Scene, book: &Book) {
    let Some(you) = scene.you.as_ref() else {
        return;
    };
    let top = view.bottom() - COOLDOWNS_UP - ROW_H;
    let right = view.right() - ROW_RIGHT;
    let mut x = view.left() + ROW_LEFT;
    for (id, left) in cooling(&scene.cooldowns, scene.now()) {
        let text = crate::bars::cooldown_text(left);
        let font = FontId::proportional(11.0);
        let width = painter
            .layout_no_wrap(text.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        if x + ICON_PX + 2.0 + width > right {
            break;
        }
        let icon = Rect::from_min_size(pos2(x, top + 1.0), Vec2::splat(ICON_PX));
        painter.rect(
            icon,
            CornerRadius::same(3),
            Color32::from_rgb(0x14, 0x14, 0x1c),
            Stroke::new(1.0, Color32::from_white_alpha(90)),
            egui::StrokeKind::Inside,
        );
        let name = book.ability(&you.class, &id).0;
        painter.text(
            icon.center(),
            Align2::CENTER_CENTER,
            initials(&name),
            FontId::proportional(9.0),
            Color32::WHITE,
        );
        let at = pos2(icon.right() + 2.0, icon.center().y);
        painter.text(
            at + vec2(1.0, 1.0),
            Align2::LEFT_CENTER,
            &text,
            font.clone(),
            Color32::BLACK,
        );
        painter.text(at, Align2::LEFT_CENTER, &text, font, Color32::WHITE);
        x = at.x + width + ICON_GAP;
    }
}

/// Draws the global cooldown, while it runs, as a line along the bottom edge of `view`,
/// shrinking to the middle as it ends.
pub fn gcd(painter: &Painter, view: Rect, scene: &Scene) {
    let share = crate::bars::to_go(scene.gcd, scene.now());
    if share <= 0.0 {
        return;
    }
    let half = view.width() * share / 2.0;
    let line = Rect::from_x_y_ranges(
        view.center().x - half..=view.center().x + half,
        view.bottom() - GCD_H..=view.bottom(),
    );
    painter.rect_filled(line, 0.0, GCD_COLOR);
}

/// How long a notice shows, in seconds, how far down the screen, and its colour.
const NOTICE_SECS: f64 = 2.0;
const NOTICE_DOWN: f32 = 0.22;
const NOTICE_COLOR: Color32 = Color32::from_rgb(0xff, 0x60, 0x50);

/// A line in red a little below the top for a moment, such as what a status you tapped does.
#[derive(Debug, Default)]
pub struct Notice {
    shown: Option<(String, f64)>,
}

impl Notice {
    /// Shows `text` from `now` in seconds, in place of what showed.
    pub fn show(&mut self, text: String, now: f64) {
        self.shown = Some((text, now + NOTICE_SECS));
    }

    /// What shows at `now`, if anything.
    pub fn text(&self, now: f64) -> Option<&str> {
        self.shown
            .as_ref()
            .filter(|(_, until)| *until > now)
            .map(|(text, _)| text.as_str())
    }

    /// Draws it in the middle of `view` near the top, while it shows at `now`.
    pub fn draw(&self, painter: &Painter, view: Rect, now: f64) {
        let Some(text) = self.text(now) else {
            return;
        };
        let at = pos2(view.center().x, view.top() + view.height() * NOTICE_DOWN);
        let font = FontId::proportional(14.0);
        let width = view.width() - 48.0;
        let mut job = egui::text::LayoutJob::simple(text.to_string(), font, NOTICE_COLOR, width);
        job.halign = egui::Align::Center;
        let galley = painter.layout_job(job);
        let shadow = Color32::from_black_alpha(200);
        let top = at - vec2(0.0, galley.size().y / 2.0);
        painter.galley_with_override_text_color(top + vec2(1.0, 1.0), galley.clone(), shadow);
        painter.galley(top, galley, NOTICE_COLOR);
    }
}

#[cfg(test)]
#[path = "phone_hud_tests.rs"]
mod tests;
