//! What a phone shows along the screen's edges in place of the desktop's bars and frames'
//! statuses, as the old client's `cooldownRow.js` and `frameLayout.js` place them: your target's
//! statuses along the top, right of the frames; your cooldowns, soonest ready first, in a row along
//! the bottom between the stick's controls and the registers', over your statuses, over your
//! experience; and the global cooldown as a thin line on the bottom edge, shrinking to the middle. With chat hidden, what's
//! said near you shows a moment near the top (`announce.js`), refusals and what a tapped status
//! does a little below it, and quest progress lower down.

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};

use crate::hud::{Book, PHONE_CLEAR_RIGHT, initials};
use crate::scene::Scene;

/// The rows along the bottom: in from the left past shift, and from the right past the utility
/// register, how far up each sits from the bottom, and how tall.
const ROW_LEFT: f32 = 256.0;
const ROW_RIGHT: f32 = 196.0;
const COOLDOWNS_UP: f32 = 31.0;
const STATUSES_UP: f32 = 9.0;
const ROW_H: f32 = 20.0;
/// The experience bar, under your statuses: how far up, and how tall.
const XP_UP: f32 = 3.0;
const XP_H: f32 = 5.0;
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

/// Where your experience bar goes in `view`, under your statuses, as wide as their row.
pub fn xp_rect(view: Rect) -> Rect {
    let bottom = view.bottom() - XP_UP;
    Rect::from_min_max(
        pos2(view.left() + ROW_LEFT, bottom - XP_H),
        pos2(view.right() - ROW_RIGHT, bottom),
    )
}

/// The pet bar's bottom, clear of shift and the utility register, and the most it's wide before
/// it wraps; and the gap between it and the cast bar over it.
const PET_UP: f32 = 80.0;
pub const PET_W: f32 = 400.0;
const OVER_GAP: f32 = 6.0;
/// How far over the cast bar's top quest progress ends.
const PROGRESS_GAP: f32 = 12.0;
/// The cast bar's height, as hud draws it.
const CAST_H: f32 = 18.0;

/// Packs the pet bar's buttons close on a phone.
pub fn compact(ui: &mut egui::Ui) {
    ui.set_max_width(PET_W);
    let spacing = ui.spacing_mut();
    spacing.item_spacing = vec2(4.0, 4.0);
    spacing.button_padding = vec2(6.0, 4.0);
    spacing.interact_size.y = 26.0;
}

/// Where the pet bar's bottom middle goes in `view`.
pub fn pet_bar_at(view: Rect) -> Pos2 {
    pos2(view.center().x, view.bottom() - PET_UP)
}

/// Where the cast bar's bottom middle goes in `view`: where the pet bar goes, or over it while it
/// shows, its top at `pet_top`.
pub fn cast_bar_at(view: Rect, pet_top: Option<f32>) -> Pos2 {
    let bottom = pet_top.map_or(view.bottom() - PET_UP, |top| top - OVER_GAP);
    pos2(view.center().x, bottom)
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

/// The most rings round a register, and how long a wait can be and still show as one.
const RINGS: usize = 2;
const RING_SECS: f64 = 60.0;

/// How long a register flashes as one of its waits ends, and how long a wait has to be to flash
/// as it ends, so that waits no longer than the global cooldown don't flash every time.
const FLASH_SECS: f64 = 0.5;
const FLASH_LEAST_SECS: f64 = 1.5;

/// What a register shows of its bar's waits.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RegisterWaits {
    /// Its rings, innermost first: each wait's share of a minute.
    pub rings: Vec<f32>,
    /// How far through its flash it is, 0 to 1, while a wait has just ended.
    pub flash: Option<f32>,
}

/// What a register whose bar holds `ids` shows of its waits: its two soonest ready, its ability's
/// own or its school's lockout, under a minute left, soonest first, each as its share of a minute,
/// so a full ring is a minute to go; and a flash as one ends. The global cooldown is left out, as
/// it holds them all alike.
pub fn register_waits(ids: &[String], scene: &Scene, book: &Book) -> RegisterWaits {
    let class = scene.you.as_ref().map_or("", |you| you.class.as_str());
    waits_of(
        ids,
        |id| {
            let own = scene.cooldowns.get(id).copied().unwrap_or_default();
            let (_, schools) = book.ability(class, id);
            let locked = schools.iter().filter_map(|s| scene.lockouts.get(s).copied());
            crate::bars::later(std::iter::once(own).chain(locked))
        },
        scene.now(),
    )
}

/// What `register_waits` shows, each of `ids` waiting `wait(id)`, at `now`.
pub fn waits_of(ids: &[String], wait: impl Fn(&str) -> crate::bars::Wait, now: f64) -> RegisterWaits {
    let mut seen: Vec<&str> = Vec::new();
    let mut waits: Vec<crate::bars::Wait> = Vec::new();
    let mut ended: Option<f64> = None;
    for id in ids.iter().filter(|id| !id.is_empty()) {
        if seen.contains(&id.as_str()) {
            continue;
        }
        seen.push(id);
        let w = wait(id);
        let since = now - w.1;
        if w.1 > now && w.1 - now < RING_SECS {
            waits.push(w);
        } else if (0.0..FLASH_SECS).contains(&since) && w.1 - w.0 > FLASH_LEAST_SECS {
            ended = Some(ended.map_or(since, |e: f64| e.min(since)));
        }
    }
    waits.sort_by(|a, b| a.1.total_cmp(&b.1));
    RegisterWaits {
        rings: waits
            .into_iter()
            .take(RINGS)
            .map(|w| ((w.1 - now) / RING_SECS) as f32)
            .collect(),
        flash: ended.map(|since| (since / FLASH_SECS) as f32),
    }
}

/// Draws your cooldowns in their row along the bottom of `view`, each its ability's icon, or its
/// initials where it has none, with the time left beside, as many as fit.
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
        let (shown, tint) = book.icon(&you.class, &id);
        let letters = initials(&name);
        crate::icons::paint_or_letters(
            painter,
            icon,
            &shown,
            tint,
            &letters,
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

/// What's said that shows: the kinds, how long each line shows in seconds, how many at once, how
/// far down they start, and their text's size.
const ANNOUNCED: [&str; 5] = ["say", "yell", "zone", "party", "whisper"];
const ANNOUNCE_SECS: f64 = 2.5;
const ANNOUNCE_LINES: usize = 2;
const ANNOUNCE_DOWN: f32 = 48.0;
const ANNOUNCE_PX: f32 = 12.0;
/// How far in from each side what's written down the middle wraps, clear of a camera there.
const CLEAR_SIDE: f32 = 72.0;

/// The lines said near you, or to you, showing a moment while chat's hidden.
#[derive(Debug, Default)]
pub struct Announce {
    lines: Vec<(String, Color32, f64)>,
}

impl Announce {
    /// Takes `line` from the log at `now` in seconds: what others say near you, in your zone or
    /// party, or whisper you shows, the newest pushing out the oldest past two.
    pub fn hear(&mut self, line: &crate::log::Line, now: f64) {
        if line.who.is_empty() || !ANNOUNCED.contains(&line.kind) {
            return;
        }
        let color = crate::log_view::color_of(line.kind);
        self.lines.push((line.text.clone(), color, now + ANNOUNCE_SECS));
        let over = self.lines.len().saturating_sub(ANNOUNCE_LINES);
        self.lines.drain(..over);
    }

    /// What shows at `now`, oldest first.
    pub fn shown(&mut self, now: f64) -> Vec<&str> {
        self.lines.retain(|(_, _, until)| *until > now);
        self.lines.iter().map(|(text, _, _)| text.as_str()).collect()
    }

    /// Draws them near the top of `view`, at `now`, each on a dark band.
    pub fn draw(&mut self, painter: &Painter, view: Rect, now: f64) {
        self.lines.retain(|(_, _, until)| *until > now);
        let mut top = view.top() + ANNOUNCE_DOWN;
        for (text, color, _) in &self.lines {
            let font = FontId::proportional(ANNOUNCE_PX);
            let galley = painter.layout(text.clone(), font, *color, view.width() - 2.0 * CLEAR_SIDE);
            let band = Rect::from_center_size(
                pos2(view.center().x, top + galley.size().y / 2.0 + 2.0),
                galley.size() + vec2(12.0, 4.0),
            );
            painter.rect_filled(band, CornerRadius::same(4), Color32::from_black_alpha(115));
            painter.galley(band.min + vec2(6.0, 2.0), galley, *color);
            top = band.bottom() + 2.0;
        }
    }
}

/// Quest progress lines' colour.
const PROGRESS_COLOR: Color32 = Color32::from_rgb(0x7f, 0xe0, 0x7f);

/// Draws the latest quest `progress` in the middle of `view`, its last line ending over the cast
/// bar, whose bottom is at `cast`.
pub fn progress(painter: &Painter, view: Rect, cast: Pos2, progress: &[crate::quests::Progress]) {
    let mut bottom = cast.y - CAST_H - PROGRESS_GAP;
    for p in progress.iter().rev() {
        let color = if p.failed { NOTICE_COLOR } else { PROGRESS_COLOR };
        let at = pos2(view.center().x, bottom);
        let font = FontId::proportional(13.0);
        painter.text(
            at + vec2(1.0, 1.0),
            Align2::CENTER_BOTTOM,
            &p.text,
            font.clone(),
            Color32::BLACK,
        );
        let line = painter.text(at, Align2::CENTER_BOTTOM, &p.text, font, color);
        bottom = line.top() - 2.0;
    }
}

/// Where a phone's alerts start down the middle, under two lines of what's said, and the gap
/// between one and the next.
pub const ALERTS_FROM: f32 = 100.0;
const ALERT_GAP: f32 = 6.0;

/// Where `area` goes: in the middle at the next spot down a phone's `column` of alerts, or
/// where `desktop` puts it.
pub fn placed(
    area: egui::Area,
    screen: Rect,
    column: Option<&f32>,
    desktop: impl FnOnce(egui::Area) -> egui::Area,
) -> egui::Area {
    match column {
        Some(y) => area
            .pivot(Align2::CENTER_TOP)
            .fixed_pos(pos2(screen.center().x, *y)),
        None => desktop(area),
    }
}

/// Moves a phone's `column` of alerts on past one that took `rect`.
pub fn took(column: Option<&mut f32>, rect: Rect) {
    if let Some(y) = column {
        *y = rect.bottom() + ALERT_GAP;
    }
}

/// How long a notice shows, in seconds, and its colour.
const NOTICE_SECS: f64 = 2.0;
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

    /// Draws it in the middle of `view` at the next spot down the `column` of alerts, while it
    /// shows at `now`.
    pub fn draw(&self, painter: &Painter, view: Rect, now: f64, column: &mut f32) {
        let Some(text) = self.text(now) else {
            return;
        };
        let font = FontId::proportional(14.0);
        let width = view.width() - 2.0 * CLEAR_SIDE;
        let mut job = egui::text::LayoutJob::simple(text.to_string(), font, NOTICE_COLOR, width);
        job.halign = egui::Align::Center;
        let galley = painter.layout_job(job);
        let shadow = Color32::from_black_alpha(200);
        let top = pos2(view.center().x, *column);
        let size = galley.size();
        painter.galley_with_override_text_color(top + vec2(1.0, 1.0), galley.clone(), shadow);
        painter.galley(top, galley, NOTICE_COLOR);
        took(Some(column), Rect::from_min_size(top, size));
    }
}

#[cfg(test)]
#[path = "phone_hud_tests.rs"]
mod tests;
